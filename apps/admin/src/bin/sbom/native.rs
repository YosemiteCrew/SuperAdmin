use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const ADDON: &str = ".next/server/superadmin.node";
const STAGED: &str = "native/index.node";
const REPORTS: [(Format, &str); 2] = [
    (Cyclone, ".next/server/superadmin.native.cdx.json"),
    (Spdx, ".next/server/superadmin.native.spdx.json"),
];

fn library(dir: &Path) -> PathBuf {
    dir.join(format!("libsuperadmin{}", env::consts::DLL_SUFFIX))
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Package {
    name: String,
    version: String,
}

type Graph = BTreeMap<Package, BTreeSet<Package>>;

fn graph(tree: &str) -> Result<(Package, Graph)> {
    let mut graph = Graph::new();
    let mut stack = Vec::new();
    for line in tree.lines() {
        let mut words = line.split_whitespace();
        let depth: usize = words.next().ok_or("missing depth")?.parse()?;
        let name = words.next().ok_or("missing crate")?;
        let version = words
            .next()
            .and_then(|v| v.strip_prefix('v'))
            .ok_or("missing version")?;
        if depth > stack.len()
            || (depth == 0 && !stack.is_empty())
            || version.is_empty()
            || (depth > 0 && words.next().is_some())
        {
            return Err("invalid Cargo dependency tree".into());
        }
        let package = Package {
            name: name.into(),
            version: version.into(),
        };
        stack.truncate(depth);
        if let Some(parent) = stack.last() {
            graph.get_mut(parent).unwrap().insert(package.clone());
        }
        graph.entry(package.clone()).or_default();
        stack.push(package);
    }
    let root = stack
        .into_iter()
        .next()
        .ok_or("empty Cargo dependency tree")?;
    if root.name != "superadmin" || !graph[&root].iter().any(|p| p.name == "neon") {
        return Err("missing native runtime dependency".into());
    }
    Ok((root, graph))
}

fn output(cmd: &mut Command) -> Result<String> {
    let out = cmd.stderr(Stdio::inherit()).output()?;
    if !out.status.success() {
        return Err(format!(
            "{} failed: {}",
            cmd.get_program().to_string_lossy(),
            out.status
        )
        .into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

fn digest(path: &Path) -> Result<String> {
    let file = fs::symlink_metadata(path)?;
    if !file.is_file() || file.len() == 0 {
        return Err("expected a nonempty native artifact".into());
    }
    let hash = match Command::new("sha256sum").arg(path).output() {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            output(Command::new("shasum").args(["-a", "256"]).arg(path))?
        }
        result => {
            let out = result?;
            if !out.status.success() {
                return Err("native checksum failed".into());
            }
            String::from_utf8(out.stdout)?
        }
    };
    let value = hash.split_whitespace().next().ok_or("missing SHA-256")?;
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid SHA-256".into());
    }
    Ok(value.into())
}

struct Build(PathBuf);

impl Drop for Build {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Inventory {
    root: Package,
    graph: Graph,
    target: String,
    hash: String,
}

fn cargo(admin: &Path, target: &str, action: &str) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.current_dir(admin)
        .args([action, "--locked", "--features", "node", "--target", target]);
    cmd
}

fn resolve(admin: &Path) -> Result<Inventory> {
    let target = output(Command::new("rustc").current_dir(admin).arg("-vV"))?
        .lines()
        .find_map(|s| s.strip_prefix("host: "))
        .ok_or("missing Rust host")?
        .to_owned();
    let (root, graph) = graph(&output(cargo(admin, &target, "tree").args([
        "--edges",
        "normal,no-proc-macro",
        "--prefix",
        "depth",
        "--format",
        " {p}",
        "--no-dedupe",
        "--color",
        "never",
    ]))?)?;
    Ok(Inventory {
        root,
        graph,
        target,
        hash: String::new(),
    })
}

impl Inventory {
    fn check_reports(&self, admin: &Path) -> Result<()> {
        for (format, path) in REPORTS {
            let doc: Value = serde_json::from_slice(&fs::read(admin.join(path))?)?;
            format.verify(&doc, self)?;
        }
        Ok(())
    }

    fn check(&self, admin: &Path) -> Result<()> {
        for file in [admin.join(STAGED), admin.join(ADDON)] {
            if digest(&file)? != self.hash {
                return Err("native artifact digest mismatch".into());
            }
        }
        Ok(())
    }
}

pub(super) fn build_admin(admin: &Path) -> Result<()> {
    let admin = admin.canonicalize()?;
    let mut inv = resolve(&admin)?;
    let target = &inv.target;
    let root = &inv.root;
    let output_dir = admin.join("target/packaged");
    fs::create_dir_all(&output_dir)?;
    let scratch = output_dir.join(format!(
        "build-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir(&scratch)?;
    let dir = Build(scratch);
    let messages = output(
        cargo(&admin, target, "build")
            .args([
                "--release",
                "--lib",
                "--jobs",
                "2",
                "--message-format=json-render-diagnostics",
                "--target-dir",
            ])
            .arg(&dir.0),
    )?;
    let release = dir.0.join(target).join("release");
    let compiled = library(&release);
    let mut built = BTreeSet::new();
    let mut found = false;
    for line in messages.lines() {
        let msg: Value = serde_json::from_str(line)?;
        if msg["reason"] != "compiler-artifact" {
            continue;
        }
        let files = msg["filenames"]
            .as_array()
            .ok_or("missing artifact paths")?;
        if files.contains(&json!(compiled))
            && msg["target"]["name"] == root.name
            && msg["package_id"].as_str().is_some_and(|s| {
                s.ends_with(&format!("#{}@{}", root.name, root.version))
                    || s.ends_with(&format!("#{}", root.version))
            })
            && msg["target"]["crate_types"]
                .as_array()
                .is_some_and(|kinds| kinds.contains(&json!("cdylib")))
            && msg["features"]
                .as_array()
                .is_some_and(|f| f.contains(&json!("node")))
            && msg["profile"]["test"] == false
            && msg["fresh"] == false
        {
            found = true;
        } else if files
            .iter()
            .filter_map(Value::as_str)
            .map(Path::new)
            .any(|p| p.starts_with(&release) && p.extension().is_some_and(|e| e == "rlib"))
        {
            let id = msg["package_id"]
                .as_str()
                .and_then(|s| s.rsplit_once('#'))
                .ok_or("missing package ID")?
                .1;
            built.insert(id.to_owned());
        }
    }
    let resolved = inv
        .graph
        .keys()
        .filter(|p| *p != root)
        .map(|p| format!("{}@{}", p.name, p.version))
        .collect();
    if !found || built != resolved {
        return Err("release artifact does not match Cargo runtime graph".into());
    }
    let retained = library(&output_dir);
    inv.hash = digest(&compiled)?;
    fs::rename(compiled, &retained)?;
    let staged = admin.join(STAGED);
    fs::create_dir_all(admin.join("native"))?;
    let candidate = dir.0.join("index.node");
    fs::copy(&retained, &candidate)?;
    fs::rename(candidate, staged)?;
    drop(dir);
    if !Command::new("next")
        .current_dir(&admin)
        .args(["build", "--webpack"])
        .status()?
        .success()
    {
        return Err("admin build failed".into());
    }
    inv.check(&admin)?;
    if digest(&retained)? != inv.hash {
        return Err("release library changed during packaging".into());
    }
    let created = output(Command::new("date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]))?;
    for (format, path) in REPORTS {
        let mut doc = format.native_report(&inv, created.trim());
        format.merge(&mut doc, &inv)?;
        fs::write(admin.join(path), serde_json::to_vec(&doc)?)?;
    }
    inv.check_reports(&admin)?;
    println!("Packaged {} {} SHA-256 {}", ADDON, inv.target, inv.hash);
    Ok(())
}

#[derive(Clone, Copy)]
enum Format {
    Cyclone,
    Spdx,
}
use Format::*;

fn array<'a>(doc: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>> {
    doc.as_object_mut()
        .ok_or("invalid report")?
        .entry(key)
        .or_insert(json!([]))
        .as_array_mut()
        .ok_or_else(|| format!("invalid {key}").into())
}

impl Format {
    fn native_report(self, inv: &Inventory, created: &str) -> Value {
        match self {
            Cyclone => json!({
                "bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1,
                "metadata": {"timestamp":created, "component":{"type":"application",
                    "bom-ref":"admin","name":"superadmin","version":inv.root.version}}
            }),
            Spdx => json!({
                "spdxVersion":"SPDX-2.3", "SPDXID":"SPDXRef-DOCUMENT", "dataLicense":"CC0-1.0",
                "name":"superadmin-native", "documentDescribes":["SPDXRef-admin"],
                "documentNamespace":format!("urn:superadmin:native:{}:{}",inv.hash,created),
                "creationInfo":{"created":created,"creators":["Tool: superadmin"]},
                "packages":[{"SPDXID":"SPDXRef-admin","name":"superadmin","versionInfo":inv.root.version,
                    "downloadLocation":"NOASSERTION","filesAnalyzed":false,
                    "licenseConcluded":"NOASSERTION","licenseDeclared":"NOASSERTION","copyrightText":"NOASSERTION"}]
            }),
        }
    }

    fn application(self, doc: &Value) -> Result<String> {
        let id = match self {
            Cyclone => doc.pointer("/metadata/component/bom-ref"),
            Spdx => doc.pointer("/documentDescribes/0").or_else(|| {
                doc["relationships"]
                    .as_array()?
                    .iter()
                    .find(|r| {
                        r["relationshipType"] == "DESCRIBES"
                            && r["spdxElementId"] == "SPDXRef-DOCUMENT"
                    })
                    .map(|r| &r["relatedSpdxElement"])
            }),
        }
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or("missing application reference")?;
        if matches!(self, Spdx)
            && !doc["packages"]
                .as_array()
                .is_some_and(|p| p.iter().any(|v| v["SPDXID"] == id))
        {
            return Err("missing application package".into());
        }
        Ok(id.into())
    }

    fn id(self, inv: &Inventory, p: &Package) -> String {
        match (self, p == &inv.root) {
            (Cyclone, true) => format!("superadmin.node-{}", inv.target),
            (Cyclone, false) => format!("pkg:cargo/{}@{}", p.name, p.version),
            (Spdx, true) => format!("SPDXRef-superadmin.node-{}", inv.target.replace('_', ".")),
            (Spdx, false) => format!(
                "SPDXRef-Cargo-{}-{}",
                p.name.replace('_', "."),
                p.version.replace('+', ".")
            ),
        }
    }

    fn component(self, inv: &Inventory, p: &Package) -> Value {
        let binary = p == &inv.root;
        let name = if binary { "superadmin.node" } else { &p.name };
        let id = self.id(inv, p);
        let purl = Cyclone.id(inv, p);
        match self {
            Cyclone => {
                let mut row =
                    json!({"type":"library","bom-ref":id,"name":name,"version":p.version});
                if binary {
                    row["hashes"] = json!([{"alg":"SHA-256","content":inv.hash}]);
                    row["properties"] =
                        json!([{"name":"target","value":inv.target},{"name":"path","value":ADDON}]);
                } else {
                    row["purl"] = json!(purl);
                }
                row
            }
            Spdx => {
                let mut row = json!({"SPDXID":id,"name":name,"versionInfo":p.version,
                    "downloadLocation":"NOASSERTION","filesAnalyzed":false,
                    "licenseConcluded":"NOASSERTION","licenseDeclared":"NOASSERTION","copyrightText":"NOASSERTION"});
                if binary {
                    row["checksums"] = json!([{"algorithm":"SHA256","checksumValue":inv.hash}]);
                    row["packageFileName"] = json!(ADDON);
                    row["sourceInfo"] = json!(format!("Rust target: {}", inv.target));
                } else {
                    row["externalRefs"] = json!([{"referenceCategory":"PACKAGE-MANAGER","referenceType":"purl","referenceLocator":purl}]);
                }
                row
            }
        }
    }

    fn is_native(self, row: &Value) -> bool {
        let cargo = |v: &Value| v.as_str().is_some_and(|s| s.starts_with("pkg:cargo/"));
        row["name"] == "superadmin.node"
            || match self {
                Cyclone => cargo(&row["purl"]) || cargo(&row["bom-ref"]),
                Spdx => {
                    row["externalRefs"]
                        .as_array()
                        .is_some_and(|refs| refs.iter().any(|r| cargo(&r["referenceLocator"])))
                        || row["SPDXID"]
                            .as_str()
                            .is_some_and(|s| s.starts_with("SPDXRef-Cargo-"))
                }
            }
    }

    fn merge(self, doc: &mut Value, inv: &Inventory) -> Result<()> {
        let app = self.application(doc)?;
        let key = match self {
            Cyclone => "components",
            Spdx => "packages",
        };
        let rows = array(doc, key)?;
        if rows.iter().any(|r| self.is_native(r)) {
            return Err("conflicting native inventory".into());
        }
        rows.extend(inv.graph.keys().map(|p| self.component(inv, p)));
        let native = self.id(inv, &inv.root);
        match self {
            Cyclone => {
                let deps = array(doc, "dependencies")?;
                if let Some(row) = deps.iter_mut().find(|r| r["ref"] == app) {
                    array(row, "dependsOn")?.push(json!(native));
                } else {
                    deps.push(json!({"ref":app,"dependsOn":[native]}));
                }
                for (p, children) in &inv.graph {
                    let ids: Vec<_> = children.iter().map(|c| self.id(inv, c)).collect();
                    deps.push(json!({"ref":self.id(inv,p),"dependsOn":ids}));
                }
            }
            Spdx => {
                let deps = array(doc, "relationships")?;
                let mut link = |from: String, to: String| {
                    deps.push(json!({"spdxElementId":from,"relationshipType":"DEPENDS_ON","relatedSpdxElement":to}))
                };
                link(app, native);
                for (p, children) in &inv.graph {
                    for c in children {
                        link(self.id(inv, p), self.id(inv, c));
                    }
                }
            }
        }
        Ok(())
    }

    fn verify(self, doc: &Value, inv: &Inventory) -> Result<()> {
        let app = self.application(doc)?;
        let (key, id, edges) = match self {
            Cyclone => ("components", "bom-ref", "dependencies"),
            Spdx => ("packages", "SPDXID", "relationships"),
        };
        let rows = doc[key].as_array().ok_or("missing packages")?;
        if rows.iter().filter(|r| self.is_native(r)).count() != inv.graph.len() {
            return Err("incorrect native package count".into());
        }
        let deps = doc[edges].as_array().ok_or("missing dependencies")?;
        let native = self.id(inv, &inv.root);
        let mut expected = BTreeMap::from([(app.clone(), vec![native.clone()])]);
        for (p, children) in &inv.graph {
            let reference = self.id(inv, p);
            if reference == app {
                return Err("conflicting application reference".into());
            }
            let mut matching = rows.iter().filter(|v| v[id] == reference);
            if matching.next() != Some(&self.component(inv, p)) || matching.next().is_some() {
                return Err(format!("missing or incorrect release component: {reference}").into());
            }
            expected.insert(
                reference,
                children.iter().map(|c| self.id(inv, c)).collect(),
            );
        }
        for (parent, mut wanted) in expected {
            let mut actual: Vec<_> = match self {
                Cyclone => {
                    let mut matches = deps.iter().filter(|d| d["ref"] == parent);
                    let ids = matches
                        .next()
                        .and_then(|d| d["dependsOn"].as_array())
                        .ok_or("missing dependency entry")?;
                    if matches.next().is_some() {
                        return Err("duplicate dependency entry".into());
                    }
                    ids.iter()
                        .map(|id| id.as_str().unwrap_or_default())
                        .collect()
                }
                Spdx => deps
                    .iter()
                    .filter(|d| {
                        d["spdxElementId"] == parent && d["relationshipType"] == "DEPENDS_ON"
                    })
                    .map(|d| d["relatedSpdxElement"].as_str().unwrap_or_default())
                    .collect(),
            };
            if parent == app {
                actual.retain(|v| {
                    *v == native || v.starts_with("pkg:cargo/") || v.starts_with("SPDXRef-Cargo-")
                });
            }
            actual.sort_unstable();
            wanted.sort_unstable();
            if actual != wanted {
                return Err(format!("incorrect release dependencies: {parent}").into());
            }
        }
        Ok(())
    }
}

fn packaged(admin: &Path) -> Result<Inventory> {
    let mut inv = resolve(admin)?;
    inv.hash = digest(&library(&admin.join("target/packaged")))?;
    inv.check(admin)?;
    inv.check_reports(admin)?;
    Ok(inv)
}

pub(super) fn verify_package(admin: &Path) -> Result<()> {
    packaged(admin).map(|_| ())
}

pub(super) fn include(admin: &Path, cdx: &Path, spdx: &Path) -> Result<()> {
    let inv = packaged(admin)?;
    let reports = [(Cyclone, cdx), (Spdx, spdx)];
    for (format, path) in reports {
        let mut doc = serde_json::from_slice(&fs::read(path)?)?;
        format.merge(&mut doc, &inv)?;
        fs::write(path, serde_json::to_vec(&doc)?)?;
    }
    inv.check(admin)?;
    for (format, path) in reports {
        format.verify(&serde_json::from_slice(&fs::read(path)?)?, &inv)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inventory() -> Inventory {
        let (root, graph) =
            graph("0 superadmin v1.0.0 (/example)\n1 neon v1.1.2\n2 either v1.19.0").unwrap();
        Inventory {
            root,
            graph,
            target: "x86_64-unknown-linux-gnu".into(),
            hash: "ab".repeat(32),
        }
    }

    #[test]
    fn rejects_incomplete_or_malformed_trees() {
        for tree in [
            "",
            "0 superadmin v1",
            "0 superadmin v1\n1 serde v1",
            "0 superadmin v1\n2 neon v1",
            "0 superadmin v1\n1 neon v1\n0 other v1",
        ] {
            assert!(graph(tree).is_err(), "{tree}");
        }
    }

    #[test]
    fn cyclone_checks_every_component_and_link() {
        let inv = inventory();
        let mut doc = json!({"metadata":{"component":{"bom-ref":"app"}},"components":[{"name":"js","bom-ref":"js"}],
            "dependencies":[{"ref":"app","dependsOn":["js"]}]});
        Cyclone.merge(&mut doc, &inv).unwrap();
        Cyclone.verify(&doc, &inv).unwrap();
        assert_eq!(doc["dependencies"][0]["dependsOn"][0], "js");
        assert_eq!(doc["components"][1]["purl"], "pkg:cargo/either@1.19.0");
        let mut extra = doc.clone();
        extra["components"]
            .as_array_mut()
            .unwrap()
            .push(json!({"purl":"pkg:cargo/syn@2"}));
        assert!(Cyclone.verify(&extra, &inv).is_err());
        for path in [
            "/components/1",
            "/components/2/version",
            "/components/3",
            "/components/3/hashes/0/content",
            "/components/3/properties/0/value",
            "/dependencies/0/dependsOn/1",
            "/dependencies/2/dependsOn/0",
            "/dependencies/3/dependsOn/0",
        ] {
            let mut bad = doc.clone();
            *bad.pointer_mut(path).unwrap() = Value::Null;
            assert!(Cyclone.verify(&bad, &inv).is_err(), "{path}");
        }
    }

    #[test]
    fn spdx_checks_every_component_and_link() {
        let inv = inventory();
        let mut doc = json!({"documentDescribes":["SPDXRef-app"],"packages":[{"SPDXID":"SPDXRef-app"}],
            "relationships":[{"spdxElementId":"SPDXRef-app","relationshipType":"DEPENDS_ON","relatedSpdxElement":"SPDXRef-js"}]});
        Spdx.merge(&mut doc, &inv).unwrap();
        Spdx.verify(&doc, &inv).unwrap();
        assert_eq!(doc["relationships"][0]["relatedSpdxElement"], "SPDXRef-js");
        assert_eq!(
            doc["packages"][1]["externalRefs"][0]["referenceLocator"],
            "pkg:cargo/either@1.19.0"
        );
        let mut extra = doc.clone();
        extra["packages"]
            .as_array_mut()
            .unwrap()
            .push(json!({"SPDXID":"SPDXRef-Cargo-unused"}));
        assert!(Spdx.verify(&extra, &inv).is_err());
        for path in [
            "/packages/1",
            "/packages/2/versionInfo",
            "/packages/3",
            "/packages/3/checksums/0/checksumValue",
            "/packages/3/sourceInfo",
            "/relationships/1",
            "/relationships/2/relatedSpdxElement",
            "/relationships/3/spdxElementId",
        ] {
            let mut bad = doc.clone();
            *bad.pointer_mut(path).unwrap() = Value::Null;
            assert!(Spdx.verify(&bad, &inv).is_err(), "{path}");
        }
    }
}
