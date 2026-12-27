use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Query<T> {
    Input(T),
    Fixed(Value),
    List(Vec<Self>),
    Object(Vec<(&'static str, Self)>),
}

pub struct Boundary<T> {
    pub before: T,
    pub at: T,
    pub id: T,
}

fn earlier<T>(value: T) -> Query<T> {
    Query::Object(vec![("lt", Query::Input(value))])
}

/// A descending page starts after the last row, including when timestamps tie.
pub fn page_filter<T>(
    field: &'static str,
    filter: Query<T>,
    cursor: Option<Boundary<T>>,
) -> Query<T> {
    use Query::{Input, List, Object};
    let bound = match cursor {
        None => Object(vec![]),
        Some(edge) => {
            let older = Object(vec![(field, earlier(edge.before))]);
            let tied = Object(vec![(field, Input(edge.at)), ("id", earlier(edge.id))]);
            Object(vec![("OR", List(vec![older, tied]))])
        }
    };
    Object(vec![("AND", List(vec![filter, bound]))])
}
