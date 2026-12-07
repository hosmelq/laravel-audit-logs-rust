mod common;

use laravel::db;
use laravel::testing::prelude::*;
use std::collections::BTreeSet;

#[laravel::test(app = common::create)]
async fn migrates_the_audit_columns_and_indexes(_app: Application) -> laravel::Result<()> {
    let connection = db::default_connection()?;
    let columns = connection.schema().columns("audit_logs").await?;
    let names = columns
        .iter()
        .map(|column| column.name.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        names,
        BTreeSet::from([
            "actor_id",
            "actor_metadata",
            "actor_name",
            "actor_type",
            "attribute_changes",
            "bucket",
            "correlation_id",
            "description",
            "event",
            "expires_at",
            "id",
            "inserted_at",
            "metadata",
            "occurred_at",
            "remote_ip",
            "source",
            "targets",
            "tenant_id",
            "user_agent",
        ])
    );
    let indexes = connection.schema().indexes("audit_logs").await?;
    assert!(
        indexes
            .iter()
            .any(|index| index.primary && index.columns == ["id"])
    );
    let indexed = indexes
        .iter()
        .filter(|index| !index.primary)
        .map(|index| index.columns.iter().map(String::as_str).collect::<Vec<_>>())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        indexed,
        BTreeSet::from([
            vec!["actor_id"],
            vec!["actor_type"],
            vec!["correlation_id"],
            vec!["event"],
            vec!["expires_at"],
            vec!["inserted_at"],
            vec!["occurred_at"],
            vec!["tenant_id", "bucket", "occurred_at", "id"],
        ])
    );
    Ok(())
}
