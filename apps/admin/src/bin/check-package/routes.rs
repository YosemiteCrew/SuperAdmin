use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

const ROUTES: [&str; 8] = [
    "api/contact/route.js",
    "api/consent/route.js",
    "api/social/instagram/scheduled/route.js",
    "api/social/tiktok/scheduled/route.js",
    "api/social/instagram/post/route.js",
    "api/social/tiktok/post/route.js",
    "(routes)/(dashboard)/audit/page.js",
    "(routes)/(dashboard)/users/page.js",
];

#[derive(Deserialize)]
struct Trace {
    files: Vec<String>,
}

// The production bundler can trace generated display data outside the server directory.
const PROJECTIONS: &[(&str, &[u8])] = &[
    (
        "features/audit/labels.json",
        include_bytes!("../../app/features/audit/labels.json"),
    ),
    (
        "features/organizations/visuals.json",
        include_bytes!("../../app/features/organizations/visuals.json"),
    ),
    (
        "features/request-labels.json",
        include_bytes!("../../app/features/request-labels.json"),
    ),
    (
        "features/users/directory-labels.json",
        include_bytes!("../../app/features/users/directory-labels.json"),
    ),
    (
        "ui/layout/navigation.json",
        include_bytes!("../../app/ui/layout/navigation.json"),
    ),
];

fn projection(file: &Path) -> Option<&'static [u8]> {
    let relative = file.strip_prefix("apps/admin/src/app").ok()?;
    PROJECTIONS
        .iter()
        .find_map(|(name, bytes)| (relative == Path::new(name)).then_some(*bytes))
}

fn relative_file(workspace: &Path, file: &Path) -> io::Result<PathBuf> {
    let source = fs::canonicalize(file)?;
    let relative = source
        .strip_prefix(workspace)
        .map_err(|_| io::Error::other("File outside package"))?;
    if relative
        .components()
        .any(|part| part.as_os_str().to_string_lossy().starts_with(".env"))
    {
        return Err(io::Error::other("Unexpected settings file"));
    }
    let manifest = relative
        .file_name()
        .is_some_and(|name| name == "package.json");
    if manifest
        || relative.starts_with("node_modules")
        || relative.starts_with("apps/admin/node_modules")
        || relative.starts_with("apps/admin/.next/server")
        || projection(relative).is_some()
    {
        return Ok(relative.to_path_buf());
    }
    Err(io::Error::other("Unexpected file in package"))
}

fn collect(workspace: &Path, manifest: &Path, files: &mut BTreeSet<PathBuf>) -> io::Result<()> {
    let base = manifest.parent().unwrap();
    let trace: Trace = serde_json::from_slice(&fs::read(manifest)?)?;
    for entry in trace.files {
        files.insert(relative_file(workspace, &base.join(entry))?);
    }
    Ok(())
}

pub fn stage(app: &Path, destination: &Path) -> io::Result<PathBuf> {
    let workspace = fs::canonicalize(app.join("../.."))?;
    let next = app.join(".next");
    let mut files = BTreeSet::new();
    for manifest in ["next-server.js.nft.json", "next-minimal-server.js.nft.json"] {
        collect(&workspace, &next.join(manifest), &mut files)?;
    }
    for route in ROUTES {
        let pages = next.join("server/app");
        files.insert(relative_file(&workspace, &pages.join(route))?);
        collect(
            &workspace,
            &pages.join(format!("{route}.nft.json")),
            &mut files,
        )?;
    }
    let package = destination.join("apps/admin");
    if !files.contains(Path::new("apps/admin/.next/server/superadmin.node")) {
        return Err(io::Error::other("Missing file in package traces"));
    }
    for file in files {
        let output = destination.join(&file);
        fs::create_dir_all(output.parent().unwrap())?;
        let source = workspace.join(&file);
        if let Some(expected) = projection(&file) {
            if fs::read(source)? != expected {
                return Err(io::Error::other(
                    "Generated display data changed after build",
                ));
            }
            fs::write(output, expected)?;
        } else {
            fs::copy(source, output)?;
        }
    }
    Ok(package)
}

pub fn configure(command: &mut Command) {
    command.env_clear();
    for name in [
        "SUPERTOKENS_API_KEY",
        "CONTACT_INTAKE_KEY",
        "CONSENT_INTAKE_KEY",
        "SOCIAL_SCHEDULER_KEY",
        "TIKTOK_CLIENT_KEY",
        "TIKTOK_CLIENT_SECRET",
        "INSTAGRAM_APP_ID",
        "INSTAGRAM_APP_SECRET",
    ] {
        command.env(name, "synthetic");
    }
    for name in [
        "NEXT_PUBLIC_APP_ORIGIN",
        "TIKTOK_REDIRECT_URI",
        "INSTAGRAM_REDIRECT_URI",
    ] {
        command.env(name, "https://example.test");
    }
    command
        .env("NODE_ENV", "production")
        .env("SUPERADMIN_BOOTSTRAP_EMAILS", "admin@example.test")
        .env("DATABASE_URL", "postgresql://127.0.0.1:1/synthetic")
        .env("SUPERTOKENS_CONNECTION_URI", "http://127.0.0.1:1")
        .env("SOCIAL_TOKEN_KEY", "00".repeat(32));
}

pub const EXERCISE: &str = r#"
async function exercise() {
  const offline = () => { throw Error('Unexpected network request'); };
  require('node:net').Socket.prototype.connect = offline;
  global.fetch = offline;
  const results = [];
  for (const [entry, requests] of JSON.parse(process.argv[3])) {
    const route = require('./.next/server/app/' + entry).routeModule;
    if (!route) throw Error('Missing page');
    if (!entry.startsWith('api/')) {
      let tree = route.userland.loaderTree;
      while (tree[1].children) tree = tree[1].children;
      const page = await tree[2].page[0]();
      results.push([entry, typeof page.default, page.metadata.title]);
      continue;
    }
    await route.ensureUserland();
    for (const [headers, body] of requests) {
      const request = new Request('https://example.test/' + entry.slice(0, -9), {
        method: 'POST', headers, body: body === null ? new FormData() : JSON.stringify(body)
      });
      const res = await route.userland.POST(request);
      results.push([res.status, await res.json()]);
    }
  }
  return results;
}
"#;

pub fn entries() -> String {
    use serde_json::json;
    let entries = ROUTES.map(|entry| {
        let requests = match entry {
            "api/contact/route.js" | "api/consent/route.js" => {
                let contact = entry == "api/contact/route.js";
                let key = if contact { "x-contact-key" } else { "x-consent-key" };
                let headers = json!({"content-type":"application/json", (key):"synthetic"});
                let mut posts = vec![
                    json!([headers, {}]),
                    json!([{"content-type":"application/json"}, {}]),
                ];
                if contact {
                    posts.push(json!([headers, {"website":"example.test"}]));
                }
                posts
            }
            path if path.starts_with("api/social/") => vec![
                json!([{"x-scheduler-key":"synthetic","origin":"https://outside.example.test"}, null]),
                json!([{}, null]),
            ],
            _ => vec![],
        };
        (entry, requests)
    });
    json!(entries).to_string()
}

pub fn expected() -> serde_json::Value {
    serde_json::json!([
        [400,{"message":"A valid email and message are required"}],
        [401,{"message":"Unauthorized"}],
        [200,{"ok":true}],
        [400,{"message":"A consentId, a valid source, and at least one category decision are required"}],
        [401,{"message":"Unauthorized"}],
        [400,{"error":"A video file is required"}],
        [401,{"error":"Unauthorized"}],
        [400,{"error":"A video file is required"}],
        [401,{"error":"Unauthorized"}],
        [403,{"error":"Cross-origin request refused"}],
        [401,{"message":"unauthorised"}],
        [403,{"error":"Cross-origin request refused"}],
        [401,{"message":"unauthorised"}],
        ["(routes)/(dashboard)/audit/page.js","function","Audit log"],
        ["(routes)/(dashboard)/users/page.js","function","Users"]
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn pairs_every_form_with_its_failure_response_before_the_download_pages() {
        let cases: Vec<(String, Vec<serde_json::Value>)> =
            serde_json::from_str(&entries()).unwrap();
        let routes: Vec<_> = cases.iter().map(|(entry, _)| entry.as_str()).collect();
        let outcomes = expected();
        let responses = outcomes.as_array().unwrap();
        assert_eq!(routes.len(), 8);
        assert_eq!(responses.len(), 15);
        let mut offset = 0;
        for (index, route) in [
            "contact",
            "consent",
            "social/instagram/scheduled",
            "social/tiktok/scheduled",
            "social/instagram/post",
            "social/tiktok/post",
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(routes[index], format!("api/{route}/route.js"));
            let (status, field, message) = match index {
                0 => (400, "message", "A valid email and message are required"),
                1 => (
                    400,
                    "message",
                    "A consentId, a valid source, and at least one category decision are required",
                ),
                2 | 3 => (400, "error", "A video file is required"),
                _ => (403, "error", "Cross-origin request refused"),
            };
            assert_eq!(
                responses[offset],
                serde_json::json!([status, { (field): message }])
            );
            offset += cases[index].1.len();
        }
        assert_eq!(offset, 13);
        assert_eq!(routes[6], "(routes)/(dashboard)/audit/page.js");
        assert_eq!(routes[7], "(routes)/(dashboard)/users/page.js");
    }

    #[test]
    fn checks_anonymous_requests_and_an_accepted_contact() {
        use serde_json::{Value, json};
        let cases: Vec<(String, Vec<Value>)> = serde_json::from_str(&entries()).unwrap();
        let outcomes = expected();
        let mut offset = 0;
        for (index, (entry, posts)) in cases.iter().enumerate() {
            if !entry.starts_with("api/") {
                assert!(posts.is_empty());
                let title = if index == 6 { "Audit log" } else { "Users" };
                assert_eq!(outcomes[offset], json!([entry, "function", title]));
                offset += 1;
                continue;
            }
            assert_eq!(posts.len(), if index == 0 { 3 } else { 2 });
            if index < 2 {
                let key = ["x-contact-key", "x-consent-key"][index];
                assert_eq!(posts[0][0][key], "synthetic");
                assert_eq!(posts[1], json!([{"content-type":"application/json"}, {}]));
                assert_eq!(
                    outcomes[offset + 1],
                    json!([401, {"message":"Unauthorized"}])
                );
            } else {
                assert_eq!(posts[1], json!([{}, null]));
                let denied = if entry.ends_with("/post/route.js") {
                    json!({"message":"unauthorised"})
                } else {
                    json!({"error":"Unauthorized"})
                };
                assert_eq!(outcomes[offset + 1], json!([401, denied]));
            }
            offset += posts.len();
        }
        assert_eq!(offset, outcomes.as_array().unwrap().len());
        assert_eq!(cases[0].1[2][0], cases[0].1[0][0]);
        assert_eq!(cases[0].1[2][1], json!({"website":"example.test"}));
        assert_eq!(outcomes[2], json!([200, {"ok":true}]));
    }

    #[test]
    fn package_probe_uses_only_the_fixture_settings() {
        let mut command = Command::new("node");
        command.env("UNRELATED", "outside");
        configure(&mut command);
        let settings: std::collections::BTreeMap<_, _> = command
            .get_envs()
            .map(|(name, value)| (name.to_str().unwrap(), value.unwrap().to_str().unwrap()))
            .collect();
        assert_eq!(settings.len(), 16);
        assert_eq!(settings["NODE_ENV"], "production");
        assert_eq!(
            settings["SUPERADMIN_BOOTSTRAP_EMAILS"],
            "admin@example.test"
        );
        assert_eq!(
            settings["DATABASE_URL"],
            "postgresql://127.0.0.1:1/synthetic"
        );
        assert_eq!(settings["SUPERTOKENS_CONNECTION_URI"], "http://127.0.0.1:1");
        assert_eq!(settings["SOCIAL_TOKEN_KEY"], "0".repeat(64));
        for name in [
            "NEXT_PUBLIC_APP_ORIGIN",
            "TIKTOK_REDIRECT_URI",
            "INSTAGRAM_REDIRECT_URI",
        ] {
            assert_eq!(settings[name], "https://example.test");
        }
        for name in [
            "SUPERTOKENS_API_KEY",
            "CONTACT_INTAKE_KEY",
            "CONSENT_INTAKE_KEY",
            "SOCIAL_SCHEDULER_KEY",
            "TIKTOK_CLIENT_KEY",
            "TIKTOK_CLIENT_SECRET",
            "INSTAGRAM_APP_ID",
            "INSTAGRAM_APP_SECRET",
        ] {
            assert_eq!(settings[name], "synthetic");
        }
    }

    #[test]
    fn copies_traced_entries_only_and_requires_the_shipped_binary() -> io::Result<()> {
        let root = env::temp_dir().join(format!("admin-trace-{}", std::process::id()));
        fs::create_dir(&root)?;
        let app = root.join("source/apps/admin");
        let next = app.join(".next");
        let addon = "server/superadmin.node";
        let empty = r#"{"files":[]}"#;
        for route in ROUTES {
            let file = next.join("server/app").join(route);
            fs::create_dir_all(file.parent().unwrap())?;
            fs::write(&file, route)?;
            fs::write(file.with_extension("js.nft.json"), empty)?;
        }
        let trace = next.join("next-server.js.nft.json");
        fs::write(next.join("next-minimal-server.js.nft.json"), empty)?;
        fs::write(next.join(addon), "sample")?;
        fs::write(next.join("server/unlisted"), "unused")?;
        fs::write(&trace, empty)?;
        let output = root.join("output");
        assert!(stage(&app, &output).is_err());
        fs::write(&trace, serde_json::json!({"files":[addon,"../package.json","../../../node_modules/provider.js"]}).to_string())?;
        fs::write(app.join("package.json"), "{}")?;
        fs::create_dir_all(root.join("source/node_modules"))?;
        fs::write(root.join("source/node_modules/provider.js"), "module")?;
        let staged = stage(&app, &output)?;
        assert_eq!(
            fs::read_to_string(staged.join(".next").join(addon))?,
            "sample"
        );
        assert_eq!(fs::read_to_string(staged.join("package.json"))?, "{}");
        assert_eq!(
            fs::read_to_string(output.join("node_modules/provider.js"))?,
            "module"
        );
        assert!(!staged.join(".next/server/unlisted").exists());
        for route in ROUTES {
            assert_eq!(
                fs::read_to_string(staged.join(".next/server/app").join(route))?,
                route
            );
        }
        let data = app.join("src/app");
        let labels = "features/audit/labels.json";
        fs::create_dir_all(data.join("features/audit"))?;
        fs::write(
            data.join(labels),
            include_bytes!("../../app/features/audit/labels.json"),
        )?;
        fs::write(data.join("features/audit/private.json"), "{}")?;
        fs::write(
            &trace,
            serde_json::json!({"files":[addon, format!("../src/app/{labels}")]}).to_string(),
        )?;
        let staged = stage(&app, &output)?;
        assert_eq!(
            fs::read(staged.join("src/app").join(labels))?,
            include_bytes!("../../app/features/audit/labels.json")
        );
        assert!(!staged.join("src/app/features/audit/private.json").exists());
        fs::write(data.join(labels), "{}")?;
        assert_eq!(
            stage(&app, &output).unwrap_err().to_string(),
            "Generated display data changed after build"
        );
        for file in [
            "../../../../outside",
            "../unrelated",
            "server/.env.sample",
            "../src/app/features/audit/private.json",
        ] {
            fs::write(next.join(file), "excluded")?;
            fs::write(
                &trace,
                serde_json::json!({"files":[addon,file]}).to_string(),
            )?;
            assert!(stage(&app, &output).is_err());
        }
        fs::remove_dir_all(&root)
    }
}
