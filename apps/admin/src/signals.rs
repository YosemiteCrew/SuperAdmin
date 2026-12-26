use crate::js_space;
use regex::{Regex, RegexBuilder};
use serde::Serialize;
use std::cmp::Reverse;
use std::sync::LazyLock;

const RULES: &[(&str, &[&str])] = &[
    (
        "access",
        &[
            r"\b(?:data )?subject access request\b|\bdsar\b",
            r"\bright (?:of|to) access\b",
            r"\b(?:copy|copies|export|download|extract) of (?:all (?:of )?)?(?:my|our) (?:personal )?(?:data|information|info|details|records?)\b",
            r"\b(?:send|give|provide|share|email) (?:me|us) (?:all )?(?:my|our) (?:personal )?(?:data|information|records?)\b",
            r"\bwhat personal (?:data|information|info) (?:do|have) you (?:have|hold|store|keep|got)\b",
            r"\bwhat (?:data|information|info) (?:do|have) you (?:have|hold|store|keep|got) (?:about|on|for) (?:me|us)\b",
            r"\b(?:data|information) you (?:hold|have|store|keep) (?:about|on) (?:me|us)\b",
            r"\bwhat do you know about me\b",
            r"\baccess to (?:all (?:of )?)?(?:my|our) (?:personal )?(?:data|information|records?)\b",
        ],
    ),
    (
        "erasure",
        &[
            r"\bright to be forgotten\b",
            r"\b(?:erasure|deletion) request\b|\bright to (?:erasure|deletion)\b",
            r"\b(?:delete|erase|remove|wipe|purge|close|cancel|deactivate) (?:my|our) (?:account|profile|data|details|information|info|records?|personal data)\b",
            r"\b(?:delete|erase|remove|wipe) (?:everything|all (?:the )?(?:data|information|records?))\b",
            r"\bforget (?:me|about me|everything about me)\b",
            r"\b(?:delete|erase|remove) (?:me|us) from your (?:database|databases|records?|system|systems)\b",
            r"\b(?:my|our) (?:account|data|profile|details|information|records?) (?:to be )?(?:deleted|erased|removed|wiped)\b",
        ],
    ),
    (
        "rectification",
        &[
            r"\bright to rectification\b|\brectification request\b",
            r"\b(?:correct|update|change|amend|rectify|fix) (?:my|our) (?:details|data|information|info|records?|personal data)\b",
            r"\b(?:my|our) (?:details|data|information|records?) (?:are|is) (?:wrong|incorrect|inaccurate|out of date|outdated)\b",
            r"\byou (?:have|hold) the (?:wrong|incorrect) (?:name|address|email|phone number|phone|details|data|information) (?:for|about|on) (?:me|us)\b",
        ],
    ),
    (
        "objection",
        &[
            r"\bright to object\b",
            r"\bstop (?:processing|using|storing|sharing|selling|holding) (?:my|our) (?:personal )?(?:data|information|info|details)\b",
            r"\bobject to (?:the |you |your )?(?:processing|use of my|my data being)\b",
            r"\bopt (?:me|us) out\b",
            r"\bopt ?-?out of (?:all )?(?:processing|marketing|profiling|tracking|data)\b",
            r"\b(?:withdraw|revoke) (?:my|our) consent\b",
            r"\b(?:stop|don't|do not) (?:contacting|emailing|messaging|calling|contact|email|message|call) (?:me|us)\b",
            r"\bstop sending (?:me|us) (?:emails?|marketing|newsletters?)\b",
            r"\b(?:remove|unsubscribe) (?:me|us) from (?:your )?(?:mailing list|email list|marketing|newsletter)\b",
        ],
    ),
];

struct Group {
    kind: &'static str,
    patterns: Vec<Regex>,
}

static GROUPS: LazyLock<Vec<Group>> = LazyLock::new(|| {
    RULES
        .iter()
        .map(|&(kind, patterns)| Group {
            kind,
            patterns: patterns
                .iter()
                .map(|pattern| {
                    RegexBuilder::new(pattern)
                        .unicode(false)
                        .build()
                        .expect("valid request phrase")
                })
                .collect(),
        })
        .collect()
});

#[derive(Debug, Serialize, PartialEq)]
pub struct Signal {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub phrases: Vec<String>,
}

fn normalize(subject: &str, message: &str) -> String {
    let units: Vec<_> = subject
        .encode_utf16()
        .chain(" . ".encode_utf16())
        .chain(message.encode_utf16())
        .take(6000)
        .collect();
    String::from_utf16_lossy(&units)
        .to_lowercase()
        .replace(['‘', '’', 'ʼ'], "'")
        .split(js_space)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn detect(subject: &str, message: &str) -> Vec<Signal> {
    let text = normalize(subject, message);
    let mut signals = Vec::new();
    for group in GROUPS.iter() {
        let mut phrases = Vec::new();
        for pattern in &group.patterns {
            if let Some(found) = pattern.find(&text) {
                let phrase = found.as_str().to_owned();
                if !phrases.contains(&phrase) {
                    phrases.push(phrase);
                }
            }
        }
        if !phrases.is_empty() {
            signals.push(Signal {
                kind: group.kind,
                phrases,
            });
        }
    }
    signals.sort_by_key(|s| Reverse(s.phrases.len()));
    signals
}

pub fn valid_contact_id(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

pub fn valid_request_type(value: &str) -> bool {
    RULES.iter().any(|(kind, _)| *kind == value)
}
