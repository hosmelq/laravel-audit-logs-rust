---
title: "Configuring Audit Context"
description: "Resolve the actor and tenant for audit events from a session, request guard, or application middleware."
weight: 1
---

Implement `AuditLogContext` to supply the actor and tenant for events recorded during a request. Both methods default to `Ok(None)`, so you can implement either one. A missing actor uses type `system`, ID `system`, and name `System`. A missing tenant uses an empty string.

## Register a resolver

Add `async-trait = "0.1"` to your application's dependencies. In this example, `User` is the application's authenticated user type and an earlier middleware adds a `CurrentTeam` to the request extensions.

```rust
use async_trait::async_trait;
use auditlog::{AuditLogContext, Identity};
use laravel::Application;
use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::http::Request;
use std::sync::Arc;

#[derive(Authenticatable, Clone)]
struct User {
    id: u64,
    name: String,
    password: Option<PasswordHash>,
    remember_token: Option<RememberToken>,
}

struct CurrentTeam(u64);

struct AppContext;

#[async_trait]
impl AuditLogContext for AppContext {
    async fn actor(&self, request: &Request) -> laravel::Result<Option<Identity>> {
        if !request.authenticated().await? {
            return Ok(None);
        }
        Ok(request.user::<User>().await?.map(|user| {
            Identity::new("user", user.id).name(user.name)
        }))
    }

    async fn tenant(&self, request: &Request) -> laravel::Result<Option<String>> {
        Ok(request.extension::<CurrentTeam>().map(|team| team.0.to_string()))
    }
}

Application::configure().with_services(|services| {
    services.instance_as::<dyn AuditLogContext>(Arc::new(AppContext));
});
```

`request.authenticated()` returns false for guests and for routes without an authentication guard. If a guard authenticated the request, read its user using the guard's user type. Errors from either resolver fail the request before the handler runs.

## Web routes

The service provider appends `resolve_audit_log_context` to the `web` group, after the session starts. If your resolver depends on middleware your application appends, remove the resolving middleware first, then append it after your application middleware in `with_middleware`. If you leave the original registration in place, the first pass resolves the context and the second pass is ignored.

```rust
use auditlog::resolve_audit_log_context;
use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::http::IntoMiddleware;

pub fn configure(select_current_team: impl IntoMiddleware + 'static) -> ApplicationBuilder {
    Application::configure().with_middleware(move |middleware, _| {
        middleware.web(|web| {
            web.remove::<resolve_audit_log_context>();
            web.append(select_current_team);
            web.append(resolve_audit_log_context);
        });
    })
}
```

The middleware resolves both values once per request. Each event uses the resolved values unless you call `actor(...)` or `tenant(...)` explicitly. An empty string passed to `tenant("")` also takes precedence. If a handler signs a user in, the resolver has already run. Pass the newly authenticated actor to that event, for example `audit.event("user.signed_in").actor(Identity::new("user", user.id)).record().await?`.

## API routes

Attach the resolving middleware after your request guard. Pass your application's `RequestGuard` type to this function when registering the `api` routes.

```rust
use auditlog::resolve_audit_log_context;
use laravel::auth::{Authenticate, RequestGuard};
use laravel::routing::Router;

pub fn routes<G: RequestGuard>(route: &mut Router) {
    route.get("/report", async || "Report")
        .middleware((Authenticate::via::<G>(), resolve_audit_log_context));
}
```

API routes without the resolving middleware use the system actor and empty tenant. The global middleware still captures [request metadata](../basic-usage/recording-events#request-metadata).

## Commands and jobs

Commands, spawned tasks, and jobs run by a queue worker use the system actor and empty tenant unless you pass explicit values. Jobs dispatched with `dispatch_sync()` or the `sync` connection run inline and see the dispatching request's resolved values.
