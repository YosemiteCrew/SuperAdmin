use std::{
    env,
    process::{Command, ExitCode},
};

fn git(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!("git {} failed", args[0]));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end_matches('\n')
        .to_owned())
}

fn commit(name: &str) -> Result<String, String> {
    git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        "--end-of-options",
        &format!("{name}^{{commit}}"),
    ])
    .map_err(|_| format!("unknown ref: {name}"))
}

fn is_clean_merge(id: &str) -> Result<bool, String> {
    let parents = git(&["rev-list", "--parents", "-n", "1", id])?;
    if parents.split_whitespace().count() != 3 {
        return Ok(false);
    }
    let tree = git(&["rev-parse", &format!("{id}^{{tree}}")])?;
    let merged = git(&[
        "merge-tree",
        "--write-tree",
        &format!("{id}^1"),
        &format!("{id}^2"),
    ]);
    Ok(merged.is_ok_and(|clean| clean == tree))
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [ahead, base] = args.as_slice() else {
        return Err("usage: branch-drift <ahead-ref> <base-ref>".into());
    };
    let head = commit(ahead)?;
    let range = format!("{}..{head}", commit(base)?);
    let ordinary = git(&["log", "--no-merges", "--format=%h %s", &range, "--"])?;
    let mut missing: Vec<_> = ordinary.lines().map(str::to_owned).collect();
    for merge in git(&["rev-list", "--merges", &range, "--"])?.lines() {
        if !is_clean_merge(merge)? {
            missing.push(git(&["log", "-1", "--format=%h %s", merge])?);
        }
    }

    if missing.is_empty() {
        println!("{base} has every change that is on {ahead}.");
        return Ok(ExitCode::SUCCESS);
    }
    println!("{ahead} has {} commit(s) that {base} lacks:", missing.len());
    println!("{}", missing.join("\n"));
    println!("Merge {ahead} into {base} to bring them back together.");
    Ok(ExitCode::FAILURE)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|reason| {
        eprintln!("{reason}");
        ExitCode::from(2)
    })
}
