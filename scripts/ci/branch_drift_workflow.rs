const WORKFLOW: &str = include_str!("../../.github/workflows/branch-drift.yml");

fn reruns_on_edit(text: &str) -> bool {
    let mut lines = text.lines();
    if !lines.any(|line| line.trim_start() == "pull_request:") {
        return false;
    }
    let Some(line) = lines.find(|line| !line.trim().is_empty()) else {
        return false;
    };
    line.starts_with(char::is_whitespace)
        && line
            .trim_start()
            .strip_prefix("types: [")
            .and_then(|list| list.split_once(']'))
            .is_some_and(|(types, _)| types.split(',').any(|kind| kind.trim() == "edited"))
}

#[test]
fn pull_request_edits_rerun_comparison() {
    assert!(reruns_on_edit(WORKFLOW));
    assert!(!reruns_on_edit(&WORKFLOW.replace("edited", "unedited")));
}

fn compares_main(text: &str) -> bool {
    let header = "\n  contained:\n    name: dev contains main\n    if: ";
    let condition = text
        .split_once(header)
        .and_then(|(_, rest)| rest.split_once('\n'));
    matches!(
        condition,
        Some((
            "github.event_name != 'pull_request' || github.base_ref == 'main'",
            _
        ))
    )
}

#[test]
fn every_pull_request_to_main_is_compared() {
    assert!(compares_main(WORKFLOW));
    assert!(!compares_main(&WORKFLOW.replace(
        "github.base_ref == 'main'",
        "github.base_ref == 'dev'"
    )));
}
