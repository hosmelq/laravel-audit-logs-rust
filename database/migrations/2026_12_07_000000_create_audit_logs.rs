use crate::AuditLogConfig;
use laravel::db::{self, Connection};

pub async fn migrate(db: &Connection) -> laravel::Result<()> {
    let config = laravel::config();
    let storage = config.section::<AuditLogConfig>();
    let connection = match &storage.connection {
        Some(name) => &db::connection(name)?,
        None => db,
    };
    connection
        .transaction(async |tx| {
            tx.schema()
                .create(&storage.table, |table| {
                    table.string("id").primary();
                    table.string("actor_id");
                    table.json("actor_metadata");
                    table.string("actor_name").nullable();
                    table.string("actor_type");
                    table.json("attribute_changes").nullable();
                    table.string("bucket").default("application");
                    table.string("correlation_id").nullable();
                    table.text("description");
                    table.string("event");
                    table.timestamp("expires_at").nullable();
                    table.timestamp("inserted_at");
                    table.json("metadata");
                    table.timestamp("occurred_at");
                    table.string("remote_ip").nullable();
                    table.string("source").default("platform");
                    table.json("targets");
                    table.string("tenant_id");
                    table.text("user_agent").nullable();

                    table.index("actor_id");
                    table.index("actor_type");
                    table.index("correlation_id");
                    table.index("event");
                    table.index("expires_at");
                    table.index("inserted_at");
                    table.index("occurred_at");
                    table.index(["tenant_id", "bucket", "occurred_at", "id"]);
                })
                .await
        })
        .await
}
