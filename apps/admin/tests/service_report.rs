use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Seek, Write},
    path::PathBuf,
    process::{self, Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("server")
}

fn file(name: &str) -> Value {
    let metric = json!({"count":20, "covered":19, "percent":95});
    json!({
        "filename":root().join(name),
        "summary":{"lines":metric, "functions":metric, "regions":metric}
    })
}

fn check(names: &[&str], files: Vec<Value>) -> Output {
    static SERIAL: AtomicUsize = AtomicUsize::new(0);
    let id = SERIAL.fetch_add(1, Ordering::Relaxed);
    let path = env::temp_dir().join(format!("source-list-{}-{id}", process::id()));
    let mut list = fs::File::create_new(&path).unwrap();
    for name in names {
        write!(list, "{}\0", root().join(name).display()).unwrap();
    }
    drop(list);
    let report_path = path.with_extension("json");
    let mut report = fs::File::create_new(&report_path).unwrap();
    serde_json::to_writer(&mut report, &json!({"data":[{"files":files}]})).unwrap();
    report.rewind().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .current_dir(root())
        .arg("service-report")
        .arg(&path)
        .stdin(report)
        .output();
    fs::remove_file(report_path).unwrap();
    fs::remove_file(path).unwrap();
    output.unwrap()
}

fn rejected(names: &[&str], files: Vec<Value>) -> String {
    let output = check(names, files);
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert!(!error.contains(&root().display().to_string()));
    error
}

const LIB: &str = "src/lib.rs";
const ROWS: &str = "src/database/listing.rs";

#[test]
fn the_exact_boundary_passes_regardless_of_file_order() {
    let output = check(&[LIB, ROWS], vec![file(ROWS), file(LIB)]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout, b"Expected 2 source files, measured 2\n");
}

#[test]
fn identifies_all_gaps_even_when_the_rounded_percentage_passes() {
    let mut lib = file(LIB);
    let mut rows = file(ROWS);
    lib["summary"]["functions"] = json!({"count":10001,"covered":9500,"percent":95});
    rows["summary"]["regions"] = json!({"count":5,"covered":4,"percent":80});
    rows["summary"]["lines"] = json!({"count":0,"covered":0,"percent":100});
    let error = rejected(&[LIB, ROWS], vec![lib, rows]);
    assert!(error.contains(r#""src/lib.rs" functions 9500/10001 (95%)"#));
    assert!(error.contains(r#""src/database/listing.rs" regions 4/5 (80%)"#));
    assert!(error.contains(r#""src/database/listing.rs" lines 0/0 (100%)"#));
    assert!(!error.contains("19/20"));
}

#[test]
fn the_same_total_cannot_hide_a_duplicate_and_an_omission() {
    let error = rejected(&[LIB, ROWS], vec![file(LIB), file(LIB)]);
    assert!(error.contains(r#""src/lib.rs" expected 1 result, found 2"#));
    assert!(error.contains(r#""src/database/listing.rs" expected 1 result, found 0"#));
}

#[test]
fn incomplete_or_unexpected_inputs_are_reported() {
    assert!(rejected(&[], vec![]).contains("Empty source inventory"));
    assert!(rejected(&[LIB, LIB], vec![file(LIB)]).contains("Invalid source inventory"));
    assert!(
        rejected(&[LIB], vec![file(LIB), file(ROWS)])
            .contains(r#"Unexpected source "src/database/listing.rs""#)
    );
    assert!(
        rejected(&[LIB], vec![file(LIB), file("other.rs")]).contains("outside source directory")
    );
    let mut bad = file(LIB);
    bad["summary"]["functions"]["covered"] = json!(19.5);
    assert!(rejected(&[LIB], vec![bad]).contains("Invalid coverage report"));
}

#[test]
fn counts_and_reported_percentages_must_each_be_valid() {
    for (field, value) in [
        ("covered", json!(21)),
        ("percent", json!(94.99)),
        ("percent", json!(100.01)),
    ] {
        let mut bad = file(LIB);
        bad["summary"]["regions"][field] = value;
        let error = rejected(&[LIB], vec![bad]);
        assert!(error.contains(r#""src/lib.rs" regions"#), "{error}");
    }
}

#[test]
fn rejects_duplicate_inputs_before_reading_large_reports() {
    let report = vec![file(LIB); 4096];
    assert!(rejected(&[LIB, LIB], report).contains("Invalid source inventory"));
}
