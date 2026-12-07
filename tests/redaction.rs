mod common;

use auditlog::{AuditLog, Identity, Log, LogData, Metadata};
use laravel::testing::prelude::*;
use serde_json::json;

fn configured() -> Application {
    common::configure()
        .with_envs([
            ("AUDIT_LOG_REDACTION_EXCLUDE", "password,token"),
            ("AUDIT_LOG_REDACTION_MASK", "123,email,token"),
            ("AUDIT_LOG_REDACTION_REPLACEMENT", "hidden"),
        ])
        .create()
}

#[laravel::test(app = configured)]
async fn redacts_event_actor_and_each_target_at_recording(app: Application) -> laravel::Result<()> {
    let metadata = Metadata::from([
        ("123".into(), false.into()),
        ("Password".into(), "public".into()),
        ("email".into(), "contact@example.com".into()),
        ("password".into(), "secret".into()),
        ("token".into(), "secret".into()),
    ]);
    let actor = Identity::new("user", 1).metadata(metadata.clone());
    app.resolve::<AuditLog>()
        .await
        .event("account.updated")
        .actor(&actor)
        .metadata(metadata.clone())
        .target(
            Identity::new("account", 2)
                .metadata(Metadata::from([("token".into(), "secret".into())])),
        )
        .target(&actor)
        .record()
        .await?;
    let log = Log::query().first_or_fail().await?;
    let expected = json!({"123": "hidden", "Password": "public", "email": "hidden"});
    assert_eq!(json!(log.metadata), expected);
    assert_eq!(json!(log.actor.metadata), expected);
    assert_eq!(json!(log.targets[0].metadata), json!({}));
    assert_eq!(json!(log.targets[1].metadata), expected);
    Ok(())
}

#[laravel::test(app = configured)]
async fn redacts_prepared_and_hand_built_logs_only_at_recording(
    app: Application,
) -> laravel::Result<()> {
    let audit = app.resolve::<AuditLog>().await;
    let metadata = Metadata::from([("email".into(), "contact@example.com".into())]);
    let prepared = audit
        .event("prepared")
        .metadata(metadata.clone())
        .prepare()
        .await?;
    let mut manual = LogData::new(Identity::new("user", 7), "security", "manual", "import");
    manual.metadata = metadata.clone();

    audit.record([prepared.clone(), manual]).await?;
    assert_eq!(prepared.metadata, metadata);
    for event in ["manual", "prepared"] {
        let log = Log::query()
            .filter(Log::event.eq(event))
            .first_or_fail()
            .await?;
        assert_eq!(json!(log.metadata), json!({"email": "hidden"}));
    }
    Ok(())
}

fn change_rules() -> Application {
    common::configure()
        .with_envs([
            ("AUDIT_LOG_REDACTION_EXCLUDE", "password"),
            ("AUDIT_LOG_REDACTION_MASK", "added,email,removed"),
        ])
        .create()
}

#[laravel::test(app = change_rules)]
async fn redacts_each_side_after_comparing_snapshots(app: Application) -> laravel::Result<()> {
    let before =
        json!({"email": "old", "password": "old", "removed": null, "settings": {"password": 1}});
    let after =
        json!({"added": false, "email": "new", "password": "new", "settings": {"password": 2}});
    app.resolve::<AuditLog>()
        .await
        .event("account.updated")
        .changes(&before, &after)
        .record()
        .await?;
    let changes = Log::query()
        .first_or_fail()
        .await?
        .attribute_changes
        .unwrap();
    assert_eq!(
        json!(changes.before),
        json!({"email": "[REDACTED]", "removed": "[REDACTED]", "settings": {"password": 1}})
    );
    assert_eq!(
        json!(changes.after),
        json!({"added": "[REDACTED]", "email": "[REDACTED]", "settings": {"password": 2}})
    );
    Ok(())
}

#[laravel::test(app = change_rules)]
async fn stores_sql_null_when_all_changes_are_excluded(app: Application) -> laravel::Result<()> {
    app.resolve::<AuditLog>()
        .await
        .event("password.changed")
        .changes(json!({"password": "old"}), json!({"password": "new"}))
        .record()
        .await?;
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
async fn preserves_sensitive_keys_without_rules(app: Application) -> laravel::Result<()> {
    let metadata = Metadata::from([("password".into(), "original".into())]);
    app.resolve::<AuditLog>()
        .await
        .event("account.updated")
        .metadata(metadata.clone())
        .record()
        .await?;
    assert_eq!(Log::query().first_or_fail().await?.metadata.0, metadata);
    Ok(())
}
