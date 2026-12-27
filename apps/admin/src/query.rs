use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Query<T> {
    Input(T),
    Fixed(Value),
    List(Vec<Self>),
    Object(Vec<(&'static str, Self)>),
}
