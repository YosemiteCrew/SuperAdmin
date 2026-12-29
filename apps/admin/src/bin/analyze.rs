use std::{
    env,
    path::Path,
    process::{Command, ExitCode, Stdio},
};

const MISSING: &str = "
  SONAR_TOKEN env var is not set.

  Generate a token at https://sonarcloud.io/account/security
  then export it before running:

      export SONAR_TOKEN=<your-token>
      pnpm sonar       # or pnpm sonar:full to include coverage
";

const NO_BRANCH: &str = "
  PR mode needs a source branch but none could be determined.
  Set SONAR_PR_BRANCH=<branch> and re-run.

";

fn current_branch(root: &Path) -> String {
    let result = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(root)
        .env_remove("SONAR_TOKEN")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match result {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
            .to_owned(),
        _ => String::new(),
    }
}

#[derive(Debug, PartialEq)]
struct PullRequest {
    key: String,
    branch: String,
    base: String,
}

fn target(
    key: String,
    branch: String,
    base: String,
    lookup: impl FnOnce() -> String,
) -> Result<Option<PullRequest>, &'static str> {
    if key.is_empty() {
        return Ok(None);
    }
    let branch = if branch.is_empty() { lookup() } else { branch };
    if branch.is_empty() {
        return Err(NO_BRANCH);
    }
    let base = if base.is_empty() { "main".into() } else { base };
    Ok(Some(PullRequest { key, branch, base }))
}

fn scanner(root: &Path, pr: Option<&PullRequest>) -> Command {
    let repo = root.parent().and_then(Path::parent).expect("apps/admin");
    let mut cmd = Command::new("node");
    cmd.current_dir(root)
        .arg(repo.join("node_modules/sonarqube-scanner/bin/sonar-scanner.js"))
        .args(["-D", "sonar.host.url=https://sonarcloud.io"]);
    let mut project = std::ffi::OsString::from("sonar.projectBaseDir=");
    project.push(root);
    cmd.arg("-D").arg(project);
    if let Some(pr) = pr {
        for (property, value) in [("key", &pr.key), ("branch", &pr.branch), ("base", &pr.base)] {
            cmd.arg("-D")
                .arg(format!("sonar.pullrequest.{property}={value}"));
        }
    }
    cmd
}

fn scan() -> Result<ExitCode, &'static str> {
    if env::var_os("SONAR_TOKEN").is_none_or(|v| v.is_empty()) {
        return Err(MISSING);
    }
    let root = std::path::absolute(option_env!("CARGO_MANIFEST_DIR").unwrap_or("apps/admin"))
        .map_err(|_| "Cannot locate the admin project.\n")?;
    if !root.join("coverage/lcov.info").exists() {
        println!(
            "  Warning: coverage/lcov.info not found. Run `pnpm sonar:full` to include test coverage in this scan.\n"
        );
    }
    let read = |name| {
        env::var_os(name)
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let pr = target(
        read("SONAR_PR_KEY"),
        read("SONAR_PR_BRANCH"),
        read("SONAR_PR_BASE"),
        || current_branch(&root),
    )?;
    if let Some(PullRequest { key, branch, base }) = &pr {
        println!("  Analyzing as pull request #{key} ({branch} → {base}).\n");
    } else {
        println!("  Analyzing as the main branch (set SONAR_PR_KEY for PR mode).\n");
    }
    let status = scanner(&root, pr.as_ref())
        .status()
        .map_err(|_| "Could not launch the scanner.\n")?;
    exit_code(status.code())
}

fn exit_code(code: Option<i32>) -> Result<ExitCode, &'static str> {
    match code {
        Some(0) => Ok(ExitCode::SUCCESS),
        Some(n @ 1..=255) => Ok(ExitCode::from(n as u8)),
        _ => Err("Scanner terminated abnormally.\n"),
    }
}

fn main() -> ExitCode {
    scan().unwrap_or_else(|message| {
        eprint!("{message}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_ignores_overrides() {
        let plan = target(String::new(), "topic".into(), "other".into(), || panic!());
        assert_eq!(plan, Ok(None));
    }

    #[test]
    fn explicit_values_are_literal() {
        let plan = target("  ".into(), " a=b ".into(), "x=y".into(), || panic!());
        assert_eq!(
            plan,
            Ok(Some(PullRequest {
                key: "  ".into(),
                branch: " a=b ".into(),
                base: "x=y".into()
            }))
        );
    }

    #[test]
    fn fallback_branch_and_base() {
        let plan = target("3".into(), String::new(), String::new(), || "topic".into());
        assert_eq!(
            plan,
            Ok(Some(PullRequest {
                key: "3".into(),
                branch: "topic".into(),
                base: "main".into()
            }))
        );
    }

    #[test]
    fn unresolved_branch_fails() {
        assert_eq!(
            target("8".into(), String::new(), "base".into(), String::new),
            Err(NO_BRANCH)
        );
    }

    #[test]
    fn scanner_arguments() {
        let root = Path::new("/fixture dir/apps/admin");
        let pr = PullRequest {
            key: "4".into(),
            branch: "a=b ; x".into(),
            base: "trunk".into(),
        };
        let args = [
            "/fixture dir/node_modules/sonarqube-scanner/bin/sonar-scanner.js",
            "-D",
            "sonar.host.url=https://sonarcloud.io",
            "-D",
            "sonar.projectBaseDir=/fixture dir/apps/admin",
            "-D",
            "sonar.pullrequest.key=4",
            "-D",
            "sonar.pullrequest.branch=a=b ; x",
            "-D",
            "sonar.pullrequest.base=trunk",
        ];
        for (plan, len) in [(None, 5), (Some(&pr), 11)] {
            let cmd = scanner(root, plan);
            assert_eq!(cmd.get_program(), "node");
            assert_eq!(cmd.get_current_dir(), Some(root));
            assert!(cmd.get_args().eq(args[..len].iter().copied()));
        }
    }

    #[test]
    fn scanner_failures_propagate() {
        for code in [0, 1, 17, 255] {
            assert_eq!(exit_code(Some(code)), Ok(ExitCode::from(code as u8)));
        }
        assert!(exit_code(None).is_err());
        assert!(exit_code(Some(256)).is_err());
    }
}
