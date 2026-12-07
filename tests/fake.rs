mod common;

use auditlog::{
    AuditLog, AuditLogContext, AuditLogIds, AuditLogServiceProvider, Identity, LogData, Metadata,
};
use laravel::container::Inject;
use laravel::http::Request;
use laravel::testing::prelude::*;
use std::sync::Arc;

#[laravel::test(app = common::create)]
async fn swapping_the_service_records_in_call_order_without_writing(
    app: Application,
) -> laravel::Result<()> {
    let fake = app.swap(AuditLog::fake());
    let audit = app.resolve::<AuditLog>().await;
    audit.event("document.created").record().await?;
    audit.event("document.published").record().await?;

    let recorded = fake.recorded();
    assert_eq!(
        recorded
            .iter()
            .map(|log| log.event.as_str())
            .collect::<Vec<_>>(),
        ["document.created", "document.published"]
    );
    assert!(recorded.iter().all(|log| log.correlation_id.is_none()));
    app.assert_database_count("audit_logs", 0).await;
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_standalone_fake_keeps_its_own_events(app: Application) -> laravel::Result<()> {
    let fake = AuditLog::fake();
    fake.event("document.created").record().await?;
    fake.assert_recorded("document.created");
    app.assert_database_count("audit_logs", 0).await;
    Ok(())
}

struct CurrentUser;

#[async_trait::async_trait]
impl AuditLogContext for CurrentUser {
    async fn actor(&self, _: &Request) -> laravel::Result<Option<Identity>> {
        Ok(Some(Identity::new("user", 42)))
    }

    async fn tenant(&self, _: &Request) -> laravel::Result<Option<String>> {
        Ok(Some("team-7".into()))
    }
}

struct CustomIds;

impl AuditLogIds for CustomIds {
    fn correlation_id(&self) -> String {
        "group-7".into()
    }

    fn log_id(&self) -> String {
        "entry-7".into()
    }
}

fn without_storage() -> Application {
    let fake = AuditLog::fake();
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("AUDIT_LOG_DEFAULTS_BUCKET", "security"),
            ("AUDIT_LOG_DEFAULTS_SOURCE", "portal"),
            ("AUDIT_LOG_REDACTION_EXCLUDE", "token"),
            ("AUDIT_LOG_REDACTION_MASK", "email"),
            ("AUDIT_LOG_RETENTION_DAYS", "4294967295"),
            ("AUDIT_LOG_STORAGE_CONNECTION", "unconfigured"),
        ])
        .with_providers(|providers| {
            providers.add(AuditLogServiceProvider);
        })
        .with_services(|services| {
            services.instance_as::<dyn AuditLogContext>(Arc::new(CurrentUser));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/publish", async |audit: Inject<AuditLog>| {
                    let published = audit
                        .event("document.published")
                        .metadata(Metadata::from([(
                            "email".into(),
                            "user@example.com".into(),
                        )]))
                        .changes(json!({"token": "old"}), json!({"token": "new"}))
                        .prepare()
                        .await?;
                    let mut manual = LogData::new(
                        Identity::new("job", 1),
                        "jobs",
                        "notification.sent",
                        "queue",
                    );
                    manual.id = Some("notification-1".into());
                    manual.without_request_metadata = true;
                    audit.record([published, manual]).await?;
                    Ok::<_, laravel::Error>("Published")
                });
            });
        })
        .create();
    app.swap(fake);
    app
}

#[laravel::test(app = without_storage)]
async fn records_resolved_request_data_and_redacts_the_batch_without_storage(app: Application) {
    let fake = app.resolve::<AuditLog>().await;
    app.swap_as::<dyn AuditLogIds>(Arc::new(CustomIds));
    app.get("/publish")
        .with_ip([192, 0, 2, 7])
        .header("user-agent", "Browser")
        .await
        .assert_ok();
    let logs = fake.recorded();
    let [published, manual] = logs.as_slice() else {
        panic!("expected the publication and its notification")
    };
    assert_eq!(published.event, "document.published");
    assert_eq!(published.bucket, "security");
    assert_eq!(published.source, "portal");
    assert_eq!(published.actor, Identity::new("user", 42));
    assert_eq!(published.tenant_id, "team-7");
    assert_eq!(published.remote_ip.as_deref(), Some("192.0.2.7"));
    assert_eq!(published.user_agent.as_deref(), Some("Browser"));
    assert_eq!(published.id.as_deref(), Some("entry-7"));
    assert_eq!(json!(published.metadata), json!({"email": "[REDACTED]"}));
    assert_eq!(published.attribute_changes, None);
    assert_eq!(published.correlation_id.as_deref(), Some("group-7"));
    assert_eq!(manual.correlation_id, published.correlation_id);
    assert_eq!(manual.id.as_deref(), Some("notification-1"));
    assert_eq!(manual.actor, Identity::new("job", 1));
    assert_eq!((&manual.remote_ip, &manual.user_agent), (&None, &None));
}

fn assert_panics_with<T>(check: impl FnOnce() -> T, fragments: &[&str]) {
    let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(check)) else {
        panic!("assertion should fail")
    };
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .expect("panic message");
    for fragment in fragments {
        assert!(
            message.contains(fragment),
            "expected {fragment:?} in {message:?}"
        );
    }
}

#[laravel::test(app = common::create)]
async fn assertions_match_the_named_event_and_report_recorded_names(
    app: Application,
) -> laravel::Result<()> {
    let fake = app.swap(AuditLog::fake());
    fake.assert_nothing_recorded();
    fake.event("published").tenant(7).record().await?;
    fake.event("published").tenant(8).record().await?;
    fake.event("sent").tenant(9).record().await?;

    fake.assert_recorded("published");
    fake.assert_recorded_times("published", 2);
    fake.assert_not_recorded("archived");
    fake.assert_recorded_where("published", |log| log.tenant_id == "8");
    fake.assert_not_recorded_where("published", |log| log.tenant_id == "9");

    let names = &["published", "sent"];
    assert_panics_with(
        || fake.assert_recorded("archived"),
        &["archived", "published", "sent"],
    );
    assert_panics_with(
        || fake.assert_recorded_where("published", |log| log.tenant_id == "9"),
        names,
    );
    assert_panics_with(|| fake.assert_recorded_times("published", 3), names);
    assert_panics_with(|| fake.assert_not_recorded("published"), names);
    assert_panics_with(
        || fake.assert_not_recorded_where("published", |log| log.tenant_id == "7"),
        names,
    );
    assert_panics_with(|| fake.assert_nothing_recorded(), names);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn correlations_require_every_named_event_in_one_nonempty_group(
    app: Application,
) -> laravel::Result<()> {
    let fake = app.swap(AuditLog::fake());
    fake.event("published").record().await?;
    fake.event("sent").record().await?;
    fake.event("published")
        .correlation_id("other")
        .record()
        .await?;
    fake.event("sent")
        .correlation_id("delivery")
        .record()
        .await?;
    assert_panics_with(
        || fake.assert_recorded_in_correlation(&["published", "sent"]),
        &["published", "sent"],
    );
    assert_panics_with(
        || fake.assert_recorded_in_correlation(&[]),
        &["at least one", "published", "sent"],
    );
    fake.correlate_with("delivery", fake.event("published").record())
        .await?;
    fake.assert_recorded_in_correlation(&["published", "sent"]);
    assert_panics_with(
        || fake.assert_recorded_in_correlation(&["sent", "missing"]),
        &["missing", "published", "sent"],
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_database_service_explains_that_it_was_not_faked(app: Application) {
    let audit = app.resolve::<AuditLog>().await;
    let message = &["AuditLog is not faked"];
    assert_panics_with(|| audit.assert_not_recorded("sent"), message);
    assert_panics_with(
        || audit.assert_not_recorded_where("sent", |_| true),
        message,
    );
    assert_panics_with(|| audit.assert_nothing_recorded(), message);
    assert_panics_with(|| audit.assert_recorded("sent"), message);
    assert_panics_with(|| audit.assert_recorded_in_correlation(&[]), message);
    assert_panics_with(|| audit.assert_recorded_times("sent", 1), message);
    assert_panics_with(|| audit.assert_recorded_where("sent", |_| true), message);
    assert_panics_with(|| audit.recorded(), message);
}
