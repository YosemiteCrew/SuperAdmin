use std::{
    env, fs,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const RELEASE: &str = env!("CARGO_BIN_EXE_release-tag");
const DRIFT: &str = env!("CARGO_BIN_EXE_branch-drift");

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

impl Repo {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = env::temp_dir().join(format!(
            "release-history-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let repo = Self(root);
        repo.git(&["init", "--quiet", "--template=", "--initial-branch=main"]);
        repo.commit("start");
        repo
    }

    fn branches() -> Self {
        let repo = Self::new();
        repo.git(&["branch", "dev"]);
        repo
    }

    fn command(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(&self.0)
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap())
            .env("HOME", &self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid");
        cmd
    }

    fn git(&self, args: &[&str]) {
        let out = self.command("git").args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }

    fn commit(&self, subject: &str) {
        fs::write(self.0.join("file.txt"), format!("{subject}\n")).unwrap();
        self.git(&["add", "file.txt"]);
        self.git(&["commit", "--quiet", "-m", subject]);
    }

    fn release(&self, date: &str) -> Output {
        self.command(RELEASE)
            .env("RELEASE_DATE", date)
            .output()
            .unwrap()
    }

    fn drift(&self, code: i32) -> String {
        let out = self.command(DRIFT).args(["main", "dev"]).output().unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn feature(&self) {
        self.git(&["checkout", "--quiet", "dev"]);
        self.commit("feat: ready to release");
    }
}

#[test]
fn first_release_uses_date() {
    let out = Repo::new().release("2026.12.25");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"v2026.12.25\n");
}

#[test]
fn same_day_releases_advance_past_existing_numbers() {
    let repo = Repo::new();
    for (tag, next) in [("v2026.12.25", 2), ("v2026.12.25.2", 3)] {
        repo.git(&["tag", tag]);
        repo.commit(&format!("fix {next}"));
        let out = repo.release("2026.12.25");
        assert!(out.status.success());
        assert_eq!(out.stdout, format!("v2026.12.25.{next}\n").as_bytes());
    }
}

#[test]
fn released_head_is_refused_even_on_another_day() {
    let repo = Repo::new();
    repo.git(&["tag", "v2026.12.24"]);
    let out = repo.release("2026.12.25");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("already released as v2026.12.24")
    );
}

#[test]
fn ignores_unrelated_tags() {
    let repo = Repo::new();
    repo.git(&["tag", "checkpoint"]);
    let out = repo.release("2026.12.25");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"v2026.12.25\n");
}

#[test]
fn omitted_date_uses_utc() {
    let repo = Repo::new();
    let today = || {
        let out = repo
            .command("date")
            .args(["-u", "+v%Y.%m.%d"])
            .output()
            .unwrap();
        assert!(out.status.success());
        out.stdout
    };
    // Midnight can fall between either clock read and the command.
    for zone in ["UTC-14", "UTC+12"] {
        let before = today();
        let out = repo.command(RELEASE).env("TZ", zone).output().unwrap();
        let after = today();
        assert!(out.status.success());
        assert!(out.stdout == before || out.stdout == after, "{out:?}");
    }
}

#[test]
fn rejects_other_date_formats() {
    let out = Repo::new().release("25-12-2026");
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}

#[test]
fn dev_ahead_contains_main() {
    let repo = Repo::branches();
    repo.feature();
    assert!(
        repo.drift(0)
            .contains("dev has every change that is on main")
    );
}

#[test]
fn lists_each_missing_commit() {
    let repo = Repo::branches();
    repo.commit("fix: straight to main");
    repo.commit("fix: another one");
    let report = repo.drift(1);
    assert!(report.contains("main has 2 commit(s) that dev lacks"));
    assert!(report.contains("fix: straight to main"));
    assert!(report.contains("fix: another one"));
}

#[test]
fn clean_promotion_is_ignored() {
    let repo = Repo::branches();
    repo.feature();
    repo.git(&["checkout", "--quiet", "main"]);
    repo.git(&["merge", "--no-ff", "-m", "promote dev", "dev"]);
    repo.drift(0);
}

#[test]
fn edits_during_promotion_are_reported() {
    let repo = Repo::branches();
    repo.feature();
    repo.git(&["checkout", "--quiet", "main"]);
    repo.git(&["merge", "--no-ff", "--no-commit", "dev"]);
    fs::write(repo.0.join("file.txt"), "edited while merging\n").unwrap();
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "chore: promote dev to main"]);
    let report = repo.drift(1);
    assert!(report.contains("main has 1 commit(s) that dev lacks"));
    assert!(report.contains("chore: promote dev to main"));
}

#[test]
fn merging_main_back_resolves_drift() {
    let repo = Repo::branches();
    repo.commit("fix: straight to main");
    repo.drift(1);
    repo.git(&["checkout", "--quiet", "dev"]);
    repo.git(&["merge", "--no-ff", "-m", "merge main into dev", "main"]);
    repo.drift(0);
}

#[test]
fn usage_and_unknown_refs_exit_two() {
    let repo = Repo::branches();
    let usage = repo.command(DRIFT).arg("main").output().unwrap();
    assert_eq!(usage.status.code(), Some(2));
    let unknown = repo
        .command(DRIFT)
        .args(["main", "no-such-branch"])
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    assert!(
        String::from_utf8(unknown.stderr)
            .unwrap()
            .contains("unknown ref: no-such-branch")
    );
}
