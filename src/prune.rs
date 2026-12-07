use crate::AuditLogConfig;
use laravel::config::Section;
use laravel::console::{Console, command};
use laravel::db::col;

/// Delete expired audit logs.
#[command("audit-log:prune")]
async fn prune(config: Section<AuditLogConfig>, console: &mut Console) -> laravel::Result<()> {
    let table = config.storage_connection()?.table(config.table.as_str());
    let expired = table.filter(col("expires_at").le(laravel::now().timestamp()));
    let mut deleted = 0;
    loop {
        let ids = expired.clone().limit(500).pluck::<String>("id").await?;
        if ids.is_empty() {
            break;
        }
        deleted += expired
            .clone()
            .filter(col("id").is_in(ids))
            .delete()
            .await?;
    }
    console.line(format!("Pruned {deleted} audit logs."));
    Ok(())
}
