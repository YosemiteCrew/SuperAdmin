mod labels;

use labels::Ordered;
use serde::Serialize;

#[derive(Serialize)]
struct Filter {
    label: &'static str,
    hint: &'static str,
    noun: &'static str,
}

#[derive(Serialize)]
struct SignInMethod {
    id: &'static str,
    label: &'static str,
}

#[derive(Serialize)]
struct Directory {
    filters: Ordered<Filter>,
    recipes: &'static [SignInMethod],
}

const DIRECTORY: Directory = Directory {
    filters: Ordered(&[
        (
            "all",
            Filter {
                label: "All",
                hint: "Every account in the directory",
                noun: "users",
            },
        ),
        (
            "mobile",
            Filter {
                label: "Mobile app users",
                hint: "Signs in with a one-time code or a social provider",
                noun: "mobile app users",
            },
        ),
        (
            "business",
            Filter {
                label: "Business users",
                hint: "Signs in with email and password",
                noun: "business users",
            },
        ),
    ]),
    recipes: &[
        SignInMethod {
            id: "emailpassword",
            label: "Email and password",
        },
        SignInMethod {
            id: "thirdparty",
            label: "Social sign-in",
        },
        SignInMethod {
            id: "passwordless",
            label: "One-time code",
        },
    ],
};

fn main() -> std::io::Result<()> {
    labels::emit(&DIRECTORY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use superadmin::users;

    #[test]
    fn projection_is_current() {
        assert_eq!(
            labels::projection(&DIRECTORY).unwrap(),
            include_str!("../app/features/users/directory-labels.json")
        );
    }

    #[test]
    fn filters_follow_directory_order() {
        let source = include_str!("../app/features/users/filter.ts");
        let (_, tail) = source
            .split_once("export const USER_TYPE_FILTERS = [")
            .unwrap();
        let (list, _) = tail.split_once(']').unwrap();
        let keys = DIRECTORY
            .filters
            .0
            .iter()
            .map(|(key, _)| *key)
            .collect::<Vec<_>>();
        assert_eq!(
            keys,
            list.split('\'').skip(1).step_by(2).collect::<Vec<_>>()
        );
        assert_eq!(keys, ["all", "mobile", "business"]);
        for &(key, ref meta) in DIRECTORY.filters.0 {
            assert_eq!(users::parse_filter(key), key);
            for field in [meta.label, meta.hint, meta.noun] {
                assert!(!field.trim().is_empty(), "{key}");
            }
        }
    }

    #[test]
    fn recipes_cover_the_returned_methods() {
        let live = DIRECTORY
            .filters
            .0
            .iter()
            .flat_map(|(key, _)| users::methods(key).unwrap_or_default())
            .copied()
            .collect::<BTreeSet<_>>();
        let keys = DIRECTORY
            .recipes
            .iter()
            .map(|method| method.id)
            .collect::<Vec<_>>();
        assert_eq!(keys.iter().copied().collect::<BTreeSet<_>>(), live);
        assert_eq!(keys, ["emailpassword", "thirdparty", "passwordless"]);
        for method in DIRECTORY.recipes {
            assert!(!method.label.trim().is_empty(), "{}", method.id);
        }
    }
}
