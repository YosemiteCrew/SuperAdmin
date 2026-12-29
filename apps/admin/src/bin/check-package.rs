#[path = "check-package/bindings.rs"]
mod bindings;
#[path = "check-package/exports.rs"]
mod exports;
#[path = "check-package/routes.rs"]
mod routes;

use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::{env, fs, io};

const ADDON: &str = ".next/server/superadmin.node";
const CALL: &str = r#"
(async () => {
  const routed = process.argv[3] !== '[]';
  const results = routed ? await exercise() : [];
  const file = process.cwd() + '/' + process.argv[1];
  const addon = routed ? require.cache[file].exports : require(file);
  const functions = Object.getOwnPropertyNames(addon).filter(name => typeof addon[name] === 'function');
  const calls = JSON.parse(process.argv[2]);
  const exportCalls = JSON.parse(process.argv[4], (_, value) => {
    if (value && Object.hasOwn(value, '$date')) return new Date(value.$date);
    if (value && Object.hasOwn(value, '$spread')) {
      return source => Array.isArray(source) ? [...source] : { ...source };
    }
    if (value && Object.hasOwn(value, '$depth')) {
      let node = value.leaf;
      for (let i = 0; i < value.$depth; i++) node = { [value.key]: node };
      return node;
    }
    return value;
  });
  const submissions = calls.map(([method, ...args]) => addon[method](...args));
  const reports = exportCalls.map(([method, ...args]) => {
    let result;
    try {
      result = addon[method](...args);
    } catch (error) {
      return { name: error.name, message: error.message };
    }
    const pending = [result], fields = [];
    while (pending.length) {
      const item = pending.pop();
      if (item === null || typeof item !== 'object') {
        const scalar = item === null || typeof item === 'string' ||
          typeof item === 'boolean' || Number.isFinite(item);
        fields.push(scalar ? item : { type: typeof item });
        continue;
      }
      const keys = Reflect.ownKeys(item);
      fields.push(Array.isArray(item) ? { array: keys } : keys);
      for (let i = keys.length - 1; i >= 0; i--) pending.push(item[keys[i]]);
    }
    return fields;
  });
  process.stdout.write(JSON.stringify([functions, results, submissions, reports]));
})().catch(error => { console.error(error.message); process.exitCode = 1; });
"#;

fn verify(node: &Path, root: &Path, routed: bool) -> io::Result<()> {
    if !fs::symlink_metadata(ADDON)?.is_file() {
        return Err(io::Error::other("Expected a packaged file"));
    }
    let mut command = Command::new(node);
    let mut program = String::new();
    let (working, readable, entries, responses) = if routed {
        routes::configure(&mut command);
        program.push_str(routes::EXERCISE);
        (
            routes::stage(&env::current_dir()?, root)?,
            root.to_owned(),
            routes::entries(),
            routes::expected(),
        )
    } else {
        command.env_clear();
        let path = root.join(ADDON);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::copy(ADDON, &path)?;
        (root.to_owned(), path, "[]".to_owned(), json!([]))
    };
    program.push_str(CALL);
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
    let checks = exports::checks();
    let output = command
        .current_dir(working)
        .args(["--no-global-search-paths", "--permission", "--allow-addons"])
        .arg(format!("--allow-fs-read={}", readable.display()))
        .args([
            "--input-type=commonjs",
            "-e",
            &program,
            ADDON,
            &calls.to_string(),
            &entries,
            &exports::calls(&checks)?,
        ])
        .output()?;
    if !output.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        return Err(io::Error::other(
            "Cannot load packaged submissions and downloads",
        ));
    }
    let (functions, pages, submissions, reports): (Vec<String>, Value, Value, Vec<Value>) =
        serde_json::from_slice(&output.stdout)?;
    bindings::verify(&functions)?;
    let expected = json!([
        {"email":"reader@example.test", "message":"Test", "newsletterConsent":false},
        consent,
        "Email,Login methods,Tenants,Joined,User ID\n\"a,b\",x,y,z,1",
        "Timestamp,Action,Actor,Target type,Target,Target ID\na,b,c,d,e,f",
        [{"type":"erasure","phrases":["delete my account"]}],
        ["case_123","erasure"],
        [null,null]
    ]);
    if pages != responses || submissions != expected {
        return Err(io::Error::other(
            "Unexpected packaged submission or download",
        ));
    }
    exports::verify(&checks, &reports)
}

fn main() -> io::Result<()> {
    let node = env::args_os()
        .nth(1)
        .ok_or_else(|| io::Error::other("Expected a runtime path"))?;
    let node = fs::canonicalize(node)?;
    let routed = match env::args_os().nth(2) {
        None => false,
        Some(flag) if flag == "--routes" => true,
        Some(_) => return Err(io::Error::other("Unknown package check")),
    };
    let root = env::temp_dir().join(format!("admin-package-{}", std::process::id()));
    fs::create_dir(&root)?;
    let outcome = fs::canonicalize(&root).and_then(|path| verify(&node, &path, routed));
    fs::remove_dir_all(&root)?;
    outcome?;
    if routed {
        println!("Compiled forms and download pages passed.");
    }
    println!("Packaged contact, consent and both CSV downloads passed.");
    println!("Packaged account and subject exports passed.");
    Ok(())
}
