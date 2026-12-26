use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::{env, fs, io};

const ADDON: &str = ".next/server/superadmin.node";
const CALL: &str = r#"
const load = process.getBuiltinModule('node:module').createRequire(process.cwd() + '/package.json');
const addon = load('./' + process.argv[1]);
const calls = JSON.parse(process.argv[2]);
process.stdout.write(JSON.stringify(calls.map(([method, ...args]) => addon[method](...args))));
"#;

fn verify(node: &Path, root: &Path) -> io::Result<()> {
    let path = root.join(ADDON);
    fs::create_dir_all(path.parent().unwrap())?;
    if !fs::symlink_metadata(ADDON)?.is_file() {
        return Err(io::Error::other("Expected a packaged file"));
    }
    fs::copy(ADDON, &path)?;
    let consent = json!({
        "consentId":"sample", "source":"web",
        "decisions":[{"category":"analytics","granted":false}]
    });
    let calls = json!([
        ["parseContact", {"email":" Reader@Example.test ", "message":" Test "}],
        ["parseConsentSubmission", consent],
        ["usersCsv", [["a,b","x","y","z","1"]]],
        ["auditCsv", [["a","b","c","d","e","f"]]],
        ["requestSignals", "", "Please delete\u{2003}my account."],
        ["requestLink", {"fromContact":"case_123","type":"erasure"}],
        ["requestLink", {"fromContact":["x","y"],"type":["access","erasure"]}]
    ]);
    let output = Command::new(node)
        .env_clear()
        .current_dir(root)
        .args(["--no-global-search-paths", "--permission", "--allow-addons"])
        .arg(format!("--allow-fs-read={}", path.display()))
        .args([
            "--input-type=commonjs",
            "-e",
            CALL,
            ADDON,
            &calls.to_string(),
        ])
        .output()?;
    if !output.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        return Err(io::Error::other(
            "Cannot load packaged submissions and downloads",
        ));
    }
    let result: Value = serde_json::from_slice(&output.stdout)?;
    let expected = json!([
        {"email":"reader@example.test", "message":"Test", "newsletterConsent":false},
        consent,
        "Email,Login methods,Tenants,Joined,User ID\n\"a,b\",x,y,z,1",
        "Timestamp,Action,Actor,Target type,Target,Target ID\na,b,c,d,e,f",
        [{"type":"erasure","phrases":["delete my account"]}],
        ["case_123","erasure"],
        [null,null]
    ]);
    if result != expected {
        return Err(io::Error::other(
            "Unexpected packaged submission or download",
        ));
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let node = env::args_os()
        .nth(1)
        .ok_or_else(|| io::Error::other("Expected a runtime path"))?;
    let node = fs::canonicalize(node)?;
    let root = env::temp_dir().join(format!("admin-package-{}", std::process::id()));
    fs::create_dir(&root)?;
    let outcome = verify(&node, &root);
    fs::remove_dir_all(&root)?;
    outcome?;
    println!("Packaged contact, consent and both CSV downloads passed.");
    Ok(())
}
