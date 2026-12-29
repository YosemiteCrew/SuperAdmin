use serde_json::{Value, json};
use superadmin::signinview::{guest_layout, sign_in_view};

#[test]
fn fixed_form_has_only_display_data() {
    assert_eq!(
        sign_in_view(),
        json!({
            "title":"Sign in","subtitle":"The panel that runs the platform.",
            "email":{"label":"Email","id":"auth-signin-email","type":"email","autoComplete":"email"},
            "password":{"label":"Password","id":"auth-signin-password","show":"Show password","hide":"Hide password","autoComplete":"current-password"},
            "incorrect":"Incorrect email or password.","failure":"Something went wrong. Please try again.",
            "submit":"Sign in","pending":"Signing in...",
            "help":"Public sign-up is disabled. Access is granted by an existing super admin."
        })
    );
}

#[test]
fn guest_header_precedes_the_focus_target() {
    let layout =
        guest_layout(|tag, props, children: Vec<Value>| Ok::<_, ()>(json!([tag, props, children])))
            .unwrap();
    assert_eq!(layout[0], "div");
    assert_eq!(layout[1]["className"], "yc-auth-shell");
    let header = &layout[2][0];
    assert_eq!(header[0], "header");
    let home = &header[2][0];
    assert_eq!(home[0], "Link");
    assert_eq!(home[1]["href"], "/auth");
    assert_eq!(home[1]["aria-label"], "Yosemite Crew Super Admin home");
    assert_eq!(
        home[2][0],
        json!(["Image",{"src":"/yosemite-crew-logo.png","alt":"Yosemite Crew","width":52,"height":52,"priority":true,"style":{"width":"auto"}},[]])
    );
    assert_eq!(home[2][1][1]["children"], "Super Admin");
    assert_eq!(
        layout[2][1],
        json!(["main",{"id":"main-content","tabIndex":-1,"className":"yc-auth-stage"},[]])
    );
}

#[test]
fn composition_propagates_each_failure() {
    let order = ["Image", "span", "Link", "header", "main", "div"];
    for (index, tag) in order.iter().enumerate() {
        let mut calls = Vec::new();
        let out = guest_layout(|name, _, _| {
            calls.push(name);
            if calls.len() == index + 1 {
                Err(name)
            } else {
                Ok(())
            }
        });
        assert_eq!(out, Err(*tag));
        assert_eq!(calls, order[..=index]);
    }
}
