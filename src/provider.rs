use crate::context::DefaultContext;
use crate::ids::UlidIds;
use crate::{AuditLog, AuditLogConfig, AuditLogContext, AuditLogIds, resolve_audit_log_context};
use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;
use std::sync::Arc;

laravel::db::migrations!(fn migrations = "database/migrations");

/// Installs audit logging in an application.
pub struct AuditLogServiceProvider;

impl ServiceProvider for AuditLogServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
        app.instance(AuditLog::database());
        app.instance_as::<dyn AuditLogContext>(Arc::new(DefaultContext));
        app.instance_as::<dyn AuditLogIds>(Arc::new(UlidIds));
        app.middleware()
            .append(crate::request::capture_request_metadata)
            .web(|web| {
                web.append(resolve_audit_log_context);
            });
        app.migrations().add(migrations());
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        if app.config().section::<AuditLogConfig>().chunk_size == 0 {
            return Err(laravel::abort_with(
                500,
                "AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE must be at least 1.",
            ));
        }
        Ok(())
    }
}
