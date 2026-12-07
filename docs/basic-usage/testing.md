---
title: "Testing Audit Logs"
description: "Record audit events in memory and assert what your application recorded."
weight: 4
---

Install an in-memory fake with `app.swap(AuditLog::fake())` before running the code under test. Handlers, jobs, and commands in that application receive the same fake. For example, if publishing a document records a publication and a notification in one batch, you can test both through the route.

```rust
use auditlog::{AuditLog, AuditLogServiceProvider};
use laravel::container::Inject;
use laravel::testing::prelude::*;

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| { providers.add(AuditLogServiceProvider); })
        .with_routing(|routing, _| {
            routing.api(|routes| {
                routes.post("/documents/42/publish", async |audit: Inject<AuditLog>| {
                    let published = audit.event("document.published").tenant(7).prepare().await?;
                    let sent = audit.event("notification.sent").prepare().await?;
                    audit.record([published, sent]).await?;
                    Ok::<_, laravel::Error>("Published")
                });
            });
        })
        .create()
}

#[laravel::test(app = create)]
async fn publishing_records_both_events(app: Application) {
    let audit = app.swap(AuditLog::fake());
    audit.assert_nothing_recorded();

    app.post("/api/documents/42/publish").await.assert_ok();

    audit.assert_recorded("document.published");
    audit.assert_recorded_times("notification.sent", 1);
    audit.assert_not_recorded("document.archived");
    audit.assert_recorded_where("document.published", |log| log.tenant_id == "7");
    audit.assert_not_recorded_where("document.published", |log| log.tenant_id.is_empty());
    audit.assert_recorded_in_correlation(&["document.published", "notification.sent"]);

    let logs = audit.recorded();
    assert_eq!(logs[0].event, "document.published");
    assert_eq!(logs[1].event, "notification.sent");
}
```

Every assertion about a specific event takes its name, even when you supply a predicate. The predicate receives a `&LogData` for that event. The count assertion takes an exact count. Use `recorded()` to get a snapshot of every log in recording order and make your own assertions across events.

The correlation assertion requires at least one event name. It succeeds when one correlation ID appears on records for every listed event. It ignores logs without a correlation ID. Failed assertions list the recorded event names. Calling an assertion or `recorded()` on the database service panics with `AuditLog is not faked`.

The fake uses the application's defaults, configured ID generators, [resolved actor and tenant](../advanced-usage/configuring-context), and [request metadata](recording-events#request-metadata). Recording applies the same [correlation](../advanced-usage/correlating-logs) and [redaction rules](../advanced-usage/redacting-sensitive-data) as a database write. The fake ignores retention and storage settings.
