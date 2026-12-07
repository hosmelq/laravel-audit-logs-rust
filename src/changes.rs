use crate::Error;
use laravel::db;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The previous and current values of the attributes that changed.
#[derive(Clone, Debug, Deserialize, db::Json, PartialEq, Serialize)]
pub struct AttributeChanges {
    pub after: Map<String, Value>,
    pub before: Map<String, Value>,
}

impl AttributeChanges {
    pub(crate) fn between(
        before: impl Serialize,
        after: impl Serialize,
    ) -> Result<Option<Self>, Error> {
        let mut before = snapshot(before)?;
        let mut after = snapshot(after)?;
        before.retain(|key, previous| {
            if after.get(key).is_some_and(|current| previous == current) {
                after.remove(key);
                false
            } else {
                true
            }
        });
        Ok((!before.is_empty() || !after.is_empty()).then_some(Self { after, before }))
    }
}

fn snapshot(value: impl Serialize) -> Result<Map<String, Value>, Error> {
    match serde_json::to_value(value) {
        Ok(Value::Object(attributes)) => Ok(attributes),
        _ => Err(Error::InvalidChanges),
    }
}
