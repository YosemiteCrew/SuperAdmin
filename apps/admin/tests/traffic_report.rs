use serde_json::{Value, json};
use std::{
    env, fs,
    path::PathBuf,
    process::{self, Command, Output},
    thread,
};

struct Workspace(PathBuf);

impl Drop for Workspace {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

impl Workspace {
    fn new() -> Self {
        let root = env::temp_dir().join(format!(
            "traffic-{}-{:?}",
            process::id(),
            thread::current().id()
        ));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&root).unwrap();
        let workspace = Self(root);
        for folder in ["history", "badges"] {
            fs::create_dir_all(workspace.path(folder)).unwrap();
        }
        workspace
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join("traffic-data").join(name)
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }
    fn run(&self, clones: &str, views: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fold-traffic"))
            .env_clear()
            .current_dir(&self.0)
            .env("CLONES_JSON", clones)
            .env("VIEWS_JSON", views)
            .output()
            .unwrap()
    }
    fn fold(&self, clones: &str, views: &str, c: [u64; 3], v: [u64; 3]) {
        let result = self.run(clones, views);
        assert_eq!(result.status.code(), Some(0));
        assert!(result.stderr.is_empty());
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            format!(
                "clones: {} total over {} day(s), {} updated\nviews:  {} total over {} day(s), {} updated\n",
                c[0], c[1], c[2], v[0], v[1], v[2]
            )
        );
    }
    fn badges(&self, messages: [&str; 4]) {
        for ((label, color), message) in [
            ("clones", "C4552D"),
            ("cloners", "8C5E3C"),
            ("views", "6B7A4F"),
            ("visitors", "A9714B"),
        ]
        .into_iter()
        .zip(messages)
        {
            let badge: Value =
                serde_json::from_str(&self.read(&format!("badges/{label}.json"))).unwrap();
            assert_eq!(
                badge,
                json!({"schemaVersion":1,"label":label,"message":message,"color":color})
            );
        }
    }
}

fn window(days: &[(u8, u64, u64)]) -> String {
    let entries: Vec<_> = days
        .iter()
        .map(|(day, count, uniques)| {
            json!({
                "timestamp": format!("2026-09-{day:02}T00:00:00Z"),
                "count": count,
                "uniques": uniques
            })
        })
        .collect();
    json!({"days":entries}).to_string()
}

const NONE: [u64; 3] = [0; 3];

#[test]
fn overlapping_dates_replace_counts() {
    let w = Workspace::new();
    w.fold(&window(&[(1, 3, 1), (2, 2, 1)]), "", [5, 2, 2], NONE);
    w.fold(&window(&[(2, 4, 2), (3, 5, 1)]), "", [12, 3, 2], NONE);
    let history: Value = serde_json::from_str(&w.read("history/clones.json")).unwrap();
    assert_eq!(
        history,
        json!({
            "2026-09-01":{"count":3,"uniques":1},
            "2026-09-02":{"count":4,"uniques":2},
            "2026-09-03":{"count":5,"uniques":1}
        })
    );
    w.badges(["12", "4", "0", "0"]);
}

#[test]
fn chronological_history() {
    let w = Workspace::new();
    w.fold(
        "",
        &window(&[(3, 1, 1), (1, 1, 1), (2, 1, 1)]),
        NONE,
        [3, 3, 3],
    );
    let day = json!({"count":1,"uniques":1});
    let ordered = json!({"2026-09-01":day,"2026-09-02":day,"2026-09-03":day});
    assert_eq!(
        w.read("history/views.json"),
        serde_json::to_string_pretty(&ordered).unwrap() + "\n"
    );
}

#[test]
fn unavailable_snapshots_keep_history() {
    let w = Workspace::new();
    w.fold(
        &window(&[(1, 7, 2)]),
        &window(&[(1, 9, 3)]),
        [7, 1, 1],
        [9, 1, 1],
    );
    let files = ["history/clones.json", "history/views.json", "README.md"];
    let before = files.map(|name| w.read(name));
    w.fold("<html>rate limited</html>", "", [7, 1, 0], [9, 1, 0]);
    assert_eq!(files.map(|name| w.read(name)), before);
    w.badges(["7", "2", "9", "3"]);
}

#[test]
fn invalid_days_are_skipped() {
    let w = Workspace::new();
    w.fold(&window(&[(1, 6, 2)]), "", [6, 1, 1], NONE);
    let invalid = json!({"days":[
        {"timestamp":"2026-09-01T00:00:00Z","count":null,"uniques":0},
        {"timestamp":"not-a-date","count":1,"uniques":1},
        {"timestamp":"2026-09-0xT00:00:00Z","count":1,"uniques":1},
        {"timestamp":"2026-09-02T00:00:00Z","count":8}
    ]});
    w.fold(&invalid.to_string(), "", [6, 1, 0], NONE);
    let history: Value = serde_json::from_str(&w.read("history/clones.json")).unwrap();
    assert_eq!(history, json!({"2026-09-01":{"count":6,"uniques":2}}));
}

#[test]
fn abbreviated_badges() {
    let w = Workspace::new();
    w.fold(
        &window(&[(1, 1500, 12_345)]),
        &window(&[(1, 2_500_000, 999)]),
        [1500, 1, 1],
        [2_500_000, 1, 1],
    );
    w.badges(["1.5k", "12k", "2.5M", "999"]);
}

#[test]
fn partial_ranges_and_rounding() {
    let w = Workspace::new();
    w.fold(
        &window(&[(1, 1250, 1050)]),
        &window(&[(2, 1_250_000, 10_500)]),
        [1250, 1, 1],
        [1_250_000, 1, 1],
    );
    w.badges(["1.3k", "1.1k", "1.3M", "11k"]);
    let report = w.read("README.md");
    let rows: Vec<_> = report
        .lines()
        .filter(|s| s.starts_with("| Clones ") || s.starts_with("| Views "))
        .collect();
    assert_eq!(
        rows,
        [
            "| Clones | 1250 | 1050 | 2026-09-01 | 2026-09-01 | 1 |",
            "| Views | 1250000 | 10500 | 2026-09-02 | 2026-09-02 | 1 |"
        ]
    );
}

#[test]
fn corrupt_history_prevents_writes() {
    let w = Workspace::new();
    fs::write(w.path("history/clones.json"), "{}").unwrap();
    fs::write(w.path("history/views.json"), "{").unwrap();
    let result = w.run(&window(&[(2, 5, 1)]), "");
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert_eq!(
        String::from_utf8(result.stderr).unwrap(),
        concat!(
            r#"Error: Custom { kind: UnexpectedEof, error: Error("EOF while parsing an object", line: 1, column: 1) }"#,
            "\n"
        )
    );
    assert_eq!(w.read("history/clones.json"), "{}");
    assert_eq!(w.read("history/views.json"), "{");
    assert!(!w.path("README.md").exists());
    assert_eq!(fs::read_dir(w.path("badges")).unwrap().count(), 0);
}
