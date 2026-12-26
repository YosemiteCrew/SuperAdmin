use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub demo: bool,
    pub corroborate: bool,
    pub environment_query: String,
    pub checks_query: String,
    pub activity_limit: usize,
}

pub fn plan(demo: &str, checks: &str, environment: &str) -> Plan {
    let demo = demo == "1";
    let mut checks_query = String::from("?checks=1");
    if demo {
        checks_query.push_str("&demo=1");
    }
    let mut environment_query = String::new();
    if !environment.is_empty() {
        environment_query = format!("?env={environment}");
        checks_query.push_str("&env=");
        checks_query.push_str(environment);
    }
    Plan {
        demo,
        corroborate: checks == "1",
        environment_query,
        checks_query,
        activity_limit: 50,
    }
}

/// Each pair holds the assignment key and the lookup key in evaluation order.
pub fn top_actions(entries: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut counts = HashMap::new();
    let mut order = Vec::new();
    for &(key, lookup) in entries {
        let count = counts.get(&lookup).copied().unwrap_or(0) + 1;
        if counts.insert(key, count).is_none() {
            order.push(key);
        }
    }
    order.sort_by_key(|key| std::cmp::Reverse(counts[key]));
    order
        .into_iter()
        .take(4)
        .map(|key| (key, counts[&key]))
        .collect()
}
