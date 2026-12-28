#[path = "xtask/coverage.rs"]
mod coverage;
#[path = "xtask/ui.rs"]
mod ui;

use serde::Deserialize;
use std::{env, io, process::ExitCode};

const REQUIRED: [&str; 11] = [
    "web-tests",
    "ui-analysis",
    "browser",
    "package",
    "runtime",
    "code-quality",
    "behavior-0/4",
    "behavior-1/4",
    "behavior-2/4",
    "behavior-3/4",
    "behavior-server",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    version: u8,
    application: String,
    platform: String,
    jobs: Vec<Job>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    name: String,
    revision: String,
    result: String,
    executed: u64,
    skipped: u64,
    artifact: Option<String>,
    staged: Option<String>,
    packaged: Option<String>,
    expected: Option<u64>,
    unviable: Option<u64>,
}

fn digest(value: &str, width: usize) -> bool {
    value.len() == width
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        && value.bytes().any(|b| b != b'0')
}

impl Job {
    fn has_artifact(&self, revision: &str) -> bool {
        let Some(id) = self.artifact.as_deref() else {
            return false;
        };
        match self.name.as_str() {
            "browser" | "package" => {
                digest(id, 64)
                    && self.staged.as_deref() == Some(id)
                    && self.packaged.as_deref() == Some(id)
            }
            _ => id == revision,
        }
    }

    fn problem(&self, revision: &str) -> Option<&'static str> {
        if self.revision != revision {
            return Some("different revision");
        }
        if self.result != "success" {
            return Some("job did not pass");
        }
        if self.executed == 0 {
            return Some("no execution evidence");
        }
        if self.skipped != 0 {
            return Some("skipped cases");
        }
        match (
            self.name.starts_with("behavior-"),
            self.expected,
            self.unviable,
        ) {
            (true, Some(total), Some(unviable))
                if self.executed.checked_add(unviable) == Some(total) => {}
            (true, _, _) => return Some("incomplete case totals"),
            (false, None, None) => {}
            (false, _, _) => return Some("unexpected case totals"),
        }
        if !self.has_artifact(revision) {
            return Some("missing or inconsistent artifact");
        }
        None
    }
}

fn checked_job<'a>(
    receipt: &'a Receipt,
    name: &str,
    revision: &str,
) -> Result<&'a Job, &'static str> {
    let mut jobs = receipt.jobs.iter().filter(|job| job.name == name);
    let job = jobs.next().ok_or("missing job")?;
    if jobs.next().is_some() {
        return Err("duplicate job");
    }
    if let Some(reason) = job.problem(revision) {
        return Err(reason);
    }
    Ok(job)
}

fn assess(receipt: &Receipt, revision: &str) -> Result<Vec<String>, &'static str> {
    if !digest(revision, 40) {
        return Err("Expected a full revision");
    }
    if receipt.version != 1 || receipt.application != "admin" || receipt.platform != "linux-x64" {
        return Err("Unsupported receipt");
    }
    if receipt
        .jobs
        .iter()
        .any(|job| !REQUIRED.contains(&job.name.as_str()))
    {
        return Err("Unexpected job");
    }
    let mut failures = Vec::new();
    let mut browser = None;
    let mut package = None;
    for name in REQUIRED {
        match checked_job(receipt, name, revision) {
            Err(reason) => failures.push(format!("{name} - {reason}")),
            Ok(job) if name == "browser" => browser = job.artifact.as_deref(),
            Ok(job) if name == "package" => package = job.artifact.as_deref(),
            Ok(_) => {}
        }
    }
    if let (Some(tested), Some(inventoried)) = (browser, package)
        && tested != inventoried
    {
        failures.push("browser - different native artifact from package".into());
    }
    Ok(failures)
}

fn run() -> Result<(), &'static str> {
    let mut args = env::args().skip(1);
    let (Some(command), Some(argument), None) = (args.next(), args.next(), args.next()) else {
        return Err(
            "Usage: cargo xtask doctor <revision>, ui-report <version> or service-report <inventory> with JSON on stdin",
        );
    };
    if command == "service-report" {
        return coverage::verify(io::stdin().lock(), &argument);
    }
    if command == "ui-report" {
        return ui::verify(io::stdin().lock(), &argument);
    }
    if command != "doctor" {
        return Err("Expected doctor");
    }
    let revision = argument;
    let receipt: Receipt =
        serde_json::from_reader(io::stdin().lock()).map_err(|_| "Invalid receipt")?;
    let failures = assess(&receipt, &revision)?;
    if failures.is_empty() {
        println!("{} checks accounted for on {revision}", REQUIRED.len());
        return Ok(());
    }
    for failure in failures {
        eprintln!("{failure}");
    }
    Err("Incomplete verification")
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Receipt, assess, digest};
    use serde_json::json;

    fn fixture() -> Receipt {
        let jobs = [
            "web-tests",
            "ui-analysis",
            "browser",
            "package",
            "runtime",
            "code-quality",
            "behavior-0/4",
            "behavior-1/4",
            "behavior-2/4",
            "behavior-3/4",
            "behavior-server",
        ]
        .map(|name| {
            let artifact = match name {
                "browser" | "package" => "b".repeat(64),
                _ => "a".repeat(40),
            };
            let mut job = json!({"name": name,"revision":"a".repeat(40),"result":"success",
                "executed":1,"skipped":0,"artifact":artifact});
            if matches!(name, "browser" | "package") {
                job["staged"] = json!(artifact);
                job["packaged"] = json!(artifact);
            }
            if name.starts_with("behavior-") {
                job["executed"] = json!(2);
                job["unviable"] = json!(1);
                job["expected"] = json!(3);
            }
            job
        });
        serde_json::from_value(
            json!({"version":1,"application":"admin","platform":"linux-x64","jobs":jobs}),
        )
        .unwrap()
    }

    #[test]
    fn every_required_job_must_be_accounted_for_once() {
        let mut receipt = fixture();
        let sha = "a".repeat(40);
        receipt.jobs.reverse();
        assert_eq!(assess(&receipt, &sha), Ok(vec![]));
        receipt.jobs.pop();
        assert_eq!(assess(&receipt, &sha).unwrap(), ["web-tests - missing job"]);
        receipt.jobs.push(fixture().jobs.remove(2));
        assert_eq!(
            assess(&receipt, &sha).unwrap(),
            ["web-tests - missing job", "browser - duplicate job"]
        );
        receipt.jobs[0].name = "unrelated".to_owned();
        assert_eq!(assess(&receipt, &sha), Err("Unexpected job"));
    }

    #[test]
    fn rejects_empty_scans_and_skips_inside_successful_jobs() {
        let mut receipt = fixture();
        receipt.jobs[1].executed = 0;
        receipt.jobs[2].skipped = 3;
        assert_eq!(
            assess(&receipt, &"a".repeat(40)).unwrap(),
            [
                "ui-analysis - no execution evidence",
                "browser - skipped cases"
            ]
        );
    }

    #[test]
    fn reports_all_unsuccessful_jobs() {
        let mut receipt = fixture();
        for (job, status) in receipt
            .jobs
            .iter_mut()
            .zip(["failure", "skipped", "pending"])
        {
            job.result = status.to_owned();
        }
        assert_eq!(
            assess(&receipt, &"a".repeat(40)).unwrap(),
            [
                "web-tests - job did not pass",
                "ui-analysis - job did not pass",
                "browser - job did not pass"
            ]
        );
    }

    #[test]
    fn requires_the_same_application_platform_and_revision() {
        let sha = "a".repeat(40);
        assert!(assess(&fixture(), "abc").is_err());
        assert!(!digest(&"0".repeat(40), 40));
        assert!(!digest(&"z".repeat(64), 64));
        assert!(!digest(&"A".repeat(40), 40));
        let mut receipt = fixture();
        receipt.jobs[0].revision = "b".repeat(40);
        assert_eq!(
            assess(&receipt, &sha).unwrap(),
            ["web-tests - different revision"]
        );
        let mut receipt = fixture();
        receipt.version = 2;
        assert!(assess(&receipt, &sha).is_err());
        let mut receipt = fixture();
        receipt.application = "other".into();
        assert!(assess(&receipt, &sha).is_err());
        let mut receipt = fixture();
        receipt.platform = "other".into();
        assert!(assess(&receipt, &sha).is_err());
    }

    #[test]
    fn the_browser_must_run_against_its_own_staged_and_packaged_build() {
        let sha = "a".repeat(40);
        let mut receipt = fixture();
        let other_build = Some("c".repeat(64));
        let failure = ["browser - missing or inconsistent artifact"];
        receipt.jobs[2].staged = other_build.clone();
        assert_eq!(assess(&receipt, &sha).unwrap(), failure);
        let mut receipt = fixture();
        receipt.jobs[2].packaged = other_build;
        assert_eq!(assess(&receipt, &sha).unwrap(), failure);
        let mut receipt = fixture();
        receipt.jobs[2].staged = None;
        assert_eq!(assess(&receipt, &sha).unwrap(), failure);
        let mut receipt = fixture();
        receipt.jobs[2].packaged = None;
        assert_eq!(assess(&receipt, &sha).unwrap(), failure);
    }

    #[test]
    fn browser_and_package_must_agree_on_the_native_artifact() {
        let sha = "a".repeat(40);
        for name in ["browser", "package"] {
            let mut receipt = fixture();
            receipt.jobs.reverse();
            let changed = receipt
                .jobs
                .iter_mut()
                .find(|job| job.name == name)
                .unwrap();
            let other = Some("d".repeat(64));
            changed.artifact = other.clone();
            changed.staged = other.clone();
            changed.packaged = other;
            assert_eq!(changed.problem(&sha), None);
            assert_eq!(
                assess(&receipt, &sha).unwrap(),
                ["browser - different native artifact from package"]
            );
        }
    }

    #[test]
    fn binds_the_release_to_both_copies_and_records_what_was_tested() {
        let sha = "a".repeat(40);
        let mut receipt = fixture();
        receipt.jobs[0].artifact = Some("d".repeat(40));
        receipt.jobs[2].artifact = None;
        receipt.jobs[3].packaged = Some("d".repeat(64));
        assert_eq!(
            assess(&receipt, &sha).unwrap(),
            [
                "web-tests - missing or inconsistent artifact",
                "browser - missing or inconsistent artifact",
                "package - missing or inconsistent artifact"
            ]
        );
        let mut receipt = fixture();
        receipt.jobs[3].staged = None;
        assert_eq!(
            assess(&receipt, &sha).unwrap(),
            ["package - missing or inconsistent artifact"]
        );
    }

    #[test]
    fn one_successful_summary_cannot_replace_the_partition_results() {
        let sha = "a".repeat(40);
        let mut receipt = fixture();
        receipt
            .jobs
            .retain(|job| !job.name.starts_with("behavior-"));
        assert_eq!(
            assess(&receipt, &sha).unwrap(),
            [
                "behavior-0/4 - missing job",
                "behavior-1/4 - missing job",
                "behavior-2/4 - missing job",
                "behavior-3/4 - missing job",
                "behavior-server - missing job",
            ]
        );
    }

    #[test]
    fn behavior_must_account_for_every_expected_case() {
        let sha = "a".repeat(40);
        let mut receipt = fixture();
        for job in &mut receipt.jobs {
            match job.name.as_str() {
                "behavior-0/4" => job.expected = None,
                "behavior-1/4" => job.unviable = None,
                "behavior-2/4" => job.executed += 1,
                "behavior-3/4" => job.executed -= 1,
                "behavior-server" => {
                    job.executed = u64::MAX;
                    job.unviable = Some(2);
                    job.expected = Some(1);
                }
                _ => {}
            }
        }
        let failures = assess(&receipt, &sha).unwrap();
        assert_eq!(failures.len(), 5);
        for (error, part) in failures.iter().zip(["0/4", "1/4", "2/4", "3/4", "server"]) {
            assert_eq!(error, &format!("behavior-{part} - incomplete case totals"));
        }
    }

    #[test]
    fn unviable_cases_cannot_replace_execution_or_describe_other_jobs() {
        let mut receipt = fixture();
        receipt.jobs[0].expected = Some(1);
        receipt.jobs[1].unviable = Some(0);
        let server = receipt
            .jobs
            .iter_mut()
            .find(|job| job.name == "behavior-server")
            .unwrap();
        server.executed = 0;
        server.unviable = server.expected;
        assert_eq!(
            assess(&receipt, &"a".repeat(40)).unwrap(),
            [
                "web-tests - unexpected case totals",
                "ui-analysis - unexpected case totals",
                "behavior-server - no execution evidence",
            ]
        );
    }
}
