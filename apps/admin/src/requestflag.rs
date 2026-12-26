use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Flag {
    pub kinds: String,
    pub phrases: Vec<(usize, usize)>,
    pub separator: &'static str,
    pub contact_prefix: &'static str,
    pub type_prefix: &'static str,
    pub prefill_index: usize,
}

pub fn plan(labels: &[String], groups: Vec<Vec<usize>>) -> Option<Flag> {
    let (prefill_index, _) = labels.iter().enumerate().next()?;
    let separator = ", ";
    let phrases = groups
        .into_iter()
        .enumerate()
        .flat_map(|(group, positions)| positions.into_iter().map(move |index| (group, index)))
        .collect();
    Some(Flag {
        kinds: labels.join(separator),
        phrases,
        separator,
        contact_prefix: "/privacy/requests?fromContact=",
        type_prefix: "&type=",
        prefill_index,
    })
}
