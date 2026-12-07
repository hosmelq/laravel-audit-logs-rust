mod common;

use auditlog::{AuditLog, AuditLogIds, Identity, Log, LogData};
use laravel::testing::prelude::*;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Default)]
struct CustomIds(AtomicUsize);

impl AuditLogIds for CustomIds {
    fn correlation_id(&self) -> String {
        format!("group-{}", self.0.fetch_add(1, Ordering::Relaxed))
    }

    fn log_id(&self) -> String {
        format!("entry-{}", self.0.fetch_add(1, Ordering::Relaxed))
    }
}

fn custom_ids() -> Application {
    common::configure()
        .with_services(|app| {
            app.instance_as::<dyn AuditLogIds>(Arc::new(CustomIds::default()));
        })
        .create()
}

#[laravel::test(app = custom_ids)]
async fn uses_the_applications_id_generators_for_preparation_and_batches(
    app: Application,
) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    let prepared = audit.event("prepared").prepare().await?;
    let prepared_id = prepared.id.clone().unwrap();
    assert!(prepared_id.starts_with("entry-"));
    let manual = LogData::new(Identity::new("user", 9), "security", "manual", "import");
    audit.record([prepared, manual]).await?;
    let first = Log::find_or_fail(prepared_id).await?;
    let second = Log::query()
        .filter(Log::event.eq("manual"))
        .first_or_fail()
        .await?;
    assert!(second.id.starts_with("entry-"));
    assert!(
        first
            .correlation_id
            .as_deref()
            .unwrap()
            .starts_with("group-")
    );
    assert_eq!(first.correlation_id, second.correlation_id);
    Ok(())
}

#[laravel::test(app = custom_ids)]
async fn keeps_the_innermost_scope_and_restores_it_after_an_error(
    app: Application,
) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    let result = audit
        .correlate_with("request-42", async {
            let inner = audit
                .correlate(async {
                    audit.event("inner").id("inner").record().await?;
                    Err::<(), _>(laravel::abort_with(409, "conflict"))
                })
                .await;
            assert!(inner.unwrap_err().to_string().contains("conflict"));

            let outer = audit.event("outer").id("outer").prepare().await?;
            let blank = audit
                .event("blank")
                .id("blank")
                .correlation_id(" ")
                .prepare()
                .await?;
            let explicit = audit
                .event("explicit")
                .id("explicit")
                .correlation_id("my-operation")
                .prepare()
                .await?;
            audit
                .correlate_with(" \t ", audit.record([outer, blank, explicit]))
                .await?;
            Ok(42)
        })
        .await?;
    assert_eq!(result, 42);

    let outside = audit.event("outside").id("outside").record();
    audit.correlate_with("", outside).await?;
    let inner = Log::find_or_fail("inner").await?;
    assert!(
        inner
            .correlation_id
            .as_deref()
            .unwrap()
            .starts_with("group-")
    );
    for (id, expected) in [
        ("outer", Some("request-42")),
        ("blank", Some("request-42")),
        ("explicit", Some("my-operation")),
        ("outside", None),
    ] {
        assert_eq!(
            Log::find_or_fail(id).await?.correlation_id.as_deref(),
            expected
        );
    }
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_scope_links_separate_record_calls(app: Application) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    audit
        .correlate(async {
            audit.event("first").id("first").record().await?;
            audit.event("second").id("second").record().await
        })
        .await?;
    let first = Log::find_or_fail("first").await?.correlation_id.unwrap();
    assert!(first.starts_with("cor_"));
    assert_eq!(
        Log::find_or_fail("second").await?.correlation_id,
        Some(first)
    );
    Ok(())
}
