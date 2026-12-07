---
title: "Configuration"
description: "Configure the recording defaults and choose where to store audit events."
weight: 3
---

The provider reads these environment variables when Laravel creates the application. The bucket and source supply defaults for events created with the builder. Set either request capture flag to `false` to disable automatic capture of that field. Explicit event values still apply. The redaction settings control which keys are [excluded or masked when recording](advanced-usage/redacting-sensitive-data). The storage table and connection apply to migrations, writes, and pruning. The insert chunk size controls how many rows each batch insert statement writes.

| Variable | Field | Type | Default |
| --- | --- | --- | --- |
| `AUDIT_LOG_DEFAULTS_BUCKET` | `bucket` | String | `application` |
| `AUDIT_LOG_DEFAULTS_SOURCE` | `source` | String | `platform` |
| `AUDIT_LOG_REDACTION_EXCLUDE` | `redaction_exclude` | Comma-separated strings | Empty list |
| `AUDIT_LOG_REDACTION_MASK` | `redaction_mask` | Comma-separated strings | Empty list |
| `AUDIT_LOG_REDACTION_REPLACEMENT` | `redaction_replacement` | String | `[REDACTED]` |
| `AUDIT_LOG_REQUEST_CAPTURE_REMOTE_IP` | `capture_remote_ip` | Boolean | `true` |
| `AUDIT_LOG_REQUEST_CAPTURE_USER_AGENT` | `capture_user_agent` | Boolean | `true` |
| `AUDIT_LOG_RETENTION_DAYS` | `retention_days` | Optional unsigned 32-bit integer | Unset |
| `AUDIT_LOG_STORAGE_CONNECTION` | `connection` | Optional string | Unset |
| `AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE` | `chunk_size` | Positive integer | `500` |
| `AUDIT_LOG_STORAGE_TABLE` | `table` | String | `audit_logs` |

An invalid boolean or integer fails application creation. A chunk size of zero fails boot. To set a default in application code, override the discovered configuration section.

```rust
use auditlog::{AuditLogConfig, AuditLogServiceProvider};
use laravel::Application;

let app = Application::configure()
    .with_providers(|providers| { providers.add(AuditLogServiceProvider); })
    .with_config(|config, _| {
        config.section_mut::<AuditLogConfig>().bucket = "security".into();
    });
```

## Retention

Set `AUDIT_LOG_RETENTION_DAYS` to the number of days to keep each new event. The expiry is relative to the occurrence time, including for backdated events. A value of `0` makes an event eligible for pruning as soon as it occurs. With retention unset, new events have no expiry. Changing the setting only affects new events.

Run `laravel audit-log:prune` to delete expired rows in batches and print the total deleted. Rows without an expiry are kept indefinitely. To prune daily, add the command to your application schedule:

```rust
use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("audit-log:prune").daily();
}
```

## Storage

Set the table name and, optionally, a named database connection before running the migration. For example, to store audit events in the `history` table on an application connection named `archive`, set:

```dotenv
AUDIT_LOG_STORAGE_CONNECTION=archive
AUDIT_LOG_STORAGE_TABLE=history
```

The migration creates the configured table and the writer inserts events there. Laravel records the migration on the connection selected by `migrate`. With the storage connection unset, the migration uses the connection being migrated (including `migrate --database archive`), and writes use the current default connection. Changing these settings after migration requires moving existing data and schema separately.

Leave `AUDIT_LOG_STORAGE_CONNECTION` unset in tests that use `refresh_database()`, which rebuilds only the default connection. To test a separate storage connection, run the `migrate` command in the test application. See [Querying Logs](advanced-usage/querying-logs#custom-storage-and-models) for reading from custom storage.
