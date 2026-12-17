use crate::scheduler::Scheduler;
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use mongodb::bson::doc;
use std::{net::{Ipv4Addr, SocketAddr}, sync::Arc, time::Duration};
use tokio::{net::TcpListener, sync::watch, task::JoinSet, time::timeout};
use yuanhub_server::{config::Properties, store::Stores};

type Result<T> = std::result::Result<T, &'static str>;
type Health = (StatusCode, Json<serde_json::Value>);

fn status(value: &'static str) -> Health {
    let code = if value == "UP" { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
    (code, Json(serde_json::json!({"status":value})))
}

struct Probes {
    stores: Stores,
    stopping: watch::Receiver<bool>,
    path: String,
    threshold: usize,
    group: Vec<String>,
}

impl Probes {
    async fn check(&self, readiness: bool) -> Health {
        if *self.stopping.borrow() {
            return status("OUT_OF_SERVICE");
        }
        let enabled = |key: &str| !readiness || self.group.iter().any(|v| v == key || v == "*");
        let checks = async {
            let mut redis = self.stores.redis.clone();
            let (mongo, cache, disk) = tokio::join!(
                async {
                    if !enabled("mongo") { return true; }
                    let (maa,hub) = tokio::join!(
                        async { self.stores.maa.run_command(doc!{"ping":1}).await },
                        async { self.stores.hub.run_command(doc!{"ping":1}).await }
                    );
                    maa.is_ok() && hub.is_ok()
                },
                async {
                    !enabled("redis") || redis::cmd("PING").query_async::<String>(&mut redis)
                        .await.is_ok_and(|reply| reply == "PONG")
                },
                async {
                    if !enabled("diskSpace") { return true; }
                    let path = self.path.clone();
                    let minimum = self.threshold as u64;
                    tokio::task::spawn_blocking(move || {
                        rustix::fs::statvfs(path).is_ok_and(|fs|
                            fs.f_bavail.saturating_mul(fs.f_frsize) >= minimum)
                    }).await.unwrap_or(false)
                }
            );
            mongo && cache && disk
        };
        let healthy = timeout(Duration::from_secs(3), checks).await.unwrap_or(false);
        if *self.stopping.borrow() { status("OUT_OF_SERVICE") }
        else if healthy { status("UP") } else { status("DOWN") }
    }
}

fn management(config: &Properties, stores: Stores, stopping: watch::Receiver<bool>) -> Result<Router> {
    if !config.get("management.endpoints.web.exposure.include").split(',').any(|v| matches!(v.trim(), "health" | "*")) {
        return Ok(Router::new());
    }
    let group: Vec<_> = config.get("management.endpoint.health.group.readiness.include")
        .split(',').map(|s| s.trim().to_owned()).collect();
    if group.iter().any(|s| !matches!(s.as_str(), "readinessState" | "mongo" | "redis" | "diskSpace" | "*")) {
        return Err("unknown readiness indicator");
    }
    let state = Arc::new(Probes {
        stores, stopping, group,
        path: config.get("management.health.diskspace.path").into(),
        threshold: config.size("management.health.diskspace.threshold")?,
    });
    let mut routes = Router::new().route("/actuator/health",
        get(|State(p): State<Arc<Probes>>| async move { p.check(false).await }));
    if config.parse("management.endpoint.health.probes.enabled")? {
        routes = routes.route("/actuator/health/liveness", get(|| async { status("UP") }))
            .route("/actuator/health/readiness", get(|State(p): State<Arc<Probes>>| async move { p.check(true).await }));
    }
    Ok(routes.with_state(state))
}

async fn bind(address: &str, port: u16) -> Result<TcpListener> {
    let listener = if address.trim().is_empty() {
        TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await
    } else {
        TcpListener::bind((address.trim(), port)).await
    }.map_err(|_| "cannot bind listener")?;
    tracing::info!(port = listener.local_addr().map_err(|_| "invalid listener")?.port(), "listening");
    Ok(listener)
}

async fn serve(listener: TcpListener, router: Router, mut stop: watch::Receiver<bool>) -> Result<()> {
    axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async move { let _ = stop.changed().await; })
        .await.map_err(|_| "HTTP server failed")
}

pub async fn run(config: &Properties, stores: Stores, mut routes: Router, jobs: Scheduler) -> Result<()> {
    let grace = config.shutdown_timeout()?;
    let enabled = config.scheduled()?;
    let port = config.parse::<u16>("server.port")?;
    let address = config.get("server.address");
    let admin_port = config.parse::<i32>("management.server.port")?;
    let admin_address = config.get("management.server.address").trim();
    let (stop, rx) = watch::channel(false);
    let mut tasks = JoinSet::new();
    let http = bind(address, port).await?;
    let admin = if admin_port == -1 {
        None
    } else {
        let port2 = u16::try_from(admin_port).map_err(|_| "invalid management port")?;
        let probes = management(config, stores, rx.clone())?;
        if port == port2 && port != 0 {
            if !admin_address.is_empty() {
                return Err("management address requires a separate port");
            }
            routes = routes.merge(probes);
            None
        } else {
            let host = if admin_address.is_empty() { address } else { admin_address };
            Some((bind(host, port2).await?, probes))
        }
    };
    let jobs = Arc::new(jobs);
    if enabled {
        jobs.beta.on_ready().await.map_err(|_| "beta initialization failed")?;
        let runner = jobs.clone();
        let shutdown = rx.clone();
        tasks.spawn(async move { runner.run(shutdown).await; Ok(()) });
    }
    if let Some((listener, probes)) = admin {
        tasks.spawn(serve(listener, probes, rx.clone()));
    }
    tasks.spawn(serve(http, routes, rx));
    tokio::select! {
        result = super::shutdown_signal() => result?,
        _ = tasks.join_next() => return Err("runtime task stopped unexpectedly"),
    }
    stop.send_replace(true);
    jobs.accounts.events.close();
    jobs.notifications.events.close();
    if config.get("server.shutdown").eq_ignore_ascii_case("graceful") {
        timeout(grace, async {
            while let Some(result) = tasks.join_next().await {
                result.map_err(|_| "runtime task failed")??;
            }
            Ok(())
        }).await.map_err(|_| "shutdown timeout")?
    } else {
        Ok(())
    }
}
