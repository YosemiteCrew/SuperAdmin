pub mod access;
pub mod account_export;
pub mod accountpolicy;
pub mod accountreport;
pub mod actionguard;
pub mod adminpage;
pub mod adoption;
pub mod analyticspage;
pub mod ap;
pub mod approvals;
pub mod audit;
pub mod auditchain;
pub mod auditdownload;
pub mod auditevent;
pub mod auditviews;
pub mod authroute;
pub mod avatars;
pub mod bulkusers;
pub mod businesses;
pub mod campaign;
pub mod caseload;
pub mod clips;
pub mod compose;
pub mod connections;
pub mod consent;
pub mod consentpages;
pub mod consentwrite;
pub mod contact;
pub mod contactlinks;
pub mod corroboration;
pub mod crmpages;
pub mod csv;
pub mod dashboard;
pub mod deadlines;
pub mod directory;
pub mod directorysearch;
pub mod documentview;
pub mod evaluation;
pub mod forbidden;
pub mod health;
pub mod healthpage;
pub mod history;
pub mod inbox;
pub mod intake;
pub mod invitations;
pub mod inviteactions;
pub mod invitepages;
pub mod leadstatus;
pub mod ledger;
pub mod licenseaccess;
pub mod licenseactions;
pub mod mailverification;
pub mod messages;
#[cfg(feature = "node")]
mod node;
pub mod notifications;
pub mod orgactions;
pub mod organizationpage;
pub mod organizations;
pub mod orgdetail;
pub mod orgindicators;
pub mod orgmembers;
pub mod orgnotes;
pub mod platformrequest;
pub mod privacypages;
pub mod profile;
pub mod publicintake;
pub mod publishing;
pub mod query;
pub mod recipients;
pub mod reels;
pub mod requestactions;
pub mod requestaddress;
pub mod requestflag;
pub mod scheduled;
pub mod session;
pub mod sessiontable;
pub mod settings;
pub mod settingspage;
pub mod shellpages;
pub mod signals;
pub mod signinview;
pub mod signout;
pub mod social;
pub mod socialcards;
pub mod socialconfig;
pub mod socialpage;
pub mod socialstore;
pub mod statistics;
pub mod subject;
pub mod subjectworkflow;
pub mod systemsettings;
pub mod systemstatus;
pub mod useractions;
pub mod userpages;
pub mod users;
pub mod views;
pub mod webhookpath;
pub mod website;

fn append_query(out: &mut String, key: &str, value: &str) {
    const HEX: &[u8] = b"0123456789ABCDEF";
    out.push(if out.is_empty() { '?' } else { '&' });
    out.push_str(key);
    out.push('=');
    for byte in value.bytes() {
        match byte {
            b' ' => out.push('+'),
            b'*' | b'-' | b'.' | b'_' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => {
                out.push(byte as char)
            }
            _ => {
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 15) as usize] as char);
            }
        }
    }
}

fn js_space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

pub fn trim(value: &str) -> &str {
    value.trim_matches(js_space)
}

fn text(input: Option<&str>, max: usize) -> Option<&str> {
    let value = trim(input?);
    (!value.is_empty() && value.encode_utf16().count() <= max).then_some(value)
}
