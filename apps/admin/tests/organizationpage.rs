use superadmin::organizationpage::{navigation, view};

#[test]
fn default_navigation_omits_optional_fields() {
    let keys = ["production".into(), "development".into()];
    let nav = navigation("unknown", "", "true", "unknown", &keys, "production");
    assert_eq!(nav.active_filter, "all");
    assert_eq!(nav.environment, "production");
    assert!(!nav.demo && !nav.keep_status && !nav.keep_environment);
    assert_eq!(nav.row_suffix, "");
    assert_eq!(nav.environments["production"], "");
    assert_eq!(nav.environments["development"], "?env=development");
    assert!(nav.tabs[0].active);
    assert_eq!(nav.tabs[1].suffix, "?status=pending");
}

#[test]
fn links_preserve_form_encoding_and_field_order() {
    let keys = ["production".into(), "development".into()];
    let nav = navigation(
        "verified",
        "* ~+&=🦉",
        "1",
        "development",
        &keys,
        "production",
    );
    assert!(nav.demo && nav.keep_status && nav.keep_environment);
    assert_eq!(
        nav.tabs
            .iter()
            .map(|t| (t.label, t.active))
            .collect::<Vec<_>>(),
        [
            ("All", false),
            ("Pending", false),
            ("Verified", true),
            ("Suspended", false)
        ]
    );
    assert_eq!(nav.row_suffix, "?demo=1&env=development");
    assert_eq!(
        nav.tabs[0].suffix,
        "?search=*+%7E%2B%26%3D%F0%9F%A6%89&demo=1&env=development"
    );
    assert_eq!(
        nav.tabs[2].suffix,
        "?status=verified&search=*+%7E%2B%26%3D%F0%9F%A6%89&demo=1&env=development"
    );
    assert_eq!(
        nav.environments["production"],
        "?status=verified&search=*+%7E%2B%26%3D%F0%9F%A6%89&demo=1"
    );
}

#[test]
fn errors_and_empty_lists_hide_counts_and_banner() {
    for (failed, total) in [(true, 2.0), (true, 0.0), (false, 0.0)] {
        let page = view(failed, total, 2.0, 0.0);
        assert_eq!(page.failed, failed);
        assert_eq!(page.empty_message, "No organizations yet.");
        assert!(page.count_label.is_none() && page.banner.is_none() && page.no_match.is_none());
    }
}

#[test]
fn pending_banner_counts_all_businesses_even_without_hits() {
    let one = view(false, 1.0, 1.0, 0.0);
    assert_eq!(one.count_label, Some("business"));
    assert_eq!(one.banner, Some("business is"));
    assert_eq!(one.no_match, Some("No organizations match these filters."));
    let many = view(false, 3.0, 2.0, 1.0);
    assert_eq!(many.count_label, Some("businesses"));
    assert_eq!(many.banner, Some("businesses are"));
    assert!(many.no_match.is_none());
    assert!(view(false, 1.0, 0.0, 1.0).banner.is_none());
}

use serde_json::{Value, json};
use superadmin::organizationpage::{BusinessLine, Directory, DirectoryTab, directory, table};

fn prepared() -> Directory<Value> {
    Directory {
        total: 3,
        pending: 1,
        matches: 1,
        error: None,
        environments: json!("choices"),
        business: json!("business icon"),
        hourglass: json!("pending icon"),
        tabs: vec![
            ("all", "All", 3, ""),
            ("pending", "Pending", 1, "?status=pending"),
        ]
        .into_iter()
        .map(|(key, label, count, suffix)| DirectoryTab {
            key: key.into(),
            label: json!(label),
            count: json!(count),
            suffix: suffix.into(),
            active: key == "pending",
        })
        .collect(),
        status: Some("pending".into()),
        demo: true,
        environment: Some("secondary".into()),
        search: json!("query"),
        table: json!("businesses table"),
    }
}

fn screen(page: Directory<Value>) -> Value {
    directory(page, |tag, attrs, children| {
        Ok::<_, ()>(if tag == "Text" {
            attrs
        } else {
            json!({"tag":tag,"attrs":attrs,"children":children})
        })
    })
    .unwrap()
}

#[test]
fn unavailable_and_empty_views_keep_the_environment_switch() {
    for error in [None, Some(json!("Unavailable"))] {
        let mut page = prepared();
        page.error = error.clone();
        if error.is_none() {
            page.total = 0;
        }
        let output = screen(page);
        let parts = output["children"].as_array().unwrap();
        assert_eq!(parts.len(), 3);
        assert_eq!(
            parts[0]["children"][0]["children"],
            json!(["Organizations"])
        );
        assert_eq!(parts[1], "choices");
        assert_eq!(parts[2]["children"][0]["children"][0], "business icon");
        let body = &parts[2]["children"][1];
        assert_eq!(body["attrs"]["style"].is_null(), error.is_some());
        assert_eq!(
            body["children"][0],
            error.unwrap_or(json!("No organizations yet."))
        );
    }
}

#[test]
fn filtered_page_keeps_all_form_values_and_the_unfiltered_totals() {
    let output = screen(prepared());
    let parts = &output["children"];
    assert_eq!(
        parts[0]["children"][0]["children"][1]["children"],
        json!([3, " ", "businesses"])
    );
    assert_eq!(parts[2]["children"][0], "pending icon");
    assert_eq!(
        parts[2]["children"][1]["children"][0]["children"],
        json!([1, " ", "business is", " awaiting verification"])
    );
    let results = &parts[3]["children"];
    assert_eq!(results[1], "businesses table");
    let controls = &results[0]["children"];
    let links = &controls[0]["children"];
    assert_eq!(links[0]["children"][0], "All");
    assert_eq!(links[0]["children"][1]["children"][0], 3);
    assert!(links[0]["attrs"].get("aria-current").is_none());
    assert_eq!(links[1]["attrs"]["aria-current"], "page");
    assert_eq!(links[1]["attrs"]["href"], "/organizations?status=pending");
    let form = &controls[1];
    assert_eq!(form["attrs"]["action"], "/organizations");
    assert_eq!(form["attrs"]["method"], "get");
    for (index, (name, value)) in [("status", "pending"), ("demo", "1"), ("env", "secondary")]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            form["children"][index]["attrs"],
            json!({"name":name,"value":value,"type":"hidden"})
        );
    }
    assert_eq!(form["children"][3], "query");
}

#[test]
fn no_matches_retains_search_without_optional_fields() {
    let mut page = prepared();
    page.pending = 0;
    page.matches = 0;
    page.environment = None;
    page.status = None;
    page.demo = false;
    let output = screen(page);
    let list = &output["children"][2]["children"];
    assert_eq!(list[0]["children"][1]["children"], json!(["query"]));
    assert_eq!(
        list[1]["children"][1]["children"][0],
        "No organizations match these filters."
    );
}

fn businesses() -> Vec<BusinessLine<Value>> {
    ["one", "two"]
        .into_iter()
        .map(|id| BusinessLine {
            key: json!(id),
            avatar: json!("mark"),
            link: json!(id),
            kind: json!("type"),
            badge: json!("badge"),
            members: json!(0),
            created: json!("date"),
            actions: json!(["actions", id]),
        })
        .collect()
}

#[test]
fn columns_and_controls_stay_with_their_business() {
    let layout = table(businesses(), |tag, attrs, key, children| {
        Ok::<_, ()>(json!({"tag":tag,"attrs":attrs,"key":key,"children":children}))
    })
    .unwrap();
    let parts = &layout["children"][0]["children"];
    let labels: Vec<_> = parts[0]["children"][0]["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|cell| cell["attrs"]["children"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        ["Name", "Type", "Status", "Members", "Created", "Actions"]
    );
    for (i, key) in ["one", "two"].into_iter().enumerate() {
        let row = &parts[1]["children"][i];
        assert_eq!(row["key"], key);
        let cells = &row["children"];
        assert_eq!(cells[0]["children"][0]["children"], json!(["mark", key]));
        assert_eq!(cells[1]["children"][0], "type");
        assert_eq!(cells[2]["children"][0], "badge");
        assert_eq!(cells[3]["children"][0], 0);
        assert_eq!(cells[4]["children"][0], "date");
        assert_eq!(cells[5]["children"][0], json!(["actions", key]));
    }
}

#[test]
fn rendering_stops_at_each_failed_element() {
    for rows in [true, false] {
        let render = |fail| {
            let mut visits = 0;
            let mut draw = || {
                visits += 1;
                if visits == fail {
                    Err(visits)
                } else {
                    Ok(Value::Null)
                }
            };
            let result = if rows {
                table(businesses(), |_, _, _, _| draw())
            } else {
                directory(prepared(), |_, _, _| draw())
            };
            (visits, result)
        };
        let (total, ok) = render(0);
        assert!(ok.is_ok() && total > 20);
        for at in 1..=total {
            assert_eq!(render(at), (at, Err(at)));
        }
    }
}
