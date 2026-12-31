//! Embedded local HTTP API and Rich Web Configurator for Twir Stream Deck.
//!
//! Runs on `127.0.0.1` inside the plugin process so the thin Property Inspector
//! can open the full visual button studio via `openUrl` without requiring Node or
//! an external web server.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tower_http::cors::CorsLayer;
use twir_deck_core::api::{DashboardChannel, TwirClient};
use twir_deck_core::config::{AppConfig, ConfigStore};
use twir_deck_core::executor::ActionEngine;
use twir_deck_core::realtime::{RealtimeHandle, RealtimeStatus};
use twir_deck_core::slot::{
    ButtonRenderInput, ButtonStateKind, ButtonVisualConfig, SlotCapabilities, SlotConfig,
    SlotEvent, SlotRuntimeState,
};
use twir_deck_render::ButtonRenderer;

const INDEX_HTML: &str = include_str!("../static/index.html");

/// Events emitted by the local configurator server so adapters (OpenAction, HID, etc.)
/// can immediately re-render affected buttons or refresh after OAuth login.
#[derive(Debug, Clone)]
pub enum ServerNotification {
    AuthChanged,
    ConfigChanged,
    SlotUpdated {
        slot_id: String,
        config: Box<SlotConfig>,
    },
}

/// Shared state for the embedded HTTP configurator server.
#[derive(Clone)]
pub struct ServerState {
    pub config: ConfigStore,
    pub client: TwirClient,
    pub engine: ActionEngine,
    pub renderer: ButtonRenderer,
    pub realtime: Option<RealtimeHandle>,
    pub notifications: broadcast::Sender<ServerNotification>,
}

/// Handle to a running embedded HTTP server.
pub struct RunningServer {
    pub addr: SocketAddr,
    pub base_url: String,
    pub notifications: broadcast::Sender<ServerNotification>,
}

impl RunningServer {
    pub fn configurator_url_for_slot(&self, slot_id: Option<&str>) -> String {
        match slot_id {
            Some(id) if !id.trim().is_empty() => format!("{}/?slot={}", self.base_url, id),
            _ => self.base_url.clone(),
        }
    }
}

/// Starts the embedded HTTP server on `127.0.0.1:<preferred_port>`, falling back to
/// an OS-assigned ephemeral port if the preferred port is already busy.
pub async fn start_server(
    config: ConfigStore,
    client: TwirClient,
    engine: ActionEngine,
    renderer: ButtonRenderer,
    realtime: Option<RealtimeHandle>,
) -> std::io::Result<RunningServer> {
    let preferred = config.get().await.local_server_port;
    let listener = match TcpListener::bind(("127.0.0.1", preferred)).await {
        Ok(l) => l,
        Err(_) => TcpListener::bind(("127.0.0.1", 0)).await?,
    };
    let addr = listener.local_addr()?;
    let (tx, _) = broadcast::channel(64);

    let state = ServerState {
        config,
        client,
        engine,
        renderer,
        realtime,
        notifications: tx.clone(),
    };

    let app = build_router(state);
    tokio::spawn(async move {
        if let Err(err) = axum::serve(listener, app).await {
            tracing::error!(error = %err, "embedded configurator server stopped");
        }
    });

    Ok(RunningServer {
        addr,
        base_url: format!("http://127.0.0.1:{}", addr.port()),
        notifications: tx,
    })
}

/// Builds the Axum router (also callable directly in unit tests).
pub fn build_router(state: ServerState) -> Router {
    Router::new()
        .route("/", get(index_page))
        .route("/api/status", get(get_status))
        .route("/api/config", put(update_config))
        .route("/api/auth/start", post(start_auth))
        .route("/api/auth/logout", post(logout))
        .route("/api/channels", get(list_channels))
        .route("/api/resources/{kind}", get(list_resources))
        .route("/api/slots", get(list_slots))
        .route("/api/slots/{id}", put(upsert_slot).delete(delete_slot))
        .route("/api/slots/{id}/trigger", post(trigger_slot))
        .route("/api/preview", post(render_preview))
        .layer(CorsLayer::permissive())
        .with_state(Arc::new(state))
}

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<twir_deck_core::CoreError> for ApiError {
    fn from(err: twir_deck_core::CoreError) -> Self {
        let code = match &err {
            twir_deck_core::CoreError::NotAuthenticated => StatusCode::UNAUTHORIZED,
            twir_deck_core::CoreError::Config(_) | twir_deck_core::CoreError::InvalidUrl(_) => {
                StatusCode::BAD_REQUEST
            }
            twir_deck_core::CoreError::Api { status, .. } => {
                StatusCode::from_u16(*status).unwrap_or(StatusCode::BAD_GATEWAY)
            }
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        Self(code, err.to_string())
    }
}

async fn index_page() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn get_status(State(state): State<Arc<ServerState>>) -> Json<Value> {
    let cfg = state.config.get().await;
    let auth = state.client.oauth().status().await;
    let user = if auth.authenticated {
        state.client.userinfo().await.ok()
    } else {
        None
    };
    let realtime_status = state
        .realtime
        .as_ref()
        .map(RealtimeHandle::status)
        .unwrap_or(RealtimeStatus::Disconnected);

    Json(json!({
        "auth": auth,
        "user": user,
        "realtime_status": realtime_status,
        "config": {
            "api_base_url": cfg.api_base_url,
            "client_id": cfg.client_id,
            "active_channel_id": cfg.active_channel_id,
            "long_press_ms": cfg.long_press_ms,
            "poll_interval_ms": cfg.poll_interval_ms,
        },
        "icons": twir_deck_render::icons::available_icons(),
    }))
}

#[derive(Debug, Deserialize)]
struct UpdateConfigBody {
    api_base_url: Option<String>,
    client_id: Option<String>,
    active_channel_id: Option<String>,
    long_press_ms: Option<u64>,
    poll_interval_ms: Option<u64>,
}

async fn update_config(
    State(state): State<Arc<ServerState>>,
    Json(body): Json<UpdateConfigBody>,
) -> Result<Json<AppConfig>, ApiError> {
    if let Some(ref url) = body.api_base_url {
        twir_deck_core::config::TwirEndpoints::from_base_url(url)?;
    }

    let updated = state
        .config
        .update(|cfg| {
            if let Some(url) = body.api_base_url {
                let changed = cfg.api_base_url.trim() != url.trim();
                cfg.api_base_url = url.trim().to_owned();
                // Reset dynamically registered client ID if user switched Twir instance.
                if changed && body.client_id.is_none() {
                    cfg.client_id = None;
                }
            }
            if let Some(cid) = body.client_id {
                let trimmed = cid.trim();
                cfg.client_id = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_owned())
                };
            }
            if let Some(ch) = body.active_channel_id {
                let trimmed = ch.trim();
                cfg.active_channel_id = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_owned())
                };
            }
            if let Some(ms) = body.long_press_ms {
                cfg.long_press_ms = ms.clamp(200, 3000);
            }
            if let Some(ms) = body.poll_interval_ms {
                cfg.poll_interval_ms = ms.clamp(1000, 60_000);
            }
        })
        .await?;

    let _ = state.notifications.send(ServerNotification::ConfigChanged);
    Ok(Json(updated))
}

#[derive(Debug, Deserialize, Default)]
struct StartAuthBody {
    scopes: Option<String>,
}

async fn start_auth(
    State(state): State<Arc<ServerState>>,
    body: Option<Json<StartAuthBody>>,
) -> Result<Json<Value>, ApiError> {
    let scopes = body.and_then(|b| b.0.scopes);
    let flow = state
        .client
        .oauth()
        .start_loopback_auth(scopes.as_deref())
        .await?;

    let tx = state.notifications.clone();
    tokio::spawn(async move {
        if let Ok(Ok(_tokens)) = flow.completion.await {
            let _ = tx.send(ServerNotification::AuthChanged);
        }
    });

    Ok(Json(json!({
        "authorize_url": flow.authorize_url,
        "redirect_uri": flow.redirect_uri,
        "client_id": flow.client_id,
    })))
}

async fn logout(State(state): State<Arc<ServerState>>) -> Result<Json<Value>, ApiError> {
    state.client.oauth().logout().await?;
    let _ = state.notifications.send(ServerNotification::AuthChanged);
    Ok(Json(json!({ "ok": true })))
}

async fn list_channels(State(state): State<Arc<ServerState>>) -> Result<Json<Value>, ApiError> {
    match state.client.list_dashboards().await {
        Ok(dashboards) => Ok(Json(
            json!({ "channels": dashboards, "source": "dashboards" }),
        )),
        Err(_) => {
            // Fall back to OAuth userinfo if the dashboards list endpoint is unavailable.
            let info = state.client.userinfo().await?;
            let channels: Vec<DashboardChannel> = info
                .channel_id
                .into_iter()
                .map(|id| DashboardChannel {
                    id,
                    is_own: true,
                    permissions: vec!["OWNER".into()],
                    platform: Some(info.platform.clone()),
                    login: Some(info.login.clone()),
                    display_name: Some(info.display_name.clone()),
                    avatar: info.avatar.clone(),
                })
                .collect();
            Ok(Json(json!({ "channels": channels, "source": "userinfo" })))
        }
    }
}

async fn list_resources(
    State(state): State<Arc<ServerState>>,
    Path(kind): Path<String>,
) -> Result<Json<Value>, ApiError> {
    match kind.as_str() {
        "events" => Ok(Json(json!({ "items": state.client.list_events().await? }))),
        "commands" => Ok(Json(
            json!({ "items": state.client.list_commands().await? }),
        )),
        "timers" => Ok(Json(json!({ "items": state.client.list_timers().await? }))),
        "keywords" => Ok(Json(
            json!({ "items": state.client.list_keywords().await? }),
        )),
        "variables" => Ok(Json(
            json!({ "items": state.client.list_variables().await? }),
        )),
        "giveaways" => Ok(Json(
            json!({ "items": state.client.list_giveaways().await? }),
        )),
        "alert-boxes" => Ok(Json(
            json!({ "items": state.client.list_alert_boxes().await? }),
        )),
        other => Err(ApiError(
            StatusCode::BAD_REQUEST,
            format!("unknown resource kind '{other}'"),
        )),
    }
}

#[derive(Debug, Serialize)]
struct SlotView {
    id: String,
    config: SlotConfig,
    runtime: SlotRuntimeState,
    preview_data_uri: Option<String>,
}

async fn list_slots(State(state): State<Arc<ServerState>>) -> Json<Value> {
    let cfg = state.config.get().await;
    let mut views = Vec::with_capacity(cfg.slots.len());
    for (id, slot_cfg) in cfg.slots {
        let runtime = state.engine.get_runtime(&id).await;
        let input = ButtonRenderInput {
            visual: slot_cfg.visual.clone(),
            runtime: runtime.clone(),
            capabilities: SlotCapabilities::default(),
        };
        let preview_data_uri = state.renderer.render(&input).ok().map(|f| f.data_uri);
        views.push(SlotView {
            id,
            config: slot_cfg,
            runtime,
            preview_data_uri,
        });
    }
    Json(json!({ "slots": views }))
}

async fn upsert_slot(
    State(state): State<Arc<ServerState>>,
    Path(id): Path<String>,
    Json(slot_cfg): Json<SlotConfig>,
) -> Result<Json<Value>, ApiError> {
    state
        .config
        .update(|cfg| {
            cfg.slots.insert(id.clone(), slot_cfg.clone());
        })
        .await?;

    let runtime = state.engine.refresh_slot(&id, &slot_cfg).await;
    let input = ButtonRenderInput {
        visual: slot_cfg.visual.clone(),
        runtime: runtime.clone(),
        capabilities: SlotCapabilities::default(),
    };
    let preview_data_uri = state.renderer.render(&input).ok().map(|f| f.data_uri);

    let _ = state.notifications.send(ServerNotification::SlotUpdated {
        slot_id: id.clone(),
        config: Box::new(slot_cfg.clone()),
    });

    Ok(Json(json!({
        "id": id,
        "config": slot_cfg,
        "runtime": runtime,
        "preview_data_uri": preview_data_uri,
    })))
}

async fn delete_slot(
    State(state): State<Arc<ServerState>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state
        .config
        .update(|cfg| {
            cfg.slots.remove(&id);
        })
        .await?;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Debug, Deserialize, Default)]
struct TriggerBody {
    #[serde(default)]
    long_press: bool,
}

async fn trigger_slot(
    State(state): State<Arc<ServerState>>,
    Path(id): Path<String>,
    body: Option<Json<TriggerBody>>,
) -> Result<Json<Value>, ApiError> {
    let cfg = state.config.get().await;
    let slot_cfg = cfg
        .slots
        .get(&id)
        .cloned()
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("slot '{id}' not found")))?;

    let event = if body.is_some_and(|b| b.0.long_press) {
        SlotEvent::LongPress
    } else {
        SlotEvent::ShortPress
    };

    let runtime = state.engine.handle_event(&id, &slot_cfg, event).await?;
    let input = ButtonRenderInput {
        visual: slot_cfg.visual.clone(),
        runtime: runtime.clone(),
        capabilities: SlotCapabilities::default(),
    };
    let preview_data_uri = state.renderer.render(&input).ok().map(|f| f.data_uri);

    let _ = state.notifications.send(ServerNotification::SlotUpdated {
        slot_id: id.clone(),
        config: Box::new(slot_cfg),
    });

    Ok(Json(json!({
        "runtime": runtime,
        "preview_data_uri": preview_data_uri,
    })))
}

#[derive(Debug, Deserialize)]
struct PreviewRequest {
    visual: ButtonVisualConfig,
    #[serde(default)]
    state: ButtonStateKind,
    #[serde(default)]
    vars: BTreeMap<String, String>,
    #[serde(default)]
    progress: Option<f32>,
    #[serde(default)]
    primary_value: Option<String>,
    #[serde(default)]
    is_on: Option<bool>,
}

async fn render_preview(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<PreviewRequest>,
) -> Result<Json<Value>, ApiError> {
    let mut vars = req.vars;
    vars.entry("brb.status".into())
        .or_insert_with(|| "04:30".into());
    vars.entry("brb.remaining".into())
        .or_insert_with(|| "04:30".into());
    vars.entry("brb.minutes".into())
        .or_insert_with(|| "5".into());
    vars.entry("song.title".into())
        .or_insert_with(|| "Synthwave Mix".into());
    vars.entry("song.artist".into())
        .or_insert_with(|| "FM-84".into());
    vars.entry("song.volume".into())
        .or_insert_with(|| "65".into());
    vars.entry("song.queue".into())
        .or_insert_with(|| "3".into());
    vars.entry("song.status".into())
        .or_insert_with(|| "PLAY".into());
    vars.entry("tts.status".into())
        .or_insert_with(|| "ON".into());
    vars.entry("tts.auto_read".into())
        .or_insert_with(|| "AUTO ON".into());
    vars.entry("tts.volume".into())
        .or_insert_with(|| "75".into());
    vars.entry("goal.title".into())
        .or_insert_with(|| "New Mic".into());
    vars.entry("goal.current".into())
        .or_insert_with(|| "65".into());
    vars.entry("goal.target".into())
        .or_insert_with(|| "100".into());
    vars.entry("goal.percent".into())
        .or_insert_with(|| "65%".into());
    vars.entry("credits.status".into())
        .or_insert_with(|| "READY".into());
    vars.entry("alertbox.name".into())
        .or_insert_with(|| "Main Alerts".into());
    vars.entry("alertbox.status".into())
        .or_insert_with(|| "LIVE".into());
    vars.entry("stream.title".into())
        .or_insert_with(|| "Evening Stream".into());
    vars.entry("stream.category".into())
        .or_insert_with(|| "Just Chatting".into());
    vars.entry("stream.status".into())
        .or_insert_with(|| "APPLY".into());
    vars.entry("giveaway.name".into())
        .or_insert_with(|| "!join".into());
    vars.entry("giveaway.status".into())
        .or_insert_with(|| "ACTIVE".into());
    vars.entry("giveaway.participants".into())
        .or_insert_with(|| "42".into());
    vars.entry("giveaway.winner".into())
        .or_insert_with(|| "Alice".into());
    vars.entry("dudes.safe_mode".into())
        .or_insert_with(|| "OFF".into());
    vars.entry("stats.viewers".into())
        .or_insert_with(|| "142".into());
    vars.entry("stats.uptime".into())
        .or_insert_with(|| "1h35m".into());
    vars.entry("stats.live".into())
        .or_insert_with(|| "LIVE".into());
    vars.entry("var.value".into())
        .or_insert_with(|| "42".into());
    vars.entry("target.state".into())
        .or_insert_with(|| "ON".into());
    vars.entry("custom.value".into())
        .or_insert_with(|| "OK".into());

    let input = ButtonRenderInput {
        visual: req.visual,
        runtime: SlotRuntimeState {
            state: req.state,
            vars,
            progress: req.progress.or(Some(0.65)),
            primary_value: req.primary_value.or_else(|| Some("42".into())),
            is_on: req.is_on.or(Some(req.state == ButtonStateKind::Active)),
        },
        capabilities: SlotCapabilities::default(),
    };

    let frame = state
        .renderer
        .render(&input)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?;

    Ok(Json(json!({
        "data_uri": frame.data_uri,
        "width": frame.width,
        "height": frame.height,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use twir_deck_core::oauth::{MemoryTokenStorage, OAuthManager};
    use twir_deck_core::slot::{ActionConfig, TemplateKind};

    #[tokio::test]
    async fn configurator_api_serves_status_preview_and_slot_crud() {
        let tmp = tempfile::tempdir().unwrap();
        let config = ConfigStore::load_or_default(tmp.path().join("config.json")).unwrap();
        config.update(|c| c.local_server_port = 0).await.unwrap();
        let storage = Arc::new(MemoryTokenStorage::default());
        let http = reqwest::Client::new();
        let oauth = OAuthManager::new(http.clone(), config.clone(), storage)
            .await
            .unwrap();
        let client = TwirClient::new(http.clone(), config.clone(), oauth);
        let engine = ActionEngine::new(client.clone());
        let renderer = ButtonRenderer::new();

        let running = start_server(config, client, engine, renderer, None)
            .await
            .unwrap();

        let status: Value = http
            .get(format!("{}/api/status", running.base_url))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(status["auth"]["authenticated"], false);
        assert_eq!(status["realtime_status"], "disconnected");
        assert_eq!(status["config"]["api_base_url"], "https://twir.app");
        let icons = status["icons"].as_array().unwrap();
        assert!(icons.iter().any(|v| v == "mic"));
        assert!(icons.iter().any(|v| v == "target"));
        assert!(!icons.iter().any(|v| v == "bot"));

        let bad_kind = http
            .get(format!("{}/api/resources/unknown-kind", running.base_url))
            .send()
            .await
            .unwrap();
        assert_eq!(bad_kind.status(), StatusCode::BAD_REQUEST);

        let unauth_alerts = http
            .get(format!("{}/api/resources/alert-boxes", running.base_url))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth_alerts.status(), StatusCode::UNAUTHORIZED);

        let preview: Value = http
            .post(format!("{}/api/preview", running.base_url))
            .json(&json!({
                "visual": {
                    "template": "progress",
                    "icon": "volume_up",
                    "label": "Volume",
                    "subtitle": "",
                    "badge": "SR",
                    "states": {}
                },
                "state": "active",
                "progress": 0.8
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(
            preview["data_uri"]
                .as_str()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );

        let mut slot_cfg = SlotConfig {
            action: ActionConfig::DudesSafeMode,
            ..Default::default()
        };
        slot_cfg.visual.template = TemplateKind::Toggle;
        slot_cfg.visual.label = "Safe Mode".into();

        let saved: Value = http
            .put(format!("{}/api/slots/test-slot-1", running.base_url))
            .json(&slot_cfg)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(saved["id"], "test-slot-1");
        assert!(
            saved["preview_data_uri"]
                .as_str()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
    }
}
