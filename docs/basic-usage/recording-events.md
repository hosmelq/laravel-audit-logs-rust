---
title: "Recording Events"
description: "Capture the event name, identities, metadata, and time of an action."
weight: 1
---

Receive the audit service through the container. Name the event, set its attributes, and await `record()` to write it.

```rust
use auditlog::{AuditLog, Identity, Metadata};
use laravel::container::Inject;

pub async fn publish(audit: Inject<AuditLog>) -> laravel::Result<()> {
    audit.event("document.published")
        .tenant(42)
        .actor(Identity::new("user", 7).name("Jane"))
        .target(Identity::new("document", "doc_9"))
        .description("Published the first revision")
        .metadata(Metadata::from([("revision".into(), 1.into())]))
        .bucket("editorial")
        .source("dashboard")
        .record()
        .await
}
```

Metadata maps string keys to strings, integers, floats, booleans, or null. Use a typed `None` such as `None::<String>.into()` for null.

Events use the actor and tenant from the [audit context](../advanced-usage/configuring-context) unless you set them explicitly. Without a resolved actor, the actor has type `system`, ID `system`, and name `System`. Without a resolved tenant, the tenant is an empty string. The description defaults to an empty string. The bucket and source come from [Configuration](../configuration).

For a historical import, set `id` and `occurred_at` explicitly. Otherwise the recorder generates an ID with the prefix `log_` followed by a ULID and takes the occurrence time when the event is prepared or recorded. The separate `inserted_at` field always records the write time. Both use the database connection's time precision, which defaults to microseconds.

To include previous and current attribute values, see [Recording Attribute Changes](recording-changes).

## Request metadata

The provider appends global middleware after the framework's host and CORS checks. During any HTTP request, events capture the client IP from `Request::ip()` and the `User-Agent` header when present. Configure trusted proxies in the application so Laravel can identify the client behind a load balancer.

Pass an `IpAddr` or a string to `remote_ip` to set the address explicitly. Use `user_agent("Importer")` to override the user agent. Call `without_request_metadata()` to omit both fields, including explicit values, regardless of call order. The [configuration flags](../configuration) control automatic capture independently.

Jobs dispatched synchronously with `dispatch_sync()` or the `sync` connection run inline and see the request values. Commands, spawned tasks, and jobs processed by a queue worker capture neither field. The middleware keeps the values in the request task and leaves them out of queue payloads.

## Prepare and record data objects

Call `prepare().await` to obtain a `LogData` without writing a row. Preparation assigns the ID and occurrence time and captures the actor, tenant, client IP, and user agent. Recording it later preserves those values and fills any missing client IP or user agent from the current request unless the event opted out.

You can also construct a `LogData` with its actor, bucket, event, and source. The recorder uses those values directly and generates a missing ID or occurrence time at recording. It fills missing request fields from the current request. Set `without_request_metadata` to `true` to clear both fields, including explicit values.

```rust
use auditlog::{AuditLog, Identity, LogData};

pub async fn import(audit: &AuditLog) -> laravel::Result<()> {
    let mut imported = LogData::new(Identity::new("user", 7), "editorial", "document.imported", "archive");
    imported.tenant_id = "org_42".into();
    imported.targets.push(Identity::new("document", "doc_9"));
    audit.record([imported]).await
}
```

See [Batching and Correlating Logs](../advanced-usage/correlating-logs) to record several events together.

## Customize generated IDs

Implement `AuditLogIds` and bind it in `with_services` to replace either generator. Each method defaults to a prefixed ULID. Explicit IDs keep their original value.

```rust
use auditlog::{AuditLogIds, AuditLogServiceProvider};
use laravel::Application;
use std::sync::Arc;

struct UuidIds;

impl AuditLogIds for UuidIds {
    fn correlation_id(&self) -> String {
        format!("operation-{}", laravel::str::uuid7())
    }

    fn log_id(&self) -> String {
        laravel::str::uuid7().to_string()
    }
}

let app = Application::configure()
    .with_providers(|providers| { providers.add(AuditLogServiceProvider); })
    .with_services(|app| { app.instance_as::<dyn AuditLogIds>(Arc::new(UuidIds)); });
```
