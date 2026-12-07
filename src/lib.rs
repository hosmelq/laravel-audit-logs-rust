//! Record and query audit events in Laravel Rust applications.

mod changes;
mod config;
mod context;
mod data;
mod error;
mod identity;
mod ids;
mod log;
mod metadata;
mod provider;
mod prune;
mod request;
mod service;

pub use changes::AttributeChanges;
pub use config::AuditLogConfig;
pub use context::AuditLogContext;
pub use data::LogData;
pub use error::Error;
pub use identity::{HasAuditLogIdentity, Identity};
pub use ids::AuditLogIds;
pub use log::Log;
pub use metadata::{Metadata, MetadataValue};
pub use provider::AuditLogServiceProvider;
pub use request::resolve_audit_log_context;
pub use service::{AuditLog, PendingLog};

#[cfg(doctest)]
mod guides {
    #[doc = include_str!("../docs/configuration.md")]
    struct Configuration;

    #[doc = include_str!("../docs/advanced-usage/configuring-context.md")]
    struct ConfiguringContext;

    #[doc = include_str!("../docs/advanced-usage/correlating-logs.md")]
    struct CorrelatingLogs;

    #[doc = include_str!("../docs/basic-usage/identities.md")]
    struct Identities;

    #[doc = include_str!("../docs/installation.md")]
    struct Installation;

    #[doc = include_str!("../docs/advanced-usage/querying-logs.md")]
    struct QueryingLogs;

    #[doc = include_str!("../docs/basic-usage/recording-changes.md")]
    struct RecordingChanges;

    #[doc = include_str!("../docs/basic-usage/recording-events.md")]
    struct RecordingEvents;

    #[doc = include_str!("../docs/basic-usage/testing.md")]
    struct Testing;
}
