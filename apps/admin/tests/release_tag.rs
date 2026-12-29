#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::{self, Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const DATE: &str = "2026.12.25";

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.0) {
            assert!(std::thread::panicking(), "fixture cleanup failed: {err}");
        }
    }
}

impl Repo {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("release-tag-{}-{nanos}", process::id()));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let repo = Self(path);
        repo.git(&["init", "--quiet", "--template=", "--initial-branch=main"]);
        repo.commit("start");
        repo
    }

    fn command(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(&self.0)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.test")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.test");
        cmd
    }

    fn git(&self, args: &[&str]) {
        let result = self.command("git").args(args).output().unwrap();
        assert!(result.status.success(), "git {args:?}: {result:?}");
    }

    fn commit(&self, subject: &str) {
        fs::write(self.0.join("file.txt"), subject).unwrap();
        self.git(&["add", "file.txt"]);
        self.git(&["commit", "--quiet", "-m", subject]);
    }

    fn next(&self, date: Option<&str>, status: i32) -> Output {
        let mut cmd = self.command(env!("CARGO_BIN_EXE_release-tag"));
        if let Some(value) = date {
            cmd.env("RELEASE_DATE", value);
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(status), "{out:?}");
        if status != 0 {
            assert!(out.stdout.is_empty(), "{out:?}");
        }
        out
    }

    fn utc_tag(&self) -> Vec<u8> {
        let out = self
            .command("date")
            .args(["-u", "+v%Y.%m.%d"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout.len(), 12);
        out.stdout
    }
}

#[test]
fn first_release() {
    assert_eq!(Repo::new().next(Some(DATE), 0).stdout, b"v2026.12.25\n");
}

#[test]
fn same_day_numbering() {
    let repo = Repo::new();
    repo.git(&["tag", "v2026.12.25"]);
    repo.commit("one");
    assert_eq!(repo.next(Some(DATE), 0).stdout, b"v2026.12.25.2\n");
    repo.git(&["tag", "v2026.12.25.2"]);
    repo.commit("two");
    assert_eq!(repo.next(Some(DATE), 0).stdout, b"v2026.12.25.3\n");
}

#[test]
fn already_released() {
    let repo = Repo::new();
    repo.git(&["tag", "v2026.12.24"]);
    let out = repo.next(Some(DATE), 1);
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("already released as v2026.12.24")
    );
}

#[test]
fn ignores_checkpoint() {
    let repo = Repo::new();
    repo.git(&["tag", "checkpoint"]);
    assert_eq!(repo.next(Some(DATE), 0).stdout, b"v2026.12.25\n");
}

#[test]
fn defaults_to_utc() {
    let repo = Repo::new();
    let before = repo.utc_tag();
    let actual = repo.next(None, 0).stdout;
    let after = repo.utc_tag();
    assert!(actual == before || actual == after, "{actual:?}");
}

#[test]
fn rejects_other_formats() {
    let out = Repo::new().next(Some("25-12-2026"), 2);
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("RELEASE_DATE")
    );
}
