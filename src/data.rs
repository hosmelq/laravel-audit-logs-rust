use crate::request::RequestMetadata;
use crate::{AttributeChanges, AuditLogConfig, AuditLogIds, Error, Identity, Metadata};
use laravel::db::{Json, Values, values};
use laravel::time::Timestamp;
use std::time::Duration;

/// An audit event prepared for recording, or assembled by the application.
#[derive(Clone, Debug)]
pub struct LogData {
    pub actor: Identity,
    pub attribute_changes: Option<AttributeChanges>,
    pub bucket: String,
    pub correlation_id: Option<String>,
    pub description: String,
    pub event: String,
    pub id: Option<String>,
    pub metadata: Metadata,
    pub occurred_at: Option<Timestamp>,
    pub remote_ip: Option<String>,
    pub source: String,
    pub targets: Vec<Identity>,
    pub tenant_id: String,
    pub user_agent: Option<String>,
    pub without_request_metadata: bool,
}

impl LogData {
    /// Assemble an event with its required fields and no builder defaults.
    pub fn new(
        actor: Identity,
        bucket: impl Into<String>,
        event: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        Self {
            actor,
            attribute_changes: None,
            bucket: bucket.into(),
            correlation_id: None,
            description: String::new(),
            event: event.into(),
            id: None,
            metadata: Metadata::new(),
            occurred_at: None,
            remote_ip: None,
            source: source.into(),
            targets: Vec::new(),
            tenant_id: String::new(),
            user_agent: None,
            without_request_metadata: false,
        }
    }

    pub(crate) fn complete(&mut self, ids: &dyn AuditLogIds) -> laravel::Result<()> {
        if std::iter::once(&self.actor)
            .chain(&self.targets)
            .any(|identity| identity.r#type.is_empty() || identity.id.is_empty())
        {
            return Err(Error::InvalidIdentity.into());
        }
        self.id.get_or_insert_with(|| ids.log_id());
        self.occurred_at
            .get_or_insert_with(|| laravel::now().timestamp());
        self.correlation_id = self
            .correlation_id
            .take()
            .filter(|id| !id.trim().is_empty());

        if self.without_request_metadata {
            self.remote_ip = None;
            self.user_agent = None;
        } else {
            RequestMetadata::fill(&mut self.remote_ip, &mut self.user_agent);
        }
        Ok(())
    }

    pub(crate) fn redacted(mut self, config: &AuditLogConfig) -> Self {
        self.metadata
            .retain(|key, value| config.keep_redacted(key, value));
        for identity in std::iter::once(&mut self.actor).chain(&mut self.targets) {
            identity
                .metadata
                .0
                .retain(|key, value| config.keep_redacted(key, value));
        }
        self.attribute_changes = self.attribute_changes.and_then(|mut changes| {
            changes
                .before
                .retain(|key, value| config.keep_redacted(key, value));
            changes
                .after
                .retain(|key, value| config.keep_redacted(key, value));
            (!changes.before.is_empty() || !changes.after.is_empty()).then_some(changes)
        });
        self
    }

    pub(crate) fn into_row(self, config: &AuditLogConfig) -> laravel::Result<Values> {
        let inserted_at = laravel::now().timestamp();
        let occurred_at = self
            .occurred_at
            .expect("completed logs have an occurrence time");
        let expires_at = config
            .retention_days
            .map(|days| occurred_at.checked_add(Duration::from_secs(u64::from(days) * 86_400)))
            .transpose()?;
        Ok(values! {
            actor_id: self.actor.id,
            actor_metadata: self.actor.metadata,
            actor_name: self.actor.name,
            actor_type: self.actor.r#type,
            attribute_changes: self.attribute_changes,
            bucket: self.bucket,
            correlation_id: self.correlation_id,
            description: self.description,
            event: self.event,
            expires_at: expires_at,
            id: self.id,
            inserted_at: inserted_at,
            metadata: Json(self.metadata),
            occurred_at: occurred_at,
            remote_ip: self.remote_ip,
            source: self.source,
            targets: Json(self.targets),
            tenant_id: self.tenant_id,
            user_agent: self.user_agent,
        })
    }
}
