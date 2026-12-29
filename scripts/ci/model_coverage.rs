use std::{collections::BTreeSet, fs, path::Path};

const PRISMA: &str = "packages/database/prisma";
const MODEL: &str = "model Widget {\n  id String @id\n}\n";
const ENABLE: &str = r#"ALTER TABLE "Widget" ENABLE ROW LEVEL SECURITY;"#;
const DISABLE: &str = r#"ALTER TABLE "Widget" DISABLE ROW LEVEL SECURITY;"#;

fn space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

fn tables(schema: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut model = None;
    for line in schema.split('\n').map(|s| s.trim_matches(space)) {
        if model.is_none() {
            model = line
                .strip_prefix("model ")
                .and_then(|s| s.split(' ').next());
        } else if let Some(map) = line.strip_prefix("@@map(") {
            if let Some((_, rest)) = map.split_once('"')
                && let Some((name, _)) = rest.rsplit_once('"')
            {
                model = Some(name);
            }
        } else if line == "}" {
            names.push(model.take().unwrap());
        }
    }
    names.sort_unstable();
    names
}

fn migrations(dir: &Path) -> Vec<String> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            dirs.push(entry.file_name().into_string().unwrap());
        }
    }
    dirs.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    dirs.into_iter()
        .map(|name| fs::read_to_string(dir.join(name).join("migration.sql")).unwrap())
        .collect()
}

fn statements(sql: &[impl AsRef<str>]) -> Vec<String> {
    let mut result = Vec::new();
    for file in sql {
        let clean = file
            .as_ref()
            .split('\n')
            .map(|line| line.split_once("--").map_or(line, |(before, _)| before))
            .collect::<Vec<_>>()
            .join("\n");
        for stmt in clean.split(';') {
            let words: Vec<_> = stmt.split(space).filter(|s| !s.is_empty()).collect();
            if !words.is_empty() {
                result.push(words.join(" "));
            }
        }
    }
    result
}

fn switch(stmt: &str) -> Option<(String, bool)> {
    const ALTER: &str = "ALTER TABLE ";
    let upper = stmt.to_uppercase();
    let (mut rest, on) =
        if upper.starts_with(ALTER) && upper.ends_with(" ENABLE ROW LEVEL SECURITY") {
            (&stmt[ALTER.len()..], true)
        } else if upper.ends_with(" DISABLE ROW LEVEL SECURITY") {
            let (before, _) = upper.rsplit_once(ALTER)?;
            // Case conversion can change byte lengths, so locate the same word boundary.
            let (end, _) = stmt
                .match_indices(' ')
                .nth(before.matches(' ').count() + 1)?;
            (&stmt[end + 1..], false)
        } else {
            return None;
        };
    for modifier in ["IF EXISTS ", "ONLY "] {
        if rest.to_uppercase().starts_with(modifier) {
            rest = &rest[modifier.len()..];
        }
    }
    let name = rest.split(' ').next()?.replace('"', "");
    Some((name.rsplit('.').next()?.to_owned(), on))
}

fn enabled(sql: &[impl AsRef<str>]) -> BTreeSet<String> {
    let mut active = BTreeSet::new();
    for stmt in statements(sql) {
        if let Some((name, on)) = switch(&stmt) {
            if on {
                active.insert(name);
            } else {
                active.remove(&name);
            }
        }
    }
    active
}

fn missing<'a>(schema: &'a str, sql: &[impl AsRef<str>]) -> Vec<&'a str> {
    let active = enabled(sql);
    tables(schema)
        .into_iter()
        .filter(|name| !active.contains(*name))
        .collect()
}

fn policies(sql: &[impl AsRef<str>]) -> Vec<String> {
    fn word(b: &u8) -> bool {
        b.is_ascii_alphanumeric() || *b == b'_'
    }
    statements(sql)
        .into_iter()
        .filter(|stmt| {
            let upper = stmt.to_uppercase();
            let bytes = upper.as_bytes();
            ["CREATE POLICY", "ALTER POLICY"].iter().any(|phrase| {
                upper.match_indices(phrase).any(|(i, _)| {
                    (i == 0 || !word(&bytes[i - 1]))
                        && !bytes.get(i + phrase.len()).is_some_and(word)
                })
            })
        })
        .collect()
}

fn schema() -> String {
    fs::read_to_string(Path::new(PRISMA).join("schema.prisma")).unwrap()
}

fn history() -> Vec<String> {
    migrations(&Path::new(PRISMA).join("migrations"))
}

#[test]
fn declared_models() {
    let source = schema();
    let names = tables(&source);
    let known = [
        "APDirectoryListing",
        "APLicenseToken",
        "ConsentEvent",
        "ConsentSubject",
        "ContactLead",
        "ContactRequest",
        "DataRequest",
    ];
    assert!(names.len() >= known.len());
    for name in known {
        assert!(names.contains(&name), "{name}");
    }
    println!("{} models", names.len());
}

#[test]
fn migration_coverage() {
    let sql = history();
    assert!(!sql.is_empty());
    assert!(!enabled(&sql).is_empty());
    assert_eq!(missing(&schema(), &sql), Vec::<&str>::new());
    println!("{} migrations, {} enabled", sql.len(), enabled(&sql).len());
}

#[test]
fn no_policies() {
    assert!(policies(&history()).is_empty());
}

#[test]
fn audit_triggers() {
    let sql = history().join("\n");
    assert!(sql.contains("BEFORE UPDATE OR DELETE ON \"AuditEvent\""));
    assert!(sql.contains("BEFORE TRUNCATE ON \"AuditEvent\""));
}

#[test]
fn table_identity_and_action() {
    for other in [
        r#"ALTER TABLE "Other" ENABLE ROW LEVEL SECURITY;"#,
        DISABLE,
        "CREATE TABLE \"Widget\" (\"id\" TEXT NOT NULL);\nALTER TABLE \"Widget\" ADD COLUMN \"name\" TEXT;",
    ] {
        assert_eq!(missing(MODEL, &[other]), ["Widget"]);
    }
    assert!(missing(MODEL, &[ENABLE]).is_empty());
}

#[test]
fn mapped_name() {
    let mapped = "model Widget {\n  id String @id\n\n  @@map(\"widgets\")\n}\n";
    assert_eq!(missing(mapped, &[ENABLE]), ["widgets"]);
    assert!(
        missing(
            mapped,
            &[r#"ALTER TABLE "widgets" ENABLE ROW LEVEL SECURITY;"#]
        )
        .is_empty()
    );
}

#[test]
fn comments_and_multiline() {
    assert!(
        missing(
            MODEL,
            &["ALTER TABLE IF EXISTS Widget\n  ENABLE ROW LEVEL\n  SECURITY;"]
        )
        .is_empty()
    );
    assert!(
        missing(
            MODEL,
            &[format!(
                "-- why this table is protected\n-- and a second line\n{ENABLE}"
            )]
        )
        .is_empty()
    );
    assert_eq!(missing(MODEL, &[format!("-- {ENABLE}")]), ["Widget"]);
}

#[test]
fn last_action_wins() {
    assert_eq!(missing(MODEL, &[ENABLE, DISABLE]), ["Widget"]);
    assert!(missing(MODEL, &[ENABLE, DISABLE, ENABLE]).is_empty());
    assert_eq!(
        missing(MODEL, &[format!("{ENABLE}\n{DISABLE}")]),
        ["Widget"]
    );
}

#[test]
fn nested_and_qualified_actions() {
    assert_eq!(
        missing(
            MODEL,
            &[ENABLE, &format!("DO $$ BEGIN\n  {DISABLE}\nEND $$;")]
        ),
        ["Widget"]
    );
    assert_eq!(
        missing(
            MODEL,
            &[
                ENABLE,
                r#"ALTER TABLE IF EXISTS ONLY "superadmin"."Widget" ADD COLUMN "x" TEXT, DISABLE ROW LEVEL SECURITY;"#
            ]
        ),
        ["Widget"]
    );
    assert_eq!(
        missing(MODEL, &[format!("DO $$ BEGIN\n  {ENABLE}\nEND $$;")]),
        ["Widget"]
    );
}

#[test]
fn directory_order() {
    let dir = std::env::temp_dir().join(format!(
        "model-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir).unwrap();
    for (first, last, expected) in [
        ("enable", "disable", vec!["Widget"]),
        ("disable", "enable", vec![]),
    ] {
        let root = dir.join(first);
        fs::create_dir(&root).unwrap();
        fs::write(
            root.join("migration_lock.toml"),
            "provider = \"postgresql\"\n",
        )
        .unwrap();
        for (date, action) in [("20260102", last), ("20260101", first)] {
            let path = root.join(format!("{date}_{action}"));
            fs::create_dir(&path).unwrap();
            fs::write(
                path.join("migration.sql"),
                if action == "enable" { ENABLE } else { DISABLE },
            )
            .unwrap();
        }
        assert_eq!(missing(MODEL, &migrations(&root)), expected);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn policy_forms() {
    for sql in [
        r#"CREATE POLICY "open" ON "Widget" USING (true);"#,
        r#"ALTER POLICY "open" ON "Widget" USING (true);"#,
        "create\n  policy \"open\"\n  on \"Widget\" using (true);",
        "DO $$ BEGIN\n  CREATE POLICY \"open\" ON \"Widget\" USING (true);\nEND $$;",
    ] {
        assert_eq!(policies(&[format!("{ENABLE}\n{sql}")]).len(), 1);
    }
}

#[test]
fn unrelated_policy_text() {
    assert!(
        policies(&[r#"-- CREATE POLICY "open" ON "Widget" USING (true);
ALTER TABLE "Widget" ADD COLUMN "policyVersion" TEXT;
DROP POLICY IF EXISTS "open" ON "Widget";"#])
        .is_empty()
    );
}
