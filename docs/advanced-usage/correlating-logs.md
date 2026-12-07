---
title: "Batching and Correlating Logs"
description: "Record events in one transaction and link related events across calls."
weight: 2
---

## Record a batch

Pass any iterator of `LogData` values to `record`. A batch uses a single transaction. Large batches use several inserts, each containing at most `AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE` rows (500 by default). If any insert fails, the transaction rolls back every chunk.

```rust
use auditlog::AuditLog;

pub async fn publish(audit: &AuditLog) -> laravel::Result<()> {
    let published = audit.event("document.published").tenant(42).prepare().await?;
    let notified = audit.event("subscriber.notified").tenant(42).prepare().await?;
    audit.record([published, notified]).await
}
```

In a batch of two or more, events missing a correlation ID share a generated ID with the prefix `cor_` followed by a ULID. A single event gets no automatic batch ID. Set `correlation_id("import-42")` on an event to keep its own ID. Empty and whitespace-only values count as missing.

## Correlate separate calls

Use `correlate` to generate a shared ID for events recorded during a future. Use `correlate_with` to supply an ID, such as the request ID. Both return the future's result. Each recording call still uses its own transaction.

```rust
use auditlog::AuditLog;

pub async fn publish(audit: &AuditLog, request_id: &str) -> laravel::Result<()> {
    audit.correlate_with(request_id, async {
        audit.event("document.published").record().await?;
        audit.event("subscriber.notified").record().await
    }).await
}
```

The innermost scope supplies the ID for single events and batches recorded inside it. An event with its own correlation ID keeps it. When the future finishes or returns an error, the enclosing scope resumes. A blank chosen ID runs the future in the current scope.

A scope belongs to the current task. Synchronously dispatched jobs run inline and share its ID. Spawned tasks and jobs processed by a queue worker run outside it.
