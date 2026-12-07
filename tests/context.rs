pub mod common;

use async_trait::async_trait;
use auditlog::{AuditLog, AuditLogContext, Identity, Log, resolve_audit_log_context};
use laravel::auth::{
    Auth, Authenticatable, Authenticate, RememberToken, RequestGuard, UserProvider,
};
use laravel::container::Inject;
use laravel::hash::PasswordHash;
use laravel::http::Request;
use laravel::testing::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Authenticatable, Clone)]
struct User {
    id: u64,
    password: Option<PasswordHash>,
    remember_token: Option<RememberToken>,
}

impl User {
    fn new(id: u64) -> Self {
        Self {
            id,
            password: None,
            remember_token: None,
        }
    }
}

struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        Ok((request.bearer_token() == Some("test-token")).then(|| User::new(87)))
    }
}

struct Users;

impl UserProvider for Users {
    type User = User;

    async fn find(&self, id: &u64) -> laravel::Result<Option<User>> {
        Ok(Some(User::new(*id)))
    }

    async fn find_for_login(&self, _: &str) -> laravel::Result<Option<User>> {
        Ok(None)
    }

    async fn update_password(&self, _: &User, _: &PasswordHash) -> laravel::Result<()> {
        Ok(())
    }

    async fn update_remember_token(&self, _: &User, _: &str) -> laravel::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct AppContext {
    actor_calls: AtomicUsize,
    tenant_calls: AtomicUsize,
}

#[async_trait]
impl AuditLogContext for AppContext {
    async fn actor(&self, request: &Request) -> laravel::Result<Option<Identity>> {
        self.actor_calls.fetch_add(1, Ordering::Relaxed);
        if request.header("x-fail") == Some("actor") {
            return Err(laravel::abort_with(503, "Actor unavailable"));
        }
        if !request.authenticated().await? {
            return Ok(None);
        }
        Ok(request
            .user::<User>()
            .await?
            .map(|user| Identity::new("user", user.id)))
    }

    async fn tenant(&self, request: &Request) -> laravel::Result<Option<String>> {
        self.tenant_calls.fetch_add(1, Ordering::Relaxed);
        if request.header("x-fail") == Some("tenant") {
            return Err(laravel::abort_with(503, "Tenant unavailable"));
        }
        Ok(request.header("x-team").map(str::to_owned))
    }
}

async fn record(audit: Inject<AuditLog>) -> laravel::Result<&'static str> {
    audit
        .event("viewed")
        .id("viewed")
        .without_request_metadata()
        .record()
        .await?;
    audit
        .event("exported")
        .id("exported")
        .actor(Identity::new("service", 3))
        .tenant("")
        .record()
        .await?;
    Ok("Recorded")
}

fn host() -> Application {
    common::configure()
        .with_services(|services| {
            let context = Arc::new(AppContext::default());
            services.instance_as::<dyn AuditLogContext>(context.clone());
            services.instance_as(context);
            services.instance(ApiTokens);
            services.instance(Users);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route
                    .middleware(Authenticate::via::<ApiTokens>())
                    .group(|route| {
                        route.get("/plain", record);
                        route
                            .get("/resolved", record)
                            .middleware(resolve_audit_log_context);
                    });
            });
            routing.web(|route| {
                route.post("/login", async |auth: Auth<User>| {
                    auth.login(&User::new(42)).await?;
                    Ok::<_, laravel::Error>("Signed in")
                });
                route.get("/report", record);
            });
        })
        .with_auth(|auth, _| {
            auth.session::<Users>();
        })
        .create()
}

#[laravel::test(app = host)]
async fn web_events_use_the_session_user_and_tenant_unless_overridden(
    app: Application,
) -> laravel::Result<()> {
    let login = app.post("/login").await;
    login.assert_ok();
    app.get("/report")
        .with_cookies_from(&login)
        .header("x-team", "team-7")
        .await
        .assert_ok();
    let log = Log::find_or_fail("viewed").await?;
    assert_eq!(log.actor, Identity::new("user", 42));
    assert_eq!(log.tenant_id, "team-7");
    let explicit = Log::find_or_fail("exported").await?;
    assert_eq!(explicit.actor, Identity::new("service", 3));
    assert_eq!(explicit.tenant_id, "");
    let context = app.resolve::<AppContext>().await;
    // Both /login and /report run the web resolvers once.
    assert_eq!(context.actor_calls.load(Ordering::Relaxed), 2);
    assert_eq!(context.tenant_calls.load(Ordering::Relaxed), 2);
    Ok(())
}

#[laravel::test(app = host)]
async fn api_events_use_the_request_guard_after_authentication(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/resolved")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/api/resolved")
        .token("test-token")
        .header("x-team", "api-team")
        .await
        .assert_ok();
    let log = Log::find_or_fail("viewed").await?;
    assert_eq!(log.actor, Identity::new("user", 87));
    assert_eq!(log.tenant_id, "api-team");
    let context = app.resolve::<AppContext>().await;
    assert_eq!(context.actor_calls.load(Ordering::Relaxed), 1);
    assert_eq!(context.tenant_calls.load(Ordering::Relaxed), 1);
    Ok(())
}

#[laravel::test(app = host)]
async fn api_events_without_resolving_middleware_use_the_defaults(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/plain")
        .token("test-token")
        .header("x-team", "api-team")
        .await
        .assert_ok();
    let log = Log::find_or_fail("viewed").await?;
    assert_eq!(log.actor, Identity::new("system", "system").name("System"));
    assert_eq!(log.tenant_id, "");
    let context = app.resolve::<AppContext>().await;
    assert_eq!(context.actor_calls.load(Ordering::Relaxed), 0);
    assert_eq!(context.tenant_calls.load(Ordering::Relaxed), 0);
    Ok(())
}

#[laravel::test(app = host)]
async fn errors_from_either_resolver_fail_the_request_before_recording(app: Application) {
    for (resolver, message) in [
        ("actor", "Actor unavailable"),
        ("tenant", "Tenant unavailable"),
    ] {
        app.get("/report")
            .header("accept", "application/json")
            .header("x-fail", resolver)
            .await
            .assert_status(503)
            .assert_json_path("message", message);
    }
    app.assert_database_count("audit_logs", 0).await;
}

fn without_metadata_scope() -> Application {
    common::configure()
        .with_middleware(|middleware, _| {
            middleware.prepend(resolve_audit_log_context);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/report", record);
            });
        })
        .create()
}

#[laravel::test(app = without_metadata_scope)]
async fn resolving_context_requires_the_global_metadata_scope(app: Application) {
    app.get("/report")
        .header("accept", "application/json")
        .await
        .assert_status(500);
    app.assert_database_count("audit_logs", 0).await;
}
