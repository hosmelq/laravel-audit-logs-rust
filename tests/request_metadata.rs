mod common;

use async_trait::async_trait;
use auditlog::{AuditLog, AuditLogContext, Identity, Log};
use laravel::container::Inject;
use laravel::foundation::ApplicationBuilder;
use laravel::http::Request;
use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;
use std::net::IpAddr;
use std::sync::Arc;

laravel::db::migrations!(fn queue_migrations = "tests/fixtures/migrations");

#[derive(Queueable)]
struct RecordJob {
    id: String,
}

#[job]
impl RecordJob {
    async fn handle(self, audit: Inject<AuditLog>) -> laravel::Result<()> {
        audit.event("job").id(self.id).record().await
    }
}

#[laravel::console::command("audit:record")]
async fn record_command(audit: Inject<AuditLog>) -> laravel::Result<()> {
    audit.event("command").id("command").record().await
}

struct JobContext;

#[async_trait]
impl AuditLogContext for JobContext {
    async fn actor(&self, _: &Request) -> laravel::Result<Option<Identity>> {
        Ok(Some(Identity::new("user", 7)))
    }

    async fn tenant(&self, _: &Request) -> laravel::Result<Option<String>> {
        Ok(Some("team".into()))
    }
}

fn routes() -> ApplicationBuilder {
    common::configure()
        .with_services(|services| {
            services.instance_as::<dyn AuditLogContext>(Arc::new(JobContext));
        })
        .with_commands(|commands, _| {
            commands.discover(env!("CARGO_CRATE_NAME"));
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["10.0.0.0/8"]);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.get("/report", async |audit: Inject<AuditLog>| {
                    audit.event("report.viewed").id("report").record().await?;
                    Ok::<_, laravel::Error>("Report")
                });
            });
            routing.web(|route| {
                route.get("/custom", async |audit: Inject<AuditLog>| {
                    audit
                        .event("custom")
                        .id("custom")
                        .remote_ip("2001:db8::1".parse::<IpAddr>()?)
                        .user_agent("Importer")
                        .record()
                        .await?;
                    audit
                        .event("private")
                        .id("private")
                        .remote_ip("192.0.2.10")
                        .without_request_metadata()
                        .user_agent("Private")
                        .record()
                        .await?;
                    Ok::<_, laravel::Error>("Recorded")
                });
                route.get("/dispatch", async || {
                    RecordJob {
                        id: "inline".into(),
                    }
                    .dispatch_sync()
                    .await?;
                    RecordJob {
                        id: "queued".into(),
                    }
                    .dispatch()
                    .await?;
                    Ok::<_, laravel::Error>("Dispatched")
                });
            });
        })
}

fn host() -> Application {
    routes().create()
}

#[laravel::test(app = host)]
async fn captures_the_client_address_and_user_agent(app: Application) -> laravel::Result<()> {
    app.get("/api/report")
        .with_ip([10, 0, 0, 1])
        .header("x-forwarded-for", "192.0.2.42")
        .header("user-agent", "Audit client")
        .await
        .assert_ok();
    let log = Log::query().first_or_fail().await?;
    assert_eq!(log.remote_ip.as_deref(), Some("192.0.2.42"));
    assert_eq!(log.user_agent.as_deref(), Some("Audit client"));
    Ok(())
}

fn without_ip() -> Application {
    routes()
        .with_env("AUDIT_LOG_REQUEST_CAPTURE_REMOTE_IP", "false")
        .create()
}

fn without_agent() -> Application {
    routes()
        .with_env("AUDIT_LOG_REQUEST_CAPTURE_USER_AGENT", "false")
        .create()
}

async fn assert_report(
    app: Application,
    ip: Option<&str>,
    agent: Option<&str>,
) -> laravel::Result<()> {
    app.get("/api/report")
        .with_ip([203, 0, 113, 7])
        .header("x-forwarded-for", "192.0.2.42")
        .header("user-agent", "Client")
        .await
        .assert_ok();
    let log = Log::find_or_fail("report").await?;
    assert_eq!(log.remote_ip.as_deref(), ip);
    assert_eq!(log.user_agent.as_deref(), agent);
    Ok(())
}

#[laravel::test(app = without_ip)]
async fn disables_ip_capture_independently(app: Application) -> laravel::Result<()> {
    assert_report(app, None, Some("Client")).await
}

#[laravel::test(app = without_agent)]
async fn disables_user_agent_capture_and_ignores_an_untrusted_forwarder(
    app: Application,
) -> laravel::Result<()> {
    assert_report(app, Some("203.0.113.7"), None).await
}

#[laravel::test(app = host)]
async fn explicit_values_override_capture_and_opt_out_clears_both(
    app: Application,
) -> laravel::Result<()> {
    app.get("/custom")
        .with_ip([192, 0, 2, 42])
        .header("user-agent", "Client")
        .await
        .assert_ok();
    let log = Log::find_or_fail("custom").await?;
    assert_eq!(log.remote_ip.as_deref(), Some("2001:db8::1"));
    assert_eq!(log.user_agent.as_deref(), Some("Importer"));
    let private = Log::find_or_fail("private").await?;
    assert_eq!((private.remote_ip, private.user_agent), (None, None));
    Ok(())
}

fn without_capture() -> Application {
    routes()
        .with_env("AUDIT_LOG_REQUEST_CAPTURE_REMOTE_IP", "false")
        .with_env("AUDIT_LOG_REQUEST_CAPTURE_USER_AGENT", "false")
        .create()
}

#[laravel::test(app = without_capture)]
async fn explicit_values_apply_with_capture_disabled(app: Application) -> laravel::Result<()> {
    app.get("/custom")
        .with_ip([192, 0, 2, 42])
        .header("user-agent", "Client")
        .await
        .assert_ok();
    let log = Log::find_or_fail("custom").await?;
    assert_eq!(log.remote_ip.as_deref(), Some("2001:db8::1"));
    assert_eq!(log.user_agent.as_deref(), Some("Importer"));
    Ok(())
}

#[laravel::test(app = host)]
async fn commands_record_without_request_metadata(app: Application) -> laravel::Result<()> {
    app.command("audit:record").await.assert_successful();
    let log = Log::find_or_fail("command").await?;
    assert_eq!(log.actor, Identity::new("system", "system").name("System"));
    assert_eq!(log.tenant_id, "");
    assert_eq!((log.remote_ip, log.user_agent), (None, None));
    Ok(())
}

fn queue_host() -> Application {
    routes()
        .with_env("QUEUE_CONNECTION", "database")
        .with_migrations(queue_migrations())
        .create()
}

#[laravel::test(app = queue_host)]
async fn only_inline_jobs_capture_the_dispatching_request(app: Application) -> laravel::Result<()> {
    app.get("/dispatch")
        .with_ip([192, 0, 2, 42])
        .header("user-agent", "Client")
        .await
        .assert_ok();
    let inline = Log::find_or_fail("inline").await?;
    assert_eq!(inline.actor, Identity::new("user", 7));
    assert_eq!(inline.tenant_id, "team");
    assert_eq!(inline.remote_ip.as_deref(), Some("192.0.2.42"));
    assert_eq!(inline.user_agent.as_deref(), Some("Client"));
    assert!(Log::find("queued").await?.is_none());
    app.command("queue:work database --stop-when-empty")
        .await
        .assert_successful();
    let queued = Log::find_or_fail("queued").await?;
    assert_eq!(
        queued.actor,
        Identity::new("system", "system").name("System")
    );
    assert_eq!(queued.tenant_id, "");
    assert_eq!((queued.remote_ip, queued.user_agent), (None, None));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn records_explicit_metadata_outside_a_request(app: Application) -> laravel::Result<()> {
    app.resolve::<AuditLog>()
        .await
        .event("import")
        .id("import")
        .remote_ip("192.0.2.10")
        .user_agent("Importer")
        .record()
        .await?;
    let log = Log::find_or_fail("import").await?;
    assert_eq!(log.remote_ip.as_deref(), Some("192.0.2.10"));
    assert_eq!(log.user_agent.as_deref(), Some("Importer"));
    Ok(())
}
