mod common;

use auditlog::{AuditLog, HasAuditLogIdentity, Identity, Log, Metadata};
use laravel::container::Inject;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

struct Account(u64);

impl HasAuditLogIdentity for Account {
    fn audit_log_identity(&self) -> Identity {
        Identity::new("account", self.0)
            .name("Finance")
            .metadata(Metadata::from([("active".into(), true.into())]))
    }
}

#[laravel::test(app = common::create)]
async fn reads_back_an_explicit_event(app: Application) -> laravel::Result<()> {
    let now: Timestamp = "2026-12-07T16:23:02.098765Z".parse()?;
    app.travel_to(now);
    let account = Account(42);
    let document = Identity::new("document", "doc_9");
    let metadata = Metadata::from([
        ("approved".into(), false.into()),
        ("count".into(), 12.into()),
        ("note".into(), None::<String>.into()),
        ("ratio".into(), 0.25.into()),
        ("region".into(), "west".into()),
    ]);
    let audit = app.resolve::<AuditLog>().await;
    audit
        .event("document.published")
        .id("historical-15")
        .actor(Identity::new("user", 1))
        .actor(&account)
        .target(&document)
        .target(&account)
        .metadata(metadata.clone())
        .tenant(123)
        .description("Published by Finance")
        .bucket("security")
        .source("import")
        .occurred_at("2025-01-02T03:04:05.678923974Z".parse()?)
        .record()
        .await?;

    let log = Log::find_or_fail("historical-15").await?;
    assert_eq!(log.actor, account.audit_log_identity());
    assert_eq!(log.targets.0, [document, account.audit_log_identity()]);
    assert_eq!(log.metadata.0, metadata);
    assert_eq!(log.tenant_id, "123");
    assert_eq!(log.id, "historical-15");
    assert_eq!(log.description, "Published by Finance");
    assert_eq!(log.event, "document.published");
    assert_eq!(log.bucket, "security");
    assert_eq!(log.source, "import");
    assert_eq!(
        log.occurred_at,
        "2025-01-02T03:04:05.678923Z".parse::<Timestamp>()?
    );
    assert_eq!(log.inserted_at, now);
    Ok(())
}

fn host() -> Application {
    common::configure()
        .with_config(|config, _| {
            let audit = config.section_mut::<auditlog::AuditLogConfig>();
            audit.bucket = "operations".into();
            audit.source = "portal".into();
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/report", async |audit: Inject<AuditLog>| {
                    audit.event("report.viewed").record().await?;
                    Ok::<_, laravel::Error>("Report")
                });
            });
        })
        .create()
}

#[laravel::test(app = host)]
async fn a_handler_records_an_event_with_defaults(app: Application) -> laravel::Result<()> {
    let now: Timestamp = "2026-12-07T16:23:02.123456Z".parse()?;
    app.travel_to(now);
    app.get("/report").with_ip([192, 0, 2, 1]).await.assert_ok();
    let log = Log::query().first_or_fail().await?;
    let ulid = log.id.strip_prefix("log_").expect("log ID prefix");
    assert!(ulid.parse::<laravel::str::Ulid>().is_ok());
    assert_eq!(log.actor, Identity::new("system", "system").name("System"));
    assert_eq!(log.bucket, "operations");
    assert_eq!(log.source, "portal");
    assert_eq!(log.description, "");
    assert_eq!(log.tenant_id, "");
    assert!(log.metadata.is_empty());
    assert!(log.targets.is_empty());
    assert_eq!(log.occurred_at, now);
    assert_eq!(log.inserted_at, now);
    assert_eq!(log.attribute_changes, None);
    assert_eq!(log.correlation_id, None);
    assert_eq!(log.expires_at, None);
    assert_eq!(log.remote_ip.as_deref(), Some("192.0.2.1"));
    assert_eq!(log.user_agent, None);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn invalid_actors_and_targets_fail_without_writing(app: Application) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    for invalid in [Identity::new("", "42"), Identity::new("user", "")] {
        for event in [
            audit.event("invalid").actor(&invalid),
            audit
                .event("invalid")
                .target(Identity::new("document", 9))
                .target(&invalid),
        ] {
            let error = event.record().await.unwrap_err();
            assert!(matches!(
                error.downcast_ref::<auditlog::Error>(),
                Some(auditlog::Error::InvalidIdentity)
            ));
        }
    }
    app.assert_database_count("audit_logs", 0).await;
    Ok(())
}

#[laravel::test(app = common::create)]
async fn filters_stored_events_by_tenant_actor_and_json_fields(
    app: Application,
) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    for (id, tenant, region, document) in [
        ("match", 42, "west", 9),
        ("other-tenant", 7, "west", 9),
        ("other-region", 42, "east", 9),
        ("other-document", 42, "west", 3),
    ] {
        audit
            .event("document.published")
            .id(id)
            .tenant(tenant)
            .actor(Account(12))
            .target(Identity::new("document", document))
            .metadata(Metadata::from([("region".into(), region.into())]))
            .record()
            .await?;
    }

    let ids = Log::query()
        .filter(Log::tenant_id.eq("42") & Log::actor.id.eq("12"))
        .filter(Log::metadata.path("region").eq("west"))
        .filter(Log::targets.path("[0]->id").eq("9"))
        .pluck(Log::id)
        .await?;
    assert_eq!(ids, ["match"]);
    Ok(())
}

fn retained() -> Application {
    common::configure()
        .with_env("AUDIT_LOG_RETENTION_DAYS", "30")
        .create()
}

#[laravel::test(app = retained)]
async fn retention_starts_when_the_event_occurs(app: Application) -> laravel::Result<()> {
    app.resolve::<AuditLog>()
        .await
        .event("imported")
        .id("old")
        .occurred_at("2024-02-01T01:02:03.123456Z".parse()?)
        .record()
        .await?;
    assert_eq!(
        Log::find_or_fail("old").await?.expires_at,
        Some("2024-03-02T01:02:03.123456Z".parse()?)
    );
    Ok(())
}
