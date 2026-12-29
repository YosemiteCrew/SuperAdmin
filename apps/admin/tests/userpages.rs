use serde_json::{Value, json};
use superadmin::userpages::profile::{self, Access, Controls, Identity, State};
use superadmin::userpages::{
    Account, FilterTab, ListOptions, detail, directory, links, list_page, row,
};

#[test]
fn links_drop_only_the_fields_that_change() {
    let all = directory(false, false, false);
    assert!(!all.search && !all.keep_type);
    assert!(all.current.is_empty());
    assert_eq!(all.clear, None);
    assert_eq!(all.first, None);
    assert_eq!(all.next, ["cursor"]);
    let filtered = directory(true, true, true);
    assert!(filtered.search && filtered.keep_type);
    assert_eq!(filtered.current, ["search", "cursor", "type"]);
    assert_eq!(filtered.first.unwrap(), ["search", "type"]);
    assert_eq!(filtered.clear.unwrap(), ["type"]);
    assert_eq!(filtered.next, filtered.current);
    let tab = directory(true, false, false);
    assert_eq!(tab.current, ["search"]);
    assert!(tab.clear.unwrap().is_empty());
}

#[test]
fn row_clips_after_fourteen_units_and_uses_join_date_without_signin() {
    let fallback = row(14.0, false);
    assert_eq!(fallback.truncate_at, None);
    assert!(fallback.joined);
    assert_eq!(
        fallback.title,
        "Has not signed in since lastSignInAt tracking was enabled — falling back to account creation time"
    );
    let seen = row(15.0, true);
    assert_eq!(seen.truncate_at, Some(14));
    assert!(!seen.joined);
    assert_eq!(seen.title, "Last sign-in");
}

fn account() -> Account {
    Account {
        bootstrap: false,
        own: false,
        admin: false,
        verified_devices: 0,
        email_methods: 0,
        all_verified: true,
    }
}

#[test]
fn bootstrap_precedes_self_and_both_hide_management() {
    for admin in [false, true] {
        for own in [false, true] {
            let protected = detail(Account {
                bootstrap: true,
                own,
                admin,
                ..account()
            });
            assert_eq!(protected.access, "bootstrap");
            assert_eq!(
                protected.role_hint,
                "Granted via the environment bootstrap allowlist and cannot be changed from here."
            );
            assert!(!protected.can_manage);
            let other = detail(Account {
                own,
                admin,
                ..account()
            });
            assert_eq!(other.access, if admin { "role" } else { "none" });
            assert_eq!(other.can_manage, !own);
            assert_eq!(
                other.role_hint,
                match (own, admin) {
                    (true, _) => "You cannot change your own access.",
                    (false, true) => "Can manage every user and organization in this panel.",
                    (false, false) => "Standard account with no super-admin access.",
                }
            );
        }
    }
}

#[test]
fn verification_distinguishes_missing_and_unverified_methods() {
    for (verified_devices, label) in [
        (0, "No verified TOTP device"),
        (1, "TOTP active (1 device)"),
        (3, "TOTP active (3 devices)"),
    ] {
        for (email_methods, all_verified, expected) in [
            (0, true, None),
            (1, true, Some(true)),
            (2, false, Some(false)),
        ] {
            let view = detail(Account {
                verified_devices,
                email_methods,
                all_verified,
                ..account()
            });
            assert_eq!(view.email_verified, expected);
            assert_eq!(view.has_device, verified_devices != 0);
            assert_eq!(view.totp_status_label, label);
        }
    }
}

#[test]
fn links_keep_search_before_cursor_and_filter_and_escape_each_value_once() {
    let links = links("A+B ~*._-🦉", "q=&/", "business", "p?x=%");
    let base = "/users?search=A%2BB+%7E*._-%F0%9F%A6%89";
    assert_eq!(
        links.current,
        format!("{base}&cursor=q%3D%26%2F&type=business")
    );
    assert_eq!(links.first, Some(format!("{base}&type=business")));
    assert_eq!(
        links.next,
        Some(format!("{base}&cursor=p%3Fx%3D%25&type=business"))
    );
    assert_eq!(links.clear.as_deref(), Some("/users?type=business"));
    assert_eq!(links.tabs.len(), 3);
    assert_eq!(links.tabs["all"], base);
    assert_eq!(links.tabs["mobile"], format!("{base}&type=mobile"));
    assert_eq!(links.tabs["business"], format!("{base}&type=business"));
}

#[test]
fn missing_values_omit_their_links_and_unrecognized_filters_return_to_all() {
    let bare = links("", "", "unknown", "");
    assert_eq!(bare.current, "/users");
    assert_eq!(bare.clear, None);
    assert_eq!(bare.first, None);
    assert_eq!(bare.next, None);
    assert_eq!(bare.tabs["all"], "/users");
    let paged = links("", "prev", "all", "next");
    assert_eq!(paged.current, "/users?cursor=prev");
    assert_eq!(paged.next.as_deref(), Some("/users?cursor=next"));
    assert_eq!(paged.first.as_deref(), Some("/users"));
    assert_eq!(paged.clear, None);
    assert_eq!(links("x", "", "all", "").clear.as_deref(), Some("/users"));
}

fn directory_options() -> ListOptions {
    ListOptions {
        filter: "mobile".to_owned(),
        keep_type: true,
        tabs: vec![
            FilterTab {
                key: "all".to_owned(),
                label: "All".to_owned(),
                hint: "Everyone".to_owned(),
                href: "/users".to_owned(),
            },
            FilterTab {
                key: "mobile".to_owned(),
                label: "Mobile".to_owned(),
                hint: "App users".to_owned(),
                href: "/users?type=mobile".to_owned(),
            },
        ],
        clear: Some("/clear".to_owned()),
        first: Some("/first".to_owned()),
        next: Some("/next".to_owned()),
        count: 1,
    }
}

fn node(tag: &str, properties: Vec<(&str, Value)>, children: Vec<Value>) -> Value {
    let props: serde_json::Map<_, _> = properties
        .into_iter()
        .map(|(key, value)| (key.to_string(), value))
        .collect();
    json!({"tag":tag, "props":props, "children":children})
}

fn display(options: ListOptions) -> Value {
    list_page(
        options,
        json!("export"),
        json!("search"),
        json!("contents"),
        |tag, attributes, children| {
            Ok::<_, std::convert::Infallible>(node(tag, attributes, children))
        },
    )
    .unwrap()
}

#[test]
fn filtered_page_keeps_the_current_tab_and_both_page_directions() {
    let root = display(directory_options());
    let blocks = &root["children"];
    let header = &blocks[0]["children"];
    assert_eq!(header[0]["children"][0]["props"]["children"], "Users");
    assert_eq!(header[1], "export");
    let tabs = &blocks[1]["children"];
    assert!(tabs[0]["props"].get("aria-current").is_none());
    assert_eq!(tabs[1]["props"]["aria-current"], "page");
    assert_eq!(tabs[1]["props"]["key"], "mobile");
    assert_eq!(tabs[1]["props"]["href"], "/users?type=mobile");
    assert_eq!(tabs[1]["props"]["title"], "App users");
    assert_eq!(tabs[1]["props"]["children"], "Mobile");
    let form = &blocks[2];
    assert_eq!(form["props"]["action"], "/users");
    assert_eq!(form["props"]["method"], "get");
    let fields = &form["children"];
    assert_eq!(
        fields[0]["props"],
        json!({"type":"hidden","name":"type","value":"mobile"})
    );
    assert_eq!(fields[1], "search");
    assert_eq!(fields[2]["props"]["type"], "submit");
    assert_eq!(fields[3]["props"]["href"], "/clear");
    assert_eq!(blocks[3], "contents");
    let pager = &blocks[4]["children"];
    assert_eq!(
        pager[0]["props"]["children"],
        json!(["Showing ", 1, " ", "user"])
    );
    let buttons = &pager[1]["children"];
    assert_eq!(buttons[0]["props"]["href"], "/first");
    assert_eq!(buttons[1]["props"]["href"], "/next");
}

#[test]
fn an_empty_directory_has_no_obsolete_filters_or_page_destinations() {
    let root = display(ListOptions {
        filter: "all".to_owned(),
        keep_type: false,
        count: 0,
        clear: None,
        first: None,
        next: None,
        ..directory_options()
    });
    let blocks = &root["children"];
    assert_eq!(blocks[1]["children"][0]["props"]["aria-current"], "page");
    let fields = blocks[2]["children"].as_array().unwrap();
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0], "search");
    assert_eq!(blocks[3]["tag"], "div");
    assert_eq!(blocks[3]["children"], json!(["contents"]));
    let pager = &blocks[4]["children"];
    assert_eq!(
        pager[0]["props"]["children"],
        json!(["Showing ", 0, " ", "users"])
    );
    assert_eq!(pager[1]["children"], json!([]));
}

#[test]
fn list_rendering_stops_at_each_failed_element() {
    for count in [0, 2] {
        let render = |fail_at| {
            let mut visits = 0;
            let result = list_page(
                ListOptions {
                    count,
                    ..directory_options()
                },
                (),
                (),
                (),
                |_, _, _| {
                    visits += 1;
                    if visits == fail_at {
                        Err(visits)
                    } else {
                        Ok(())
                    }
                },
            );
            (result, visits)
        };
        let steps = if count == 0 { 19 } else { 18 };
        assert_eq!(render(0), (Ok(()), steps));
        for position in 1..=steps {
            assert_eq!(render(position), (Err(position), position));
        }
    }
}

fn profile_identity() -> Identity<Value> {
    Identity {
        initials: json!("AB"),
        email: json!("name"),
        id: json!("id"),
        export: json!("export"),
        emails: json!("first, second"),
        methods: json!("method"),
        tenants: json!("first team"),
        joined: json!("then"),
        last_seen: Some(json!("today")),
        phones: Some(json!("phone")),
    }
}

fn profile_actions() -> Controls<Value> {
    Controls {
        role_hint: json!("reason"),
        role: json!("role"),
        status: json!("change"),
        verification: json!("verify"),
        sessions: json!("sessions"),
        factors: json!("enrolled"),
        reset: json!("reset"),
        activity: json!("timeline"),
        delete: json!("remove"),
    }
}

fn profile_state() -> State {
    State {
        access: Access::Role,
        disabled: true,
        email_verified: Some(false),
        primary: false,
    }
}

fn project(state: State, identity: Identity<Value>, fail: usize) -> (Result<Value, usize>, usize) {
    let mut visits = 0;
    let result = profile::page(
        state,
        identity,
        profile_actions(),
        |tag, properties, children| {
            visits += 1;
            if fail == visits {
                return Err(visits);
            }
            Ok(node(tag, properties, children))
        },
    );
    (result, visits)
}

#[test]
fn the_profile_keeps_the_order_and_controls_of_each_section() {
    let root = project(profile_state(), profile_identity(), 0).0.unwrap();
    let children = root["children"].as_array().unwrap();
    assert_eq!(children.len(), 10);
    assert_eq!(children[0]["children"][0]["props"]["href"], "/users");
    assert_eq!(children[1]["children"][1], "export");
    let caption = &children[1]["children"][0]["children"];
    assert_eq!(caption[0]["children"][0], "AB");
    assert_eq!(
        caption[1]["children"][0]["children"][0]["children"][0],
        "name"
    );
    assert_eq!(
        caption[1]["children"][0]["children"][1]["props"]["children"],
        "Disabled"
    );
    assert_eq!(caption[1]["children"][1]["children"][0], "id");
    let facts = children[2]["children"][1]["children"].as_array().unwrap();
    let labels: Vec<_> = facts
        .iter()
        .map(|pair| pair["children"][0]["props"]["children"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        [
            "Emails",
            "Login methods",
            "Tenants",
            "First joined",
            "Last seen",
            "Phone numbers",
            "Primary user"
        ]
    );
    for (pair, text) in facts.iter().zip([
        "first, second",
        "method",
        "first team",
        "then",
        "today",
        "phone",
    ]) {
        assert_eq!(pair["children"][1]["children"][0], text);
    }
    assert_eq!(facts[6]["children"][1]["props"]["children"], "No");
    for (index, title, action) in [
        (3, "Access", "role"),
        (4, "Account status", "change"),
        (5, "Email verification", "verify"),
        (7, "Two-factor authentication", "reset"),
    ] {
        assert_eq!(children[index]["children"][0]["props"]["children"], title);
        assert_eq!(children[index]["children"][1]["children"][1], action);
    }
    assert_eq!(children[6], "sessions");
    for (index, label) in [(2, "Identity"), (8, "Activity")] {
        assert_eq!(children[index]["children"][0]["props"]["children"], label);
    }
    assert_eq!(
        children[9]["children"][0]["children"][0]["props"]["children"],
        "Danger zone"
    );
    assert_eq!(children[8]["children"][1], "timeline");
    assert_eq!(children[9]["children"][1]["children"][1], "remove");
}

fn state_of(section: &Value) -> &Value {
    &section["children"][1]["children"][0]["children"][0]
}

#[test]
fn states_keep_access_source_and_verification_outcomes_distinct() {
    for (access, description, badge, verified, text) in [
        (
            Access::Role,
            "Super admin",
            Some("Role"),
            false,
            "Not verified",
        ),
        (
            Access::Bootstrap,
            "Super admin",
            Some("Bootstrap"),
            true,
            "Verified",
        ),
        (Access::None, "Standard user", None, false, "Not verified"),
    ] {
        let state = State {
            access,
            email_verified: Some(verified),
            ..profile_state()
        };
        let root = project(state, profile_identity(), 0).0.unwrap();
        let panels = &root["children"];
        let labels = &state_of(&panels[3])["children"];
        assert_eq!(labels[0]["props"]["children"], description);
        assert_eq!(labels[1]["props"]["children"].as_str(), badge);
        assert_eq!(state_of(&panels[4])["props"]["children"], "Disabled");
        assert_eq!(state_of(&panels[5])["props"]["children"], text);
        assert_eq!(state_of(&panels[7])["children"][0], "enrolled");
    }
}

#[test]
fn unavailable_profile_fields_do_not_displace_the_session_history() {
    let state = State {
        primary: true,
        disabled: false,
        email_verified: None,
        ..profile_state()
    };
    let data = Identity {
        phones: None,
        last_seen: None,
        ..profile_identity()
    };
    let root = project(state, data, 0).0.unwrap();
    let panels = root["children"].as_array().unwrap();
    assert_eq!(panels.len(), 9);
    let facts = panels[2]["children"][1]["children"].as_array().unwrap();
    assert_eq!(facts.len(), 6);
    assert_eq!(
        facts[4]["children"][1]["children"][0]["props"]["children"],
        "No sign-in recorded since tracking was enabled"
    );
    assert_eq!(facts[5]["children"][1]["props"]["children"], "Yes");
    assert_eq!(state_of(&panels[4])["props"]["children"], "Active");
    assert_eq!(panels[5], "sessions");
}

#[test]
fn profile_rendering_propagates_each_failure_immediately() {
    let (page, steps) = project(profile_state(), profile_identity(), 0);
    assert!(page.is_ok());
    assert!(steps > 50);
    for failure in 1..=steps {
        assert_eq!(
            project(profile_state(), profile_identity(), failure),
            (Err(failure), failure)
        );
    }
}
