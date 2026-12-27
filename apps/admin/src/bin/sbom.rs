#[path = "sbom/native.rs"]
mod native;

use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus, Stdio},
};

const VERSION: &str = "v1.50.0";

fn platform(os: &str) -> Result<&'static str, String> {
    match os {
        "Linux" => Ok("linux"),
        "Darwin" => Ok("darwin"),
        _ => Err(format!("unsupported platform: {os}")),
    }
}

fn release(os: &str, arch: &str) -> Result<(String, &'static str), String> {
    let arch = match arch {
        "x86_64" => "amd64",
        "aarch64" | "arm64" => "arm64",
        _ => return Err(format!("unsupported architecture: {arch}")),
    };
    let platform = format!("syft_{os}_{arch}");
    let digest = match platform.as_str() {
        "syft_darwin_amd64" => "d11a8c7bc27114853bd7c1e1b2f3be3ddda3a1de17aee585329f04c369341c75",
        "syft_darwin_arm64" => "e32fdb9d47823fa633748a1efca2528fd77c37469ea93c9e40ab835da44e4cce",
        "syft_linux_amd64" => "bf7b29ff57f06da30918266a0e1c2885a8f99784798d1bdb1628886aa015d788",
        "syft_linux_arm64" => "887c57cbcc2d0e8c5c110a4571a3fc7150058b24d74f993ee4663516e5c8ce86",
        _ => {
            return Err(format!(
                "no pinned digest for {platform} - add it to the table in this script"
            ));
        }
    };
    Ok((format!("syft_{}_{os}_{arch}.tar.gz", &VERSION[1..]), digest))
}

type Outcome<T> = Result<T, u8>;

fn fail(message: impl std::fmt::Display) -> u8 {
    eprintln!("{message}");
    1
}

fn check(status: ExitStatus) -> Outcome<()> {
    if status.success() {
        return Ok(());
    }
    if let Some(code) = status.code() {
        return Err(code as u8);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        Err((128 + status.signal().unwrap_or(0)) as u8)
    }
    #[cfg(not(unix))]
    Err(1)
}

fn command_error(cmd: &Command, error: io::Error) -> u8 {
    eprintln!("{}: {error}", cmd.get_program().to_string_lossy());
    match error.kind() {
        io::ErrorKind::NotFound => 127,
        _ => 126,
    }
}

fn run(cmd: &mut Command) -> Outcome<()> {
    check(cmd.status().map_err(|e| command_error(cmd, e))?)
}

fn capture(cmd: &mut Command) -> Outcome<String> {
    let output = cmd
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| command_error(cmd, e))?;
    stdout(output)
}

fn stdout(output: std::process::Output) -> Outcome<String> {
    check(output.status)?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end_matches('\n')
        .to_owned())
}

fn pinned(output: &str) -> bool {
    output
        .split('\n')
        .find(|line| line.starts_with("Version:"))
        .and_then(|line| line.split([' ', '\t']).filter(|s| !s.is_empty()).nth(1))
        .is_some_and(|version| version == VERSION || version == &VERSION[1..])
}

struct Tools {
    bin: PathBuf,
    path: OsString,
}

impl Tools {
    fn command(&self, name: &str) -> Command {
        let mut cmd = Command::new(name);
        cmd.env("PATH", &self.path);
        cmd
    }

    fn ensure_syft(&self) -> Outcome<()> {
        let mut probe = self.command("syft");
        match probe.arg("version").output() {
            Ok(output) => {
                check(output.status)?;
                if pinned(&String::from_utf8_lossy(&output.stdout)) {
                    return Ok(());
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(command_error(&probe, e)),
        }
        eprintln!("installing syft {VERSION} into {}", self.bin.display());
        let os = platform(&capture(self.command("uname").arg("-s"))?).map_err(fail)?;
        let arch = capture(self.command("uname").arg("-m"))?;
        let (tarball, expected) = release(os, &arch).map_err(fail)?;
        let tmp = PathBuf::from(capture(self.command("mktemp").arg("-d"))?);
        let result = self.install(&tmp, &tarball, expected);
        let _ = fs::remove_file(tmp.join(tarball));
        let _ = fs::remove_file(tmp.join("syft"));
        let cleanup = fs::remove_dir(tmp);
        result?;
        cleanup.map_err(fail)
    }

    fn install(&self, tmp: &Path, tarball: &str, expected: &str) -> Outcome<()> {
        let archive = tmp.join(tarball);
        run(self
            .command("curl")
            .args(["-sSfL", "--retry", "3", "--retry-delay", "2", "-o"])
            .arg(&archive)
            .arg(format!(
                "https://github.com/anchore/syft/releases/download/{VERSION}/{tarball}"
            )))?;

        let mut hash = self.command("sha256sum");
        let output = match hash.arg(&archive).stderr(Stdio::inherit()).output() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                capture(self.command("shasum").args(["-a", "256"]).arg(&archive))?
            }
            result => stdout(result.map_err(|e| command_error(&hash, e))?)?,
        };
        let actual = output
            .split('\n')
            .map(|line| {
                line.split([' ', '\t'])
                    .find(|s| !s.is_empty())
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join("\n");
        let actual = actual.trim_end_matches('\n');
        if actual != expected {
            eprintln!("DIGEST MISMATCH for {tarball}: expected {expected}, got {actual}");
            return Err(1);
        }
        fs::create_dir_all(&self.bin).map_err(fail)?;
        run(self
            .command("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(tmp)
            .arg("syft"))?;
        run(self
            .command("install")
            .args(["-m", "0755"])
            .arg(tmp.join("syft"))
            .arg(self.bin.join("syft")))
    }
}

#[derive(Deserialize)]
struct Catalog {
    components: Option<Vec<Component>>,
}

#[derive(Deserialize)]
struct Component {
    r#type: Option<String>,
    group: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct Manifest {
    dependencies: Option<HashMap<String, serde_json::Value>>,
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Outcome<T> {
    let bytes = fs::read(path).map_err(|e| fail(format!("{}: {e}", path.display())))?;
    serde_json::from_slice(&bytes).map_err(|e| fail(format!("{}: {e}", path.display())))
}

fn packages(catalog: Catalog) -> Result<HashSet<String>, String> {
    catalog
        .components
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.r#type.as_deref() != Some("file"))
        .map(|c| {
            let name = c.name.ok_or("missing component name")?;
            Ok(match c.group.filter(|g| !g.is_empty()) {
                Some(group) => format!("{group}/{name}"),
                None => name,
            })
        })
        .collect()
}

fn missing_dependencies(
    listed: &HashSet<String>,
    manifests: Vec<Manifest>,
) -> Result<Vec<String>, &'static str> {
    let mut missing = Vec::new();
    for (name, range) in manifests
        .into_iter()
        .filter_map(|m| m.dependencies)
        .flatten()
    {
        let range = range
            .as_str()
            .ok_or("TypeError: range.startsWith is not a function")?;
        if !range.starts_with("workspace:") && !listed.contains(&name) {
            missing.push(name);
        }
    }
    missing.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    missing.dedup();
    Ok(missing)
}

fn verify(root: &Path, cdx: &Path) -> Outcome<()> {
    let listed = packages(read_json(cdx)?).map_err(fail)?;
    let mut manifests = Vec::new();
    for dir in ["apps", "packages"] {
        let base = root.join(dir);
        if !base.exists() {
            continue;
        }
        let mut entries = fs::read_dir(base)
            .map_err(fail)?
            .collect::<io::Result<Vec<_>>>()
            .map_err(fail)?;
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path().join("package.json");
            if path.exists() {
                manifests.push(read_json(&path)?);
            }
        }
    }
    let missing = missing_dependencies(&listed, manifests).map_err(fail)?;
    if !missing.is_empty() {
        return Err(fail(format!(
            "SBOM is missing runtime dependencies: {}",
            missing.join(", ")
        )));
    }
    println!(
        "SBOM lists {} packages, every declared runtime dependency included",
        listed.len()
    );
    Ok(())
}

fn source_version(root: &Path) -> OsString {
    if let Some(sha) = env::var_os("GITHUB_SHA").filter(|s| !s.is_empty()) {
        return sha;
    }
    match Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "HEAD"])
        .output()
    {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .trim_end_matches('\n')
            .into(),
        _ => "unknown".into(),
    }
}

fn prefixed(prefix: &str, path: &Path) -> OsString {
    let mut value = OsString::from(prefix);
    value.push(path);
    value
}

fn generate() -> Outcome<()> {
    let root = env::var_os("SBOM_REPO_ROOT")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .unwrap()
                .to_owned()
        });
    if env::var_os("SBOM_SCRIPT").is_none() {
        let admin = root.join("apps/admin");
        if env::args_os().skip(1).eq(["--build-admin"]) {
            return native::build_admin(&admin).map_err(fail);
        }
        if env::args_os().skip(1).eq(["--verify-package"]) {
            return native::verify_package(&admin).map_err(fail);
        }
    }
    if env::args_os().nth(1).is_some() {
        let script = env::var_os("SBOM_SCRIPT").unwrap_or_else(|| "scripts/ci/sbom.sh".into());
        eprintln!("usage: {} (no arguments)", script.to_string_lossy());
        return Err(2);
    }
    let version = source_version(&root);
    let production = env::var_os("SBOM_PRODUCTION_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.clone());
    if production != root
        && fs::read(production.join("pnpm-lock.yaml")).map_err(fail)?
            != fs::read(root.join("pnpm-lock.yaml")).map_err(fail)?
    {
        return Err(fail("production lockfile differs from the release"));
    }
    let modules = production.join("node_modules/.modules.yaml");
    if !modules.is_file() {
        eprintln!(
            "node_modules missing - run pnpm install --frozen-lockfile --prod --ignore-scripts first"
        );
        return Err(2);
    }
    if !fs::read(modules).is_ok_and(|data| {
        data.split(|b| *b == b'\n')
            .any(|line| line == b"  devDependencies: false")
    }) {
        eprintln!(
            "node_modules includes devDependencies, which do not ship - reinstall with --prod"
        );
        return Err(2);
    }
    let bin = root.join(".security-tools/bin");
    let mut path = bin.as_os_str().to_owned();
    path.push(":");
    path.push(env::var_os("PATH").unwrap_or_default());
    let tools = Tools { bin, path };
    tools.ensure_syft()?;
    let dir = root.join("security/sbom");
    fs::create_dir_all(&dir).map_err(fail)?;
    let cdx = dir.join("superadmin.cdx.json");
    let spdx = dir.join("superadmin.spdx.json");
    run(tools
        .command("syft")
        .arg("scan")
        .arg(prefixed("dir:", &production))
        .args([
            "--override-default-catalogers",
            "javascript-package-cataloger",
            "--exclude",
            "./**/.next/**",
            "--exclude",
            "./**/coverage/**",
            "--exclude",
            "./.security-tools/**",
            "--exclude",
            "./security/**",
            "--source-name",
            "superadmin",
            "--source-version",
        ])
        .arg(&version)
        .arg("-o")
        .arg(prefixed("cyclonedx-json=", &cdx))
        .arg("-o")
        .arg(prefixed("spdx-json=", &spdx)))?;
    verify(&root, &cdx)?;
    native::include(&root.join("apps/admin"), &cdx, &spdx).map_err(fail)?;
    println!(
        "SBOMs written for {}: {} and {}",
        version.to_string_lossy(),
        cdx.display(),
        spdx.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    ExitCode::from(generate().err().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::from_str;

    #[test]
    fn version_uses_first_labeled_line() {
        assert!(pinned("Application: syft\nVersion: v1.50.0\n"));
        assert!(pinned("Version: 1.50.0"));
        assert!(!pinned("Version: 1.50.01\nVersion: 1.50.0"));
        assert!(!pinned(" Version: 1.50.0"));
    }

    #[test]
    fn platform_aliases_select_release() {
        assert_eq!(platform("Darwin"), Ok("darwin"));
        assert_eq!(platform("Linux"), Ok("linux"));
        assert_eq!(release("darwin", "aarch64"), release("darwin", "arm64"));
        assert_eq!(
            release("linux", "arm64").unwrap().0,
            "syft_1.50.0_linux_arm64.tar.gz"
        );
        assert_eq!(
            release("darwin", "x86_64").unwrap().0,
            "syft_1.50.0_darwin_amd64.tar.gz"
        );
        assert!(platform("Windows").is_err());
        assert!(release("linux", "amd64").is_err());
    }

    #[test]
    fn scoped_names_deduplicate_and_files_do_not_count() {
        let catalog = from_str(r#"{"components":[{"group":"@a","name":"b"},{"name":"@a/b"},{"type":"file","name":"c"}]}"#).unwrap();
        assert_eq!(packages(catalog).unwrap(), HashSet::from(["@a/b".into()]));
    }

    #[test]
    fn missing_names_are_unique_in_utf16_order() {
        let manifests = vec![
            from_str(r#"{"dependencies":{"z":"1","a":"workspace:*","@a/b":"1","𐀀":"2","Ａ":"3"}}"#).unwrap(),
            from_str(r#"{"dependencies":{"z":"1","b":"workspace","c":"2"},"devDependencies":{"dev":"*"} }"#).unwrap(),
        ];
        assert_eq!(
            missing_dependencies(&HashSet::from(["c".into()]), manifests).unwrap(),
            ["@a/b", "b", "z", "𐀀", "Ａ"]
        );
    }

    #[test]
    fn invalid_ranges_fail_even_for_listed_packages() {
        let manifest = from_str(r#"{"dependencies":{"x":1}}"#).unwrap();
        assert!(missing_dependencies(&HashSet::from(["x".into()]), vec![manifest]).is_err());
    }
}
