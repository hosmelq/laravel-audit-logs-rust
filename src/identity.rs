use crate::Metadata;
use laravel::db::{Embed, Json};
use serde::{Deserialize, Serialize};

/// The identity of an actor or target at the time of an event.
#[derive(Clone, Debug, Deserialize, Embed, PartialEq, Serialize)]
pub struct Identity {
    pub id: String,
    pub metadata: Json<Metadata>,
    pub name: Option<String>,
    pub r#type: String,
}

impl Identity {
    /// Create an identity with a type and an ID.
    pub fn new(r#type: impl Into<String>, id: impl ToString) -> Self {
        Self {
            id: id.to_string(),
            metadata: Json(Metadata::new()),
            name: None,
            r#type: r#type.into(),
        }
    }

    /// Replace the identity's metadata.
    pub fn metadata(mut self, metadata: Metadata) -> Self {
        self.metadata = Json(metadata);
        self
    }

    /// Set the display name.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Implement this trait to pass an application value to the event builder.
pub trait HasAuditLogIdentity {
    /// The identity to store for this value.
    fn audit_log_identity(&self) -> Identity;
}

impl HasAuditLogIdentity for Identity {
    fn audit_log_identity(&self) -> Identity {
        self.clone()
    }
}

impl<T: HasAuditLogIdentity + ?Sized> HasAuditLogIdentity for &T {
    fn audit_log_identity(&self) -> Identity {
        T::audit_log_identity(self)
    }
}
