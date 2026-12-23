mod logging;
mod runtime;
mod scheduler;
use chrono::{DateTime, SecondsFormat};
use std::{collections::BTreeMap, env, sync::Arc};
use tokio::signal;
use yuanhub_application::{
    auth::{Auth, Jwt}, clients::ClientStatistics, consent::{Policy, Service},
    features::{Settings, Value}, system::{Git, ReleaseToken, ShareState, System},
};
use yuanhub_server::{auth::MongoIdentity, config::Properties, snapshots::StateStore, store::{ClientVersions, Stores}};
use yuanhub_server::{accounts::{MongoAccounts, load_catalog}, mail::Sender};
use yuanhub_application::{admin::Authorization, beta, notification};
use yuanhub_server::{admin::MongoAdmin, beta::MongoBeta, notification::MongoNotifications, report::{Directory, Reports}};

fn build_git() -> Option<Git> {
    let id = option_env!("YH_GIT_ID")?;
    let time = DateTime::from_timestamp(option_env!("YH_GIT_TIME")?.parse().ok()?, 0)?;
    Some(Git {
        branch: option_env!("YH_GIT_BRANCH")?,
        commit_id: id,
        short_commit_id: id.get(..7)?,
        commit_time: time.to_rfc3339_opts(SecondsFormat::Secs, true),
    })
}

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    std::panic::set_hook(Box::new(|_| tracing::error!("unexpected panic")));
    let env: BTreeMap<_, _> = env::vars().collect();
    let features = Settings::resolve(&env)?;
    let config = Properties::load(&env)?;
    let media_cleanup_paused = config.parse::<bool>("share.media.cleanup-paused")?;
    let account_closure_paused = config.parse::<bool>("share.account-closure.paused")?;
    let battle_panel_enabled = config.parse::<bool>("share.battle-panel.enabled")?;
    let rules = config.get("share.battle-panel.rules");
    let rules_present = !rules.trim().is_empty() && std::path::Path::new(rules).is_file();
    // No isolated database ownership adapter exists yet.
    if config.active("agent-test") || config.active("test") || config.parse::<bool>("share.agent-test.enabled")? {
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
    logging::init(&config)?;
    if account_closure_paused {
        tracing::info!("scheduled account closure deletion paused");
    }
    let enabled_flags = features.release.items.values().filter(|v| v.value == Value::Flag(true)).count();
    tracing::info!(
        version = config.get("share.info.version"), commit = option_env!("YH_GIT_ID").unwrap_or("unknown"),
        profile = features.release.instance_profile, feature_revision = %features.release.full_revision,
        enabled_flags,
        "starting"
    );
    yuanhub_application::operator::panel::wear_restrictions().map_err(|_| "invalid star restrictions")?;
    tracing::info!(battle_panel_enabled, rules_present, "入战面板引擎未内置，忽略 share.battle-panel.engine，计算不可用");
    let snapshots = if config.active("prod") || env.contains_key("YUANHUB_JAR") || env.contains_key("YUANHUB_BINARY")
        || features.release.instance_profile == "controlled"
    {
        StateStore::Managed(Default::default())
    } else {
        StateStore::Local(ShareState::local(&features))
    };
    let options = config.http()?;
    let jwt = Jwt::new(config.get("share.jwt.secret")).map_err(|_| "JWT signing key is required")?;
    let catalog = load_catalog(env.get("YUANHUB_DOCUMENTS_SHA256").map(String::as_str),
        features.release.instance_profile == "controlled")?;
    let policy = Policy::new(catalog, config.get("share.jwt.secret")).map_err(|_| "invalid choice key")?;
    let sender = Sender::new(&config)?;
    let media_config = yuanhub_server::media::Config::load(&config)?;
    let stores = Stores::connect(&config.databases()?).await?;
    let identity = Arc::new(MongoIdentity::new(&stores).map_err(|_| "cannot initialize password verifier")?);
    let accounts = MongoAccounts::new(identity.clone(), stores.maa.clone(), sender,
        config.parse("share.vcode.expire")?, config.parse("spring.data.mongodb.auto-index-creation")?).await?;
    let auth = Arc::new(Auth::new(identity, jwt, config.parse("share.jwt.expire")?,
        config.parse("share.jwt.refresh-expire")?).map_err(|_| "invalid JWT lifetime")?);
    let users = Arc::new(accounts);
    let service = Arc::new(Service {
        auth, policy, store: users.clone(),
        visible: matches!(features.public.features.get("crossUserVisibility"), Some(Value::Flag(true))),
    });
    let app = Arc::new(System {
        git: build_git(),
        info: config.info(),
        features,
        snapshots: Arc::new(snapshots),
        documents_sha256: env.get("YUANHUB_DOCUMENTS_SHA256").cloned(),
        release_token: ReleaseToken::new(env.get("YUANHUB_RELEASE_METADATA_TOKEN").cloned().unwrap_or_default()),
        clients: ClientStatistics::new(Arc::new(ClientVersions(stores.redis.clone()))),
    });
    let admin = Arc::new(MongoAdmin::new(&stores, config.parse("share.perf.permission-cache-ttl-seconds")?));
    let campaign = beta::Config {
        id: config.get("share.beta.campaign-id").into(),
        local: config.parse("share.beta.local-test-mode")?,
        limit: config.parse("share.beta.capacity-hard-limit")?,
    };
    let auto = config.parse("spring.data.mongodb.auto-index-creation")?;
    let events = Arc::new(notification::Events::default());
    let directory = Arc::new(Directory::new(admin.clone(), &stores.maa, auto).await?);
    let store = Arc::new(MongoNotifications::new(&stores.hub, auto, events.clone(), directory.clone()).await?);
    let beta_store = MongoBeta::new(admin.clone(), campaign, config.parse("share.perf.beta-cache-ttl-seconds")?,
        auto, store.clone()).await?;
    let notifications = Arc::new(notification::Service { store: store.clone(), events, users: service.clone() });
    let beta = Arc::new(beta::Service::new(Arc::new(Authorization::new(admin.clone())), Arc::new(beta_store)));
    let hub = Arc::new(yuanhub_server::account::Hub::new(&stores.hub, auto).await?);
    let panels = Arc::new(yuanhub_server::catalogs::Panels::new(stores.hub.clone()));
    let accounts = Arc::new(yuanhub_application::account::Service {
        store: hub.clone(), today: hub.clone(), users: service.clone(), beta: beta.clone(), system: app.clone(),
        events: Arc::default(), cascade: hub.clone(),
        projection: panels.clone(),
        versions: yuanhub_application::account::Versions::new(config.get("share.jwt.secret"),
            [config.get("share.info.public-base-url").into(), config.get("share.info.domain").into()],
            app.features.release.full_revision.clone()).map_err(|_| "invalid share key")?,
    });
    let help = Arc::new(yuanhub_application::help::Service {
        auth: beta.authorization.clone(),
        store: Arc::new(yuanhub_server::help::Help::new(admin.clone(),auto).await?),
    });
    let media = Arc::new(yuanhub_server::media::Storage::new(admin.clone(),media_config,auto).await?);
    let reports = Arc::new(Reports {
        directory, media: media.clone(), notices: store, consent: service.clone(),
        base: config.get("share.info.public-base-url").into(),
        external: matches!(app.features.public.features.get("externalAnalysis"), Some(Value::Flag(true))),
    });
    let integration = Arc::new(yuanhub_application::integration::Service {
        store: Arc::new(yuanhub_server::integration::Tokens::new(admin.clone(), auto).await?),
        auth: beta.authorization.clone(), external: reports.external,
        reports: reports.clone(), reviews: reports.clone(),
    });
    let diagnostic_store = Arc::new(yuanhub_server::diagnostics::Diagnostics::new(
        &stores, beta.authorization.clone(), reports.clone(), auto, config.parse("share.media.max-size")?).await?);
    let catalogs = Arc::new(yuanhub_server::catalogs::Catalogs::new(
            stores.hub.clone(), auto, config.parse("share.ledger.max-plans-per-user")?,
            config.parse("share.perf.catalog-cache-ttl-seconds")?, &config, yuanhub_server::catalogs::PanelServices {
                panels, media:media.clone(),directory:reports.directory.clone(),max_size:config.parse("share.media.max-size")?,
            }, accounts.clone(),
        ).await?);
    let closure = Arc::new(yuanhub_server::closure::Lifecycle {
        users: users.clone(), hub, media: media.clone(), service: service.clone(),
        accounts: accounts.events.clone(), notifications: notifications.events.clone(),
    });
    let content = yuanhub_api::Content {
        closure: closure.clone(),
        openapi: catalogs.clone(),
        inventory: catalogs.clone(),
        star: catalogs.clone(),
        recruitment: catalogs.clone(),
        operator: catalogs.clone(),
        demo: options.local_ready.then(|| Arc::new(yuanhub_server::demo::Demos(stores.maa.clone())) as Arc<dyn yuanhub_application::demo::Store>),
        stronghold: catalogs.clone(),
        battle_panel_enabled,
        battle: catalogs.clone(),
        yearreview: catalogs.clone(),
        statistics: catalogs.clone(),
        diagnostics: Arc::new(yuanhub_application::diagnostics::Service {
            tokens: diagnostic_store.clone(), intake: diagnostic_store.clone(), center: diagnostic_store,
            jpeg: Arc::new(yuanhub_server::media::Jpeg), beta: beta.clone(), consent: service.clone(), integration,
            enabled: ["thirdPartyConnections", "diagnosticsIntake"].iter().all(|k|
                app.features.release.items.get(*k).is_some_and(|v| v.value == Value::Flag(true))),
        }),
        reports,
        media: Arc::new(yuanhub_application::media::Service {
            help: help.clone(),
            store: media.clone(),
            public_upload: matches!(app.features.public.features.get("publicMediaUpload"), Some(Value::Flag(true))),
            max: config.parse("share.media.max-size")?,
            base: config.get("share.info.public-base-url").into(),
        }),
        help,
        catalogs,
        preferences: Arc::new(yuanhub_server::preferences::Preferences(stores.hub.clone())),
        posts: Arc::new(yuanhub_application::post::Service::new(
            Arc::new(yuanhub_server::post::Posts::new(&stores, auto).await?), &app.features)),
        changelog: Arc::new(yuanhub_application::changelog::Service {
            store: Arc::new(yuanhub_server::changelog::Changelog::new(admin, auto).await?),
            auth: beta.authorization.clone(),
            token: env.get("YUANHUB_CHANGELOG_DRAFT_TOKEN").filter(|s| !s.trim().is_empty())
                .cloned().map(ReleaseToken::new),
        }),
    };
    let jobs = scheduler::Scheduler {
        closure, account_closure_paused,
        accounts: accounts.clone(), notifications: notifications.clone(),
        beta: beta.clone(), system: app.clone(), media, media_cleanup_paused,
    };
    let routes = yuanhub_api::router(app, service, beta, notifications, accounts, content, options)?;
    runtime::run(&config, stores, routes, jobs, users).await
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
