---
title: "Actors and Targets"
description: "Describe an application type once and reuse its identity across events."
weight: 2
---

Each event has one actor and an ordered list of targets. Calling `actor` again replaces the previous actor. Each call to `target` appends an identity.

Use `Identity::new(kind, id)` for an inline identity. For an application type that appears in multiple events, implement `HasAuditLogIdentity`. The ID is stored as a string.

```rust
use auditlog::{AuditLog, HasAuditLogIdentity, Identity, Metadata};

struct User {
    id: u64,
    name: String,
}

impl HasAuditLogIdentity for User {
    fn audit_log_identity(&self) -> Identity {
        Identity::new("user", self.id)
            .name(&self.name)
            .metadata(Metadata::from([("staff".into(), true.into())]))
    }
}

async fn remove_member(audit: &AuditLog, manager: &User, member: &User) -> laravel::Result<()> {
    audit.event("member.removed")
        .actor(manager)
        .target(member)
        .record()
        .await
}
```

An empty identity type or ID makes `prepare()` and `record()` return `Error::InvalidIdentity`. Both check the actor and every target, and `record()` writes nothing on error.
