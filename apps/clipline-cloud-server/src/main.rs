mod admin;
mod auth;
mod clips;
mod config;
mod db_startup;
mod error;
mod health;
mod limits;
mod logging;
mod mail;
mod media;
mod operator;
mod raster;
mod steamgriddb;
mod uploads;
mod validation;
mod wire_time;

use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::Context;
use axum::{
    body::Body,
    extract::{ConnectInfo, DefaultBodyLimit, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use clipline_cloud_core::jobs::{
    ensure_cleanup_clip_sweep, ensure_cleanup_session_sweep, ensure_optimize_video_backfill,
    JobRunner, JobRunnerConfig,
};
use clipline_cloud_db::{Database, Repositories};
use clipline_cloud_storage::{LocalStorage, S3Storage, S3StorageConfig, SharedStorageBackend};
use config::{Config, ProcessRole, PublicMediaMode, StorageConfig};
use tokio::task::JoinHandle;
use tokio::{
    net::TcpListener,
    sync::{watch, RwLock},
};
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
use tower_http::{catch_panic::CatchPanicLayer, compression::CompressionLayer, services::ServeDir};
use tracing::{info, warn, Instrument};
use url::Url;

const MIB: u64 = 1024 * 1024;
const GAME_CATEGORY_MAP_TTL: Duration = Duration::from_secs(60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
const UPLOAD_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const UPLOAD_MIN_PROGRESS_BYTES: usize = 64 * 1024;
const DEFAULT_CONTENT_SECURITY_POLICY: &str = "default-src 'self'; base-uri 'self'; frame-ancestors 'none'; object-src 'none'; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'";

#[derive(Clone)]
pub(crate) struct AppState {
    pub(crate) config: Arc<Config>,
    pub(crate) database: Database,
    pub(crate) repositories: Repositories,
    pub(crate) storage: SharedStorageBackend,
    pub(crate) auth: auth::AuthRuntime,
    game_category_map_cache: Arc<RwLock<Option<CachedGameCategoryMap>>>,
    readiness: health::ReadinessCache,
}

#[derive(Clone)]
struct CachedGameCategoryMap {
    loaded_at: Instant,
    entries: Arc<HashMap<String, ResolvedGameCategory>>,
}

impl AppState {
    pub(crate) async fn invalidate_game_category_map(&self) {
        *self.game_category_map_cache.write().await = None;
    }

    pub(crate) fn request_public_url(&self, headers: &HeaderMap) -> url::Url {
        request_public_url(&self.config, headers)
    }
}

pub(crate) fn request_public_url(config: &Config, headers: &HeaderMap) -> url::Url {
    config.public_url_for_parts(
        header_opt(headers, header::ORIGIN.as_str()),
        header_opt(headers, header::HOST.as_str()),
        header_opt(headers, "x-forwarded-proto"),
    )
}

fn header_opt<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

#[derive(Debug, Clone)]
pub(crate) struct ClientIp(pub(crate) String);

impl ClientIp {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

async fn game_display_name_map(
    state: &AppState,
) -> Result<Arc<HashMap<String, ResolvedGameCategory>>, error::ApiError> {
    if let Some(cached) = state.game_category_map_cache.read().await.as_ref() {
        if cached.loaded_at.elapsed() < GAME_CATEGORY_MAP_TTL {
            return Ok(cached.entries.clone());
        }
    }
    let mut cache = state.game_category_map_cache.write().await;
    if let Some(cached) = cache.as_ref() {
        if cached.loaded_at.elapsed() < GAME_CATEGORY_MAP_TTL {
            return Ok(cached.entries.clone());
        }
    }
    let categories = state
        .repositories
        .game_categories
        .list()
        .await?
        .into_iter()
        .map(|category| (category.id.clone(), category))
        .collect::<HashMap<_, _>>();
    let entries: Arc<HashMap<String, ResolvedGameCategory>> = Arc::new(
        state
            .repositories
            .game_categories
            .list_all_names()
            .await?
            .into_iter()
            .filter_map(|name| {
                categories.get(&name.category_id).map(|category| {
                    (
                        name.reported_name.to_lowercase(),
                        ResolvedGameCategory {
                            id: category.id.clone(),
                            display_name: category.display_name.clone(),
                            video_art_url: category
                                .video_artwork_thumb_url
                                .as_ref()
                                .zip(category.video_artwork_id)
                                .map(|(_, artwork_id)| {
                                    format!(
                                        "/api/v1/public/game-categories/{}/artwork/video?v={artwork_id}",
                                        category.id
                                    )
                                }),
                            icon_url: category
                                .icon_artwork_thumb_url
                                .as_ref()
                                .zip(category.icon_artwork_id)
                                .map(|(_, artwork_id)| {
                                    format!(
                                        "/api/v1/public/game-categories/{}/artwork/icon?v={artwork_id}",
                                        category.id
                                    )
                                }),
                        },
                    )
                })
            })
            .collect(),
    );
    *cache = Some(CachedGameCategoryMap {
        loaded_at: Instant::now(),
        entries: entries.clone(),
    });
    Ok(entries)
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedGameCategory {
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) video_art_url: Option<String>,
    pub(crate) icon_url: Option<String>,
}

fn game_display_name(
    game_name: Option<&str>,
    display_names: &HashMap<String, ResolvedGameCategory>,
) -> Option<String> {
    game_name.and_then(|name| {
        display_names
            .get(&name.to_lowercase())
            .map(|category| category.display_name.clone())
    })
}

fn game_category_id(
    game_name: Option<&str>,
    display_names: &HashMap<String, ResolvedGameCategory>,
) -> Option<String> {
    game_name.and_then(|name| {
        display_names
            .get(&name.to_lowercase())
            .map(|category| category.id.clone())
    })
}

fn game_video_art_url(
    game_name: Option<&str>,
    display_names: &HashMap<String, ResolvedGameCategory>,
) -> Option<String> {
    game_name.and_then(|name| {
        display_names
            .get(&name.to_lowercase())
            .and_then(|category| category.video_art_url.clone())
    })
}

fn game_icon_url(
    game_name: Option<&str>,
    display_names: &HashMap<String, ResolvedGameCategory>,
) -> Option<String> {
    game_name.and_then(|name| {
        display_names
            .get(&name.to_lowercase())
            .and_then(|category| category.icon_url.clone())
    })
}

/// Pins glibc's mmap threshold. By default glibc raises it after the first large
/// free, so each 19 MiB Argon2 buffer then lives in, and stays with, the arena of
/// whichever thread hashed a password. A fixed threshold returns them to the OS.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn release_large_allocations_on_free() {
    // SAFETY: mallopt only updates allocator parameters and takes no pointers.
    unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, MIB as libc::c_int) };
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    release_large_allocations_on_free();
    match operator::parse_invocation(std::env::args().skip(1))? {
        operator::Invocation::Server => {}
        operator::Invocation::Help => {
            operator::print_help();
            return Ok(());
        }
        operator::Invocation::ResetPassword(command) => {
            let config = Config::from_env().context("failed to load configuration")?;
            return operator::reset_password(command, &config).await;
        }
    }

    let config = Config::from_env().context("failed to load configuration")?;
    logging::init(&config.log_level).context("failed to initialize logging")?;

    log_config_summary(&config);

    for warning in config.startup_warnings() {
        warn!(event = "config.warning", message = %warning);
    }

    run(config).await
}

async fn run(config: Config) -> anyhow::Result<()> {
    let bind_addr = config.bind_addr;
    let process_role = config.process_role;
    let config = Arc::new(config);
    let database = db_startup::connect_and_migrate(&config.database_url)
        .await
        .context("failed to connect database and run migrations")?;

    info!(
        event = "database.ready",
        backend = ?database.kind(),
    );
    let repositories = Repositories::new(database.clone());
    repositories
        .reconcile_game_categories()
        .await
        .context("failed to reconcile game categories")?;
    if process_role.runs_http() {
        auth::ensure_first_admin(&config, &repositories)
            .await
            .context("failed to ensure first owner user")?;
    } else {
        info!(
            event = "auth.bootstrap_admin.skipped",
            process_role = process_role.as_str()
        );
    }

    let storage = build_storage(&config)
        .await
        .context("failed to initialize storage backend")?;
    info!(
        event = "storage.selected",
        backend = config.storage_backend_name(),
    );

    match process_role {
        ProcessRole::All => {
            let (job_shutdown_tx, job_runner_handle) =
                start_job_runner(&config, repositories.clone(), storage.clone(), "server").await?;
            let server_result = run_http_server(
                config,
                database,
                repositories,
                storage,
                bind_addr,
                Some(job_shutdown_tx.clone()),
            )
            .await;
            stop_job_runner(job_shutdown_tx, job_runner_handle).await;
            server_result?;
        }
        ProcessRole::Web => {
            run_http_server(config, database, repositories, storage, bind_addr, None).await?;
        }
        ProcessRole::Worker => {
            let (job_shutdown_tx, job_runner_handle) =
                start_job_runner(&config, repositories, storage, "worker").await?;
            shutdown_signal().await;
            stop_job_runner(job_shutdown_tx, job_runner_handle).await;
        }
    }

    Ok(())
}

async fn run_http_server(
    config: Arc<Config>,
    database: Database,
    repositories: Repositories,
    storage: SharedStorageBackend,
    bind_addr: SocketAddr,
    job_shutdown: Option<watch::Sender<bool>>,
) -> anyhow::Result<()> {
    let auth_runtime = auth::AuthRuntime::new(config.session_secret.as_deref());
    let app = router(config, database, repositories, storage, auth_runtime);
    let listener = TcpListener::bind(bind_addr)
        .await
        .with_context(|| format!("failed to bind {bind_addr}"))?;
    let local_addr = listener
        .local_addr()
        .context("failed to read local address")?;

    info!(event = "server.listening", bind_addr = %local_addr);

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        shutdown_signal().await;
        if let Some(sender) = job_shutdown {
            let _ = sender.send(true);
        }
    })
    .await
    .context("server failed")
}

async fn start_job_runner(
    config: &Config,
    repositories: Repositories,
    storage: SharedStorageBackend,
    runner_prefix: &str,
) -> anyhow::Result<(watch::Sender<bool>, JoinHandle<()>)> {
    clipline_cloud_core::media_processing::check_sandbox_support()
        .context("media worker filesystem sandbox is unavailable")?;
    clipline_cloud_core::media_processing::cleanup_abandoned_scratch()
        .await
        .context("failed to clean abandoned media scratch files")?;
    ensure_cleanup_session_sweep(&repositories)
        .await
        .context("failed to schedule cleanup session sweep")?;
    ensure_cleanup_clip_sweep(&repositories)
        .await
        .context("failed to schedule cleanup clip sweep")?;
    if config.video_optimization.enabled && config.video_optimization.backfill {
        ensure_optimize_video_backfill(&repositories)
            .await
            .context("failed to schedule video optimization backfill")?;
    }

    let (job_shutdown_tx, job_shutdown_rx) = watch::channel(false);
    let job_runner = JobRunner::new(
        repositories,
        storage,
        JobRunnerConfig {
            runner_id: format!("{runner_prefix}-{}", clipline_cloud_db::new_ulid()),
            poll_interval: config.job_poll_interval,
            concurrency: config.job_concurrency,
            lock_timeout: config.job_lock_timeout,
            retry_base_delay: config.job_retry_base_delay,
            retry_max_delay: config.job_retry_max_delay,
            video_optimization: config.video_optimization.clone(),
            media_processing: config.media_processing.clone(),
        },
    );
    Ok((
        job_shutdown_tx,
        tokio::spawn(job_runner.run_until_shutdown(job_shutdown_rx)),
    ))
}

async fn stop_job_runner(job_shutdown_tx: watch::Sender<bool>, job_runner_handle: JoinHandle<()>) {
    let _ = job_shutdown_tx.send(true);
    if let Err(error) = job_runner_handle.await {
        warn!(event = "jobs.runner_join_failed", error = %error);
    }
}

fn log_config_summary(config: &Config) {
    info!(
        event = "config.loaded",
        process_role = config.process_role.as_str(),
        public_url = %config.public_url,
        additional_public_urls = ?config
            .additional_public_urls
            .iter()
            .map(url::Url::as_str)
            .collect::<Vec<_>>(),
        database_url = %redact_url_credentials(&config.database_url),
        storage_backend = config.storage_backend_name(),
        bootstrap_admin_username_configured = config.bootstrap_admin_username.is_some(),
        bootstrap_admin_password_configured = config.bootstrap_admin_password.is_some(),
        max_upload_size_bytes = config.max_upload_size_bytes,
        upload_part_size_bytes = config.upload_part_size_bytes,
        single_put_max_bytes = config.single_put_max_bytes,
        upload_session_ttl_seconds = config.upload_session_ttl.as_secs(),
        direct_s3_uploads = config.direct_s3_uploads,
        job_poll_interval_seconds = config.job_poll_interval.as_secs(),
        job_lock_timeout_seconds = config.job_lock_timeout.as_secs(),
        job_retry_base_delay_seconds = config.job_retry_base_delay.as_secs(),
        job_retry_max_delay_seconds = config.job_retry_max_delay.as_secs(),
        video_optimization_enabled = config.video_optimization.enabled,
        video_optimization_crf = config.video_optimization.settings.crf,
        video_optimization_preset = %config.video_optimization.settings.preset.as_str(),
        video_optimization_max_width = ?config.video_optimization.settings.max_width,
        video_optimization_min_savings_percent = config.video_optimization.min_savings_percent,
        video_optimization_keep_original = config.video_optimization.keep_original,
        video_optimization_backfill = config.video_optimization.backfill,
        public_media_mode = config.public_media_mode.as_str(),
        public_read_url_ttl_seconds = config.public_read_url_ttl.as_secs(),
        max_active_upload_sessions_per_user = config.max_active_upload_sessions_per_user,
        user_storage_quota_bytes = config.user_storage_quota_bytes,
        global_storage_warning_threshold_bytes = config.global_storage_warning_threshold_bytes,
        trusted_proxy_hops = ?config.trusted_proxy_hops,
        session_secret_configured = config.session_secret.is_some(),
        static_dir = %config.static_dir.display(),
    );

    match &config.storage {
        StorageConfig::Local { data_dir } => {
            info!(event = "config.storage.local", data_dir = %data_dir.display());
        }
        StorageConfig::S3 {
            endpoint,
            bucket,
            region,
            access_key_id,
            secret_access_key,
            force_path_style,
            prefix,
        } => {
            info!(
                event = "config.storage.s3",
                endpoint = %endpoint,
                bucket = %bucket,
                region = %region,
                credentials_configured = !access_key_id.is_empty() && !secret_access_key.is_empty(),
                force_path_style = *force_path_style,
                prefix = prefix.as_deref().unwrap_or(""),
            );
        }
    }
}

fn redact_url_credentials(raw_url: &str) -> String {
    let Ok(mut url) = Url::parse(raw_url) else {
        return "<redacted>".to_string();
    };
    if !url.username().is_empty() {
        let _ = url.set_username("***");
    }
    if url.password().is_some() {
        let _ = url.set_password(Some("***"));
    }
    let pairs: Vec<_> = url
        .query_pairs()
        .map(|(key, value)| {
            let secret = matches!(
                key.to_ascii_lowercase().as_str(),
                "password" | "pass" | "pwd" | "token" | "secret" | "sslpassword"
            );
            (
                key.into_owned(),
                if secret {
                    "***".to_owned()
                } else {
                    value.into_owned()
                },
            )
        })
        .collect();
    if !pairs.is_empty() {
        url.query_pairs_mut().clear().extend_pairs(pairs);
    }
    url.to_string()
}

async fn build_storage(config: &Config) -> anyhow::Result<SharedStorageBackend> {
    match &config.storage {
        StorageConfig::Local { data_dir } => Ok(Arc::new(LocalStorage::new(data_dir.clone()))),
        StorageConfig::S3 {
            endpoint,
            bucket,
            region,
            access_key_id,
            secret_access_key,
            force_path_style,
            prefix,
        } => Ok(Arc::new(
            S3Storage::new(S3StorageConfig {
                endpoint: endpoint.clone(),
                bucket: bucket.clone(),
                region: region.clone(),
                access_key_id: access_key_id.clone(),
                secret_access_key: secret_access_key.clone(),
                force_path_style: *force_path_style,
                prefix: prefix.clone(),
            })
            .await?,
        )),
    }
}

fn router(
    config: Arc<Config>,
    database: Database,
    repositories: Repositories,
    storage: SharedStorageBackend,
    auth: auth::AuthRuntime,
) -> Router {
    let static_files = ServeDir::new(&config.static_dir);
    let max_upload_request_body_bytes = upload_request_body_limit(&config);
    let state = AppState {
        config: config.clone(),
        database,
        repositories,
        storage,
        auth,
        game_category_map_cache: Arc::default(),
        readiness: health::ReadinessCache::default(),
    };
    let cache_warm_state = state.clone();
    tokio::spawn(async move {
        media::warm_game_category_artwork_cache(&cache_warm_state).await;
    });

    Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .route("/", get(spa_index))
        .route("/login", get(spa_index))
        .route("/reset-password", get(spa_index))
        .route("/about", get(spa_index))
        .route("/public", get(spa_index))
        .route("/search", get(spa_index))
        .route("/games", get(spa_index))
        .route("/game/{*path}", get(spa_index))
        .route("/library", get(spa_index))
        .route("/admin", get(spa_index))
        .route("/admin/game-categories", get(spa_index))
        .route("/admin/game-categories/{*path}", get(spa_index))
        .route("/account", get(spa_index))
        .route("/profile", get(spa_index))
        .route("/u/{*path}", get(spa_index))
        .route("/clip/{*path}", get(spa_index))
        .merge(auth::routes())
        .merge(admin::routes())
        .merge(clips::routes())
        .merge(media::routes())
        .merge(uploads::routes(max_upload_request_body_bytes))
        .fallback_service(static_files)
        .layer(DefaultBodyLimit::max(
            config::DEFAULT_REQUEST_BODY_LIMIT_BYTES,
        ))
        .layer(middleware::from_fn(public_read_budget))
        .layer(middleware::from_fn(request_timeout))
        .layer(middleware::from_fn_with_state(
            config.clone(),
            secure_headers,
        ))
        .layer(middleware::from_fn_with_state(
            config.clone(),
            attach_client_ip,
        ))
        .layer(
            CompressionLayer::new()
                .compress_when(DefaultPredicate::new().and(NotForContentType::const_new("video/"))),
        )
        .layer(CatchPanicLayer::new())
        .layer(middleware::from_fn(trace_request))
        .with_state(state)
}

async fn public_read_budget(request: Request<Body>, next: Next) -> Response {
    if request.method() == axum::http::Method::GET
        && request.uri().path().starts_with("/api/v1/public/")
    {
        let actor = request
            .extensions()
            .get::<ClientIp>()
            .map(|ip| ip.0.as_str())
            .unwrap_or("unknown");
        let source = limits::source_key(actor);
        let query = request.uri().query().unwrap_or("");
        if url::form_urlencoded::parse(query.as_bytes())
            .any(|(key, value)| key == "q" && !value.trim().is_empty())
        {
            if let Err(error) =
                limits::check("public-search-source", &source, 30, Duration::from_secs(60))
            {
                return error.into_response();
            }
            if let Err(error) =
                limits::check("public-search-global", "all", 120, Duration::from_secs(60))
            {
                return error.into_response();
            }
        }
        if let Err(error) = limits::check("public-read", &source, 120, Duration::from_secs(60)) {
            return error.into_response();
        }
    }
    next.run(request).await
}

async fn request_timeout(mut request: Request<Body>, next: Next) -> Response {
    let segments: Vec<_> = request.uri().path().split('/').collect();
    let upload_body = request.method() == axum::http::Method::PUT
        && matches!(
            segments.as_slice(),
            ["", "api", "v1", "uploads", _, "content"]
                | ["", "api", "v1", "uploads", _, "parts", _]
        );
    if upload_body {
        let (deadline, mut updates) = watch::channel(tokio::time::Instant::now() + REQUEST_TIMEOUT);
        let inner = std::mem::replace(request.body_mut(), Body::empty());
        *request.body_mut() = Body::new(UploadProgressBody {
            inner,
            deadline: deadline.clone(),
            reading: false,
            progress_deadline: tokio::time::Instant::now() + UPLOAD_IDLE_TIMEOUT,
            progress_bytes: 0,
        });
        let response = next.run(request);
        tokio::pin!(response);
        loop {
            let until = *updates.borrow_and_update();
            tokio::select! {
                response = &mut response => return response,
                _ = tokio::time::sleep_until(until) => return StatusCode::REQUEST_TIMEOUT.into_response(),
                _ = updates.changed() => {},
            }
        }
    }
    tokio::time::timeout(REQUEST_TIMEOUT, next.run(request))
        .await
        .unwrap_or_else(|_| StatusCode::REQUEST_TIMEOUT.into_response())
}

// Auth runs before the first body poll. While receiving, each nonempty data
// frame renews the idle deadline. Receiving 64 KiB also renews the progress
// deadline, so trickling tiny frames cannot keep a slot forever. EOF restores
// the normal processing deadline.
struct UploadProgressBody {
    inner: Body,
    deadline: watch::Sender<tokio::time::Instant>,
    reading: bool,
    progress_deadline: tokio::time::Instant,
    progress_bytes: usize,
}

impl http_body::Body for UploadProgressBody {
    type Data = axum::body::Bytes;
    type Error = axum::Error;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        let body = self.get_mut();
        if !body.reading {
            body.reading = true;
            body.progress_deadline = tokio::time::Instant::now() + UPLOAD_IDLE_TIMEOUT;
            body.deadline
                .send_replace(tokio::time::Instant::now() + UPLOAD_IDLE_TIMEOUT);
        }
        let frame = std::pin::Pin::new(&mut body.inner).poll_frame(cx);
        match &frame {
            std::task::Poll::Ready(Some(Ok(frame)))
                if frame.data_ref().is_some_and(|data| !data.is_empty()) =>
            {
                let now = tokio::time::Instant::now();
                body.progress_bytes = body
                    .progress_bytes
                    .saturating_add(frame.data_ref().unwrap().len());
                if body.progress_bytes >= UPLOAD_MIN_PROGRESS_BYTES {
                    body.progress_bytes = 0;
                    body.progress_deadline = now + UPLOAD_IDLE_TIMEOUT;
                }
                body.deadline.send_replace(if body.inner.is_end_stream() {
                    now + REQUEST_TIMEOUT
                } else {
                    (now + UPLOAD_IDLE_TIMEOUT).min(body.progress_deadline)
                });
            }
            std::task::Poll::Ready(None | Some(Err(_))) => {
                body.deadline
                    .send_replace(tokio::time::Instant::now() + REQUEST_TIMEOUT);
            }
            _ => {}
        }
        frame
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }
    fn size_hint(&self) -> http_body::SizeHint {
        self.inner.size_hint()
    }
}

async fn trace_request(request: Request<Body>, next: Next) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    // Router::layer runs after Axum matches the route and inserts MatchedPath.
    let route = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|path| path.as_str().to_string())
        .unwrap_or_else(|| "static".to_string());
    let span = tracing::info_span!("http.request", method = %method, route = %route);
    let response = next.run(request).instrument(span).await;
    info!(event = "http.response", method = %method, route = %route,
        status = response.status().as_u16(), latency_us = started.elapsed().as_micros() as u64);
    response
}

async fn spa_index(State(state): State<AppState>) -> Result<Response, StatusCode> {
    let index_path = state.config.static_dir.join("index.html");
    let bytes = tokio::fs::read(index_path)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        Body::from(bytes),
    )
        .into_response())
}

async fn attach_client_ip(
    State(config): State<Arc<Config>>,
    ConnectInfo(remote_addr): ConnectInfo<SocketAddr>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    let client_ip = resolve_client_ip(&config, remote_addr, request.headers());
    request.extensions_mut().insert(ClientIp(client_ip));
    next.run(request).await
}

async fn secure_headers(
    State(config): State<Arc<Config>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path();
    let api = path.starts_with("/api/");
    let public = path.starts_with("/api/v1/public/");
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    // Public clip and comment JSON can also contain viewer-specific permissions.
    if api && !(public && headers.contains_key(header::CACHE_CONTROL)) {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.append(
            header::VARY,
            HeaderValue::from_static("Cookie, Authorization"),
        );
    }
    if !headers.contains_key(HeaderName::from_static("content-security-policy")) {
        headers.insert(
            HeaderName::from_static("content-security-policy"),
            content_security_policy(&config),
        );
    }
    insert_static_header(
        headers,
        HeaderName::from_static("x-content-type-options"),
        "nosniff",
    );
    insert_static_header(
        headers,
        HeaderName::from_static("referrer-policy"),
        "no-referrer",
    );
    insert_static_header(
        headers,
        HeaderName::from_static("permissions-policy"),
        "camera=(), microphone=(), geolocation=(), payment=(), usb=()",
    );
    if config.public_url.scheme() == "https" {
        insert_static_header(
            headers,
            HeaderName::from_static("strict-transport-security"),
            "max-age=31536000; includeSubDomains",
        );
    }
    response
}

fn insert_static_header(headers: &mut HeaderMap, name: HeaderName, value: &'static str) {
    if !headers.contains_key(&name) {
        headers.insert(name, HeaderValue::from_static(value));
    }
}

fn content_security_policy(config: &Config) -> HeaderValue {
    let media_sources = presigned_media_sources(config);
    if media_sources.is_empty() {
        return HeaderValue::from_static(DEFAULT_CONTENT_SECURITY_POLICY);
    }
    let policy = format!(
        "default-src 'self'; base-uri 'self'; frame-ancestors 'none'; object-src 'none'; img-src 'self' data: blob:; media-src 'self' blob: {}; connect-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'",
        media_sources.join(" ")
    );
    HeaderValue::from_str(&policy)
        .unwrap_or_else(|_| HeaderValue::from_static(DEFAULT_CONTENT_SECURITY_POLICY))
}

fn presigned_media_sources(config: &Config) -> Vec<String> {
    storage_presigned_media_sources(&config.storage, config.public_media_mode)
}

fn storage_presigned_media_sources(
    storage: &StorageConfig,
    public_media_mode: PublicMediaMode,
) -> Vec<String> {
    if public_media_mode != PublicMediaMode::Presigned {
        return Vec::new();
    }
    let StorageConfig::S3 {
        endpoint,
        force_path_style,
        ..
    } = storage
    else {
        return Vec::new();
    };
    let Ok(url) = url::Url::parse(endpoint) else {
        return Vec::new();
    };
    let origin = url.origin().ascii_serialization();
    if origin == "null" {
        return Vec::new();
    }

    let mut sources = vec![origin];
    if !force_path_style && url.scheme() == "https" {
        if let Some(host) = url.host_str() {
            sources.push(format!("https://*.{host}"));
        }
    }
    sources
}

fn resolve_client_ip(config: &Config, remote_addr: SocketAddr, headers: &HeaderMap) -> String {
    resolve_client_ip_from_trusted(&config.trusted_proxy_hops, remote_addr, headers)
}

fn resolve_client_ip_from_trusted(
    trusted_proxy_hops: &[std::net::IpAddr],
    remote_addr: SocketAddr,
    headers: &HeaderMap,
) -> String {
    let remote_ip = remote_addr.ip();
    let Some(mut chain) = forwarded_for_chain(headers) else {
        return remote_ip.to_string();
    };
    chain.push(remote_ip);
    while chain
        .last()
        .is_some_and(|ip| trusted_proxy_hops.contains(ip))
    {
        chain.pop();
    }
    chain.last().copied().unwrap_or(remote_ip).to_string()
}

fn forwarded_for_chain(headers: &HeaderMap) -> Option<Vec<std::net::IpAddr>> {
    let value = headers
        .get(HeaderName::from_static("x-forwarded-for"))?
        .to_str()
        .ok()?;
    // Only trust the valid suffix: malformed entries to its left cannot erase
    // the client address, or make us cross an untrusted proxy boundary.
    let mut chain = Vec::new();
    for entry in value.split(',').rev() {
        let Ok(ip) = entry.trim().parse::<std::net::IpAddr>() else {
            break;
        };
        chain.push(ip);
    }
    chain.reverse();
    (!chain.is_empty()).then_some(chain)
}

fn upload_request_body_limit(config: &Config) -> usize {
    let derived_part_size = round_up_to_mib_saturating(
        config
            .max_upload_size_bytes
            .div_ceil(10_000)
            .max(config.upload_part_size_bytes),
    )
    .max(config.single_put_max_bytes);
    usize::try_from(derived_part_size).unwrap_or(usize::MAX)
}

fn round_up_to_mib_saturating(value: u64) -> u64 {
    value
        .checked_add(MIB - 1)
        .map(|value| (value / MIB) * MIB)
        .unwrap_or(u64::MAX)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            warn!(event = "server.shutdown_signal_error", signal = "ctrl_c", error = %error);
        }
    };

    #[cfg(unix)]
    {
        let terminate = async {
            match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                Ok(mut signal) => {
                    signal.recv().await;
                }
                Err(error) => {
                    warn!(event = "server.shutdown_signal_error", signal = "sigterm", error = %error);
                }
            }
        };

        tokio::select! {
            _ = ctrl_c => {}
            _ = terminate => {}
        }
    }

    #[cfg(not(unix))]
    {
        ctrl_c.await;
    }

    info!(event = "server.shutdown");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::readiness_response;
    use axum::body::to_bytes;
    use axum::Json;
    use clipline_cloud_db::NewUser;
    use serde_json::{json, Value};
    use tower::ServiceExt;
    use tracing::instrument::WithSubscriber;

    struct TestRouter {
        app: Router,
        repositories: Repositories,
        _temp_dir: tempfile::TempDir,
    }

    struct UnreadableBody;

    impl tokio::io::AsyncRead for UnreadableBody {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            _: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            panic!("rejected uploads must not read the request body");
        }
    }

    pub(crate) fn unreadable_body() -> Body {
        Body::from_stream(tokio_util::io::ReaderStream::new(UnreadableBody))
    }

    #[tokio::test]
    async fn unauthenticated_uploads_are_rejected_without_reading_bodies() {
        let test = test_router().await;
        for uri in [
            "/api/v1/uploads/missing/content",
            "/api/v1/uploads/missing/parts/1",
        ] {
            for authorization in [None, Some("Bearer invalid")] {
                let mut request = Request::builder()
                    .method("PUT")
                    .uri(uri)
                    .header(header::CONTENT_TYPE, "video/mp4");
                if let Some(value) = authorization {
                    request = request.header(header::AUTHORIZATION, value);
                }
                let response = test
                    .app
                    .clone()
                    .oneshot(request_with_connect_info(
                        request.body(unreadable_body()).unwrap(),
                    ))
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
            }
        }
    }

    #[tokio::test]
    async fn requests_with_stalled_bodies_time_out() {
        struct StalledBody;
        impl tokio::io::AsyncRead for StalledBody {
            fn poll_read(
                self: std::pin::Pin<&mut Self>,
                _: &mut std::task::Context<'_>,
                _: &mut tokio::io::ReadBuf<'_>,
            ) -> std::task::Poll<std::io::Result<()>> {
                std::task::Poll::Pending
            }
        }
        let test = test_router().await;
        tokio::time::pause();
        let body = Body::from_stream(tokio_util::io::ReaderStream::new(StalledBody));
        let request = request_with_connect_info(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(body)
                .unwrap(),
        );
        let response = test.app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
    }

    #[tokio::test(start_paused = true)]
    async fn uploads_can_progress_past_the_normal_request_deadline() {
        use tokio::io::AsyncWriteExt;
        let app = Router::new()
            .route(
                "/api/v1/uploads/{id}/content",
                axum::routing::put(|body: axum::body::Bytes| async move {
                    assert_eq!(body.len(), 8 * UPLOAD_MIN_PROGRESS_BYTES);
                    StatusCode::OK
                }),
            )
            .layer(middleware::from_fn(request_timeout));
        let (mut writer, reader) = tokio::io::duplex(UPLOAD_MIN_PROGRESS_BYTES);
        let sender = tokio::spawn(async move {
            for _ in 0..8 {
                writer
                    .write_all(&vec![b'x'; UPLOAD_MIN_PROGRESS_BYTES])
                    .await
                    .unwrap();
                tokio::time::sleep(Duration::from_secs(20)).await;
            }
        });
        let body = Body::from_stream(tokio_util::io::ReaderStream::new(reader));
        let started = tokio::time::Instant::now();
        let response = app
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/uploads/test/content")
                    .body(body)
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(started.elapsed() > REQUEST_TIMEOUT);
        sender.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn trickling_uploads_time_out_and_release_capacity() {
        use tokio::io::AsyncWriteExt;
        let workers = Arc::new(tokio::sync::Semaphore::new(1));
        let handler_workers = workers.clone();
        let app = Router::new()
            .route(
                "/api/v1/uploads/{id}/content",
                axum::routing::put(move |body: Body| {
                    let workers = handler_workers.clone();
                    async move {
                        let _permit = workers.try_acquire().unwrap();
                        axum::body::to_bytes(body, usize::MAX).await.unwrap();
                        StatusCode::OK
                    }
                }),
            )
            .layer(middleware::from_fn(request_timeout));
        let (mut writer, reader) = tokio::io::duplex(8);
        let sender = tokio::spawn(async move {
            writer.write_all(b"x").await.unwrap();
            tokio::time::sleep(Duration::from_secs(29)).await;
            writer.write_all(b"x").await.unwrap();
            tokio::time::sleep(Duration::from_secs(29)).await;
        });
        let started = tokio::time::Instant::now();
        let response = app
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/uploads/test/content")
                    .body(Body::from_stream(tokio_util::io::ReaderStream::new(reader)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(started.elapsed(), UPLOAD_IDLE_TIMEOUT);
        assert_eq!(workers.available_permits(), 1);
        sender.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn stalled_uploads_and_post_upload_processing_are_bounded() {
        let app = Router::new()
            .route(
                "/api/v1/uploads/{id}/parts/{part}",
                axum::routing::put(|_: axum::body::Bytes| async {
                    tokio::time::sleep(REQUEST_TIMEOUT + Duration::from_secs(1)).await;
                    StatusCode::OK
                }),
            )
            .layer(middleware::from_fn(request_timeout));
        let (_writer, reader) = tokio::io::duplex(8);
        let body = Body::from_stream(tokio_util::io::ReaderStream::new(reader));
        let started = tokio::time::Instant::now();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/uploads/test/parts/1")
                    .body(body)
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(started.elapsed(), UPLOAD_IDLE_TIMEOUT);
        let started = tokio::time::Instant::now();
        let response = app
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/uploads/test/parts/1")
                    .body(Body::from("complete body"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(started.elapsed(), REQUEST_TIMEOUT);
    }

    fn headers_with_xff(value: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            HeaderName::from_static("x-forwarded-for"),
            HeaderValue::from_static(value),
        );
        headers
    }

    #[test]
    fn forwarded_for_uses_rightmost_untrusted_hop() {
        let headers = headers_with_xff("198.51.100.9, 203.0.113.7");
        let trusted = ["10.0.0.2".parse().unwrap()];
        let remote_addr = "10.0.0.2:443".parse().unwrap();

        assert_eq!(
            resolve_client_ip_from_trusted(&trusted, remote_addr, &headers),
            "203.0.113.7"
        );
    }

    #[test]
    fn forwarded_for_strips_trusted_trailing_proxy_hops() {
        let headers = headers_with_xff("203.0.113.7, 10.0.0.1");
        let trusted = ["10.0.0.1".parse().unwrap(), "10.0.0.2".parse().unwrap()];
        let remote_addr = "10.0.0.2:443".parse().unwrap();

        assert_eq!(
            resolve_client_ip_from_trusted(&trusted, remote_addr, &headers),
            "203.0.113.7"
        );
    }

    #[test]
    fn untrusted_remote_peer_ignores_forwarded_for() {
        let headers = headers_with_xff("203.0.113.7");
        let trusted = ["10.0.0.2".parse().unwrap()];
        let remote_addr = "198.51.100.9:443".parse().unwrap();

        assert_eq!(
            resolve_client_ip_from_trusted(&trusted, remote_addr, &headers),
            "198.51.100.9"
        );
    }

    #[test]
    fn upload_request_body_limit_rounds_derived_part_size() {
        assert_eq!(round_up_to_mib_saturating((64 * MIB) + 1), 65 * MIB);
    }

    #[test]
    fn presigned_media_csp_sources_include_virtual_host_subdomains() {
        let storage = StorageConfig::S3 {
            endpoint: "https://t3.storageapi.dev/path".to_string(),
            bucket: "clipline".to_string(),
            region: "auto".to_string(),
            access_key_id: "access".to_string(),
            secret_access_key: "secret".to_string(),
            force_path_style: false,
            prefix: None,
        };

        assert_eq!(
            storage_presigned_media_sources(&storage, PublicMediaMode::Presigned),
            vec![
                "https://t3.storageapi.dev".to_string(),
                "https://*.t3.storageapi.dev".to_string()
            ]
        );
        assert_eq!(
            storage_presigned_media_sources(&storage, PublicMediaMode::Proxy),
            Vec::<String>::new()
        );
    }

    #[test]
    fn presigned_media_csp_sources_omit_wildcard_for_path_style_s3() {
        let storage = StorageConfig::S3 {
            endpoint: "https://r2.example.com".to_string(),
            bucket: "clipline".to_string(),
            region: "auto".to_string(),
            access_key_id: "access".to_string(),
            secret_access_key: "secret".to_string(),
            force_path_style: true,
            prefix: None,
        };

        assert_eq!(
            storage_presigned_media_sources(&storage, PublicMediaMode::Presigned),
            vec!["https://r2.example.com".to_string()]
        );
    }

    #[tokio::test]
    async fn request_metrics_keep_matched_routes_and_redact_request_values() {
        struct LogWriter(Arc<std::sync::Mutex<Vec<u8>>>);
        impl std::io::Write for LogWriter {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let test = test_router().await;
        let output = Arc::new(std::sync::Mutex::new(Vec::new()));
        let writer_output = output.clone();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .without_time()
            .with_current_span(false)
            .with_span_list(false)
            .with_writer(move || LogWriter(writer_output.clone()))
            .finish();
        let cases = [
            ("/healthz", "/healthz", StatusCode::OK),
            (
                "/api/v1/clips/page?token=private-query-token",
                "/api/v1/clips/page",
                StatusCode::UNAUTHORIZED,
            ),
            (
                "/api/v1/public/clips/private-share-id?token=private-query-token",
                "/api/v1/public/clips/{share_id}",
                StatusCode::NOT_FOUND,
            ),
            (
                "/assets/missing.js?token=private-query-token",
                "static",
                StatusCode::NOT_FOUND,
            ),
        ];
        async {
            for (uri, _, status) in cases {
                let request = request_with_connect_info(
                    Request::builder().uri(uri).body(Body::empty()).unwrap(),
                );
                let response = test.app.clone().oneshot(request).await.unwrap();
                assert_eq!(response.status(), status, "{uri}");
            }
        }
        .with_subscriber(subscriber)
        .await;

        let logs = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        let responses = logs
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|event| event["fields"]["event"] == "http.response")
            .collect::<Vec<_>>();
        assert_eq!(responses.len(), cases.len(), "{logs}");
        for (event, (_, route, status)) in responses.iter().zip(cases) {
            assert_eq!(event["fields"]["route"], route);
            assert_eq!(event["fields"]["status"], status.as_u16());
            assert!(event["fields"]["latency_us"].is_u64());
        }
        assert!(!logs.contains("private-share-id"), "{logs}");
        assert!(!logs.contains("private-query-token"), "{logs}");
    }

    #[tokio::test]
    async fn global_body_limit_rejects_oversized_login_json() {
        let test = test_router().await;
        let request = request_with_connect_info(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(
                    r#"{{"username":"test","password":"{}"}}"#,
                    "x".repeat(config::DEFAULT_REQUEST_BODY_LIMIT_BYTES)
                )))
                .expect("request"),
        );

        let response = test.app.oneshot(request).await.expect("response");

        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn game_category_admin_routes_serve_the_spa_for_direct_navigation() {
        let test = test_router().await;
        for uri in [
            "/admin/game-categories",
            "/admin/game-categories/category-1",
        ] {
            let request = request_with_connect_info(
                Request::builder()
                    .uri(uri)
                    .body(Body::empty())
                    .expect("request"),
            );
            let response = test.app.clone().oneshot(request).await.expect("response");

            assert_eq!(response.status(), StatusCode::OK, "{uri}");
            assert_eq!(
                response.headers().get(header::CONTENT_TYPE),
                Some(&HeaderValue::from_static("text/html; charset=utf-8")),
                "{uri}"
            );
        }
    }

    #[tokio::test]
    async fn upload_metadata_route_rejects_media_sized_json() {
        let test = test_router().await;
        let request = request_with_connect_info(
            Request::builder()
                .method("POST")
                .uri("/api/v1/uploads")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(
                    r#"{{"title":"{}"}}"#,
                    "x".repeat(uploads::UPLOAD_JSON_BODY_LIMIT)
                )))
                .expect("request"),
        );

        let response = test.app.oneshot(request).await.expect("response");

        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    fn assert_api_no_store(response: &Response) {
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let vary = response
            .headers()
            .get_all(header::VARY)
            .iter()
            .flat_map(|v| v.to_str().unwrap().split(','))
            .map(|v| v.trim().to_ascii_lowercase())
            .collect::<Vec<_>>();
        assert!(vary.iter().any(|v| v == "cookie"));
        assert!(vary.iter().any(|v| v == "authorization"));
    }

    #[tokio::test]
    async fn authenticated_api_and_expired_credentials_are_not_cacheable() {
        use sha2::{Digest, Sha256};

        let test = test_router().await;
        let admin = test
            .repositories
            .users
            .create(&NewUser::new("cache-admin", "hash", "admin"))
            .await
            .unwrap();
        let token = clipline_cloud_db::NewDeviceToken::new(
            &admin.id,
            "desktop",
            format!("{:x}", Sha256::digest(b"cache-test")),
        );
        test.repositories
            .device_tokens
            .create(&token)
            .await
            .unwrap();
        for (method, uri, expected) in [
            ("GET", "/api/v1/auth/me", StatusCode::OK),
            ("GET", "/api/v1/auth/device-tokens", StatusCode::OK),
            ("GET", "/api/v1/auth/sessions", StatusCode::OK),
            ("GET", "/api/v1/users", StatusCode::OK),
            ("GET", "/api/v1/admin/settings", StatusCode::OK),
            ("POST", "/api/v1/auth/logout", StatusCode::OK),
            ("GET", "/api/v1/auth/me", StatusCode::UNAUTHORIZED),
        ] {
            let request = request_with_connect_info(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header(header::AUTHORIZATION, "Bearer cache-test")
                    .body(Body::empty())
                    .unwrap(),
            );
            let response = test.app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), expected, "{uri}");
            assert_api_no_store(&response);
        }
    }

    #[tokio::test]
    async fn public_view_debounce_uses_the_same_source_as_the_budget() {
        let test = test_router().await;
        let owner = test
            .repositories
            .users
            .create(&NewUser::new("viewer-test", "hash", "user"))
            .await
            .unwrap();
        let mut clip = clipline_cloud_db::NewClip::new(&owner.id, "shared", "local");
        clip.status = "ready".into();
        clip.visibility = "public".into();
        clip.public_share_id = Some("c_viewtest".into());
        test.repositories.clips.create(&clip).await.unwrap();

        for (ip, expected) in [
            ("2001:db8:1:2::1", StatusCode::OK),
            ("2001:db8:1:2::2", StatusCode::TOO_MANY_REQUESTS),
            ("2001:db8:1:3::2", StatusCode::OK),
            ("192.0.2.1", StatusCode::OK),
            ("::ffff:192.0.2.1", StatusCode::TOO_MANY_REQUESTS),
            ("::ffff:192.0.2.2", StatusCode::OK),
        ] {
            let request = Request::builder()
                .method("POST")
                .uri("/api/v1/public/clips/c_viewtest/view")
                .extension(ConnectInfo(SocketAddr::new(ip.parse().unwrap(), 8080)))
                .body(Body::empty())
                .unwrap();
            let response = test.app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), expected, "{ip}");
        }
        let request = request_with_connect_info(
            Request::builder()
                .uri("/api/v1/public/clips/c_viewtest")
                .body(Body::empty())
                .unwrap(),
        );
        let response = test.app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_api_no_store(&response);
        let body = to_bytes(response.into_body(), 8192).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["view_count"],
            4
        );
    }

    #[tokio::test]
    async fn avatar_route_allows_body_larger_than_global_limit() {
        let test = test_router().await;
        let username = "avatar-limit-user";
        let password = "correct-password";
        test.repositories
            .users
            .create(&NewUser::new(
                username,
                auth::hash_password(password).expect("password hash"),
                "user",
            ))
            .await
            .expect("user");

        let login_body = serde_json::to_vec(&json!({
            "username": username,
            "password": password,
        }))
        .expect("login body");
        let login_request = request_with_connect_info(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(login_body))
                .expect("login request"),
        );
        let login_response = test
            .app
            .clone()
            .oneshot(login_request)
            .await
            .expect("login response");
        assert_eq!(login_response.status(), StatusCode::OK);
        assert_api_no_store(&login_response);
        let cookie = login_response
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .expect("session cookie")
            .to_string();
        let login_body = to_bytes(
            login_response.into_body(),
            config::DEFAULT_REQUEST_BODY_LIMIT_BYTES,
        )
        .await
        .expect("login response body");
        let login_json: Value = serde_json::from_slice(&login_body).expect("login json");
        let csrf_token = login_json
            .get("csrf_token")
            .and_then(Value::as_str)
            .expect("csrf token");

        let mut avatar = include_bytes!("share-fallback.jpg").to_vec();
        avatar.resize(config::DEFAULT_REQUEST_BODY_LIMIT_BYTES + 1, 0);
        let avatar_request = request_with_connect_info(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/me/avatar")
                .header(header::CONTENT_TYPE, "image/jpeg")
                .header(header::COOKIE, cookie)
                .header(header::ORIGIN, "http://localhost:8080")
                .header(
                    HeaderName::from_static("x-csrf-token"),
                    HeaderValue::from_str(csrf_token).expect("csrf header"),
                )
                .body(Body::from(avatar))
                .expect("avatar request"),
        );

        let response = test
            .app
            .clone()
            .oneshot(avatar_request)
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        assert_api_no_store(&response);

        let public = request_with_connect_info(
            Request::builder()
                .uri(format!("/api/v1/public/users/{username}/avatar"))
                .body(Body::empty())
                .unwrap(),
        );
        let response = test.app.oneshot(public).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "public, no-cache"
        );
    }

    #[test]
    fn readiness_response_reports_not_ready_when_a_dependency_fails() {
        let (status, Json(body)) = readiness_response("ok", "ok", true);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body.status, "ok");
        assert_eq!(body.database, "ok");
        assert_eq!(body.storage, "ok");

        let (status, Json(body)) = readiness_response("error", "ok", false);
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body.status, "not_ready");
        assert_eq!(body.database, "error");
        assert_eq!(body.storage, "ok");

        let (status, Json(body)) = readiness_response("ok", "error", false);
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body.status, "not_ready");
        assert_eq!(body.database, "ok");
        assert_eq!(body.storage, "error");
    }

    async fn test_router() -> TestRouter {
        let (temp_dir, state) = test_state().await;
        let repositories = state.repositories.clone();
        let app = router(
            state.config,
            state.database,
            repositories.clone(),
            state.storage,
            state.auth,
        );
        TestRouter {
            app,
            repositories,
            _temp_dir: temp_dir,
        }
    }

    pub(crate) async fn test_state() -> (tempfile::TempDir, AppState) {
        let temp_dir = tempfile::tempdir().expect("temp dir");
        let database_url = format!("sqlite://{}", temp_dir.path().join("clipline.db").display());
        let config = Arc::new(Config::for_tests(
            database_url.clone(),
            temp_dir.path().join("data"),
        ));
        let database = Database::connect_and_migrate(&database_url)
            .await
            .expect("database");
        let repositories = Repositories::new(database.clone());
        let storage: SharedStorageBackend =
            Arc::new(LocalStorage::new(temp_dir.path().join("data")));
        let auth = auth::AuthRuntime::new(config.session_secret.as_deref());
        (
            temp_dir,
            AppState {
                config,
                database,
                repositories,
                storage,
                auth,
                game_category_map_cache: Arc::default(),
                readiness: health::ReadinessCache::default(),
            },
        )
    }

    fn request_with_connect_info(mut request: Request<Body>) -> Request<Body> {
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 8080))));
        request
    }
}
