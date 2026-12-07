use serde::{Deserialize, Serialize};
use serde_json::Number;
use std::collections::BTreeMap;

/// Event, actor, or target metadata. Each value is one JSON scalar.
///
/// ```compile_fail
/// use auditlog::Metadata;
/// let _ = Metadata::from([("nested".into(), vec![1, 2].into())]);
/// ```
pub type Metadata = BTreeMap<String, MetadataValue>;

/// A scalar stored in an audit metadata object.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
pub enum MetadataValue {
    Boolean(bool),
    Null,
    Number(Number),
    String(String),
}

macro_rules! from_integer {
    ($($ty:ty),+ $(,)?) => {$(
        impl From<$ty> for MetadataValue {
            fn from(value: $ty) -> Self {
                Self::Number(value.into())
            }
        }
    )+};
}

from_integer!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl From<f64> for MetadataValue {
    fn from(value: f64) -> Self {
        Number::from_f64(value).map_or(Self::Null, Self::Number)
    }
}

impl From<f32> for MetadataValue {
    fn from(value: f32) -> Self {
        f64::from(value).into()
    }
}

impl From<bool> for MetadataValue {
    fn from(value: bool) -> Self {
        Self::Boolean(value)
    }
}

impl From<String> for MetadataValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for MetadataValue {
    fn from(value: &str) -> Self {
        Self::String(value.into())
    }
}

impl<T: Into<MetadataValue>> From<Option<T>> for MetadataValue {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}
