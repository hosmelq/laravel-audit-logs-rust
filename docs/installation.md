---
title: "Installation"
description: "Install the crate, register the provider, and migrate the audit log table."
weight: 2
---

## Requirements

Laravel Audit Logs Rust requires Rust 1.99 or later and Laravel Rust 0.3.

## Install the crate

Add the crate to your application:

```bash
cargo add laravel-audit-logs
```

Enable the Laravel Rust driver for your database in the application. Use `database-postgres` for PostgreSQL, `database-mysql` for MySQL or MariaDB, or `database-sqlite` for SQLite.

The crate's library is named `auditlog`. Register the provider in your application's `src/app.rs`.

```rust
use auditlog::AuditLogServiceProvider;
use laravel::Application;
use laravel::foundation::ApplicationBuilder;

pub fn configure() -> ApplicationBuilder {
    Application::configure().with_providers(|providers| {
        providers.add(AuditLogServiceProvider);
    })
}
```

Run the migration to create `audit_logs` on the default connection, or [configure another storage location](configuration#storage) before migrating.

```bash
laravel migrate
```

Handlers, jobs, listeners, and commands can now receive `Inject<AuditLog>`.

## Versioning

Releases stay at 0.x while Laravel Rust is in beta. Until the framework reaches 1.0, its minor releases may break its API and its patch releases never do, so each Laravel Rust minor gets a new minor of this package.

## Next steps

Review the [configuration](configuration), then [record your first event](basic-usage/recording-events).
