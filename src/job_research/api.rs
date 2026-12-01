use super::{
    coordinator,
    journal::Journal,
    postgres::Archive,
    profile::{DatabaseConfig, JobProfile},
};
use crate::provider::Provider;
use crate::settings::{
    api::Activity,
    service::{SavedConnections, SettingsService},
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::Path as FsPath, sync::Arc};
use tokio::sync::{Mutex, RwLock};
use uuid::Uuid;

#[derive(Default, Clone)]
struct Connections {
    profile: Option<JobProfile>,
    database: Option<DatabaseConfig>,
    archive: Option<Archive>,
    search_key: Option<String>,
    gmail: Option<Arc<Mutex<super::delivery::Gmail>>>,
}
impl Connections {
    async fn saved(&self, provider: &Arc<RwLock<Option<Provider>>>) -> SavedConnections {
        SavedConnections {
            profile: self.profile.clone(),
            database: self.database.clone(),
            search_key: self.search_key.clone(),
            model: provider.read().await.as_ref().map(Provider::saved_config),
            google: match &self.gmail {
                Some(g) => Some(g.lock().await.saved()),
                None => None,
            },
        }
    }
    fn restored(saved: SavedConnections) -> anyhow::Result<Self> {
        Ok(Self {
            profile: saved.profile,
            database: saved.database,
            search_key: saved.search_key,
            gmail: saved
                .google
                .map(super::delivery::Gmail::restore)
                .transpose()?
                .map(|g| Arc::new(Mutex::new(g))),
            archive: None,
        })
    }
}
#[derive(Clone)]
struct JobState {
    journal: Journal,
    connections: Arc<RwLock<Connections>>,
    provider: Arc<RwLock<Option<Provider>>>,
    csrf: String,
    settings: Arc<Mutex<SettingsService>>,
    activity: Activity,
    _server_lock: Arc<std::fs::File>,
}
struct Error(StatusCode, &'static str);
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(json!({"code":self.1,"message":self.1,"retryable":false,"stage":"job_research"})),
        )
            .into_response()
    }
}
fn storage(_: anyhow::Error) -> Error {
    Error(StatusCode::BAD_REQUEST, "job_storage_or_request_failed")
}
async fn google_start(
    State(s): State<JobState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    if input != json!({}) {
        return Err(Error(StatusCode::BAD_REQUEST, "unexpected_oauth_fields"));
    }
    let c = s.connections.read().await;
    let profile = c
        .profile
        .as_ref()
        .ok_or(Error(StatusCode::BAD_REQUEST, "private_profile_missing"))?;
    if profile.allowed_sender.is_empty() {
        return Err(Error(StatusCode::BAD_REQUEST, "allowed_sender_missing"));
    }
    let gmail = c
        .gmail
        .clone()
        .ok_or(Error(StatusCode::BAD_REQUEST, "google_client_missing"))?;
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let port = host
        .rsplit(':')
        .next()
        .and_then(|p| p.parse::<u16>().ok())
        .ok_or(Error(StatusCode::BAD_REQUEST, "invalid_callback_port"))?;
    let url = gmail
        .lock()
        .await
        .start(format!(
            "http://127.0.0.1:{port}/api/job-research/oauth/google/callback"
        ))
        .map_err(storage)?;
    Ok(Json(json!({"authorization_url":url})))
}
#[derive(Deserialize)]
struct GoogleCallback {
    state: Option<String>,
    code: Option<String>,
    error: Option<String>,
}
async fn google_callback(
    State(s): State<JobState>,
    Query(input): Query<GoogleCallback>,
) -> Result<Response, Error> {
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    if input.error.is_some() {
        return Ok(
            Html("<p>Google 연결이 취소되었습니다. / Google connection cancelled.</p>")
                .into_response(),
        );
    }
    let mut settings = s.settings.lock().await;
    let c = s.connections.read().await;
    let profile = c
        .profile
        .as_ref()
        .ok_or(Error(StatusCode::BAD_REQUEST, "private_profile_missing"))?;
    let gmail = c
        .gmail
        .as_ref()
        .ok_or(Error(StatusCode::BAD_REQUEST, "google_client_missing"))?;
    gmail
        .lock()
        .await
        .callback(
            input.state.as_deref().unwrap_or_default(),
            input.code.as_deref().unwrap_or_default(),
            &profile.allowed_sender,
        )
        .await
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "google_authorization_failed"))?;
    settings
        .persist(&c.saved(&s.provider).await)
        .await
        .map_err(|_| {
            Error(
                StatusCode::BAD_REQUEST,
                "google_connected_but_settings_save_failed",
            )
        })?;
    Ok(([(header::CACHE_CONTROL,"no-store"),(header::REFERRER_POLICY,"no-referrer")],Html("<p>Google 연결을 확인했습니다. ResearchOps로 돌아가세요. / Google connected. Return to ResearchOps.</p>")).into_response())
}
fn protect(headers: &HeaderMap, state: &JobState) -> Result<(), Error> {
    if headers
        .get("x-researchops-csrf")
        .and_then(|v| v.to_str().ok())
        != Some(state.csrf.as_str())
    {
        return Err(Error(StatusCode::FORBIDDEN, "csrf_token_required"));
    }
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !(host.starts_with("127.0.0.1:")
        || host.starts_with("localhost:")
        || host.starts_with("[::1]:"))
    {
        return Err(Error(StatusCode::FORBIDDEN, "invalid_local_host"));
    }
    if let Some(origin) = headers.get("origin") {
        if origin.to_str().ok() != Some(format!("http://{host}").as_str()) {
            return Err(Error(StatusCode::FORBIDDEN, "origin_mismatch"));
        }
    }
    Ok(())
}

pub fn router(path: &FsPath, provider: Arc<RwLock<Option<Provider>>>) -> anyhow::Result<Router> {
    router_with_settings(
        path,
        provider,
        Arc::new(Mutex::new(SettingsService::new(path))),
        Activity::default(),
        Uuid::new_v4().to_string(),
        None,
    )
}
pub fn router_with_settings(
    path: &FsPath,
    provider: Arc<RwLock<Option<Provider>>>,
    settings: Arc<Mutex<SettingsService>>,
    activity: Activity,
    csrf: String,
    restored: Option<SavedConnections>,
) -> anyhow::Result<Router> {
    let lock_path = path.with_extension("jobs.lock");
    let server_lock = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)?;
    server_lock
        .try_lock()
        .map_err(|_| anyhow::anyhow!("another job server owns this database"))?;
    let journal = Journal::open(path)?;
    journal.recover()?;
    let state = JobState {
        journal,
        connections: Arc::new(RwLock::new(
            restored
                .map(Connections::restored)
                .transpose()?
                .unwrap_or_default(),
        )),
        provider,
        csrf,
        settings,
        activity,
        _server_lock: Arc::new(server_lock),
    };
    Ok(Router::new()
        .route(
            "/api/settings/storage",
            get(storage_status).put(storage_save),
        )
        .route("/api/settings/storage/initialize", post(storage_initialize))
        .route(
            "/api/settings/storage/schema",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                    crate::settings::postgres::INITIALIZE_SQL,
                )
            }),
        )
        .route(
            "/api/settings/storage/local/initialize",
            post(local_initialize),
        )
        .route("/api/settings/storage/restore", post(storage_restore))
        .route("/api/settings/storage/select", post(storage_select))
        .route("/api/settings/storage/connect", post(storage_connect))
        .route("/api/settings/storage/forget", post(storage_forget))
        .route(
            "/jobs",
            get(|| async { Html(include_str!("../../web/job-research.html")) }),
        )
        .route(
            "/job-research.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../web/job-research.js"),
                )
            }),
        )
        .route(
            "/i18n.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../web/i18n.js"),
                )
            }),
        )
        .route("/api/job-research/connections", get(connections))
        .route(
            "/api/job-research/connections/{kind}",
            get(connection).put(connect).delete(disconnect),
        )
        .route(
            "/api/job-research/connections/{kind}/test",
            post(test_connection),
        )
        .route("/api/job-research/profiles", get(profiles))
        .route("/api/job-research/runs", get(runs).post(create))
        .route("/api/job-research/runs/{id}", get(detail))
        .route("/api/job-research/runs/{id}/execute", post(execute))
        .route("/api/job-research/runs/{id}/reports", get(reports))
        .route("/api/job-research/runs/{id}/improvements", post(improve))
        .route("/api/job-research/reports/{id}", get(report))
        .route("/api/job-research/reports/{id}/deliver", post(deliver))
        .route(
            "/api/job-research/reports/{id}/delivery",
            get(delivery_status),
        )
        .route("/api/job-research/oauth/google/start", post(google_start))
        .route(
            "/api/job-research/oauth/google/callback",
            get(google_callback),
        )
        .with_state(state))
}
async fn connections(State(s): State<JobState>) -> Json<Value> {
    let c = s.connections.read().await;
    let model = s.provider.read().await;
    let mail_connected = if let Some(gmail) = &c.gmail {
        gmail.lock().await.connected()
    } else {
        false
    };
    Json(
        json!({"csrf":s.csrf,"profile":c.profile.is_some(),"database":{"configured":c.database.is_some(),"tested":c.archive.is_some()},"search":{"configured":c.search_key.is_some()},"model":{"configured":model.is_some(),"tested":model.as_ref().is_some_and(|p|p.tested)},"mail":{"configured":c.gmail.is_some(),"tested":mail_connected},"operations_enabled":c.profile.as_ref().is_some_and(|p|p.allow_operations)}),
    )
}
async fn storage_status(State(s): State<JobState>) -> Json<Value> {
    let settings = s.settings.lock().await;
    let mut status = settings.status();
    let c = s.connections.read().await;
    status["selected_backend"] = json!(c.database.as_ref().map(|d| d.backend).unwrap_or_default());
    status["selected_workspace"] = json!(c.database.as_ref().and_then(|d| d.workspace_id));
    status["targets"] = json!(settings
        .targets()
        .unwrap_or_default()
        .into_iter()
        .map(|t| t.identity)
        .collect::<Vec<_>>());
    Json(status)
}
async fn local_initialize(
    State(s): State<JobState>,
    headers: HeaderMap,
    Json(mut input): Json<Value>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    let provided_profile = input
        .as_object_mut()
        .and_then(|v| v.remove("profile"))
        .map(serde_json::from_value::<JobProfile>)
        .transpose()
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid_private_profile"))?;
    let mut config: DatabaseConfig = serde_json::from_value(input)
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid_database_config"))?;
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    if s.journal.has_uncertain().map_err(storage)? {
        return Err(Error(
            StatusCode::CONFLICT,
            "resolve_uncertain_work_before_switch",
        ));
    }
    if config.backend != crate::settings::types::DatabaseBackend::Local {
        return Err(Error(StatusCode::BAD_REQUEST, "local_backend_required"));
    }
    if config.url.is_empty() {
        let path = std::env::var_os("RESEARCHOPS_LOCAL_URL_FILE").ok_or(Error(
            StatusCode::BAD_REQUEST,
            "start_local_compose_profile_or_enter_local_url",
        ))?;
        config.url = std::fs::read_to_string(path)
            .map_err(|_| Error(StatusCode::BAD_REQUEST, "local_database_secret_unavailable"))?
            .trim()
            .into();
    }
    let mut settings = s.settings.lock().await;
    let mut c = s.connections.write().await;
    let source = provided_profile
        .as_ref()
        .or(c.profile.as_ref())
        .ok_or(Error(StatusCode::BAD_REQUEST, "private_profile_missing"))?;
    let profile = crate::settings::local::initialize(&config, source)
        .await
        .map_err(|_| {
            Error(
                StatusCode::BAD_REQUEST,
                "local_initialization_failed_active_database_preserved",
            )
        })?;
    let archive = Archive::connect(&config, profile.clone())
        .await
        .map_err(storage)?;
    archive.preflight().await.map_err(storage)?;
    let mut next = c.clone();
    next.profile = Some(profile);
    next.database = Some(config);
    next.archive = Some(archive);
    next.gmail = None;
    let saved = next.saved(&s.provider).await;
    settings.initialize(&saved).await.map_err(storage)?;
    settings.save(&saved).await.map_err(storage)?;
    *c = next;
    Ok(Json(settings.status()))
}
async fn storage_initialize(
    State(s): State<JobState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    if input != json!({}) {
        return Err(Error(StatusCode::BAD_REQUEST, "unexpected_storage_fields"));
    }
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    if s.journal.has_uncertain().map_err(storage)? {
        return Err(Error(
            StatusCode::CONFLICT,
            "resolve_uncertain_work_before_switch",
        ));
    }
    let mut settings = s.settings.lock().await;
    let mut c = s.connections.write().await;
    let mut next = c.clone();
    let profile = next
        .profile
        .clone()
        .ok_or(Error(StatusCode::BAD_REQUEST, "private_profile_missing"))?;
    let config = next.database.as_mut().ok_or(Error(
        StatusCode::BAD_REQUEST,
        "database_connection_missing",
    ))?;
    if config.workspace_id.is_none() {
        config.workspace_id = Some(Uuid::new_v4());
    }
    let archive = Archive::connect(config, profile).await.map_err(|_| {
        Error(
            StatusCode::BAD_REQUEST,
            "database_tls_or_credentials_failed",
        )
    })?;
    archive.preflight().await.map_err(|_| {
        Error(
            StatusCode::BAD_REQUEST,
            "contract_or_schema_preflight_failed",
        )
    })?;
    next.archive = Some(archive);
    let saved = next.saved(&s.provider).await;
    settings
        .initialize(&saved)
        .await
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "settings_initialization_failed"))?;
    settings.save(&saved).await.map_err(|_| {
        Error(
            StatusCode::BAD_REQUEST,
            "settings_save_failed_previous_connection_preserved",
        )
    })?;
    *c = next;
    let mut status = settings.status();
    status["initialized"] = json!(true);
    Ok(Json(status))
}
async fn storage_save(
    State(s): State<JobState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    if input != json!({}) {
        return Err(Error(StatusCode::BAD_REQUEST, "unexpected_storage_fields"));
    }
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    if s.journal.has_uncertain().map_err(storage)? {
        return Err(Error(
            StatusCode::CONFLICT,
            "resolve_uncertain_work_before_switch",
        ));
    }
    let mut settings = s.settings.lock().await;
    let saved = s.connections.read().await.saved(&s.provider).await;
    settings.save(&saved).await.map_err(|_| {
        Error(
            StatusCode::BAD_REQUEST,
            "settings_save_failed_previous_connection_preserved",
        )
    })?;
    Ok(Json(settings.status()))
}
async fn storage_restore(
    State(s): State<JobState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    if input != json!({}) {
        return Err(Error(StatusCode::BAD_REQUEST, "unexpected_storage_fields"));
    }
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    let mut settings = s.settings.lock().await;
    let saved = settings
        .restore_checked(|saved| {
            s.journal.ensure_reconnect(
                saved
                    .profile
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("profile missing"))?,
                saved
                    .database
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("database missing"))?,
            )
        })
        .await
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "settings_restore_failed"))?
        .ok_or(Error(StatusCode::BAD_REQUEST, "saved_settings_missing"))?;
    let provider = saved
        .model
        .clone()
        .map(Provider::new)
        .transpose()
        .map_err(storage)?;
    let restored = Connections::restored(saved).map_err(storage)?;
    *s.connections.write().await = restored;
    *s.provider.write().await = provider;
    Ok(Json(settings.status()))
}
async fn storage_select(
    State(s): State<JobState>,
    headers: HeaderMap,
    Json(identity): Json<crate::settings::types::Identity>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    let mut settings = s.settings.lock().await;
    let saved = settings
        .select_checked(&identity, |saved| {
            s.journal.ensure_reconnect(
                saved
                    .profile
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("profile missing"))?,
                saved
                    .database
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("database missing"))?,
            )
        })
        .await
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "settings_restore_failed"))?;
    let provider = saved
        .model
        .clone()
        .map(Provider::new)
        .transpose()
        .map_err(storage)?;
    let c = Connections::restored(saved).map_err(storage)?;
    *s.connections.write().await = c;
    *s.provider.write().await = provider;
    Ok(Json(settings.status()))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StorageConnection {
    profile: JobProfile,
    database: DatabaseConfig,
    initialize_settings: bool,
}
async fn storage_connect(
    State(s): State<JobState>,
    headers: HeaderMap,
    Json(mut input): Json<StorageConnection>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    if input.database.workspace_id.is_none() {
        input.database.workspace_id = Some(Uuid::new_v4());
    }
    s.journal
        .ensure_reconnect(&input.profile, &input.database)
        .map_err(|_| Error(StatusCode::CONFLICT, "resolve_uncertain_work_before_switch"))?;
    let mut settings = s.settings.lock().await;
    let mut c = s.connections.write().await;
    let archive = Archive::connect(&input.database, input.profile.clone())
        .await
        .map_err(|_| {
            Error(
                StatusCode::BAD_REQUEST,
                "database_tls_or_credentials_failed",
            )
        })?;
    archive.preflight().await.map_err(|_| {
        Error(
            StatusCode::BAD_REQUEST,
            "contract_or_schema_preflight_failed",
        )
    })?;
    let mut next = c.clone();
    next.profile = Some(input.profile);
    next.database = Some(input.database);
    next.archive = Some(archive);
    next.gmail = None;
    let saved = next.saved(&s.provider).await;
    if input.initialize_settings {
        settings
            .initialize(&saved)
            .await
            .map_err(|_| Error(StatusCode::BAD_REQUEST, "settings_initialization_failed"))?;
    }
    settings.save(&saved).await.map_err(|_| {
        Error(
            StatusCode::BAD_REQUEST,
            "settings_save_failed_previous_connection_preserved",
        )
    })?;
    *c = next;
    Ok(Json(settings.status()))
}
async fn storage_forget(
    State(s): State<JobState>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    if input != json!({}) {
        return Err(Error(StatusCode::BAD_REQUEST, "unexpected_storage_fields"));
    }
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    if s.journal.has_uncertain().map_err(storage)? {
        return Err(Error(
            StatusCode::CONFLICT,
            "resolve_uncertain_work_before_switch",
        ));
    }
    let mut settings = s.settings.lock().await;
    settings
        .forget()
        .await
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "settings_forget_failed"))?;
    *s.connections.write().await = Connections::default();
    *s.provider.write().await = None;
    Ok(Json(settings.status()))
}
async fn connection(
    State(s): State<JobState>,
    Path(kind): Path<String>,
) -> Result<Json<Value>, Error> {
    let all = connections(State(s)).await.0;
    all.get(&kind)
        .cloned()
        .map(Json)
        .ok_or(Error(StatusCode::NOT_FOUND, "unknown_connection"))
}
fn idle(s: &JobState) -> Result<(), Error> {
    if s.journal.has_active().map_err(storage)? {
        return Err(Error(StatusCode::CONFLICT, "wait_for_active_execution"));
    }
    Ok(())
}
async fn connect(
    State(s): State<JobState>,
    Path(kind): Path<String>,
    headers: HeaderMap,
    Json(value): Json<Value>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    let mut settings = s.settings.lock().await;
    let mut c = s.connections.write().await;
    idle(&s)?;
    let mut next = c.clone();
    match kind.as_str() {
        "mail" => {
            let mut config: super::delivery::GoogleConfig = serde_json::from_value(value)
                .map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid_google_config"))?;
            let preserve = config.client_secret.is_empty() && c.gmail.is_some();
            if config.client_secret.is_empty() {
                if let Some(gmail) = &c.gmail {
                    let old = gmail.lock().await.saved();
                    if old.config.client_id == config.client_id {
                        config.client_secret = old.config.client_secret;
                    }
                }
            }
            let gmail = super::delivery::Gmail::new(config).map_err(storage)?;
            let same_client = if let Some(old) = &c.gmail {
                old.lock().await.saved().config.client_id == gmail.saved().config.client_id
            } else {
                false
            };
            next.gmail = if preserve && same_client {
                c.gmail.clone()
            } else {
                Some(Arc::new(Mutex::new(gmail)))
            };
        }
        "profile" => {
            let p: JobProfile = serde_json::from_value(value)
                .map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid_private_profile"))?;
            p.validate().map_err(storage)?;
            if let Some(database) = &c.database {
                s.journal.ensure_reconnect(&p, database).map_err(|_| {
                    Error(StatusCode::CONFLICT, "resolve_uncertain_work_before_switch")
                })?;
            }
            next.profile = Some(p);
            next.archive = None;
            next.gmail = None;
        }
        "database" => {
            let mut config: DatabaseConfig = serde_json::from_value(value)
                .map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid_database_config"))?;
            if config.url.is_empty() {
                config.url = c
                    .database
                    .as_ref()
                    .filter(|old| old.backend == config.backend)
                    .map(|old| old.url.clone())
                    .unwrap_or_default();
            }
            let legacy = match &c.profile {
                Some(profile) => s
                    .journal
                    .has_legacy_scope(profile, &config)
                    .map_err(storage)?,
                None => false,
            };
            if config.workspace_id.is_none() && !legacy {
                config.workspace_id = c
                    .database
                    .as_ref()
                    .filter(|old| {
                        let mut candidate = config.clone();
                        candidate.workspace_id = old.workspace_id;
                        old.backend == config.backend
                            && old.schema == config.schema
                            && c.profile.as_ref().is_some_and(|p| {
                                p.fingerprint(old).ok() == p.fingerprint(&candidate).ok()
                            })
                    })
                    .and_then(|old| old.workspace_id)
                    .or_else(|| Some(Uuid::new_v4()));
            }
            if let Some(profile) = &c.profile {
                crate::settings::postgres::connect_options(&config, &profile.project_ref)
                    .map_err(storage)?;
                s.journal.ensure_reconnect(profile, &config).map_err(|_| {
                    Error(StatusCode::CONFLICT, "resolve_uncertain_work_before_switch")
                })?;
                if c.archive.is_some() {
                    let candidate = Archive::connect(&config, profile.clone())
                        .await
                        .map_err(storage)?;
                    candidate.preflight().await.map_err(storage)?;
                }
            } else if s.journal.has_uncertain().map_err(storage)? {
                return Err(Error(
                    StatusCode::CONFLICT,
                    "resolve_uncertain_work_before_switch",
                ));
            }
            next.database = Some(config);
            next.archive = None;
        }
        "search" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Input {
                key: String,
            }
            let input: Input = serde_json::from_value(value)
                .map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid_search_config"))?;
            if (input.key.is_empty() && c.search_key.is_none())
                || input.key.len() > 4096
                || input.key.contains(['\r', '\n'])
            {
                return Err(Error(StatusCode::BAD_REQUEST, "invalid_search_key"));
            }
            if !input.key.is_empty() {
                next.search_key = Some(input.key);
            }
        }
        _ => return Err(Error(StatusCode::BAD_REQUEST, "unknown_connection")),
    }
    settings
        .persist(&next.saved(&s.provider).await)
        .await
        .map_err(storage)?;
    *c = next;
    Ok(Json(
        json!({"configured":true,"tested":false,"persisted":settings.enabled()}),
    ))
}
async fn disconnect(
    State(s): State<JobState>,
    Path(kind): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    let mut settings = s.settings.lock().await;
    let mut c = s.connections.write().await;
    idle(&s)?;
    if settings.enabled() && matches!(kind.as_str(), "profile" | "database") {
        return Err(Error(
            StatusCode::CONFLICT,
            "forget_storage_before_removing_identity",
        ));
    }
    let mut next = c.clone();
    match kind.as_str() {
        "mail" => next.gmail = None,
        "profile" => {
            next.profile = None;
            next.archive = None;
            next.gmail = None;
        }
        "database" => {
            next.database = None;
            next.archive = None;
        }
        "search" => next.search_key = None,
        _ => return Err(Error(StatusCode::BAD_REQUEST, "unknown_connection")),
    }
    settings
        .persist(&next.saved(&s.provider).await)
        .await
        .map_err(storage)?;
    *c = next;
    Ok(Json(json!({"configured":false})))
}
async fn test_connection(
    State(s): State<JobState>,
    Path(kind): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    let _activity = s.activity.change().map_err(storage)?;
    idle(&s)?;
    if kind == "mail" {
        let mut settings = s.settings.lock().await;
        let c = s.connections.read().await;
        let profile = c
            .profile
            .as_ref()
            .ok_or(Error(StatusCode::BAD_REQUEST, "private_profile_missing"))?;
        let gmail = c
            .gmail
            .as_ref()
            .ok_or(Error(StatusCode::BAD_REQUEST, "google_connection_missing"))?;
        gmail
            .lock()
            .await
            .verify_connection(&profile.allowed_sender)
            .await
            .map_err(|_| Error(StatusCode::BAD_REQUEST, "google_authorization_failed"))?;
        settings
            .persist(&c.saved(&s.provider).await)
            .await
            .map_err(storage)?;
        return Ok(Json(json!({"tested":true})));
    }
    if kind != "database" {
        return Err(Error(
            StatusCode::BAD_REQUEST,
            "connection_test_not_available",
        ));
    }
    let mut c = s.connections.write().await;
    let config = c.database.as_ref().ok_or(Error(
        StatusCode::BAD_REQUEST,
        "database_connection_missing",
    ))?;
    let profile = c
        .profile
        .clone()
        .ok_or(Error(StatusCode::BAD_REQUEST, "private_profile_missing"))?;
    let archive = Archive::connect(config, profile).await.map_err(|_| {
        Error(
            StatusCode::BAD_REQUEST,
            "database_tls_or_credentials_failed",
        )
    })?;
    let result = archive.preflight().await.map_err(|_| {
        Error(
            StatusCode::BAD_REQUEST,
            "contract_or_schema_preflight_failed",
        )
    })?;
    c.archive = Some(archive);
    Ok(Json(result))
}
async fn profiles(State(s): State<JobState>) -> Json<Value> {
    let c = s.connections.read().await;
    Json(
        json!({"presets":[{"id":"kr_daily","name_key":"daily"},{"id":"weekly","name_key":"weekly"}],"configured":c.profile.as_ref().map(|p|json!({"id":p.id,"role":p.role,"version":p.version}))}),
    )
}
async fn runs(State(s): State<JobState>) -> Result<Json<Value>, Error> {
    Ok(Json(json!(s.journal.runs().map_err(storage)?)))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    #[serde(default = "daily")]
    role: String,
}
fn daily() -> String {
    "kr_daily".into()
}
async fn create(
    State(s): State<JobState>,
    headers: HeaderMap,
    Json(input): Json<Create>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    Ok(Json(
        s.journal
            .create(
                &input.role,
                &crate::execution::kst_date(crate::engine::now()),
            )
            .map_err(storage)?,
    ))
}
async fn detail(State(s): State<JobState>, Path(id): Path<String>) -> Result<Json<Value>, Error> {
    Ok(Json(s.journal.detail(&id).map_err(storage)?))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Improvement {
    artifact_id: String,
    gap: String,
}
async fn improve(
    State(s): State<JobState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(input): Json<Improvement>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    let parent = s.journal.detail(&id).map_err(storage)?;
    let _activity = s.activity.run().map_err(storage)?;
    let c = s.connections.read().await;
    let archive = c.archive.as_ref().ok_or(Error(
        StatusCode::BAD_REQUEST,
        "database_connection_missing",
    ))?;
    let role: super::types::Role =
        serde_json::from_value(parent["role"].clone()).map_err(|e| storage(e.into()))?;
    let fingerprint = super::postgres::effective_fingerprint(&archive.fingerprint, role);
    if !s
        .journal
        .matches_profile(&id, &fingerprint)
        .map_err(storage)?
    {
        return Err(Error(StatusCode::CONFLICT, "report_profile_changed"));
    }
    let artifact = s.journal.artifact(&input.artifact_id).map_err(storage)?;
    if artifact["run_id"] != id
        || !artifact["gates"]["missing"]
            .as_array()
            .is_some_and(|g| g.iter().any(|v| v == &input.gap))
        || !matches!(
            input.gap.as_str(),
            "full_assessment_readback"
                | "official_market_sources"
                | "priority_and_linkedin_checks"
                | "database_manifest_validation"
        )
    {
        return Err(Error(StatusCode::BAD_REQUEST, "unsupported_report_gap"));
    }
    let next = s
        .journal
        .create(
            parent["role"].as_str().unwrap_or_default(),
            &crate::execution::kst_date(crate::engine::now()),
        )
        .map_err(storage)?;
    s.journal
        .event(
            next["id"].as_str().unwrap_or_default(),
            "",
            "improvement_requested",
            &json!({"parent_run":id,"artifact_id":input.artifact_id,"gap":input.gap}),
        )
        .map_err(storage)?;
    if let (Some(remote), Some(date)) =
        (parent["remote_id"].as_str(), parent["seed_as_of"].as_str())
    {
        s.journal
            .bind_preparation(next["id"].as_str().unwrap_or_default(), remote, date)
            .map_err(storage)?;
    }
    s.journal
        .bind_profile(next["id"].as_str().unwrap_or_default(), &fingerprint)
        .map_err(storage)?;
    Ok(Json(next))
}
async fn execute(
    State(s): State<JobState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<(StatusCode, Json<Value>), Error> {
    protect(&headers, &s)?;
    let activity = s.activity.run().map_err(storage)?;
    if input != json!({}) {
        return Err(Error(
            StatusCode::BAD_REQUEST,
            "unexpected_execution_fields",
        ));
    }
    let connections = s.connections.read().await;
    let run = s.journal.detail(&id).map_err(storage)?;
    let role: super::types::Role = serde_json::from_value(run["role"].clone())
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid_run_role"))?;
    if let (Some(profile), Some(database)) = (&connections.profile, &connections.database) {
        if profile.role == super::types::Role::KrDaily && role == super::types::Role::Weekly {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "profile_does_not_authorize_weekly",
            ));
        }
        s.journal
            .bind_profile(
                &id,
                &super::postgres::effective_fingerprint(
                    &profile.fingerprint(database).map_err(storage)?,
                    role,
                ),
            )
            .map_err(|_| Error(StatusCode::CONFLICT, "profile_scope_changed"))?;
    }
    let session = s
        .journal
        .begin(&id)
        .map_err(|_| Error(StatusCode::CONFLICT, "execution_active_or_invalid_run"))?;
    let mut c = connections.clone();
    c.archive = c
        .archive
        .as_ref()
        .map(|a| a.for_role(role))
        .transpose()
        .map_err(storage)?;
    drop(connections);
    let provider = s.provider.read().await.clone();
    let response = json!({"session_id":session,"run_id":id,"status":"accepted"});
    tokio::spawn(async move {
        let _activity = activity;
        if coordinator::execute(
            s.journal.clone(),
            id.clone(),
            session.clone(),
            c.archive,
            provider,
            c.search_key,
        )
        .await
        .is_err()
        {
            let _ = s.journal.finish(
                &id,
                &session,
                &json!({"code":"journal_failure","resume":"inspect_remote_state"}),
                false,
            );
        }
    });
    Ok((StatusCode::ACCEPTED, Json(response)))
}
async fn reports(State(s): State<JobState>, Path(id): Path<String>) -> Result<Json<Value>, Error> {
    let run = s.journal.detail(&id).map_err(storage)?;
    let mut artifacts = s.journal.artifacts(&id).map_err(storage)?;
    let archive = s.connections.read().await.archive.clone();
    let today = crate::execution::kst_date(crate::engine::now());
    for item in &mut artifacts {
        item["freshness"] = json!("unverified");
        if item["gates"]["ready"] != true {
            continue;
        }
        if !super::policy::report_date_gate(
            run["seed_as_of"].as_str().unwrap_or_default(),
            run["report_as_of"].as_str().unwrap_or_default(),
            &today,
        )
        .passed
        {
            item["stale"] = json!(true);
            item["freshness"] = json!("stale");
            continue;
        }
        if let Some(archive) = &archive {
            let fingerprint = super::postgres::effective_fingerprint(
                &archive.fingerprint,
                super::types::Role::Weekly,
            );
            if !s
                .journal
                .matches_profile(&id, &fingerprint)
                .map_err(storage)?
            {
                item["stale"] = json!(true);
                item["freshness"] = json!("stale");
                continue;
            }
            let check = async {
                let artifact = s
                    .journal
                    .artifact(item["id"].as_str().unwrap_or_default())?;
                s.journal
                    .verify_market_observation(&id, &artifact["gates"]["market_observation"])?;
                let pins = archive.preflight().await?;
                let remote = run["remote_id"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("preparation missing"))?;
                let rankings = archive.rankings(remote).await?;
                Ok::<bool, anyhow::Error>(
                    pins["template_sha256"] == artifact["template_hash"]
                        && artifact["gates"]["ranking_sha256"]
                            == crate::engine::hash(&rankings.to_string())
                        && archive
                            .validate_manifest(remote, &artifact["manifest"])
                            .await?,
                )
            };
            if let Ok(Ok(fresh)) =
                tokio::time::timeout(std::time::Duration::from_secs(8), check).await
            {
                item["stale"] = json!(!fresh);
                item["freshness"] = json!(if fresh { "verified" } else { "stale" });
            }
        }
    }
    Ok(Json(json!(artifacts)))
}
async fn delivery_status(
    State(s): State<JobState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Error> {
    Ok(Json(json!(s
        .journal
        .artifact_deliveries(&id)
        .map_err(storage)?)))
}
async fn deliver(
    State(s): State<JobState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<Json<Value>, Error> {
    protect(&headers, &s)?;
    let _activity = s.activity.run().map_err(storage)?;
    idle(&s)?;
    if input != json!({}) {
        return Err(Error(StatusCode::BAD_REQUEST, "unexpected_delivery_fields"));
    }
    let c = s.connections.read().await;
    let archive = c.archive.as_ref().ok_or(Error(
        StatusCode::BAD_REQUEST,
        "database_connection_missing",
    ))?;
    let gmail = c
        .gmail
        .as_ref()
        .ok_or(Error(StatusCode::BAD_REQUEST, "google_connection_missing"))?;
    let artifact = s.journal.artifact(&id).map_err(storage)?;
    let fingerprint =
        super::postgres::effective_fingerprint(&archive.fingerprint, super::types::Role::Weekly);
    if !s
        .journal
        .matches_profile(
            artifact["run_id"].as_str().unwrap_or_default(),
            &fingerprint,
        )
        .map_err(storage)?
    {
        return Err(Error(StatusCode::CONFLICT, "report_profile_changed"));
    }
    let budget = Arc::new(super::sources::RequestBudget::new(
        std::time::Duration::from_secs(900),
        200,
    ));
    let result = super::sources::REQUEST_BUDGET
        .scope(budget, async {
            super::delivery::deliver(archive, &s.journal, &mut *gmail.lock().await, &id).await
        })
        .await;
    s.settings
        .lock()
        .await
        .persist(&c.saved(&s.provider).await)
        .await
        .map_err(|_| {
            Error(
                StatusCode::BAD_REQUEST,
                "delivery_state_recorded_but_settings_save_failed",
            )
        })?;
    let result = result.map_err(|_| {
        Error(
            StatusCode::BAD_REQUEST,
            "delivery_gate_failed_or_unconfirmed",
        )
    })?;
    Ok(Json(result))
}
async fn report(State(s): State<JobState>, Path(id): Path<String>) -> Result<Response, Error> {
    let a = s.journal.artifact(&id).map_err(storage)?;
    Ok(([(header::CONTENT_TYPE,"text/html; charset=utf-8"),(header::CONTENT_SECURITY_POLICY,"default-src 'none'; style-src 'unsafe-inline'; img-src 'none'; form-action 'none'; sandbox"),(header::X_CONTENT_TYPE_OPTIONS,"nosniff")],a["html"].as_str().unwrap_or_default().to_string()).into_response())
}
