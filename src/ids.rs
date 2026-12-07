/// Generates identifiers for events and for groups of related events.
pub trait AuditLogIds: Send + Sync {
    /// The ID shared by a batch or correlation scope. Defaults to `cor_` followed by a ULID.
    fn correlation_id(&self) -> String {
        format!("cor_{}", laravel::str::ulid())
    }

    /// The ID of one log. Defaults to `log_` followed by a ULID.
    fn log_id(&self) -> String {
        format!("log_{}", laravel::str::ulid())
    }
}

pub(crate) struct UlidIds;

impl AuditLogIds for UlidIds {}
