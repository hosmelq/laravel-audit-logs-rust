mod common;

use auditlog::{AttributeChanges, AuditLog, AuditLogContext, Identity, Log, LogData};
use laravel::container::Inject;
use laravel::http::Request;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test(app = common::create)]
async fn prepares_an_event_at_the_time_of_the_action(app: Application) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    let occurred: Timestamp = "2026-12-07T12:00:00Z".parse()?;
    app.travel_to(occurred);
    let prepared = audit.event("document.published").prepare().await?;
    let id = prepared.id.clone().expect("prepared ID");
    assert!(id.starts_with("log_"));
    assert_eq!(prepared.occurred_at, Some(occurred));
    app.assert_database_count("audit_logs", 0).await;

    let inserted: Timestamp = "2026-12-07T14:00:00Z".parse()?;
    app.travel_to(inserted);
    audit.record([prepared]).await?;
    let log = Log::find_or_fail(id).await?;
    assert_eq!(log.occurred_at, occurred);
    assert_eq!(log.inserted_at, inserted);
    Ok(())
}

fn small_chunks() -> Application {
    common::configure()
        .with_env("AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE", "2")
        .create()
}

#[laravel::test(app = small_chunks)]
async fn rolls_back_an_earlier_bulk_insert_when_the_next_chunk_fails(
    app: Application,
) -> laravel::Result<()> {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let audit = app.resolve::<AuditLog>().await;
    let first = audit.event("first").id("first").prepare().await?;
    let second = audit.event("second").id("second").prepare().await?;
    let duplicate = first.clone();
    let inserts = Arc::new(AtomicUsize::new(0));
    laravel::db::listen({
        let inserts = inserts.clone();
        move |query| {
            if query.sql.to_lowercase().starts_with("insert into") {
                inserts.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
    let error = audit.record([first, second, duplicate]).await.unwrap_err();
    assert!(laravel::db::is_unique_violation(&error), "{error}");
    app.assert_database_count("audit_logs", 0).await;
    assert_eq!(inserts.load(Ordering::Relaxed), 1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn records_hand_built_fields_and_generates_only_missing_values(
    app: Application,
) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    let now: Timestamp = "2026-12-07T12:00:00Z".parse()?;
    app.travel_to(now);
    let mut data = LogData::new(Identity::new("user", 42), "", "imported", "");
    data.attribute_changes = Some(AttributeChanges {
        after: Default::default(),
        before: Default::default(),
    });
    data.correlation_id = Some("  ".into());
    audit.record([data]).await?;
    let log = Log::query().first_or_fail().await?;
    assert!(log.id.starts_with("log_"));
    assert_eq!(log.occurred_at, now);
    assert_eq!(log.actor, Identity::new("user", 42));
    assert_eq!(log.bucket, "");
    assert_eq!(log.event, "imported");
    assert_eq!(log.source, "");
    assert_eq!(log.tenant_id, "");
    assert!(log.attribute_changes.is_none());
    assert!(log.correlation_id.is_none());
    Ok(())
}

struct HeaderContext;

#[async_trait::async_trait]
impl AuditLogContext for HeaderContext {
    async fn actor(&self, request: &Request) -> laravel::Result<Option<Identity>> {
        Ok(request.header("x-user").map(|id| Identity::new("user", id)))
    }

    async fn tenant(&self, request: &Request) -> laravel::Result<Option<String>> {
        Ok(request.header("x-tenant").map(str::to_owned))
    }
}

type Prepared = std::sync::Mutex<Vec<LogData>>;

fn request_host() -> Application {
    common::configure()
        .with_services(|app| {
            app.instance(Prepared::default());
            app.instance_as::<dyn AuditLogContext>(std::sync::Arc::new(HeaderContext));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get(
                    "/prepare",
                    async |audit: Inject<AuditLog>, pending: Inject<Prepared>| {
                        let captured = audit.event("reviewed").id("captured").prepare().await?;
                        let private = audit
                            .event("private")
                            .id("private")
                            .without_request_metadata()
                            .prepare()
                            .await?;
                        pending.lock().unwrap().extend([captured, private]);
                        Ok::<_, laravel::Error>("Prepared")
                    },
                );
                route.get(
                    "/record",
                    async |audit: Inject<AuditLog>, pending: Inject<Prepared>| {
                        let mut logs = std::mem::take(&mut *pending.lock().unwrap());
                        let mut manual =
                            LogData::new(Identity::new("user", 9), "security", "manual", "import");
                        manual.id = Some("manual".into());
                        let mut private = manual.clone();
                        private.id = Some("manual-private".into());
                        private.without_request_metadata = true;
                        private.remote_ip = Some("192.0.2.99".into());
                        private.user_agent = Some("Private".into());
                        logs.extend([manual, private]);
                        audit.record(logs).await?;
                        Ok::<_, laravel::Error>("Recorded")
                    },
                );
            });
        })
        .create()
}

#[laravel::test(app = request_host)]
async fn keeps_preparation_request_metadata_and_fills_hand_built_logs_at_recording(
    app: Application,
) -> laravel::Result<()> {
    app.get("/prepare")
        .with_ip([192, 0, 2, 1])
        .header("user-agent", "First")
        .await
        .assert_ok();
    app.assert_database_count("audit_logs", 0).await;
    app.get("/record")
        .with_ip([192, 0, 2, 2])
        .header("user-agent", "Second")
        .await
        .assert_ok();
    for (id, ip, agent) in [
        ("captured", Some("192.0.2.1"), Some("First")),
        ("manual", Some("192.0.2.2"), Some("Second")),
        ("manual-private", None, None),
        ("private", None, None),
    ] {
        let log = Log::find_or_fail(id).await?;
        assert_eq!(
            (log.remote_ip.as_deref(), log.user_agent.as_deref()),
            (ip, agent)
        );
    }
    Ok(())
}

#[laravel::test(app = request_host)]
async fn preserves_the_prepared_context_and_fills_a_missing_user_agent(
    app: Application,
) -> laravel::Result<()> {
    app.get("/prepare")
        .header("x-tenant", "original")
        .header("x-user", "42")
        .await
        .assert_ok();
    app.get("/record")
        .header("user-agent", "Second")
        .header("x-tenant", "different")
        .header("x-user", "87")
        .await
        .assert_ok();

    for (id, agent) in [("captured", Some("Second")), ("private", None)] {
        let log = Log::find_or_fail(id).await?;
        assert_eq!(log.actor, Identity::new("user", 42));
        assert_eq!(log.tenant_id, "original");
        assert_eq!(log.user_agent.as_deref(), agent);
    }
    let manual = Log::find_or_fail("manual").await?;
    assert_eq!(manual.actor, Identity::new("user", 9));
    assert_eq!(manual.tenant_id, "");
    Ok(())
}

#[laravel::test(app = small_chunks)]
async fn links_only_the_missing_correlation_ids_across_chunks(
    app: Application,
) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    let explicit = audit
        .event("first")
        .id("1")
        .correlation_id("mine")
        .prepare()
        .await?;
    let missing = audit.event("second").id("2").prepare().await?;
    let blank = audit
        .event("third")
        .id("3")
        .correlation_id("  ")
        .prepare()
        .await?;
    assert!(blank.correlation_id.is_none());
    audit
        .record([explicit, missing].into_iter().chain([blank]))
        .await?;
    let first = Log::find_or_fail("1").await?;
    let second = Log::find_or_fail("2").await?;
    let third = Log::find_or_fail("3").await?;
    assert_eq!(first.correlation_id.as_deref(), Some("mine"));
    let generated = second.correlation_id.expect("batch ID");
    assert!(
        generated
            .strip_prefix("cor_")
            .unwrap()
            .parse::<laravel::str::Ulid>()
            .is_ok()
    );
    assert_eq!(third.correlation_id.as_deref(), Some(generated.as_str()));
    Ok(())
}
