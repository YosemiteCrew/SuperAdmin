use superadmin::invitepages::{Status, presentation, status};

#[test]
fn pending_links_show_both_actions() {
    let view = presentation(Status::Pending);
    assert_eq!(view.label, "Pending");
    assert!(view.can_revoke);
    assert_eq!(view.closed_message, None);
}

#[test]
fn closed_links_replace_actions_with_the_matching_explanation() {
    for (status, label, message) in [
        (
            Status::Expired,
            "Expired",
            "This invite link has expired. Ask a super-admin to generate a new one.",
        ),
        (
            Status::Revoked,
            "Revoked",
            "This invite link has been revoked.",
        ),
        (
            Status::Used,
            "Used",
            "This invite has already been accepted.",
        ),
    ] {
        let view = presentation(status);
        assert_eq!(view.label, label);
        assert!(!view.can_revoke);
        assert_eq!(view.closed_message, Some(message));
    }
}

#[test]
fn revoked_links_stop_before_use_or_expiry_checks() {
    let mut reads = Vec::new();
    let result = status(
        &mut reads,
        |reads, field| {
            reads.push(field);
            Ok(true)
        },
        |_| Err("unexpected clock read"),
    );
    assert_eq!(result, Ok(Status::Revoked));
    assert_eq!(reads, ["revokedAt"]);
}

#[test]
fn used_links_stop_before_the_clock() {
    let mut reads = Vec::new();
    let result = status(
        &mut reads,
        |reads, field| {
            reads.push(field);
            Ok(field == "usedAt")
        },
        |_| Err("unexpected clock read"),
    );
    assert_eq!(result, Ok(Status::Used));
    assert_eq!(reads, ["revokedAt", "usedAt"]);
}

#[test]
fn unclaimed_links_stay_pending_through_the_deadline() {
    for (expires_at, expected) in [
        (99.0, Status::Expired),
        (100.0, Status::Pending),
        (101.0, Status::Pending),
        (f64::NAN, Status::Pending),
    ] {
        let result = status(
            &mut (),
            |_, _| Ok::<_, ()>(false),
            |_| Ok((100.0, expires_at)),
        );
        assert_eq!(result, Ok(expected));
    }
}

#[test]
fn a_failed_read_stops_the_decision_at_the_first_error() {
    for failure in ["revokedAt", "usedAt", "time"] {
        let result = status(
            &mut (),
            |_, name| {
                if name == failure {
                    Err(name)
                } else {
                    Ok(false)
                }
            },
            |_| Err("time"),
        );
        assert_eq!(result, Err(failure));
    }
}

fn render(
    tag: &str,
    props: serde_json::Value,
    children: Vec<serde_json::Value>,
) -> Result<serde_json::Value, ()> {
    Ok(serde_json::json!([tag, props, children]))
}

#[test]
fn the_register_keeps_the_form_and_five_aligned_columns() {
    let form = serde_json::json!("form");
    let rows = serde_json::json!(["first", "second"]);
    let page = superadmin::invitepages::register(form.clone(), Some(rows.clone()), render).unwrap();
    let children = &page[2];
    assert_eq!(children[0][2][0][1]["children"], "Invites");
    assert_eq!(children[1], form);
    let list = &children[2][2];
    assert_eq!(list[0][2][0][1]["children"], "All invites");
    assert_eq!(list[1][1]["className"], "overflow-x-auto");
    let table = &list[1][2][0];
    assert_eq!(table[0], "table");
    let columns = &table[2][0][2];
    let headings = &table[2][1][2][0][2];
    assert_eq!(columns.as_array().unwrap().len(), 5);
    assert_eq!(headings.as_array().unwrap().len(), 5);
    for (i, (width, title)) in [
        ("w-[1.7fr]", "Email"),
        ("w-[1.5fr]", "Created by"),
        ("w-[1.1fr]", "Expires"),
        ("w-[1fr]", "Status"),
        ("w-[1.4fr]", "Used by / Action"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(columns[i][0], "col");
        assert_eq!(columns[i][1]["className"], width);
        assert_eq!(headings[i][0], "th");
        assert_eq!(headings[i][1]["children"], title);
        assert_eq!(
            headings[i][1]["className"]
                .as_str()
                .unwrap()
                .ends_with(" text-right"),
            i == 4
        );
    }
    assert_eq!(table[2][2][2][0], rows);
    let empty = superadmin::invitepages::register(form.clone(), None, render).unwrap();
    assert_eq!(empty[2][1], form);
    let content = &empty[2][2][2];
    assert_eq!(content[1][0], "p");
    assert_eq!(content[1][1]["children"], "No invites yet.");
    assert_eq!(content[2], list[2]);
    assert!(
        list[2][1]["children"]
            .as_str()
            .unwrap()
            .starts_with("The 50 most-recent invites")
    );
}

#[test]
fn only_pending_rows_ask_for_a_revoke_form() {
    for (state, label, tint, action) in [
        (
            Status::Pending,
            "Pending",
            "bg-[var(--avatar-green-bg)]",
            "Revoke",
        ),
        (
            Status::Expired,
            "Expired",
            "bg-[var(--warn-bg)]",
            "Recipient",
        ),
        (
            Status::Revoked,
            "Revoked",
            "bg-[var(--danger-bg)]",
            "Recipient",
        ),
        (Status::Used, "Used", "bg-[var(--inset)]", "Recipient"),
    ] {
        let row = superadmin::invitepages::entry(state, render).unwrap();
        assert_eq!(row[0], "tr");
        let cells = row[2].as_array().unwrap();
        assert_eq!(cells.len(), 5);
        assert!(cells.iter().all(|cell| cell[0] == "td"));
        for (cell, tag) in cells
            .iter()
            .zip(["Email", "Creator", "Expiry", "span", action])
        {
            assert_eq!(cell[2][0][0], tag);
        }
        let badge = &cells[3][2][0][1];
        assert_eq!(badge["children"], label);
        assert!(
            badge["className"]
                .as_str()
                .unwrap()
                .split_ascii_whitespace()
                .any(|token| token == tint)
        );
        let inner = &cells[4][2][0][2];
        if state == Status::Pending {
            assert_eq!(inner[0][0], "button");
            assert_eq!(inner[0][1]["type"], "submit");
            assert_eq!(inner[0][1]["children"], "Revoke");
        } else {
            assert!(inner.as_array().unwrap().is_empty());
        }
    }
}

#[test]
fn an_interrupted_invite_render_stops_at_the_first_error() {
    for (state, expected) in [
        (Some(Status::Pending), 12),
        (Some(Status::Used), 11),
        (None, 24),
        (None, 9),
    ] {
        for stop in 1..=expected + 1 {
            let mut visits = 0;
            let draw = |_, _, _: Vec<()>| {
                visits += 1;
                if visits == stop { Err(stop) } else { Ok(()) }
            };
            let result = match state {
                Some(state) => superadmin::invitepages::entry(state, draw),
                None => superadmin::invitepages::register((), (expected == 24).then_some(()), draw),
            };
            assert_eq!(result, if stop <= expected { Err(stop) } else { Ok(()) });
            assert_eq!(visits, stop.min(expected));
        }
    }
}

#[test]
fn unavailable_links_never_ask_for_recipient_details_or_an_action() {
    for (state, title, explanation) in [
        (
            None,
            "Invite not found",
            "This link is invalid or has already been used.",
        ),
        (
            Some(Status::Used),
            "used",
            "This invite has already been accepted.",
        ),
        (
            Some(Status::Expired),
            "expired",
            "This invite link has expired. Ask a super-admin to generate a new one.",
        ),
        (
            Some(Status::Revoked),
            "revoked",
            "This invite link has been revoked.",
        ),
    ] {
        let mut calls = Vec::new();
        let card = superadmin::invitepages::letter(state, |tag, props, children| {
            calls.push(tag);
            render(tag, props, children)
        })
        .unwrap();
        assert_eq!(calls, ["p", "p", "div"]);
        assert_eq!(card[2][0][1]["children"], title);
        assert!(
            card[1]["className"]
                .as_str()
                .unwrap()
                .contains("text-center")
        );
        assert_eq!(
            card[2][0][1]["className"]
                .as_str()
                .unwrap()
                .ends_with(" capitalize"),
            state.is_some()
        );
        assert_eq!(card[2][1][1]["children"], explanation);
    }
}

#[test]
fn a_pending_link_places_its_action_after_the_expiry() {
    let letter = superadmin::invitepages::letter(Some(Status::Pending), render).unwrap();
    let content = &letter[2][0][2];
    assert_eq!(content[0][0], "h1");
    assert_eq!(content[0][1]["children"], "You're invited");
    let sentence = &content[1][2];
    assert_eq!(sentence[0][0], "Creator");
    assert_eq!(
        sentence[0][1]["className"],
        "font-semibold text-[color:var(--ink)]"
    );
    assert_eq!(sentence[1][1]["children"], " ");
    assert_eq!(sentence[2][1]["children"], "has invited");
    assert_eq!(sentence[3], sentence[1]);
    assert_eq!(sentence[4][0], "Email");
    assert_eq!(sentence[4][1], sentence[0][1]);
    assert_eq!(sentence[5][1]["children"], " to become a Super Admin.");
    let expiry = &content[2][2];
    assert_eq!(expiry[0][1]["children"], "This link expires ");
    assert_eq!(expiry[1][0], "Expiry");
    assert_eq!(expiry[2][1]["children"], ".");
    assert_eq!(content[3][0], "Accept");
    assert_eq!(
        letter[2][1][1]["children"],
        "Sign in with the invited email address. Accepting grants super-admin privileges to that account."
    );
}

#[test]
fn a_failed_invitation_stops_requesting_content() {
    for (state, expected) in [
        (None, 3),
        (Some(Status::Expired), 3),
        (Some(Status::Pending), 16),
    ] {
        for stop in 1..=expected + 1 {
            let mut visits = 0;
            let result = superadmin::invitepages::letter(state, |_, _, _: Vec<()>| {
                visits += 1;
                if visits == stop { Err(stop) } else { Ok(()) }
            });
            assert_eq!(result, if stop <= expected { Err(stop) } else { Ok(()) });
            assert_eq!(visits, stop.min(expected));
        }
    }
}
