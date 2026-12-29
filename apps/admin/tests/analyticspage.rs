use serde_json::{Value, json};
use superadmin::analyticspage::{Chart, method_row, panels};
use superadmin::analyticspage::{
    Methods, peak, percentage, recent, sample_hint, trend, verification, width,
};

#[test]
fn sample_hint_requires_exact_cap() {
    assert_eq!(sample_hint(499), None);
    assert_eq!(
        sample_hint(500).as_deref(),
        Some("Based on the 500 newest users")
    );
    assert_eq!(sample_hint(501), None);
}

#[test]
fn rolling_windows_include_cutoff_and_future() {
    let times = [
        -604800001.0,
        -604800000.0,
        -2592000000.0,
        -2592000001.0,
        1.0,
        f64::NAN,
    ];
    assert_eq!(recent(&times, 0.0, 7), 2);
    assert_eq!(recent(&times, 0.0, 30), 4);
}

#[test]
fn verification_rounds_only_with_password_accounts() {
    assert_eq!(verification(0, 0), ("N/A".into(), None));
    assert_eq!(
        verification(1, 8),
        ("13%".into(), Some("1 of 8 email accounts".into()))
    );
    assert_eq!(percentage(2, 3).as_deref(), Some("67%"));
    assert_eq!(percentage(0, 3).as_deref(), Some("0%"));
}

#[test]
fn methods_count_once_per_user_and_keep_tie_order() {
    let mut methods = Methods::default();
    methods.add([
        (0, vec![0xd800]),
        (1, vec![0xd800]),
        (2, vec![0xd801]),
        (3, vec![65]),
    ]);
    methods.add([(4, vec![65])]);
    assert_eq!(methods.ranked(), [(3, 2), (0, 1), (2, 1)]);
}

#[test]
fn trend_is_half_open_with_fixed_day_lengths() {
    let days = trend(
        &[
            -1123200001.0,
            -1123200000.0,
            -1.0,
            0.0,
            86399999.0,
            86400000.0,
        ],
        0.0,
    );
    assert_eq!(days.len(), 14);
    assert_eq!(days[0], (-1123200000.0, 1));
    assert_eq!(days[12], (-86400000.0, 1));
    assert_eq!(days[13], (0.0, 2));
}

#[test]
fn earliest_positive_peak_wins() {
    assert_eq!(peak(&trend(&[], 0.0)), None);
    assert_eq!(peak(&[(0.0, 1), (1.0, 3), (2.0, 3)]), Some(1));
}

#[test]
fn bar_width_keeps_fractional_percentages() {
    assert_eq!(width(0, 0), 0.0);
    assert_eq!(width(1, 3), 33.33333333333333);
}

fn draw(tag: &'static str, props: Value, children: Vec<Value>) -> Result<Value, ()> {
    Ok(json!({"tag":tag,"props":props,"nodes":children}))
}

fn sample() -> Chart {
    serde_json::from_value(json!({
        "trend":[{"label":"Apr 1","count":1,"width":"25%"},{"label":"Apr 2","count":4,"width":"100%"}],
        "sample":"Most recent sample",
        "peakDay":{"label":"Apr 2","count":4,"suffix":"s"}
    })).unwrap()
}

#[test]
fn signup_bars_and_peak_share_the_same_dates_and_totals() {
    let view = panels(sample(), Some(json!(["a", "b"])), draw).unwrap();
    let chart = &view["nodes"][0]["nodes"];
    let labels = &chart[0]["nodes"];
    assert_eq!(
        labels[0]["props"]["children"],
        json!(["Signups · last ", 2, " days"])
    );
    assert_eq!(labels[1]["props"]["children"], "Most recent sample");
    let days = chart[1]["nodes"].as_array().unwrap();
    assert_eq!(days.len(), 2);
    for (bar, (date, count, width)) in days.iter().zip([("Apr 1", 1, "25%"), ("Apr 2", 4, "100%")])
    {
        assert_eq!(bar["tag"], "li");
        assert_eq!(bar["props"]["key"], date);
        let data = &bar["nodes"];
        assert_eq!(data[0]["props"]["children"], date);
        assert_eq!(data[1]["nodes"][0]["props"]["style"]["width"], width);
        assert_eq!(data[2]["props"]["children"], count);
    }
    let side = &view["nodes"][1]["nodes"];
    let table = &side[0]["nodes"][1]["nodes"][0];
    assert_eq!(table["tag"], "table");
    assert_eq!(table["nodes"][0]["nodes"][0], json!(["a", "b"]));
    let note = &side[1]["nodes"];
    assert_eq!(note[0]["nodes"][0]["tag"], "Sparkles");
    let sentence = &note[1]["nodes"];
    assert_eq!(sentence[0]["props"], "Apr 2");
    assert_eq!(sentence[3]["tag"], "em");
    assert_eq!(sentence[3]["props"]["children"], json!([4, " signup", "s"]));
    assert_eq!(sentence[5]["props"], 2);
}

#[test]
fn absent_methods_keep_the_empty_panel_and_omit_the_peak() {
    for hint in [Value::Null, json!("")] {
        let data = serde_json::from_value(json!({"trend":[],"sample":hint})).unwrap();
        let view = panels(data, None, draw).unwrap();
        let labels = &view["nodes"][0]["nodes"][0]["nodes"];
        assert_eq!(labels.as_array().unwrap().len(), 1);
        let side = view["nodes"][1]["nodes"].as_array().unwrap();
        assert_eq!(side.len(), 1);
        let empty = &side[0]["nodes"];
        assert_eq!(empty[0]["nodes"][0]["props"]["children"], "Sign-in methods");
        assert_eq!(empty[1]["props"]["children"], "No users yet.");
    }
}

#[test]
fn method_badges_precede_the_count_and_share() {
    for (method, icon) in [
        ("emailpassword", "Mail"),
        ("thirdparty", "Google"),
        ("passwordless", "Phone"),
        ("constructor", "Key"),
        ("", "Key"),
    ] {
        let row = method_row(method, 3, "75%", draw).unwrap();
        let cells = row["nodes"].as_array().unwrap();
        assert_eq!(row["tag"], "tr");
        assert_eq!(cells.len(), 3);
        assert!(cells.iter().all(|cell| cell["tag"] == "td"));
        let label = &cells[0]["nodes"][0]["nodes"];
        assert_eq!(label[0]["props"]["aria-hidden"], true);
        assert_eq!(label[0]["nodes"][0]["tag"], icon);
        assert_eq!(label[1]["tag"], "Method");
        assert_eq!(cells[1]["props"]["children"], 3);
        assert_eq!(cells[2]["props"]["children"], "75%");
    }
}

#[test]
fn rendering_stops_at_the_first_unavailable_chart_or_method_element() {
    let badge = ["Key", "span", "Method", "span", "td", "td", "td", "tr"];
    let chart = [
        "h2", "span", "div", "span", "span", "span", "span", "li", "span", "span", "span", "span",
        "li", "ul", "section", "h2", "div", "tbody", "table", "div", "section", "Sparkles", "Text",
        "h2", "em", "Text", "Text", "Text", "Text", "Text", "Text", "p", "section", "div", "div",
    ];
    let empty = [
        "h2", "div", "ul", "section", "h2", "div", "div", "section", "div", "div",
    ];
    for (view, expected) in [
        ("badge", badge.as_slice()),
        ("chart", &chart),
        ("empty", &empty),
    ] {
        let size = expected.len();
        for target in 1..=size + 1 {
            let mut visits = Vec::new();
            let render = |tag: &'static str, _: Value, _: Vec<()>| {
                visits.push(tag);
                if visits.len() == target {
                    Err(visits.len())
                } else {
                    Ok(())
                }
            };
            let result = match view {
                "badge" => method_row("", 1, "100%", render),
                "chart" => panels(sample(), Some(()), render),
                _ => panels(
                    serde_json::from_value(json!({"trend":[]})).unwrap(),
                    None,
                    render,
                ),
            };
            assert_eq!(visits.len(), target.min(size));
            assert_eq!(visits, &expected[..target.min(size)]);
            assert_eq!(result, if target > size { Ok(()) } else { Err(target) });
        }
    }
}
