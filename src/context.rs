use crate::Identity;
use async_trait::async_trait;
use laravel::http::Request;

/// Supplies the application's default actor and tenant for an HTTP request.
#[async_trait]
pub trait AuditLogContext: Send + Sync {
    /// The default actor for events recorded during this request.
    async fn actor(&self, _request: &Request) -> laravel::Result<Option<Identity>> {
        Ok(None)
    }

    /// The default tenant for events recorded during this request.
    async fn tenant(&self, _request: &Request) -> laravel::Result<Option<String>> {
        Ok(None)
    }
}

pub(crate) struct DefaultContext;

impl AuditLogContext for DefaultContext {}
