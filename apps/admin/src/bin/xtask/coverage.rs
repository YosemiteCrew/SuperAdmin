use serde::Deserialize;
use std::{collections::BTreeMap, env, fs, io::Read, path::Path};

#[derive(Deserialize)]
struct Report {
    data: Vec<Profile>,
}

#[derive(Deserialize)]
struct Profile {
    files: Vec<Source>,
}

#[derive(Deserialize)]
struct Source {
    filename: String,
    summary: Summary,
}

#[derive(Deserialize)]
struct Summary {
    lines: Counts,
    functions: Counts,
    regions: Counts,
}

#[derive(Deserialize)]
struct Counts {
    count: u64,
    covered: u64,
    percent: f64,
}

impl Counts {
    fn passes(&self) -> bool {
        self.count > 0
            && self.covered <= self.count
            && u128::from(self.covered) * 100 >= u128::from(self.count) * 95
            && (95.0..=100.0).contains(&self.percent)
    }
}

fn label(file: &str, root: &Path) -> String {
    match Path::new(file).strip_prefix(root) {
        Ok(relative) if relative.starts_with("src") => format!("{relative:?}"),
        _ => "outside source directory".to_owned(),
    }
}

fn gaps(file: &str, summary: &Summary) -> usize {
    let mut failures = 0;
    for (name, counts) in [
        ("lines", &summary.lines),
        ("functions", &summary.functions),
        ("regions", &summary.regions),
    ] {
        if !counts.passes() {
            failures += 1;
            eprintln!(
                "{file} {name} {}/{} ({}%)",
                counts.covered, counts.count, counts.percent
            );
        }
    }
    failures
}

pub(super) fn verify(input: impl Read, inventory: &str) -> Result<(), &'static str> {
    let root = env::current_dir().map_err(|_| "Cannot locate source directory")?;
    let sources = fs::read_to_string(inventory).map_err(|_| "Cannot read source inventory")?;
    let mut expected = BTreeMap::new();
    for file in sources.split_terminator('\0') {
        if file.is_empty() || expected.insert(file, Vec::new()).is_some() {
            return Err("Invalid source inventory");
        }
    }
    if expected.is_empty() {
        return Err("Empty source inventory");
    }
    let report: Report = serde_json::from_reader(input).map_err(|_| "Invalid coverage report")?;
    let mut measured = 0;
    let mut failures = 0;
    for file in report.data.into_iter().flat_map(|profile| profile.files) {
        measured += 1;
        if let Some(matches) = expected.get_mut(file.filename.as_str()) {
            matches.push(file.summary);
        } else {
            eprintln!("Unexpected source {}", label(&file.filename, &root));
            failures += 1;
        }
    }
    println!(
        "Expected {} source files, measured {measured}",
        expected.len()
    );
    for (source, matches) in expected {
        let path = label(source, &root);
        if let [summary] = matches.as_slice() {
            failures += gaps(&path, summary);
        } else {
            eprintln!("{path} expected 1 result, found {}", matches.len());
            failures += 1;
        }
    }
    if failures > 0 {
        return Err("Incomplete service coverage");
    }
    Ok(())
}
