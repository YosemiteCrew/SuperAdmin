use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, env, fs, io};

#[derive(Deserialize, Serialize, PartialEq)]
struct Day {
    count: u64,
    uniques: u64,
}

type History = BTreeMap<String, Day>;

fn history(path: &str) -> io::Result<History> {
    match fs::read(path) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(History::new()),
        Err(error) => Err(error),
    }
}

fn date(item: &Value) -> Option<&str> {
    let day = item.get("timestamp")?.as_str()?.get(..10)?;
    day.bytes()
        .enumerate()
        .all(|(index, ch)| match index {
            4 | 7 => ch == b'-',
            _ => ch.is_ascii_digit(),
        })
        .then_some(day)
}

fn fold(history: &mut History, variable: &str) -> usize {
    let snapshot: Value = env::var(variable)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    let mut changed = 0;
    for item in snapshot["days"].as_array().into_iter().flatten() {
        let Some(key) = date(item) else { continue };
        let Ok(day) = Day::deserialize(item) else {
            continue;
        };
        if history.get(key) != Some(&day) {
            history.insert(key.to_owned(), day);
            changed += 1;
        }
    }
    changed
}

fn abbreviated(value: u128) -> String {
    if value < 1000 {
        return value.to_string();
    }
    let thousands = value as f64 / 1000.0;
    if (10_000..1_000_000).contains(&value) {
        return format!("{}k", thousands.round());
    }
    let (number, unit) = if value < 10_000 {
        (thousands, 'k')
    } else {
        (value as f64 / 1_000_000.0, 'M')
    };
    // Match the existing badges at exact decimal halfway points.
    let rounded = if number.fract() == 0.25 {
        number.next_up()
    } else {
        number
    };
    format!("{rounded:.1}{unit}")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Badge<'a> {
    schema_version: u8,
    label: &'a str,
    message: String,
    color: &'a str,
}

fn write_json(path: &str, value: &impl Serialize) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    fs::write(path, text)
}

fn badge(label: &str, value: u128, color: &str) -> io::Result<()> {
    write_json(
        &format!("traffic-data/badges/{label}.json"),
        &Badge {
            schema_version: 1,
            label,
            message: abbreviated(value),
            color,
        },
    )
}

fn summary(label: &str, history: &History, changed: usize) -> io::Result<String> {
    let count: u128 = history.values().map(|d| u128::from(d.count)).sum();
    let uniques: u128 = history.values().map(|d| u128::from(d.uniques)).sum();
    let days = history.len();
    let mut dates = history.keys().map(String::as_str);
    let first = dates.clone().next().unwrap_or("-");
    let last = dates.next_back().unwrap_or("-");
    if label == "Clones" {
        badge("clones", count, "C4552D")?;
        badge("cloners", uniques, "8C5E3C")?;
    } else {
        badge("views", count, "6B7A4F")?;
        badge("visitors", uniques, "A9714B")?;
    }
    let name = label.to_lowercase() + ":";
    println!("{name:<7} {count} total over {days} day(s), {changed} updated");
    Ok(format!(
        "| {label} | {count} | {uniques} | {first} | {last} | {days} |"
    ))
}

fn main() -> io::Result<()> {
    let clones_path = "traffic-data/history/clones.json";
    let views_path = "traffic-data/history/views.json";
    let mut clones = history(clones_path)?;
    let mut views = history(views_path)?;
    let clone_updates = fold(&mut clones, "CLONES_JSON");
    let view_updates = fold(&mut views, "VIEWS_JSON");
    write_json(clones_path, &clones)?;
    write_json(views_path, &views)?;
    let clone_row = summary("Clones", &clones, clone_updates)?;
    let view_row = summary("Views", &views, view_updates)?;
    fs::write(
        "traffic-data/README.md",
        format!(
            include_str!("traffic.md.in"),
            clones = clone_row,
            views = view_row
        ),
    )
}
