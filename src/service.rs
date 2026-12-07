mod fake;

use crate::request::RequestMetadata;
use crate::{
    AttributeChanges, AuditLogConfig, AuditLogIds, Error, HasAuditLogIdentity, Identity, LogData,
    Metadata,
};
use laravel::time::Timestamp;
use serde::Serialize;
use std::sync::Mutex;

tokio::task_local! {
    static CORRELATION_ID: String;
}

/// Records audit events in the configured audit log table.
pub struct AuditLog {
    storage: Storage,
}

enum Storage {
    Database,
    Fake(Mutex<Vec<LogData>>),
}

impl AuditLog {
    pub(crate) fn database() -> Self {
        Self {
            storage: Storage::Database,
        }
    }

    /// Run an operation with a generated correlation ID.
    pub async fn correlate<T>(
        &self,
        future: impl Future<Output = laravel::Result<T>>,
    ) -> laravel::Result<T> {
        let ids = laravel::resolve::<dyn AuditLogIds>().await?;
        self.correlate_with(ids.correlation_id(), future).await
    }

    /// Run an operation with a chosen correlation ID. A blank ID keeps the current scope.
    pub async fn correlate_with<T>(
        &self,
        id: impl Into<String>,
        future: impl Future<Output = laravel::Result<T>>,
    ) -> laravel::Result<T> {
        let id = id.into();
        if id.trim().is_empty() {
            return future.await;
        }
        CORRELATION_ID.scope(id, future).await
    }

    /// Start an event with the given name.
    pub fn event(&self, event: impl Into<String>) -> PendingLog<'_> {
        let config = laravel::config();
        let defaults = config.section::<AuditLogConfig>();
        let (bucket, source) = (defaults.bucket.clone(), defaults.source.clone());
        PendingLog {
            actor: None,
            attribute_changes: Ok(None),
            audit: self,
            bucket,
            capture_request_metadata: true,
            correlation_id: None,
            description: String::new(),
            event: event.into(),
            id: None,
            metadata: Metadata::new(),
            occurred_at: None,
            remote_ip: None,
            source,
            targets: Vec::new(),
            tenant_id: None,
            user_agent: None,
        }
    }

    /// Record prepared or hand-built events.
    pub async fn record(&self, logs: impl IntoIterator<Item = LogData>) -> laravel::Result<()> {
        let mut remaining = logs.into_iter().peekable();
        let Some(first) = remaining.next() else {
            return Ok(());
        };
        let is_batch = remaining.peek().is_some();
        let ids = laravel::resolve::<dyn AuditLogIds>().await?;
        let mut correlation_id = CORRELATION_ID.try_with(Clone::clone).ok();
        let config = laravel::config();
        let storage = config.section::<AuditLogConfig>();
        let logs = std::iter::once(first).chain(remaining).map(|mut log| {
            log.complete(&*ids)?;
            if log.correlation_id.is_none() && (is_batch || correlation_id.is_some()) {
                log.correlation_id = Some(
                    correlation_id
                        .get_or_insert_with(|| ids.correlation_id())
                        .clone(),
                );
            }
            Ok(log.redacted(storage))
        });
        if let Storage::Fake(recorded) = &self.storage {
            let batch = logs.collect::<laravel::Result<Vec<_>>>()?;
            recorded.lock().unwrap().extend(batch);
            return Ok(());
        }

        let mut logs = logs.peekable();
        let connection = storage.storage_connection()?;
        let table = connection.table(storage.table.as_str());
        connection
            .transaction(async |_| {
                while logs.peek().is_some() {
                    let rows = logs
                        .by_ref()
                        .take(storage.chunk_size)
                        .map(|log| log?.into_row(storage))
                        .collect::<laravel::Result<Vec<_>>>()?;
                    table.insert(rows).await?;
                }
                Ok(())
            })
            .await
    }
}

/// An event being built for preparation or recording.
#[must_use = "call prepare().await or record().await to finish the event"]
pub struct PendingLog<'a> {
    actor: Option<Identity>,
    attribute_changes: Result<Option<AttributeChanges>, Error>,
    audit: &'a AuditLog,
    bucket: String,
    capture_request_metadata: bool,
    correlation_id: Option<String>,
    description: String,
    event: String,
    id: Option<String>,
    metadata: Metadata,
    occurred_at: Option<Timestamp>,
    remote_ip: Option<String>,
    source: String,
    targets: Vec<Identity>,
    tenant_id: Option<String>,
    user_agent: Option<String>,
}

impl PendingLog<'_> {
    /// Set the actor responsible for the event.
    pub fn actor(mut self, actor: impl HasAuditLogIdentity) -> Self {
        self.actor = Some(actor.audit_log_identity());
        self
    }

    /// Set the bucket the event belongs to.
    pub fn bucket(mut self, bucket: impl Into<String>) -> Self {
        self.bucket = bucket.into();
        self
    }

    /// Keep only attributes whose serialized values differ between snapshots.
    pub fn changes(mut self, before: impl Serialize, after: impl Serialize) -> Self {
        self.attribute_changes = AttributeChanges::between(before, after);
        self
    }

    /// Link the event to other logs from the same operation.
    pub fn correlation_id(mut self, id: impl Into<String>) -> Self {
        self.correlation_id = Some(id.into());
        self
    }

    /// Set a human-readable description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// Set the event's ID.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Replace the event's metadata.
    pub fn metadata(mut self, metadata: Metadata) -> Self {
        self.metadata = metadata;
        self
    }

    /// Set when the event happened.
    pub fn occurred_at(mut self, occurred_at: Timestamp) -> Self {
        self.occurred_at = Some(occurred_at);
        self
    }

    /// Override the client IP for this event.
    pub fn remote_ip(mut self, ip: impl ToString) -> Self {
        self.remote_ip = Some(ip.to_string());
        self
    }

    /// Set where the event originated.
    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = source.into();
        self
    }

    /// Add an identity affected by the event.
    pub fn target(mut self, target: impl HasAuditLogIdentity) -> Self {
        self.targets.push(target.audit_log_identity());
        self
    }

    /// Set the tenant the event belongs to.
    pub fn tenant(mut self, tenant: impl ToString) -> Self {
        self.tenant_id = Some(tenant.to_string());
        self
    }

    /// Override the user agent for this event.
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }

    /// Omit both request fields, including any explicit overrides.
    pub fn without_request_metadata(mut self) -> Self {
        self.capture_request_metadata = false;
        self
    }

    /// Capture the event's defaults and request metadata without writing it.
    pub async fn prepare(self) -> laravel::Result<LogData> {
        let mut log = self.into_data()?;
        let ids = laravel::resolve::<dyn AuditLogIds>().await?;
        log.complete(&*ids)?;
        Ok(log)
    }

    /// Write the event to the database.
    pub async fn record(self) -> laravel::Result<()> {
        self.audit.record([self.into_data()?]).await
    }

    fn into_data(self) -> laravel::Result<LogData> {
        let context = RequestMetadata::context();
        Ok(LogData {
            actor: self
                .actor
                .or(context.actor)
                .unwrap_or_else(|| Identity::new("system", "system").name("System")),
            attribute_changes: self.attribute_changes?,
            bucket: self.bucket,
            correlation_id: self.correlation_id,
            description: self.description,
            event: self.event,
            id: self.id,
            metadata: self.metadata,
            occurred_at: self.occurred_at,
            remote_ip: self.remote_ip,
            source: self.source,
            targets: self.targets,
            tenant_id: self.tenant_id.or(context.tenant).unwrap_or_default(),
            user_agent: self.user_agent,
            without_request_metadata: !self.capture_request_metadata,
        })
    }
}
