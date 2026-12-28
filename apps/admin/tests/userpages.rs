use serde_json::{Value, json};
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

fn display(options: ListOptions) -> Value {
    list_page(
        options,
        json!("export"),
        json!("search"),
        json!("contents"),
        |tag, attributes, children| {
            let props: serde_json::Map<_, _> = attributes
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect();
            Ok::<_, std::convert::Infallible>(
                json!({"tag":tag, "props":props, "children":children}),
            )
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
