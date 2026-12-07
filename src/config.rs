use laravel::config::Section;
use laravel::db;

/// The audit log settings discovered by the package provider.
#[derive(Clone, Debug, Section)]
pub struct AuditLogConfig {
    #[env("AUDIT_LOG_DEFAULTS_BUCKET", default = "application")]
    pub bucket: String,
    #[env("AUDIT_LOG_REQUEST_CAPTURE_REMOTE_IP", default = true)]
    pub capture_remote_ip: bool,
    #[env("AUDIT_LOG_REQUEST_CAPTURE_USER_AGENT", default = true)]
    pub capture_user_agent: bool,
    #[env("AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE", default = 500)]
    pub chunk_size: usize,
    #[env("AUDIT_LOG_STORAGE_CONNECTION")]
    pub connection: Option<String>,
    #[env("AUDIT_LOG_REDACTION_EXCLUDE", separator = ",")]
    pub redaction_exclude: Vec<String>,
    #[env("AUDIT_LOG_REDACTION_MASK", separator = ",")]
    pub redaction_mask: Vec<String>,
    #[env("AUDIT_LOG_REDACTION_REPLACEMENT", default = "[REDACTED]")]
    pub redaction_replacement: String,
    #[env("AUDIT_LOG_RETENTION_DAYS")]
    pub retention_days: Option<u32>,
    #[env("AUDIT_LOG_DEFAULTS_SOURCE", default = "platform")]
    pub source: String,
    #[env("AUDIT_LOG_STORAGE_TABLE", default = "audit_logs")]
    pub table: String,
}

impl AuditLogConfig {
    /// Return whether to retain the key, replacing its value when masked.
    pub(crate) fn keep_redacted<T: From<String>>(&self, key: &String, value: &mut T) -> bool {
        if self.redaction_exclude.contains(key) {
            return false;
        }
        if self.redaction_mask.contains(key) {
            *value = self.redaction_replacement.clone().into();
        }
        true
    }

    pub(crate) fn storage_connection(&self) -> laravel::Result<db::Connection> {
        match &self.connection {
            Some(name) => db::connection(name),
            None => db::default_connection(),
        }
    }
}
