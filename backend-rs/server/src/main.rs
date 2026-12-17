use chrono::Utc;
use std::{collections::BTreeMap, env, future::IntoFuture, sync::Arc, time::Duration};
use tokio::{net::TcpListener, signal, sync::oneshot, time};
use yuanhub_application::{
    clients::ClientStatistics, features::Settings, system::{ReleaseToken, ShareState, System},
};
use yuanhub_server::{config::Properties, snapshots::StateStore, store::{ClientVersions, Stores}};

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    tracing_subscriber::fmt().json().with_target(false).init();
    std::panic::set_hook(Box::new(|_| tracing::error!("unexpected panic")));
    let env: BTreeMap<_, _> = env::vars().collect();
    let features = Settings::resolve(&env)?;
    let config = Properties::load(&env)?;
    // No isolated database ownership adapter exists yet.
    if config.active("agent-test") || config.active("test") || config.get("share.agent-test.enabled") == "true" {
        return Err("test database isolation is not available");
    }
    if config.active("prod") || !config.active("local") {
        let key = config.get("share.jwt.secret");
        if key.trim().encode_utf16().count() < 48
            || ["please-change", "local-development", "local-tests-only"].iter().any(|s| key.starts_with(s))
            || key.chars().all(|c| key.starts_with(c))
            || config.parse::<bool>("debug.email.no-send")?
        {
            return Err("invalid signing or email configuration");
        }
    }
    let snapshots = if config.active("prod") || env.contains_key("YUANHUB_JAR")
        || features.release.instance_profile == "controlled"
    {
        StateStore::Managed(Default::default())
    } else {
        StateStore::Local(ShareState::local(&features))
    };
    let options = config.http()?;
    let port = config.parse::<u16>("server.port")?;
    let grace = config.shutdown_timeout()?;
    let stores = Stores::connect(&config.databases()?).await?;
    let app = Arc::new(System {
        info: config.info(),
        features,
        snapshots: Arc::new(snapshots),
        documents_sha256: env.get("YUANHUB_DOCUMENTS_SHA256").cloned(),
        release_token: ReleaseToken::new(env.get("YUANHUB_RELEASE_METADATA_TOKEN").cloned().unwrap_or_default()),
        clients: ClientStatistics::new(Arc::new(ClientVersions(stores.redis.clone()))),
    });
    let routes = yuanhub_api::router(app.clone(), options).map_err(|_| "invalid CORS configuration")?;
    let listener = TcpListener::bind(("localhost", port)).await.map_err(|_| "cannot bind HTTP port")?;
    tracing::info!(port, "listening locally");
    let flush = tokio::spawn(async move {
        loop {
            time::sleep(Duration::from_secs(60)).await;
            app.clients.flush(Utc::now()).await;
        }
    });

    let (stop, stopped) = oneshot::channel::<()>();
    let server = axum::serve(listener, routes).with_graceful_shutdown(async move {
        let _ = stopped.await;
    }).into_future();
    tokio::pin!(server);
    tokio::select! {
        result = &mut server => result.map_err(|_| "HTTP server failed")?,
        result = shutdown_signal() => {
            result?;
            let _ = stop.send(());
            if config.get("server.shutdown") == "graceful" {
                time::timeout(grace, &mut server).await.map_err(|_| "shutdown timeout")?
                    .map_err(|_| "HTTP drain failed")?;
            }
        }
    }
    flush.abort();
    Ok(())
}

async fn shutdown_signal() -> Result<(), &'static str> {
    #[cfg(unix)]
    {
        use signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).map_err(|_| "cannot watch SIGTERM")?;
        tokio::select! {
            result = signal::ctrl_c() => result.map_err(|_| "cannot watch SIGINT"),
            _ = term.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    signal::ctrl_c().await.map_err(|_| "cannot watch shutdown signal")
}
