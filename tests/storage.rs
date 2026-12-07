use auditlog::{AuditLog, AuditLogConfig, AuditLogServiceProvider};
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn configure(archive_url: String) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("AUDIT_LOG_STORAGE_INSERT_CHUNK_SIZE", "1"),
            ("AUDIT_LOG_STORAGE_TABLE", "history"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("DB_MAX_CONNECTIONS", "1"),
        ])
        .with_config(move |config, _| {
            config.database.add_connection(
                "archive",
                ConnectionConfig::new(archive_url.clone()).max_connections(1),
            );
        })
        .with_providers(|providers| {
            providers.add(AuditLogServiceProvider);
        })
}

fn archive() -> Application {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".into());
    configure(url)
        .with_env("AUDIT_LOG_RETENTION_DAYS", "0")
        .with_env("AUDIT_LOG_STORAGE_CONNECTION", "archive")
        .with_env(
            "AUDIT_LOG_STORAGE_TABLE",
            // Unique per run, and short enough for index names under 63 bytes.
            format!(
                "history_{}",
                &laravel::str::ulid().to_string().to_lowercase()[18..]
            ),
        )
        .create()
}

#[laravel::test(app = archive)]
async fn migrates_and_writes_on_the_configured_connection(app: Application) -> laravel::Result<()> {
    app.command("migrate").await.assert_successful();
    let archive = db::connection("archive")?;
    let table = &app.config().section::<AuditLogConfig>().table;
    assert!(archive.schema().has_table(table).await?);
    assert!(!db::default_connection()?.schema().has_table(table).await?);
    app.assert_database_count("migrations", 1).await;

    app.resolve::<AuditLog>()
        .await
        .event("document.published")
        .record()
        .await?;
    app.assert_database_count(table, 1)
        .connection("archive")
        .await;
    let audit = app.resolve::<AuditLog>().await;
    let event = audit.event("document.updated").prepare().await?;
    let error = audit.record([event.clone(), event]).await.unwrap_err();
    assert!(db::is_unique_violation(&error), "{error}");
    app.assert_database_count(table, 1)
        .connection("archive")
        .await;
    archive.schema().drop(table).await?;
    Ok(())
}

#[laravel::test(app = archive)]
async fn prunes_expired_batches_on_the_configured_connection(
    app: Application,
) -> laravel::Result<()> {
    app.command("migrate").await.assert_successful();
    let archive = db::connection("archive")?;
    let table = &app.config().section::<AuditLogConfig>().table;
    let now: Timestamp = "2027-01-01T00:00:00Z".parse()?;
    app.travel_to(now);
    let audit = app.resolve::<AuditLog>().await;
    let past: Timestamp = "2026-12-31T23:59:59Z".parse()?;
    let mut expired = Vec::new();
    for _ in 0..500 {
        expired.push(audit.event("expired").occurred_at(past).prepare().await?);
    }
    audit.record(expired).await?;
    for (id, time) in [
        ("boundary", now),
        ("future", "2027-01-01T00:00:01Z".parse()?),
        ("permanent", now),
    ] {
        audit
            .event("test")
            .id(id)
            .occurred_at(time)
            .record()
            .await?;
    }
    archive
        .table(table.as_str())
        .filter(db::col("id").eq("permanent"))
        .update(laravel::db::values! { expires_at: None::<Timestamp> })
        .await?;
    app.command("audit-log:prune")
        .await
        .assert_successful()
        .assert_output_contains("Pruned 501 audit logs");
    let remaining = archive
        .table(table.as_str())
        .order_by("id")
        .pluck::<String>("id")
        .await?;
    assert_eq!(remaining, ["future", "permanent"]);
    app.command("audit-log:prune")
        .await
        .assert_successful()
        .assert_output_contains("Pruned 0 audit logs");
    archive.schema().drop(table).await?;
    Ok(())
}

fn renamed() -> Application {
    configure("sqlite::memory:".into()).create()
}

#[laravel::test(app = renamed)]
async fn a_failed_index_rolls_back_the_table_and_allows_a_retry(
    app: Application,
) -> laravel::Result<()> {
    let archive = db::connection("archive")?;
    archive
        .schema()
        .create("imports", |table| {
            table.string("event");
            table.index("event").name("history_event_index");
        })
        .await?;

    app.command("migrate --database archive")
        .await
        .assert_failed();
    assert!(!archive.schema().has_table("history").await?);

    archive.schema().drop("imports").await?;
    app.command("migrate --database archive")
        .await
        .assert_successful();
    assert!(archive.schema().has_table("history").await?);
    Ok(())
}

#[laravel::test(app = renamed)]
async fn migrates_on_the_selected_connection_without_a_storage_override(
    app: Application,
) -> laravel::Result<()> {
    app.command("migrate --database archive")
        .await
        .assert_successful();
    assert!(
        db::connection("archive")?
            .schema()
            .has_table("history")
            .await?
    );
    assert!(
        !db::default_connection()?
            .schema()
            .has_table("history")
            .await?
    );

    app.command("migrate").await.assert_successful();
    app.resolve::<AuditLog>()
        .await
        .event("document.published")
        .record()
        .await?;
    app.assert_database_count("history", 1).await;
    app.assert_database_count("history", 0)
        .connection("archive")
        .await;
    Ok(())
}
