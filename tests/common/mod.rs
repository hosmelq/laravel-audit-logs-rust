use auditlog::AuditLogServiceProvider;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env(
            "DATABASE_URL",
            std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".into()),
        )
        .with_providers(|providers| {
            providers.add(AuditLogServiceProvider);
        })
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}
