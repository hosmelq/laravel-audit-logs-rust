use crate::{AttributeChanges, Identity, Metadata};
use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;

/// An audit event stored on the default connection.
#[model(table = "audit_logs")]
pub struct Log {
    pub id: String,
    #[embed]
    pub actor: Identity,
    pub attribute_changes: Option<AttributeChanges>,
    pub bucket: String,
    pub correlation_id: Option<String>,
    pub description: String,
    pub event: String,
    pub expires_at: Option<Timestamp>,
    pub inserted_at: Timestamp,
    pub metadata: Json<Metadata>,
    pub occurred_at: Timestamp,
    pub remote_ip: Option<String>,
    pub source: String,
    pub targets: Json<Vec<Identity>>,
    pub tenant_id: String,
    pub user_agent: Option<String>,
}
