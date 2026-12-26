const GREEN: u32 = 0x10b981;
const RED: u32 = 0xef4444;

#[derive(Debug, PartialEq)]
pub struct Field<T> {
    pub name: &'static str,
    pub value: T,
    pub inline: bool,
}

#[derive(Debug, PartialEq)]
pub struct Embed<T, const N: usize> {
    pub title: &'static str,
    pub color: u32,
    pub fields: [Field<T>; N],
    pub timestamp: T,
}

fn decision<T>(approved: bool, single: bool, value: T, actor: T, timestamp: T) -> Embed<T, 2> {
    Embed {
        title: match (single, approved) {
            (true, true) => "Account approved",
            (true, false) => "Account rejected",
            (false, true) => "Accounts approved",
            (false, false) => "Accounts rejected",
        },
        color: if approved { GREEN } else { RED },
        fields: [
            Field {
                name: if single { "Account" } else { "Accounts" },
                value,
                inline: true,
            },
            Field {
                name: "By",
                value: actor,
                inline: true,
            },
        ],
        timestamp,
    }
}

pub fn account<T>(decision_name: &str, email: T, actor: T, timestamp: T) -> Embed<T, 2> {
    decision(decision_name == "approved", true, email, actor, timestamp)
}

pub fn bulk<T>(decision_name: &str, count: T, actor: T, timestamp: T) -> Embed<T, 2> {
    decision(decision_name == "approved", false, count, actor, timestamp)
}

pub fn campaign<T>(subject: T, count: T, sender: T, timestamp: T) -> Embed<T, 3> {
    Embed {
        title: "Campaign sent",
        color: GREEN,
        fields: [
            Field {
                name: "Subject",
                value: subject,
                inline: false,
            },
            Field {
                name: "Recipients",
                value: count,
                inline: true,
            },
            Field {
                name: "Sent by",
                value: sender,
                inline: true,
            },
        ],
        timestamp,
    }
}
