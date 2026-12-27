use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env, fs,
    hash::{BuildHasher, RandomState},
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

const MANIFEST: &str = "package.json";
const LOCK: &str = "pnpm-lock.yaml";

// Object.keys visits array indices first, then other names in insertion order.
#[derive(Clone, Deserialize, Serialize)]
#[serde(untagged)]
enum Json {
    Object(#[serde(with = "members")] Vec<(String, Json)>),
    Array(Vec<Json>),
    Scalar(Value),
}

mod members {
    use super::Json;
    use serde::{Deserializer, Serializer, de};
    use std::fmt;

    pub fn serialize<S: Serializer>(pairs: &[(String, Json)], s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(pairs.iter().map(|(k, v)| (k, v)))
    }

    struct Object;
    impl<'de> de::Visitor<'de> for Object {
        type Value = Vec<(String, Json)>;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("an object")
        }

        fn visit_map<M: de::MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut pairs: Self::Value = Vec::new();
            while let Some((key, value)) = map.next_entry::<String, Json>()? {
                if let Some((_, old)) = pairs.iter_mut().find(|(k, _)| k == &key) {
                    *old = value;
                } else {
                    pairs.push((key, value));
                }
            }
            pairs.sort_by_key(|(k, _)| {
                k.parse::<u32>()
                    .ok()
                    .filter(|i| i.to_string() == *k)
                    .unwrap_or(u32::MAX)
            });
            Ok(pairs)
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(String, Json)>, D::Error> {
        d.deserialize_map(Object)
    }
}

impl Json {
    fn fields(&self) -> &[(String, Json)] {
        match self {
            Self::Object(fields) => fields,
            _ => &[],
        }
    }

    fn get(&self, key: &str) -> &Self {
        if let Self::Array(items) = self
            && let Ok(index) = key.parse::<usize>()
            && index.to_string() == key
            && let Some(value) = items.get(index)
        {
            return value;
        }
        self.fields()
            .iter()
            .find(|(k, _)| k == key)
            .map_or(&Self::Scalar(Value::Null), |(_, v)| v)
    }

    fn keys(&self) -> Vec<String> {
        match self {
            Self::Array(items) => (0..items.len()).map(|i| i.to_string()).collect(),
            Self::Scalar(Value::String(s)) => (0..s.encode_utf16().count())
                .map(|i| i.to_string())
                .collect(),
            _ => self.fields().iter().map(|(k, _)| k.clone()).collect(),
        }
    }

    fn candidate(&self, selector: &str) -> io::Result<Vec<u8>> {
        let mut copy = self.clone();
        let mut field = &mut copy;
        for name in ["pnpm", "overrides"] {
            let Self::Object(fields) = field else {
                unreachable!()
            };
            field = &mut fields.iter_mut().find(|(k, _)| k == name).unwrap().1;
        }
        match field {
            Self::Object(fields) => fields.retain(|(k, _)| k != selector),
            Self::Array(items) => {
                items[selector.parse::<usize>().unwrap()] = Self::Scalar(Value::Null)
            }
            _ => return Err(io::Error::other("Cannot delete override")),
        }
        let mut bytes = serde_json::to_vec_pretty(&copy)?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

fn metadata(keys: &[String], manifest: &Json, err: &mut impl Write) -> io::Result<bool> {
    let reasons = manifest.get("overrideReasons").keys();
    let effects = manifest.get("overrideResolutionEffects").keys();
    let mut valid = true;
    for (label, left, right) in [
        ("missingReasons", keys, reasons.as_slice()),
        ("staleReasons", &reasons, keys),
        ("missingEffects", keys, &effects),
        ("staleEffects", &effects, keys),
    ] {
        let mut diff: Vec<_> = left
            .iter()
            .filter(|k| !right.contains(k))
            .map(String::as_str)
            .collect();
        if !diff.is_empty() {
            valid = false;
            diff.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            writeln!(err, "{label}: {}", diff.join(", "))?;
        }
    }
    Ok(valid)
}

fn resolution(lock: &str) -> String {
    if let Some((start, rest)) = lock.split_once("\noverrides:\n")
        && let Some((_, end)) = rest.split_once("\nimporters:\n")
    {
        return format!("{start}\nimporters:\n{end}");
    }
    lock.to_owned()
}

struct Scratch(PathBuf);

impl Scratch {
    fn clean(mut self) -> io::Result<()> {
        fs::remove_dir_all(std::mem::take(&mut self.0))
    }

    fn create(parent: &Path) -> io::Result<Self> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        loop {
            let id = RandomState::new().hash_one(());
            let path = parent.join(format!("superadmin-overrides-{id:016x}"));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

fn copy_workspace(root: &Path, target: &Path) -> io::Result<()> {
    for file in [".npmrc", "pnpm-workspace.yaml"] {
        fs::copy(root.join(file), target.join(file))?;
    }
    for dir in ["apps", "packages"] {
        let mut entries = fs::read_dir(root.join(dir))?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            if entry.file_type()?.is_dir() {
                let dest = target.join(dir).join(entry.file_name());
                fs::create_dir_all(&dest)?;
                fs::copy(entry.path().join(MANIFEST), dest.join(MANIFEST))?;
            }
        }
    }
    Ok(())
}

struct Run {
    status: Option<i32>,
    stderr: String,
    stdout: String,
}

impl Run {
    fn failure(self, err: &mut impl Write) -> io::Result<i32> {
        let code = self.status.map_or("null".to_owned(), |s| s.to_string());
        let message = [self.stderr, self.stdout]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| format!("pnpm exited {code}"));
        writeln!(err, "{message}")?;
        Ok(self.status.unwrap_or(1))
    }
}

fn resolve(command: &mut Command) -> Run {
    match command.output() {
        Ok(output) => Run {
            status: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        },
        Err(_) => Run {
            status: None,
            stderr: String::new(),
            stdout: String::new(),
        },
    }
}

fn check(
    root: &Path,
    temp: &Path,
    mut run: impl FnMut(&mut Command) -> Run,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<i32> {
    let manifest: Json = serde_json::from_slice(&fs::read(root.join(MANIFEST))?)?;
    if matches!(manifest, Json::Scalar(Value::Null)) {
        return Err(io::Error::other(
            "Cannot read properties of null (reading 'pnpm')",
        ));
    }
    let selectors = manifest.get("pnpm").get("overrides").keys();
    if !metadata(&selectors, &manifest, err)? {
        return Ok(1);
    }
    let expected = manifest.get("overrideResolutionEffects");
    let original = fs::read_to_string(root.join(LOCK))?;
    let baseline = resolution(&original);
    let scratch = Scratch::create(temp)?;
    let dir = &scratch.0;
    copy_workspace(root, dir)?;
    let mut changed = Vec::new();
    let mut bearing = 0;
    for selector in &selectors {
        writeln!(out, "Checking {selector}")?;
        fs::write(dir.join(MANIFEST), manifest.candidate(selector)?)?;
        fs::write(dir.join(LOCK), &original)?;
        let result = run(Command::new("pnpm")
            .args([
                "install",
                "--lockfile-only",
                "--ignore-scripts",
                "--no-frozen-lockfile",
            ])
            .current_dir(dir));
        if result.status != Some(0) {
            let status = result.failure(err);
            scratch.clean()?;
            return status;
        }
        let affects = resolution(&fs::read_to_string(dir.join(LOCK))?) != baseline;
        bearing += usize::from(affects);
        if !matches!(expected.get(selector), Json::Scalar(Value::Bool(v)) if *v == affects) {
            changed.push(selector.as_str());
        }
    }
    scratch.clean()?;
    if !changed.is_empty() {
        writeln!(
            err,
            "pnpm override resolution changed: {}",
            changed.join(", ")
        )?;
        return Ok(1);
    }
    let count = selectors.len();
    writeln!(
        out,
        "{count} pnpm overrides checked: {bearing} load-bearing, {} redundant.",
        count - bearing
    )?;
    Ok(0)
}

fn main() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let status = check(
        root,
        &env::temp_dir(),
        resolve,
        &mut io::stdout(),
        &mut io::stderr(),
    )?;
    std::process::exit(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGINAL: &str = "version: 6\noverrides:\n  x: 1\nimporters:\n  .: {}\n";
    const TWO: &str = r#"{"pnpm":{"overrides":{"z":"1","a":"2"}},"overrideReasons":{"a":"a","z":"z"},"overrideResolutionEffects":{"z":true,"a":false}}"#;

    fn fixture(manifest: &str) -> Scratch {
        let root = Scratch::create(&env::temp_dir()).unwrap();
        for dir in ["apps/admin", "packages/types", "temp"] {
            fs::create_dir_all(root.0.join(dir)).unwrap();
        }
        for (file, content) in [
            (MANIFEST, manifest),
            (LOCK, ORIGINAL),
            (".npmrc", ""),
            ("pnpm-workspace.yaml", "packages: []"),
            ("apps/admin/package.json", "{}"),
            ("packages/types/package.json", "{}"),
            ("apps/skip", "skip"),
            ("apps/admin/extra", "extra"),
        ] {
            fs::write(root.0.join(file), content).unwrap();
        }
        root
    }

    fn exercise(root: &Scratch, run: impl FnMut(&mut Command) -> Run) -> (i32, String, String) {
        let temp = root.0.join("temp");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = check(&root.0, &temp, run, &mut out, &mut err).unwrap();
        assert!(fs::read_dir(temp).unwrap().next().is_none());
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn success() -> Run {
        Run {
            status: Some(0),
            stderr: String::new(),
            stdout: String::new(),
        }
    }

    #[test]
    fn strips_only_the_first_complete_header() {
        let body = "version: 6\nimporters:\n  .: {}\n";
        assert_eq!(resolution(ORIGINAL), body);
        assert_eq!(resolution(&ORIGINAL.repeat(2)), format!("{body}{ORIGINAL}"));
        for text in [
            "overrides:\nfoo\nimporters:\n",
            "\noverrides:\nimporters:\n",
            "\noverrides:\r\nxxx\nimporters:\n",
            "\noverrides:\nfoo",
        ] {
            assert_eq!(resolution(text), text);
        }
    }

    #[test]
    fn metadata_precedes_lock_and_sorts_utf16() {
        let root = fixture(
            r#"{"pnpm":{"overrides":{"Ｚ":1,"a":1,"😀":1}},"overrideReasons":{"old":1},"overrideResolutionEffects":{"gone":false,"a":true}}"#,
        );
        fs::remove_file(root.0.join(LOCK)).unwrap();
        assert_eq!(
            exercise(&root, |_| panic!()),
            (
                1,
                String::new(),
                "missingReasons: a, 😀, Ｚ\nstaleReasons: old\nmissingEffects: 😀, Ｚ\nstaleEffects: gone\n".into()
            )
        );
    }

    #[test]
    fn candidate_keeps_js_key_order_and_last_value() {
        let input = r#"{"pnpm":{"overrides":{"z":"old","02":2,"10":10,"2":2,"a":0,"z":"new","4294967295":1,"b":1}}}"#;
        let m: Json = serde_json::from_str(input).unwrap();
        assert_eq!(
            m.get("pnpm").get("overrides").keys(),
            ["2", "10", "z", "02", "a", "4294967295", "b"]
        );
        let bytes = m.candidate("02").unwrap();
        let output = String::from_utf8(bytes).unwrap();
        assert!(output.ends_with("}\n"));
        assert_eq!(
            output.split_whitespace().collect::<String>(),
            r#"{"pnpm":{"overrides":{"2":2,"10":10,"z":"new","a":0,"4294967295":1,"b":1}}}"#
        );
    }

    #[test]
    fn each_selector_gets_a_fresh_baseline() {
        let root = fixture(TWO);
        let mut dirs = Vec::new();
        let result = exercise(&root, |cmd| {
            let dir = cmd.get_current_dir().unwrap();
            assert_eq!(dir.parent().unwrap(), root.0.join("temp"));
            assert_eq!(cmd.get_program(), "pnpm");
            assert_eq!(
                cmd.get_args().collect::<Vec<_>>(),
                [
                    "install",
                    "--lockfile-only",
                    "--ignore-scripts",
                    "--no-frozen-lockfile"
                ]
            );
            for file in [
                ".npmrc",
                "pnpm-workspace.yaml",
                "apps/admin/package.json",
                "packages/types/package.json",
                LOCK,
            ] {
                assert_eq!(
                    fs::read(dir.join(file)).unwrap(),
                    fs::read(root.0.join(file)).unwrap()
                );
            }
            assert!(!dir.join("apps/skip").exists() && !dir.join("apps/admin/extra").exists());
            let m: Value = serde_json::from_slice(&fs::read(dir.join(MANIFEST)).unwrap()).unwrap();
            let first = dirs.is_empty();
            assert_eq!(
                m["pnpm"]["overrides"],
                if first {
                    serde_json::json!({"a":"2"})
                } else {
                    serde_json::json!({"z":"1"})
                }
            );
            dirs.push(dir.to_owned());
            fs::write(
                dir.join(LOCK),
                if first {
                    "changed".to_owned()
                } else {
                    ORIGINAL.replace("x: 1", "y: 2")
                },
            )
            .unwrap();
            success()
        });
        assert_eq!(dirs.len(), 2);
        assert_eq!(dirs[0], dirs[1]);
        assert_eq!(
            result,
            (
                0,
                "Checking z\nChecking a\n2 pnpm overrides checked: 1 load-bearing, 1 redundant.\n"
                    .into(),
                String::new()
            )
        );
        assert_eq!(fs::read_to_string(root.0.join(MANIFEST)).unwrap(), TWO);
        assert_eq!(fs::read_to_string(root.0.join(LOCK)).unwrap(), ORIGINAL);
    }

    #[test]
    fn reports_all_changes_without_coercing_effects() {
        let root = fixture(&TWO.replace("false", "0"));
        assert_eq!(
            exercise(&root, |_| success()),
            (
                1,
                "Checking z\nChecking a\n".into(),
                "pnpm override resolution changed: z, a\n".into()
            )
        );
    }

    #[test]
    fn resolver_failure_stops_and_cleans_up() {
        let root = fixture(TWO);
        for (status, stderr, stdout, code, message) in [
            (Some(7), "err\n", "out", 7, "err\n\n"),
            (Some(9), "", "out", 9, "out\n"),
            (Some(4), "", "", 4, "pnpm exited 4\n"),
            (None, "", "", 1, "pnpm exited null\n"),
        ] {
            assert_eq!(
                exercise(&root, |_| Run {
                    status,
                    stderr: stderr.into(),
                    stdout: stdout.into()
                }),
                (code, "Checking z\n".into(), message.into())
            );
        }
    }

    #[test]
    fn null_manifest_is_not_an_empty_workspace() {
        let root = fixture("null");
        let result = check(
            &root.0,
            &root.0.join("temp"),
            |_| panic!(),
            &mut Vec::new(),
            &mut Vec::new(),
        );
        assert!(result.is_err());
    }

    #[test]
    fn empty_workspace_still_checks_manifest_tree() {
        let root = fixture("{}");
        assert_eq!(
            exercise(&root, |_| panic!()),
            (
                0,
                "0 pnpm overrides checked: 0 load-bearing, 0 redundant.\n".into(),
                String::new()
            )
        );
        fs::remove_file(root.0.join("packages/types/package.json")).unwrap();
        let temp = root.0.join("temp");
        let failure = check(
            &root.0,
            &temp,
            |_| panic!(),
            &mut Vec::new(),
            &mut Vec::new(),
        )
        .unwrap_err();
        assert_eq!(failure.kind(), io::ErrorKind::NotFound);
        assert!(fs::read_dir(temp).unwrap().next().is_none());
    }
}
