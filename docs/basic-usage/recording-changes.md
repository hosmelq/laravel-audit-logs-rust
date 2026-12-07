---
title: "Recording Attribute Changes"
description: "Compare two snapshots and read the attributes that changed."
weight: 3
---

Pass maps or serializable structs to `changes(before, after)`. Both snapshots must serialize to JSON objects. If either fails to do so, `prepare()` and `record()` return `Error::InvalidChanges`.

```rust
use auditlog::{AuditLog, Log};
use serde_json::json;

pub async fn publish(audit: &AuditLog) -> laravel::Result<()> {
    audit.event("document.published")
        .id("publication-42")
        .changes(
            json!({"status": "draft", "title": "Release notes"}),
            json!({"published": true, "status": "public", "title": "Release notes"}),
        )
        .record()
        .await?;

    let log = Log::find_or_fail("publication-42").await?;
    let changes = log.attribute_changes.unwrap();
    assert_eq!(changes.before["status"], "draft");
    assert_eq!(changes.after["published"], true);
    assert!(!changes.before.contains_key("published"));
    assert!(!changes.after.contains_key("title"));
    Ok(())
}
```

Comparison is strict. An integer differs from its string or floating-point equivalent, zero differs from false, and an empty string differs from null. A missing key differs from a key with a null value. Added and removed attributes appear only on the side where they exist.

Nested arrays and objects are compared as a whole. If any part differs, both maps contain the complete nested value. When the snapshots match, the column stores SQL null and the model returns `None`, just as it does when you omit `changes()`.

## Redact changes

[Redaction rules](../advanced-usage/redacting-sensitive-data) apply after comparing the snapshots. A masked attribute keeps its name on each side where it appeared, even if both stored values become the same replacement string. Excluded attributes disappear from both sides. If every change is excluded, the column stores SQL null.
