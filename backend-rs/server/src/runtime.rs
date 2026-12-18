use crate::scheduler::Scheduler;
use axum::{Json, Router, extract::{Request, State}, http::{HeaderMap, StatusCode, header},
    middleware::{self, Next}, response::{IntoResponse, Response}, routing::get};
use mongodb::bson::doc;
use std::{net::{Ipv4Addr, SocketAddr}, sync::Arc, time::Duration};
use tokio::{net::TcpListener, sync::watch, task::JoinSet, time::timeout};
use yuanhub_server::{accounts::MongoAccounts, config::Properties, store::Stores};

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
            if !(mongo && cache && disk) {
                tracing::warn!(readiness, mongo_ok = mongo, redis_ok = cache, disk_ok = disk, "health check failed");
            }
            mongo && cache && disk
        };
        let healthy = timeout(Duration::from_secs(3), checks).await.unwrap_or_else(|_| {
            tracing::warn!(readiness, "health check timed out");
            false
        });
        if *self.stopping.borrow() { status("OUT_OF_SERVICE") }
        else if healthy { status("UP") } else { status("DOWN") }
    }
}

async fn probe_options(headers: HeaderMap) -> Response {
    if headers.contains_key(header::ORIGIN) && headers.contains_key(header::ACCESS_CONTROL_REQUEST_METHOD) {
        return (StatusCode::FORBIDDEN, axum::body::Body::from("Invalid CORS request")).into_response();
    }
    [(header::ALLOW, "GET,HEAD,OPTIONS")].into_response()
}

async fn probe_media(req: Request, next: Next) -> Response {
    if req.method() == axum::http::Method::OPTIONS { return next.run(req).await; }
    let vendor = "application/vnd.spring-boot.actuator.v3+json";
    let accept = req.headers().get(header::ACCEPT).and_then(|h| h.to_str().ok()).unwrap_or("*/*");
    let Some(mime) = accept.split(',').find_map(|part| {
        match part.split(';').next()?.trim() {
            "*/*" | "application/*" | "application/vnd.spring-boot.actuator.v3+json" => Some(vendor),
            "application/json" => Some("application/json"),
            "application/vnd.spring-boot.actuator.v2+json" => Some("application/vnd.spring-boot.actuator.v2+json"),
            _ => None,
        }
    }) else { return StatusCode::NOT_ACCEPTABLE.into_response(); };
    let mut response = next.run(req).await;
    if response.headers().contains_key(header::CONTENT_TYPE) {
        response.headers_mut().insert(header::CONTENT_TYPE, axum::http::HeaderValue::from_static(mime));
    }
    response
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
    let enabled = config.parse("management.endpoint.health.probes.enabled")?;
    let health = get(move |State(p): State<Arc<Probes>>, uri: axum::http::Uri| async move {
        match uri.path().trim_end_matches('/') {
            "/actuator/health" => {
                let (code, Json(mut body)) = p.check(false).await;
                if enabled { body["groups"] = serde_json::json!(["liveness", "readiness"]); }
                (code, Json(body)).into_response()
            }
            "/actuator/health/liveness" if enabled => status("UP").into_response(),
            "/actuator/health/readiness" if enabled => p.check(true).await.into_response(),
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    }).options(probe_options);
    Ok(Router::new().route("/actuator/health", health.clone())
        .route("/actuator/health/", health.clone())
        .route("/actuator/health/{*component}", health)
        .layer(middleware::from_fn(probe_media))
        .layer(middleware::from_fn(yuanhub_api::security_headers))
        .with_state(state))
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

pub async fn run(
    config: &Properties, stores: Stores, mut routes: Router, jobs: Scheduler, users: Arc<MongoAccounts>,
) -> Result<()> {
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
        tracing::info!("starting beta maintenance");
        jobs.beta.on_ready().await.map_err(|_| "beta initialization failed")?;
        let runner = jobs.clone();
        let shutdown = rx.clone();
        tasks.spawn(async move { runner.run(shutdown).await; Ok(()) });
    }
    if let Some((listener, probes)) = admin {
        tasks.spawn(serve(listener, probes, rx.clone()));
    }
    tasks.spawn(serve(http, routes, rx));
    tracing::info!(scheduling = enabled, "serving");
    tokio::select! {
        result = super::shutdown_signal() => result?,
        _ = tasks.join_next() => return Err("runtime task stopped unexpectedly"),
    }
    tracing::info!("stopping");
    stop.send_replace(true);
    jobs.accounts.events.close();
    jobs.notifications.events.close();
    if config.get("server.shutdown").eq_ignore_ascii_case("graceful") {
        timeout(grace, async {
            while let Some(result) = tasks.join_next().await {
                result.map_err(|_| "runtime task failed")??;
            }
            // In-flight HTTP handlers may enqueue mail right up to completion.
            users.drain_mail().await;
            Result::Ok(())
        }).await.map_err(|_| "shutdown timeout")??;
        tracing::info!("drained");
        Ok(())
    } else {
        Ok(())
    }
}
