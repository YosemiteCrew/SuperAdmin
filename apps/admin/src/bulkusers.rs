use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Disable,
    Enable,
    Delete,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    CheckDisable,
    CheckDelete,
    ReadMetadata,
    Disable,
    Enable,
    Lookup,
    Delete,
    #[serde(rename = "user.disable")]
    AuditDisable,
    #[serde(rename = "user.enable")]
    AuditEnable,
    #[serde(rename = "user.delete")]
    AuditDelete,
    Revoke,
    Done,
    Skipped,
}

// Check the submitted size before inspecting or deduplicating any element.
pub fn selection<T, E>(
    length: u32,
    limit: u32,
    mut read: impl FnMut(u32) -> Result<Option<(Vec<u16>, T)>, E>,
) -> Result<Vec<T>, E> {
    let mut targets = Vec::new();
    if length > limit {
        return Ok(targets);
    }
    let mut seen = HashSet::new();
    for index in 0..length {
        if let Some((key, value)) = read(index)?
            && !key.is_empty()
            && seen.insert(key)
        {
            targets.push(value);
        }
    }
    Ok(targets)
}

pub fn first(action: Action, is_actor: bool) -> Step {
    match action {
        Action::Enable => Step::ReadMetadata,
        Action::Disable | Action::Delete if is_actor => Step::Skipped,
        Action::Disable => Step::CheckDisable,
        Action::Delete => Step::CheckDelete,
    }
}

#[derive(PartialEq, Debug)]
pub enum Observation {
    Yes,
    No,
    Number,
    Other,
}

impl Step {
    pub fn after(self, observation: Observation) -> Self {
        use Observation::{No, Number, Yes};
        match self {
            Self::CheckDisable if observation == No => Self::Disable,
            Self::CheckDelete if observation == No => Self::Lookup,
            Self::ReadMetadata if observation == Number => Self::Enable,
            Self::CheckDisable | Self::CheckDelete | Self::ReadMetadata => Self::Skipped,
            // Only a confirmed absence stops deletion. Label lookup can fail.
            Self::Lookup if observation == No => Self::Skipped,
            Self::Lookup => Self::Delete,
            Self::Delete => Self::AuditDelete,
            Self::Enable => Self::AuditEnable,
            Self::Disable if observation == Yes => Self::AuditDisable,
            // Retrying a durable disable still needs to revoke outstanding sessions.
            Self::Disable | Self::AuditDisable => Self::Revoke,
            Self::AuditEnable | Self::AuditDelete | Self::Revoke => Self::Done,
            Self::Done | Self::Skipped => self,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Done,
    Skipped,
    Failed,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Counts {
    pub done: usize,
    pub skipped: usize,
    pub failed: usize,
}

pub fn count(outcomes: Vec<Outcome>) -> Counts {
    let mut counts = Counts::default();
    for outcome in outcomes {
        match outcome {
            Outcome::Done => counts.done += 1,
            Outcome::Skipped => counts.skipped += 1,
            Outcome::Failed => counts.failed += 1,
        }
    }
    counts
}
