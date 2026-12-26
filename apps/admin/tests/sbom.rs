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
printf '%s' "$CATALOG" > "$SBOM_REPO_ROOT/security/sbom/superadmin.cdx.json"
"#,
    );
    let mut command = Command::new(env!("CARGO_BIN_EXE_sbom"));
    command
        .env_remove("GITHUB_SHA")
        .env("SBOM_REPO_ROOT", &root)
        .env("PATH", &bin)
        .env("CATALOG", r#"{"components":[{"name":"example"}]}"#);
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
    for invalid in ["{", r#"{"components":[{}]}"#] {
        let run = command.env("CATALOG", invalid).output().unwrap();
        assert_eq!(run.status.code(), Some(1));
        assert!(run.stdout.is_empty());
    }
    fs::remove_dir_all(&root).unwrap();
}
