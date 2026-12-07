mod common;

use auditlog::AuditLogConfig;
use laravel::testing::prelude::*;

#[laravel::test(app = common::create)]
async fn discovers_the_default_configuration(app: Application) {
    let config = app.config().section::<AuditLogConfig>();
    assert_eq!(config.bucket, "application");
    assert!(config.capture_remote_ip);
    assert!(config.capture_user_agent);
    assert_eq!(config.chunk_size, 500);
    assert_eq!(config.connection, None);
    assert!(config.redaction_exclude.is_empty());
    assert!(config.redaction_mask.is_empty());
    assert_eq!(config.redaction_replacement, "[REDACTED]");
    assert_eq!(config.retention_days, None);
    assert_eq!(config.source, "platform");
    assert_eq!(config.table, "audit_logs");
}

#[test]
fn accepts_environment_overrides() {
    let app = common::configure()
        .with_envs([
            ("AUDIT_LOG_DEFAULTS_BUCKET", "security"),
            ("AUDIT_LOG_DEFAULTS_SOURCE", "worker"),
            ("AUDIT_LOG_REDACTION_EXCLUDE", "password,token"),
            ("AUDIT_LOG_REDACTION_MASK", "address,email"),
            ("AUDIT_LOG_REDACTION_REPLACEMENT", "***"),
            ("AUDIT_LOG_REQUEST_CAPTURE_REMOTE_IP", "false"),
            ("AUDIT_LOG_REQUEST_CAPTURE_USER_AGENT", "false"),
            ("AUDIT_LOG_RETENTION_DAYS", "0"),
            ("AUDIT_LOG_STORAGE_CONNECTION", "archive"),
            ("AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE", "3"),
            ("AUDIT_LOG_STORAGE_TABLE", "history"),
        ])
        .create();
    let config = app.config().section::<AuditLogConfig>();
    assert_eq!(config.bucket, "security");
    assert!(!config.capture_remote_ip);
    assert!(!config.capture_user_agent);
    assert_eq!(config.chunk_size, 3);
    assert_eq!(config.connection.as_deref(), Some("archive"));
    assert_eq!(config.redaction_exclude, ["password", "token"]);
    assert_eq!(config.redaction_mask, ["address", "email"]);
    assert_eq!(config.redaction_replacement, "***");
    assert_eq!(config.retention_days, Some(0));
    assert_eq!(config.source, "worker");
    assert_eq!(config.table, "history");
}

#[test]
fn malformed_settings_fail_application_creation() {
    for (key, value) in [
        ("AUDIT_LOG_REQUEST_CAPTURE_REMOTE_IP", "sometimes"),
        ("AUDIT_LOG_REQUEST_CAPTURE_USER_AGENT", "sometimes"),
        ("AUDIT_LOG_RETENTION_DAYS", "-1"),
        ("AUDIT_LOG_RETENTION_DAYS", "thirty"),
        ("AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE", "many"),
    ] {
        let error = common::configure()
            .with_env(key, value)
            .try_create()
            .expect_err("invalid configuration");
        assert!(error.to_string().contains(key), "{error}");
    }
}

#[laravel::test]
async fn a_zero_chunk_size_stops_boot() {
    let result = common::configure()
        .with_env("AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE", "0")
        .create()
        .boot()
        .await;
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE")
    );
}
