use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    version: String,
    schema_version: u8,
    mode: String,
    ok: bool,
    react_detected: bool,
    projects: [Project; 1],
    summary: Summary,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    project: Identity,
    scanned_file_count: u64,
    skipped_checks: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    project_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    score: u8,
    error_count: u64,
}

fn read(input: impl Read, version: &str) -> Result<(u64, u8), &'static str> {
    let report: Report = serde_json::from_reader(input).map_err(|_| "Invalid UI report")?;
    let [app] = report.projects;
    if report.version != version
        || report.schema_version != 1
        || report.mode != "full"
        || app.project.project_name != "admin"
    {
        return Err("Unexpected UI report");
    }
    if !report.ok
        || !report.react_detected
        || app.scanned_file_count == 0
        || !app.skipped_checks.is_empty()
    {
        return Err("Incomplete UI analysis");
    }
    if report.summary.error_count != 0 || report.summary.score > 100 {
        return Err("Invalid UI result");
    }
    Ok((app.scanned_file_count, report.summary.score))
}

pub fn verify(input: impl Read, version: &str) -> Result<(), &'static str> {
    let (files, score) = read(input, version)?;
    eprintln!("Admin UI files scanned: {files}");
    println!("{score}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn sample() -> Value {
        json!({
            "version": "0.7.4", "schemaVersion": 1, "mode": "full", "ok": true,
            "reactDetected": true,
            "projects": [{"project": {"projectName": "admin"}, "scannedFileCount": 17,
                          "skippedChecks": []}],
            "summary": {"score": 96, "errorCount": 0}
        })
    }

    fn result(report: &Value) -> Result<(u64, u8), &'static str> {
        read(report.to_string().as_bytes(), "0.7.4")
    }

    #[test]
    fn full_app_reports_the_actual_count_and_score() {
        assert_eq!(result(&sample()), Ok((17, 96)));
    }

    #[test]
    fn checks_the_application_and_report_format() {
        for (field, value) in [
            ("/version", json!("0.7.5")),
            ("/schemaVersion", json!(3)),
            ("/mode", json!("changed")),
            ("/projects/0/project/projectName", json!("other")),
        ] {
            let mut input = sample();
            *input.pointer_mut(field).unwrap() = value;
            assert_eq!(result(&input), Err("Unexpected UI report"), "{field}");
        }
    }

    #[test]
    fn a_perfect_score_cannot_hide_missing_work() {
        for (field, value) in [
            ("/ok", json!(false)),
            ("/reactDetected", json!(false)),
            ("/projects/0/scannedFileCount", json!(0)),
            ("/projects/0/skippedChecks", json!(["lint"])),
        ] {
            let mut input = sample();
            input["summary"]["score"] = json!(100);
            *input.pointer_mut(field).unwrap() = value;
            assert_eq!(result(&input), Err("Incomplete UI analysis"), "{field}");
        }
    }

    #[test]
    fn errors_and_invalid_scores_are_reported() {
        for (field, value) in [("errorCount", 1), ("score", 101)] {
            let mut input = sample();
            input["summary"][field] = json!(value);
            assert_eq!(result(&input), Err("Invalid UI result"), "{field}");
        }
    }

    #[test]
    fn requires_one_project_and_numeric_measurements() {
        let mut input = sample();
        for projects in [
            json!([]),
            json!([input["projects"][0], input["projects"][0]]),
        ] {
            input["projects"] = projects;
            assert_eq!(result(&input), Err("Invalid UI report"));
        }
        let mut input = sample();
        input["summary"]["score"] = Value::Null;
        assert_eq!(result(&input), Err("Invalid UI report"));
    }
}
