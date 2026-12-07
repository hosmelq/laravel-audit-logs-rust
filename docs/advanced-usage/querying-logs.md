---
title: "Querying Logs"
description: "Filter audit events by tenant, actor, and JSON metadata with the Log model."
weight: 4
---

Use `auditlog::Log` to read from `audit_logs` on the default connection. Retrieve a known ID with `Log::find_or_fail(id)`, or use a model query to filter and order the history.

```rust
use auditlog::Log;

pub async fn recent_publications(tenant: &str) -> laravel::Result<Vec<Log>> {
    Log::query()
        .filter(Log::tenant_id.eq(tenant) & Log::event.eq("document.published"))
        .filter(Log::metadata.path("region").eq("west"))
        .order_by(Log::occurred_at.desc())
        .limit(25)
        .get()
        .await
}
```

The model exposes the actor as an `Identity`. Its targets are a JSON list of identities in recording order. Access `log.actor.id`, iterate over `log.targets.iter()`, or read `log.metadata.get("region")` directly. For paginated history, use the model query's `paginate` method.

For events with changed attributes, `log.attribute_changes` contains the `before` and `after` maps described in [Recording Attribute Changes](../basic-usage/recording-changes).

## Custom storage and models

The table and connection of a Laravel Rust model are fixed at compile time. If you change either [storage setting](../configuration#storage), declare an application model for that location. Include the columns your query needs. You can add scopes and relationships directly to this model without registering it with the package.

For example, an application with `history` and `tenants` on the `archive` connection can list publication events and load their tenants. This example assumes every publication event references an existing tenant.

```rust
use laravel::db::Condition;
use laravel::model::{BelongsTo, model};

#[model(connection = "archive", table = "tenants")]
pub struct Tenant {
    pub id: String,
    pub name: String,
}

#[model(connection = "archive", table = "history")]
pub struct History {
    pub id: String,
    pub event: String,
    pub tenant_id: String,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
}

impl History {
    pub fn for_event(event: &str) -> Condition {
        History::event.eq(event)
    }
}

pub async fn publications() -> laravel::Result<Vec<History>> {
    History::query()
        .filter(History::for_event("document.published"))
        .with(History::tenant)
        .get()
        .await
}
```

For a count or another query that does not need a model, use the query builder on the configured connection. Use `db::table("history")` for a renamed table on the default connection.

```rust
use laravel::db::{self, col};

pub async fn publication_count() -> laravel::Result<u64> {
    db::connection("archive")?
        .table("history")
        .filter(col("event").eq("document.published"))
        .count()
        .await
}
```
