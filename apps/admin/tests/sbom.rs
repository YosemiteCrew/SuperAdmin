#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn tool(bin: &Path, name: &str, body: &str) {
    let path = bin.join(name);
    fs::write(&path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn installs_only_the_matching_release_and_checks_the_resulting_inventory() {
    let root = std::env::temp_dir().join(format!("admin-catalog-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let bin = root.join("tools");
    fs::create_dir(&bin).unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    fs::write(
        root.join("node_modules/.modules.yaml"),
        "  devDependencies: false\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("apps/admin")).unwrap();
    tool(
        &bin,
        "rustc",
        r#"[ "$1" = -vV ]; echo "host: $TEST_TARGET""#,
    );
    tool(
        &bin,
        "cargo",
        r#"
action=$1
shift
[ "$1 $2 $3 $4 $5" = "--locked --features node --target $TEST_TARGET" ]
shift 5
case "$action" in
  tree)
    [ "$*" = "--edges normal,no-proc-macro --prefix depth --format  {p} --no-dedupe --color never" ]
    echo "0 superadmin v0.1.0"
    echo "1 neon v1.1.2"
    echo "2 serde_json v1.0.157"
    echo "3 memchr v2.8.4"
    echo "1 regex v1.13.2"
    echo "2 memchr v2.8.4"
    if [ "$FAULT" = depth ]; then echo "4 missing v1.0.0"; fi
    ;;
  build)
    [ "$1 $2 $3 $4 $5 $6" = "--release --lib --jobs 2 --message-format=json-render-diagnostics --target-dir" ]
    out="$7/$TEST_TARGET/release"
    /bin/mkdir -p "$out"
    lib="$out/libsuperadmin$SUFFIX"
    printf 'sample library' > "$lib"
    echo '{"reason":"build-script-executed"}'
    printf '{"reason":"compiler-artifact","package_id":"registry#syn@2.0.0","filenames":["%s/release/syn.rlib"]}\n' "$7"
    printf '{"reason":"compiler-artifact","package_id":"registry#helper@1.0.0","filenames":["%s/helper.rmeta"]}\n' "$out"
    for id in neon@1.1.2 serde_json@1.0.157 memchr@2.8.4 regex@1.13.2; do
      if [ "$FAULT" = missing ] && [ "$id" = memchr@2.8.4 ]; then continue; fi
      printf '{"reason":"compiler-artifact","package_id":"registry#%s","filenames":["%s/%s.rlib"]}\n' "$id" "$out" "$id"
    done
    feature=node
    if [ "$FAULT" = feature ]; then feature=other; fi
    fresh=false
    if [ "$FAULT" = stale ]; then fresh=true; fi
    printf '{"reason":"compiler-artifact","package_id":"path#superadmin@0.1.0","filenames":["%s"],"target":{"name":"superadmin","crate_types":["cdylib"]},"features":["%s"],"profile":{"test":false},"fresh":%s}\n' "$lib" "$feature" "$fresh"
    ;;
  *) exit 1 ;;
esac
"#,
    );
    tool(&bin, "git", "exit 1");
    tool(
        &bin,
        "uname",
        r#"if [ "$1" = -s ]; then echo Linux; else echo x86_64; fi"#,
    );
    tool(
        &bin,
        "mktemp",
        r#"/bin/mkdir "$SBOM_REPO_ROOT/tmp"; echo "$SBOM_REPO_ROOT/tmp""#,
    );
    tool(
        &bin,
        "curl",
        r#"
[ "$6" = -o ]
[ "$8" = "https://github.com/anchore/syft/releases/download/v1.50.0/syft_1.50.0_linux_amd64.tar.gz" ]
echo sample > "$7"
"#,
    );
    tool(
        &bin,
        "shasum",
        r#"
[ "$1" = -a ] && [ "$2" = 256 ] && [ -f "$3" ] || exit 4
case "$3" in
  *.node)
    case "$FAULT" in
      digest) printf 'changed' >> "$3" ;;
      malformed) echo invalid; exit 0 ;;
      cdx|spdx) echo '{}' > "$SBOM_REPO_ROOT/security/sbom/superadmin.$FAULT.json" ;;
    esac
    /bin/cp "$3" "$SBOM_REPO_ROOT/superadmin.node"
    ;;
esac
case "$3" in
  *.so|*.dylib|*.node)
    PATH="$BUILD_PATH"
    if command -v sha256sum >/dev/null; then exec sha256sum "$3"; fi
    exec shasum "$@"
    ;;
esac
echo "bf7b29ff57f06da30918266a0e1c2885a8f99784798d1bdb1628886aa015d788  $3"
"#,
    );
    tool(
        &bin,
        "tar",
        r#"
[ "$1" = -xzf ] && [ -f "$2" ] && [ "$3" = -C ] && [ "$5" = syft ] || exit 5
/bin/cp "$SBOM_REPO_ROOT/tools/scanner" "$4/syft"
"#,
    );
    tool(
        &bin,
        "install",
        r#"
[ "$1" = -m ] && [ "$2" = 0755 ] || exit 6
/bin/cp "$3" "$4"
/bin/chmod "$2" "$4"
"#,
    );
    tool(
        &bin,
        "scanner",
        r#"
if [ "$1" = version ]; then echo 'Version: 1.50.0'; exit; fi
[ "$1" = scan ]
printf '%s' '{"packages":[{"SPDXID":"SPDXRef-app","name":"superadmin"}],"relationships":[{"spdxElementId":"SPDXRef-DOCUMENT","relationshipType":"DESCRIBES","relatedSpdxElement":"SPDXRef-app"}]}' > "$SBOM_REPO_ROOT/security/sbom/superadmin.spdx.json"
printf '%s' "$CATALOG" > "$SBOM_REPO_ROOT/security/sbom/superadmin.cdx.json"
"#,
    );
    let mut command = Command::new(env!("CARGO_BIN_EXE_sbom"));
    command
        .env_remove("GITHUB_SHA")
        .env("SBOM_REPO_ROOT", &root)
        .env("TEST_TARGET", format!("{}-test", std::env::consts::ARCH))
        .env("SUFFIX", std::env::consts::DLL_SUFFIX)
        .env("FAULT", "")
        .env("BUILD_PATH", std::env::var_os("PATH").unwrap())
        .env("PATH", &bin)
        .env(
            "CATALOG",
            r#"{"metadata":{"component":{"bom-ref":"app"}},"components":[{"name":"example"}]}"#,
        );
    let run = command.output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let out = String::from_utf8(run.stdout).unwrap();
    assert!(out.contains("SBOM lists 1 packages"));
    assert!(out.contains("SBOMs written for unknown:"));
    assert!(root.join(".security-tools/bin/syft").is_file());
    assert!(!root.join("tmp").exists());
    check_release(&root);
    let mismatch = "release artifact does not match Cargo runtime graph";
    for (fault, diagnostic) in [
        ("depth", "invalid Cargo dependency tree"),
        ("missing", mismatch),
        ("feature", mismatch),
        ("stale", mismatch),
        ("digest", "native artifact digest mismatch"),
        ("malformed", "invalid SHA-256"),
        ("cdx", "missing application reference"),
        ("spdx", "missing application reference"),
    ] {
        let run = command.env("FAULT", fault).output().unwrap();
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_eq!(run.status.code(), Some(1), "{fault}: {stderr}");
        assert!(stderr.contains(diagnostic), "{fault}: {stderr}");
        assert!(!String::from_utf8_lossy(&run.stdout).contains("SBOMs written"));
    }
    command.env("FAULT", "");
    for invalid in ["{", r#"{"components":[{}]}"#] {
        let run = command.env("CATALOG", invalid).output().unwrap();
        assert_eq!(run.status.code(), Some(1));
        assert!(run.stdout.is_empty());
    }
    fs::remove_dir_all(&root).unwrap();
}

fn check_release(root: &Path) {
    let report = |format: &str| -> serde_json::Value {
        serde_json::from_slice(
            &fs::read(root.join(format!("security/sbom/superadmin.{format}.json"))).unwrap(),
        )
        .unwrap()
    };
    let cdx = report("cdx");
    let spdx = report("spdx");
    let components = cdx["components"].as_array().unwrap();
    let packages = spdx["packages"].as_array().unwrap();
    let find = |name: &str| {
        let c = components.iter().find(|c| c["name"] == name).unwrap();
        let s = packages.iter().find(|s| s["name"] == name).unwrap();
        assert_eq!(c["version"], s["versionInfo"]);
        (c, s)
    };
    let (binary, package) = find("superadmin.node");
    let hash = binary["hashes"][0]["content"].as_str().unwrap();
    assert_eq!(hash.len(), 64);
    let digest = Command::new("shasum")
        .args(["-a", "256"])
        .arg(root.join("superadmin.node"))
        .output()
        .unwrap();
    assert!(digest.status.success());
    assert_eq!(
        String::from_utf8(digest.stdout)
            .unwrap()
            .split_whitespace()
            .next(),
        Some(hash)
    );
    assert!(
        binary["properties"][0]["value"]
            .as_str()
            .unwrap()
            .starts_with(std::env::consts::ARCH)
    );
    assert_eq!(
        package["sourceInfo"],
        format!(
            "Rust target: {}",
            binary["properties"][0]["value"].as_str().unwrap()
        )
    );
    assert_eq!(package["checksums"][0]["checksumValue"], hash);
    assert_eq!(package["packageFileName"], ".next/server/superadmin.node");
    assert_eq!(components[0]["name"], "example");
    for name in ["neon-macros", "serde_derive", "syn", "windows-link", "wasi"] {
        assert!(!components.iter().chain(packages).any(|p| p["name"] == name));
    }
    for (from, to) in [
        ("superadmin.node", "neon"),
        ("neon", "serde_json"),
        ("serde_json", "memchr"),
        ("regex", "memchr"),
    ] {
        let (a, b) = find(from);
        let (c, d) = find(to);
        assert!(
            cdx["dependencies"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["ref"] == a["bom-ref"]
                    && e["dependsOn"].as_array().unwrap().contains(&c["bom-ref"]))
        );
        assert!(
            spdx["relationships"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["spdxElementId"] == b["SPDXID"]
                    && e["relationshipType"] == "DEPENDS_ON"
                    && e["relatedSpdxElement"] == d["SPDXID"])
        );
    }
}
