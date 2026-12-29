use crate::session::{AccessStep, Evidence, Gate, RoleEvidence, RoleStep, SessionStep};
use neon::types::extract::Json;

#[neon::export]
fn panel_session(evidence: Json<Evidence>) -> Json<SessionStep> {
    Json(evidence.0.decide())
}

#[neon::export]
fn panel_role(evidence: Json<RoleEvidence>) -> Json<RoleStep> {
    Json(evidence.0.decide())
}

#[neon::export]
fn panel_access(gate: Json<Gate>) -> Json<AccessStep> {
    Json(gate.0.decide())
}
