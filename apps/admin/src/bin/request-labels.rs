mod labels;

use labels::Ordered;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RequestLabels {
    request_types: Ordered<&'static str>,
    data_statuses: Ordered<&'static str>,
    contact_statuses: Ordered<&'static str>,
}

const LABELS: RequestLabels = RequestLabels {
    request_types: Ordered(&[
        ("access", "Access"),
        ("erasure", "Erasure"),
        ("rectification", "Rectification"),
        ("objection", "Objection"),
    ]),
    data_statuses: Ordered(&[
        ("received", "Received"),
        ("in_progress", "In progress"),
        ("fulfilled", "Fulfilled"),
        ("rejected", "Rejected"),
    ]),
    contact_statuses: Ordered(&[
        ("new", "New"),
        ("in_progress", "In progress"),
        ("closed", "Closed"),
        ("spam", "Spam"),
    ]),
};

fn main() -> std::io::Result<()> {
    labels::emit(&LABELS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn projection_is_current() {
        assert_eq!(
            labels::projection(&LABELS).unwrap(),
            include_str!("../app/features/request-labels.json")
        );
    }

    #[test]
    fn labels_are_unique_by_key_and_nonempty() {
        for labels in [
            LABELS.request_types,
            LABELS.data_statuses,
            LABELS.contact_statuses,
        ] {
            let mut keys = HashSet::new();
            for &(key, label) in labels.0 {
                assert!(keys.insert(key), "duplicate key: {key}");
                assert!(!label.trim().is_empty(), "empty label for {key}");
            }
        }
    }

    fn check_order(labels: Ordered<&'static str>, source: &str, declaration: &str) {
        let (_, tail) = source.split_once(declaration).unwrap();
        let (values, _) = tail.split_once(';').unwrap();
        let expected = values.split('\'').skip(1).step_by(2).collect::<Vec<_>>();
        assert_eq!(expected.len(), 4, "{declaration}");
        assert_eq!(
            labels.0.iter().map(|pair| pair.0).collect::<Vec<_>>(),
            expected,
            "{declaration}"
        );
    }

    #[test]
    fn keys_match_the_declared_types_in_order() {
        let data = include_str!("../app/features/dataRequests/types.ts");
        let contact = include_str!("../app/features/contact/store.ts");
        check_order(LABELS.request_types, data, "export const REQUEST_TYPES");
        check_order(LABELS.data_statuses, data, "export const REQUEST_STATUSES");
        check_order(
            LABELS.contact_statuses,
            contact,
            "export const REQUEST_STATUSES",
        );
        check_order(
            LABELS.contact_statuses,
            contact,
            "export type RequestStatus =",
        );
    }
}
