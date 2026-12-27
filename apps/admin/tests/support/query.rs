use serde_json::Value;
use superadmin::query::Query;

pub(super) fn materialize(query: Query<Value>) -> Value {
    match query {
        Query::Input(value) | Query::Fixed(value) => value,
        Query::List(items) => Value::Array(items.into_iter().map(materialize).collect()),
        Query::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key.to_owned(), materialize(value)))
                .collect(),
        ),
    }
}
