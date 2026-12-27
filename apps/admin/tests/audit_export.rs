use superadmin::{
    auditdownload::{self, Cell},
    csv,
    history::{self, Projection},
};

const LABELS: [(Option<&str>, &str); 8] = [
    (Some("plain"), "plain"),
    (Some("north, west"), "\"north, west\""),
    (Some("A \"quoted\" label"), "\"A \"\"quoted\"\" label\""),
    (Some("line\nbreak"), "\"line\nbreak\""),
    (Some("東京 😀"), "東京 😀"),
    (Some("+preview"), "'+preview"),
    (Some("\tsample"), "'\tsample"),
    (None, ""),
];

type Fields<'a> = Vec<(&'static str, Option<&'a str>)>;

fn field<'a>(fields: &Fields<'a>, key: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(name, _)| *name == key)
        .and_then(|(_, value)| *value)
}

fn download_row(i: usize) -> [String; 6] {
    let id = format!("match-{i:06}");
    let target = format!("member-{id}");
    let millis = (1_705_276_800_000_u64 + i as u64 * 1000).to_string();
    let mut source: Fields = vec![
        ("id", Some(&id)),
        ("action", Some("user.disable")),
        ("actorId", Some("agent-001")),
        ("actorEmail", Some("history-fixture@example.invalid")),
        ("targetType", Some("user")),
        ("targetId", Some(&target)),
        ("targetLabel", LABELS[i % 8].0),
        ("at", Some("date")),
        ("prevHash", Some("previous-only")),
        ("hash", Some("current-only")),
    ];
    for mode in [Projection::Stored, Projection::Public] {
        source = history::project(
            &mut source,
            mode,
            |fields, key| Ok::<_, ()>(field(fields, key)),
            |_, label| Ok(label.is_some()),
            |_, date| {
                assert!(mode == Projection::Stored && date == Some("date"));
                Ok(Some(millis.as_str()))
            },
        )
        .unwrap();
    }
    assert!(
        source
            .iter()
            .all(|(key, _)| !matches!(*key, "prevHash" | "hash"))
    );
    auditdownload::row(
        &mut source,
        |fields, cell| {
            Ok::<_, ()>(match cell {
                Cell::Timestamp => {
                    let ms = field(fields, "at").unwrap().parse::<u64>().unwrap();
                    let seconds = ms / 1000;
                    Some(format!(
                        "2024-01-15T{:02}:{:02}:{:02}.{:03}Z",
                        seconds / 3600 % 24,
                        seconds / 60 % 60,
                        seconds % 60,
                        ms % 1000
                    ))
                }
                Cell::ActionLabel => (field(fields, "action") == Some("user.disable"))
                    .then(|| "Disabled account".to_owned()),
                Cell::Field(key) => field(fields, key).map(str::to_owned),
            })
        },
        |_, value| value.is_none(),
        Some(String::new()),
    )
    .unwrap()
    .map(Option::unwrap)
}

#[test]
fn history_download_preserves_newest_first_rows_and_labels() {
    for count in [500, 5000] {
        let rows: Vec<_> = (0..count).rev().map(download_row).collect();
        let actual = csv::audit(rows.iter().map(|row| row.each_ref().map(String::as_str)));
        let mut expected = String::from("Timestamp,Action,Actor,Target type,Target,Target ID");
        for i in (0..count).rev() {
            expected.push_str(&format!(
                "\n2024-01-15T{:02}:{:02}:{:02}.000Z,Disabled account,history-fixture@example.invalid,user,{},member-match-{i:06}",
                i / 3600, i / 60 % 60, i % 60, LABELS[i % 8].1
            ));
        }
        assert!(actual == expected, "incorrect CSV for {count} rows");
    }
}
