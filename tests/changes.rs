mod common;

use auditlog::{AuditLog, Error, Log};
use laravel::testing::prelude::*;
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;

#[laravel::test(app = common::create)]
async fn stores_only_strict_differences_on_each_side(app: Application) -> laravel::Result<()> {
    #[derive(Serialize)]
    struct Snapshot {
        flag: i32,
        label: &'static str,
        number: i32,
        removed: Option<bool>,
        settings: serde_json::Value,
        stable: bool,
        text: i32,
    }
    let before = Snapshot {
        flag: 0,
        label: "",
        number: 1,
        removed: None,
        settings: json!({"values": [1, 2]}),
        stable: true,
        text: 1,
    };
    let after = json!({
        "added": null,
        "flag": false,
        "label": null,
        "number": 1.0,
        "settings": {"values": [1.0, 2]},
        "stable": true,
        "text": "1"
    });
    app.resolve::<AuditLog>()
        .await
        .event("document.updated")
        .id("change")
        .changes(before, after)
        .record()
        .await?;
    let changes = Log::find_or_fail("change")
        .await?
        .attribute_changes
        .unwrap();
    assert_eq!(
        json!(changes.before),
        json!({
            "flag": 0,
            "label": "",
            "number": 1,
            "removed": null,
            "settings": {"values": [1, 2]},
            "text": 1
        })
    );
    assert_eq!(
        json!(changes.after),
        json!({
            "added": null,
            "flag": false,
            "label": null,
            "number": 1.0,
            "settings": {"values": [1.0, 2]},
            "text": "1"
        })
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn equal_snapshots_store_sql_null(app: Application) -> laravel::Result<()> {
    let snapshot = BTreeMap::from([("settings", json!([false, 0, null, ""]))]);
    app.resolve::<AuditLog>()
        .await
        .event("document.saved")
        .changes(&snapshot, &snapshot)
        .record()
        .await?;
    assert!(
        Log::query()
            .first_or_fail()
            .await?
            .attribute_changes
            .is_none()
    );
    assert_eq!(
        Log::query()
            .filter(Log::attribute_changes.is_null())
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn rejects_invalid_snapshots_without_recording(app: Application) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    for log in [
        audit.event("invalid").changes(json!({}), [1]),
        audit.event("invalid").changes(false, json!({})),
        audit
            .event("invalid")
            .changes(json!({}), BTreeMap::from([((1, 2), true)])),
    ] {
        let error = log.record().await.unwrap_err();
        assert!(matches!(
            error.downcast_ref::<Error>(),
            Some(Error::InvalidChanges)
        ));
    }
    app.assert_database_count("audit_logs", 0).await;
    Ok(())
}
