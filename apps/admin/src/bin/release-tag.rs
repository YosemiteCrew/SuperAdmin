use std::{
    collections::HashSet,
    env,
    process::{Command, ExitCode},
};

fn output(program: &str, args: &[&str]) -> Result<String, String> {
    let result = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(format!("{program} failed to read release information"));
    }
    Ok(String::from_utf8_lossy(&result.stdout)
        .trim_end()
        .to_owned())
}

fn run() -> Result<ExitCode, String> {
    let date = match env::var("RELEASE_DATE") {
        Ok(value) if !value.is_empty() => value,
        _ => output("date", &["-u", "+%Y.%m.%d"])?,
    };
    if date.len() != 10
        || !date.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'.',
            _ => b.is_ascii_digit(),
        })
    {
        eprintln!("RELEASE_DATE must look like 2026.12.25");
        return Ok(ExitCode::from(2));
    }
    let existing = output("git", &["tag", "--points-at", "HEAD", "--list", "v[0-9]*"])?;
    if let Some(tag) = existing.lines().next() {
        return Err(format!("this commit is already released as {tag}"));
    }
    let base = format!("v{date}");
    let tags = output("git", &["tag", "--list", &format!("{base}*")])?;
    let used: HashSet<_> = tags.lines().collect();
    let mut tag = base.clone();
    let mut number = 1;
    while used.contains(tag.as_str()) {
        number += 1;
        tag = format!("{base}.{number}");
    }
    println!("{tag}");
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|reason| {
        eprintln!("{reason}");
        ExitCode::FAILURE
    })
}
