use crate::{AuditLogConfig, AuditLogContext, Identity};
use laravel::config::Section;
use laravel::container::Inject;
use laravel::http::{Next, Request, Response, middleware};
use std::cell::OnceCell;

tokio::task_local! {
    static REQUEST_METADATA: RequestMetadata;
}

pub(crate) struct RequestMetadata {
    pub context: OnceCell<ResolvedContext>,
    pub remote_ip: Option<String>,
    pub user_agent: Option<String>,
}

#[derive(Clone, Default)]
pub(crate) struct ResolvedContext {
    pub actor: Option<Identity>,
    pub tenant: Option<String>,
}

impl RequestMetadata {
    pub fn context() -> ResolvedContext {
        REQUEST_METADATA
            .try_with(|request| request.context.get().cloned())
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn fill(remote_ip: &mut Option<String>, user_agent: &mut Option<String>) {
        let _ = REQUEST_METADATA.try_with(|request| {
            if remote_ip.is_none() {
                remote_ip.clone_from(&request.remote_ip);
            }
            if user_agent.is_none() {
                user_agent.clone_from(&request.user_agent);
            }
        });
    }
}

#[middleware]
pub(crate) async fn capture_request_metadata(
    config: Section<AuditLogConfig>,
    request: Request,
    next: Next,
) -> Response {
    let metadata = RequestMetadata {
        context: OnceCell::new(),
        remote_ip: config.capture_remote_ip.then(|| request.ip().to_string()),
        user_agent: if config.capture_user_agent {
            request.header("user-agent").map(str::to_owned)
        } else {
            None
        },
    };
    REQUEST_METADATA.scope(metadata, next.run(request)).await
}

/// Resolve the actor and tenant after the request's authentication middleware.
#[middleware]
pub async fn resolve_audit_log_context(
    context: Inject<dyn AuditLogContext>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let resolved = REQUEST_METADATA
        .try_with(|metadata| metadata.context.get().is_some())
        .map_err(|_| {
            laravel::Error::msg(
                "Resolving audit log context requires the audit log request metadata middleware.",
            )
        })?;
    if !resolved {
        let resolved = ResolvedContext {
            actor: context.actor(&request).await?,
            tenant: context.tenant(&request).await?,
        };
        REQUEST_METADATA.with(|metadata| {
            metadata.context.get_or_init(|| resolved);
        });
    }
    Ok(next.run(request).await)
}
