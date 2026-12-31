//! Typed REST API client for Twir (`twir.app/api`).
//!
//! Covers all OAuth REST operations used by Twir Stream Deck:
//! - Dashboard & Stream Info (`GET /v1/dashboards`, `GET /v1/dashboard/stats`,
//!   `PATCH /v1/channels/stream-info`)
//! - Overlays (`GET /v1/channels/overlays/brb/state`, `PUT .../brb/{start,stop}`,
//!   `GET/PATCH /v1/channels/overlays/tts`, `GET /v1/channels/overlays/donation-goal`,
//!   `POST .../donation-goal/{id}/progress`, `GET /v1/channels/overlays/end-credits`,
//!   `POST .../end-credits/roll`, `GET .../dudes/policy`, `PUT .../dudes/safe-mode`)
//! - Alert Boxes (`GET /v1/alert-boxes`, `GET/PATCH /v1/alert-boxes/{id}`,
//!   `POST /v1/alert-boxes/{id}/preview`)
//! - Song Requests, Giveaways, Events, Commands, Timers, Keywords, Variables,
//!   OAuth Userinfo, and arbitrary custom REST calls.

use chrono::{DateTime, Utc};
use http::Method;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::ConfigStore;
use crate::oauth::OAuthManager;
use crate::slot::StreamPlatform;
use crate::{CoreError, Result};

/// Standard Twir `{ "data": T }` response envelope.
#[derive(Debug, Clone, Deserialize)]
pub struct DataEnvelope<T> {
    pub data: T,
}

/// `GET /api/oauth/userinfo` response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    pub id: String,
    #[serde(default)]
    pub channel_id: Option<String>,
    pub platform: String,
    pub login: String,
    pub display_name: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub scope: String,
}

/// `GET /api/v1/dashboards` item (MR !574).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardChannel {
    pub id: String,
    #[serde(default)]
    pub is_own: bool,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub login: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

/// `GET /api/v1/dashboard/stats` response (MR !574).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DashboardStats {
    #[serde(default)]
    pub stream_category_id: String,
    #[serde(default)]
    pub stream_category_name: String,
    #[serde(default)]
    pub stream_viewers: Option<i64>,
    #[serde(default)]
    pub stream_started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub stream_title: String,
    #[serde(default)]
    pub stream_chat_messages: i64,
    #[serde(default)]
    pub followers: i64,
    #[serde(default)]
    pub used_emotes: i64,
    #[serde(default)]
    pub requested_songs: i64,
    #[serde(default)]
    pub subs: i64,
}

/// `GET /api/v1/channels/overlays/brb/state` response (MR !577).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct BrbState {
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub ends_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub minutes: Option<i32>,
    #[serde(default)]
    pub text: Option<String>,
}

/// `GET /api/v1/channels/overlays/tts` & `PATCH /api/v1/channels/overlays/tts` payload (MR !577).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct TtsOverlaySettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub voice: String,
    #[serde(default)]
    pub pitch: i32,
    #[serde(default)]
    pub rate: i32,
    #[serde(default)]
    pub volume: i32,
    #[serde(default)]
    pub read_chat_messages: bool,
    #[serde(default)]
    pub read_chat_messages_nicknames: bool,
}

/// Partial update body for `PATCH /v1/channels/overlays/tts`.
#[derive(Debug, Clone, Serialize, Default)]
pub struct UpdateTtsOverlayRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_chat_messages: Option<bool>,
}

/// Donation goal status (`ACTIVE` or `CLOSED`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DonationGoalStatus {
    #[default]
    Active,
    Closed,
}

/// `GET /api/v1/channels/overlays/donation-goal` goal payload (MR !577).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DonationGoal {
    pub id: String,
    pub title: String,
    pub currency: String,
    pub target_amount: String,
    pub current_amount: String,
    #[serde(default)]
    pub target_amount_minor: i64,
    #[serde(default)]
    pub current_amount_minor: i64,
    #[serde(default)]
    pub progress: f64,
    #[serde(default)]
    pub status: DonationGoalStatus,
    #[serde(default)]
    pub ends_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
struct ActiveDonationGoalResponse {
    goal: Option<DonationGoal>,
}

/// Adjustment mode for `POST /v1/channels/overlays/donation-goal/{id}/progress`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProgressAdjustMode {
    Set,
    Add,
    Subtract,
}

/// `GET /api/v1/channels/overlays/end-credits` payload (MR !577).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct EndCreditsSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
}

/// `GET /api/v1/alert-boxes` summary item (MR !577).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertBoxSummary {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    #[serde(default)]
    pub revision: i32,
}

/// Variation summary inside `AlertBoxAlertSummary`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertBoxVariationSummary {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    #[serde(default)]
    pub is_fallback: bool,
    #[serde(default)]
    pub position: i32,
}

/// Alert summary inside `AlertBoxDetail`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertBoxAlertSummary {
    pub id: String,
    pub event_code: String,
    pub name: String,
    pub enabled: bool,
    #[serde(default)]
    pub position: i32,
    #[serde(default)]
    pub variations: Vec<AlertBoxVariationSummary>,
}

/// `GET /api/v1/alert-boxes/{id}` detail response (MR !577).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertBoxDetail {
    #[serde(rename = "box")]
    pub alert_box: AlertBoxSummary,
    #[serde(default)]
    pub alerts: Vec<AlertBoxAlertSummary>,
}

/// `POST /api/v1/alert-boxes/{id}/preview` response (MR !577).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertBoxPreviewResponse {
    pub box_id: String,
    pub alert_id: String,
    pub event_type: String,
    #[serde(default)]
    pub matched_variation_id: Option<String>,
    #[serde(default)]
    pub delivered_to_overlay: bool,
}

/// Live track reported by `nowPlayingCurrentTrack` GraphQL subscription.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NowPlayingTrack {
    pub artist: String,
    pub title: String,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub progress_ms: Option<i64>,
    #[serde(default)]
    pub duration_ms: Option<i64>,
}

/// `GET /api/v1/keywords` item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwirKeyword {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub response: String,
    pub enabled: bool,
    #[serde(default)]
    pub cooldown: i64,
    #[serde(default)]
    pub is_reply: bool,
    #[serde(default)]
    pub is_regular_expression: bool,
    #[serde(default)]
    pub usage_count: i64,
    #[serde(default)]
    pub roles_ids: Vec<String>,
    #[serde(default)]
    pub platforms: Vec<String>,
}

/// `GET /api/v1/song-requests/current` payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongPlaybackState {
    pub video_id: String,
    pub title: String,
    pub position: f64,
    pub is_playing: bool,
    pub volume: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
struct CurrentSongResponse {
    current: Option<SongPlaybackState>,
}

/// `GET /api/v1/song-requests/queue` item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongQueueItem {
    pub id: String,
    pub title: String,
    pub song_link: String,
    pub duration_seconds: i64,
    pub ordered_by_name: String,
    pub ordered_by_display_name: String,
    pub queue_position: i64,
}

/// `GET /api/v1/channels/overlays/dudes/policy` response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DudesSpritePolicy {
    #[serde(default)]
    pub custom_sprites_enabled: bool,
    #[serde(default)]
    pub safe_mode: bool,
}

/// `GET /api/v1/events` item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwirEvent {
    pub id: String,
    #[serde(default)]
    pub channel_id: String,
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(default)]
    pub description: String,
    pub enabled: bool,
    #[serde(default)]
    pub online_only: bool,
}

/// `GET /api/v1/commands` item (preserves raw JSON fields for safe read-modify-write PATCH).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwirCommand {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub module: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub cooldown: Option<i64>,
    #[serde(default)]
    pub cooldown_type: Option<String>,
    #[serde(default)]
    pub visible: Option<bool>,
    #[serde(default)]
    pub is_reply: Option<bool>,
    #[serde(default)]
    pub keep_responses_order: Option<bool>,
    #[serde(default)]
    pub denied_users_ids: Vec<String>,
    #[serde(default)]
    pub allowed_users_ids: Vec<String>,
    #[serde(default)]
    pub roles_ids: Vec<String>,
    #[serde(default)]
    pub online_only: Option<bool>,
    #[serde(default)]
    pub offline_only: Option<bool>,
    #[serde(default)]
    pub enabled_categories: Vec<String>,
    #[serde(default)]
    pub required_watch_time: Option<i64>,
    #[serde(default)]
    pub required_messages: Option<i64>,
    #[serde(default)]
    pub required_used_channel_points: Option<i64>,
    #[serde(default)]
    pub responses: Vec<Value>,
    #[serde(default)]
    pub roles_cooldowns: Vec<Value>,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub group: Option<Value>,
    #[serde(default)]
    pub expire: Option<Value>,
}

/// `GET /api/v1/timers` item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwirTimer {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    #[serde(default)]
    pub offline_enabled: bool,
    #[serde(default)]
    pub online_enabled: bool,
    #[serde(default)]
    pub time_interval: i64,
    #[serde(default)]
    pub message_interval: i64,
    #[serde(default)]
    pub responses: Vec<Value>,
    #[serde(default)]
    pub platforms: Vec<String>,
}

/// `GET /api/v1/variables` item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwirVariable {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(rename = "type")]
    pub var_type: String,
    #[serde(default)]
    pub eval_value: String,
    #[serde(default)]
    pub response: String,
    #[serde(default)]
    pub script_language: String,
}

/// `POST /api/v1/variables/evaluate` response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluateVariableResult {
    pub result: String,
}

/// `GET /api/v1/giveaways` item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwirGiveaway {
    pub id: String,
    #[serde(default, rename = "type")]
    pub giveaway_type: String,
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default)]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub stopped_at: Option<DateTime<Utc>>,
}

/// `POST /api/v1/giveaways/{id}/choose-winners` item.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GiveawayWinner {
    pub display_name: String,
    pub user_id: String,
    pub user_login: String,
}

/// `GET /api/v1/giveaways/{id}/participants` item.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GiveawayParticipant {
    pub id: String,
    pub user_id: String,
    pub user_login: String,
    pub display_name: String,
    pub is_winner: bool,
    pub giveaway_id: String,
}

/// Typed Twir REST client with transparent OAuth refresh and `X-Channel-ID` routing.
#[derive(Clone)]
pub struct TwirClient {
    http: reqwest::Client,
    config: ConfigStore,
    oauth: OAuthManager,
}

impl TwirClient {
    pub fn new(http: reqwest::Client, config: ConfigStore, oauth: OAuthManager) -> Self {
        Self {
            http,
            config,
            oauth,
        }
    }

    pub fn oauth(&self) -> &OAuthManager {
        &self.oauth
    }

    pub fn config(&self) -> &ConfigStore {
        &self.config
    }

    async fn send_json_raw(
        &self,
        method: Method,
        full_url: &str,
        body: Option<&Value>,
        channel_override: Option<&str>,
    ) -> Result<Value> {
        let active_channel = match channel_override {
            Some(c) if !c.trim().is_empty() => Some(c.to_owned()),
            _ => self
                .config
                .get()
                .await
                .active_channel_id
                .filter(|c| !c.trim().is_empty()),
        };

        let mut token = self.oauth.valid_access_token().await?;

        for attempt in 0..2 {
            let mut req = self
                .http
                .request(method.clone(), full_url)
                .bearer_auth(&token);

            if let Some(ref ch) = active_channel {
                req = req.header("X-Channel-ID", ch);
            }
            if let Some(payload) = body {
                req = req.json(payload);
            }

            let resp = req.send().await?;
            let status = resp.status();
            let text = resp.text().await?;

            if status == http::StatusCode::UNAUTHORIZED && attempt == 0 {
                token = self.oauth.refresh_after_unauthorized(&token).await?;
                continue;
            }

            if !status.is_success() {
                return Err(CoreError::Api {
                    status: status.as_u16(),
                    message: extract_error_message(&text),
                });
            }

            if text.trim().is_empty() {
                return Ok(Value::Null);
            }
            let parsed: Value = serde_json::from_str(&text)?;
            return Ok(parsed);
        }

        Err(CoreError::NotAuthenticated)
    }

    async fn api_request<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<T> {
        let endpoints = self.config.endpoints().await?;
        let url = endpoints.api_url(path);
        let value = self.send_json_raw(method, &url, body, None).await?;
        Ok(serde_json::from_value(value)?)
    }

    async fn api_data<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<T> {
        let env: DataEnvelope<T> = self.api_request(method, path, body).await?;
        Ok(env.data)
    }

    // ---- OAuth & Channel Discovery ----

    pub async fn userinfo(&self) -> Result<UserInfo> {
        let endpoints = self.config.endpoints().await?;
        let url = endpoints.oauth_userinfo_url();
        let value = self.send_json_raw(Method::GET, &url, None, None).await?;
        Ok(serde_json::from_value(value)?)
    }

    /// `GET /v1/dashboards` (MR !574).
    pub async fn list_dashboards(&self) -> Result<Vec<DashboardChannel>> {
        self.api_data(Method::GET, "/v1/dashboards", None).await
    }

    /// `GET /v1/dashboard/stats`.
    pub async fn dashboard_stats(&self) -> Result<DashboardStats> {
        self.api_data(Method::GET, "/v1/dashboard/stats", None)
            .await
    }

    /// `PATCH /v1/channels/stream-info` (MR !577).
    pub async fn update_stream_info(
        &self,
        platform: StreamPlatform,
        title: Option<&str>,
        category_id: Option<&str>,
    ) -> Result<()> {
        let title = title.map(str::trim).filter(|s| !s.is_empty());
        let category_id = category_id.map(str::trim).filter(|s| !s.is_empty());
        if title.is_none() && category_id.is_none() {
            return Err(CoreError::Config(
                "stream info preset requires a title or category_id".into(),
            ));
        }
        let mut obj = serde_json::Map::new();
        obj.insert(
            "platform".into(),
            Value::String(platform.as_api_str().into()),
        );
        if let Some(t) = title {
            obj.insert("title".into(), Value::String(t.into()));
        }
        if let Some(cid) = category_id {
            obj.insert("category_id".into(), Value::String(cid.into()));
        }
        let body = Value::Object(obj);
        let _: Value = self
            .api_request(Method::PATCH, "/v1/channels/stream-info", Some(&body))
            .await?;
        Ok(())
    }

    // ---- BRB Overlay ----

    /// `GET /v1/channels/overlays/brb/state` (MR !577).
    pub async fn brb_state(&self) -> Result<BrbState> {
        self.api_data(Method::GET, "/v1/channels/overlays/brb/state", None)
            .await
    }

    /// `PUT /v1/channels/overlays/brb/start`
    pub async fn brb_start(&self, minutes: i32, text: Option<String>) -> Result<()> {
        let clean_text = text.filter(|t| !t.trim().is_empty());
        let body = json!({
            "time": minutes.max(1),
            "text": clean_text,
        });
        let _: Value = self
            .api_request(Method::PUT, "/v1/channels/overlays/brb/start", Some(&body))
            .await?;
        Ok(())
    }

    /// `PUT /v1/channels/overlays/brb/stop`
    pub async fn brb_stop(&self) -> Result<()> {
        let _: Value = self
            .api_request(Method::PUT, "/v1/channels/overlays/brb/stop", None)
            .await?;
        Ok(())
    }

    // ---- TTS Overlay (MR !577) ----

    /// `GET /v1/channels/overlays/tts`
    pub async fn tts_settings(&self) -> Result<TtsOverlaySettings> {
        self.api_data(Method::GET, "/v1/channels/overlays/tts", None)
            .await
    }

    /// `PATCH /v1/channels/overlays/tts`
    pub async fn tts_update(&self, patch: &UpdateTtsOverlayRequest) -> Result<TtsOverlaySettings> {
        let body = serde_json::to_value(patch)?;
        self.api_data(Method::PATCH, "/v1/channels/overlays/tts", Some(&body))
            .await
    }

    // ---- Donation Goal Overlay (MR !577) ----

    /// `GET /v1/channels/overlays/donation-goal`
    pub async fn donation_goal_active(&self) -> Result<Option<DonationGoal>> {
        let resp: ActiveDonationGoalResponse = self
            .api_data(Method::GET, "/v1/channels/overlays/donation-goal", None)
            .await?;
        Ok(resp.goal)
    }

    /// `POST /v1/channels/overlays/donation-goal/{id}/progress`
    pub async fn donation_goal_adjust_progress(
        &self,
        goal_id: &str,
        mode: ProgressAdjustMode,
        amount: &str,
    ) -> Result<DonationGoal> {
        let body = json!({
            "mode": mode,
            "amount": amount.trim(),
        });
        self.api_data(
            Method::POST,
            &format!("/v1/channels/overlays/donation-goal/{goal_id}/progress"),
            Some(&body),
        )
        .await
    }

    // ---- End Credits Overlay (MR !577) ----

    /// `GET /v1/channels/overlays/end-credits`
    pub async fn end_credits_settings(&self) -> Result<EndCreditsSettings> {
        self.api_data(Method::GET, "/v1/channels/overlays/end-credits", None)
            .await
    }

    /// `POST /v1/channels/overlays/end-credits/roll`
    pub async fn end_credits_roll(&self) -> Result<()> {
        let _: Value = self
            .api_request(Method::POST, "/v1/channels/overlays/end-credits/roll", None)
            .await?;
        Ok(())
    }

    // ---- Alert Boxes (MR !577) ----

    /// `GET /v1/alert-boxes`
    pub async fn list_alert_boxes(&self) -> Result<Vec<AlertBoxSummary>> {
        self.api_data(Method::GET, "/v1/alert-boxes", None).await
    }

    /// `GET /v1/alert-boxes/{id}`
    pub async fn get_alert_box(&self, box_id: &str) -> Result<AlertBoxDetail> {
        self.api_data(Method::GET, &format!("/v1/alert-boxes/{box_id}"), None)
            .await
    }

    /// `PATCH /v1/alert-boxes/{id}`
    pub async fn set_alert_box_enabled(
        &self,
        box_id: &str,
        enabled: bool,
    ) -> Result<AlertBoxSummary> {
        let body = json!({ "enabled": enabled });
        self.api_data(
            Method::PATCH,
            &format!("/v1/alert-boxes/{box_id}"),
            Some(&body),
        )
        .await
    }

    /// `POST /v1/alert-boxes/{id}/preview`
    pub async fn preview_alert_box(
        &self,
        box_id: &str,
        event_type: &str,
        deliver_to_overlay: bool,
    ) -> Result<AlertBoxPreviewResponse> {
        let body = json!({
            "event_type": event_type.trim().to_ascii_uppercase(),
            "deliver_to_overlay": deliver_to_overlay,
        });
        self.api_data(
            Method::POST,
            &format!("/v1/alert-boxes/{box_id}/preview"),
            Some(&body),
        )
        .await
    }

    // ---- Song Requests ----

    pub async fn song_current(&self) -> Result<Option<SongPlaybackState>> {
        let resp: CurrentSongResponse = self
            .api_request(Method::GET, "/v1/song-requests/current", None)
            .await?;
        Ok(resp.current)
    }

    pub async fn song_queue(&self) -> Result<Vec<SongQueueItem>> {
        self.api_data(Method::GET, "/v1/song-requests/queue", None)
            .await
    }

    pub async fn song_play(&self, video_id: &str) -> Result<()> {
        let body = json!({ "video_id": video_id });
        let _: Value = self
            .api_request(Method::POST, "/v1/song-requests/play", Some(&body))
            .await?;
        Ok(())
    }

    pub async fn song_play_next(&self) -> Result<()> {
        let _: Value = self
            .api_request(Method::POST, "/v1/song-requests/play-next", None)
            .await?;
        Ok(())
    }

    pub async fn song_pause(&self) -> Result<()> {
        let _: Value = self
            .api_request(Method::POST, "/v1/song-requests/pause", None)
            .await?;
        Ok(())
    }

    pub async fn song_skip(&self) -> Result<()> {
        let _: Value = self
            .api_request(Method::POST, "/v1/song-requests/skip", None)
            .await?;
        Ok(())
    }

    pub async fn song_set_volume(&self, volume: i64) -> Result<()> {
        let clamped = volume.clamp(0, 100);
        let body = json!({ "volume": clamped });
        let _: Value = self
            .api_request(Method::POST, "/v1/song-requests/volume", Some(&body))
            .await?;
        Ok(())
    }

    pub async fn song_clear_queue(&self) -> Result<()> {
        let _: Value = self
            .api_request(Method::DELETE, "/v1/song-requests/queue", None)
            .await?;
        Ok(())
    }

    pub async fn song_set_playback_output(&self, output: &str) -> Result<Value> {
        let body = json!({ "output": output });
        self.api_request(
            Method::PUT,
            "/v1/song-requests/playback-output",
            Some(&body),
        )
        .await
    }

    pub async fn song_play_playlist_item(&self, item_id: &str) -> Result<()> {
        let _: Value = self
            .api_request(
                Method::POST,
                &format!("/v1/song-requests/playlist/items/{item_id}/play"),
                None,
            )
            .await?;
        Ok(())
    }

    /// Toggles Song Requests playback: pauses if currently playing; resumes current video
    /// or starts the next queued item if paused/idle.
    pub async fn song_toggle_play_pause(&self) -> Result<bool> {
        if let Some(current) = self.song_current().await? {
            if current.is_playing {
                self.song_pause().await?;
                return Ok(false);
            }
            if !current.video_id.is_empty() {
                self.song_play(&current.video_id).await?;
                return Ok(true);
            }
        }
        self.song_play_next().await?;
        Ok(true)
    }

    // ---- Dudes Overlay Safe Mode ----

    pub async fn dudes_policy(&self) -> Result<DudesSpritePolicy> {
        self.api_data(Method::GET, "/v1/channels/overlays/dudes/policy", None)
            .await
    }

    pub async fn dudes_set_safe_mode(&self, enabled: bool) -> Result<DudesSpritePolicy> {
        let body = json!({ "enabled": enabled });
        self.api_data(
            Method::PUT,
            "/v1/channels/overlays/dudes/safe-mode",
            Some(&body),
        )
        .await
    }

    // ---- Giveaways ----

    pub async fn list_giveaways(&self) -> Result<Vec<TwirGiveaway>> {
        self.api_data(Method::GET, "/v1/giveaways", None).await
    }

    pub async fn get_giveaway(&self, id: &str) -> Result<TwirGiveaway> {
        self.api_data(Method::GET, &format!("/v1/giveaways/{id}"), None)
            .await
    }

    pub async fn giveaway_participants(&self, id: &str) -> Result<Vec<GiveawayParticipant>> {
        self.api_data(
            Method::GET,
            &format!("/v1/giveaways/{id}/participants"),
            None,
        )
        .await
    }

    pub async fn giveaway_start(&self, id: &str) -> Result<TwirGiveaway> {
        self.api_data(Method::POST, &format!("/v1/giveaways/{id}/start"), None)
            .await
    }

    pub async fn giveaway_stop(&self, id: &str) -> Result<TwirGiveaway> {
        self.api_data(Method::POST, &format!("/v1/giveaways/{id}/stop"), None)
            .await
    }

    pub async fn giveaway_choose_winners(&self, id: &str) -> Result<Vec<GiveawayWinner>> {
        self.api_data(
            Method::POST,
            &format!("/v1/giveaways/{id}/choose-winners"),
            None,
        )
        .await
    }

    // ---- Keywords ----

    pub async fn list_keywords(&self) -> Result<Vec<TwirKeyword>> {
        self.api_data(Method::GET, "/v1/keywords", None).await
    }

    /// Toggles a keyword's `enabled` state using read-modify-write so `roles_ids` and
    /// `platforms` are preserved intact.
    pub async fn toggle_keyword(&self, keyword_id: &str) -> Result<TwirKeyword> {
        let keywords = self.list_keywords().await?;
        let kw = keywords
            .into_iter()
            .find(|k| k.id == keyword_id)
            .ok_or_else(|| CoreError::Api {
                status: 404,
                message: format!("keyword '{keyword_id}' not found"),
            })?;

        let body = json!({
            "text": kw.text,
            "response": kw.response,
            "enabled": !kw.enabled,
            "cooldown": kw.cooldown,
            "is_reply": kw.is_reply,
            "is_regular_expression": kw.is_regular_expression,
            "usage_count": kw.usage_count,
            "roles_ids": kw.roles_ids,
            "platforms": kw.platforms,
        });

        self.api_data(
            Method::PATCH,
            &format!("/v1/keywords/{keyword_id}"),
            Some(&body),
        )
        .await
    }

    // ---- Events ----

    pub async fn list_events(&self) -> Result<Vec<TwirEvent>> {
        self.api_data(Method::GET, "/v1/events", None).await
    }

    pub async fn toggle_event(&self, event_id: &str) -> Result<TwirEvent> {
        self.api_data(Method::POST, &format!("/v1/events/{event_id}/toggle"), None)
            .await
    }

    // ---- Commands ----

    pub async fn list_commands(&self) -> Result<Vec<TwirCommand>> {
        self.api_data(Method::GET, "/v1/commands", None).await
    }

    pub async fn get_command(&self, command_id: &str) -> Result<TwirCommand> {
        self.api_data(Method::GET, &format!("/v1/commands/{command_id}"), None)
            .await
    }

    /// Toggles a command's `enabled` state using read-modify-write so all required
    /// fields of Twir's strict `PATCH /v1/commands/{id}` schema are preserved intact.
    pub async fn toggle_command(&self, command_id: &str) -> Result<bool> {
        let cmd = self.get_command(command_id).await?;
        let next_enabled = !cmd.enabled;

        let responses: Vec<Value> = cmd
            .responses
            .iter()
            .enumerate()
            .map(|(idx, r)| {
                json!({
                    "text": r.get("text").and_then(Value::as_str).unwrap_or(""),
                    "order": r.get("order").and_then(Value::as_i64).unwrap_or(idx as i64),
                    "twitch_category_ids": r.get("twitch_category_ids").cloned().unwrap_or_else(|| json!([])),
                })
            })
            .collect();

        let role_cooldowns: Vec<Value> = cmd
            .roles_cooldowns
            .iter()
            .map(|rc| {
                json!({
                    "role_id": rc.get("role_id").cloned().unwrap_or(Value::Null),
                    "cooldown": rc.get("cooldown").and_then(Value::as_i64).unwrap_or(0),
                })
            })
            .collect();

        let group_id = cmd
            .group
            .as_ref()
            .and_then(|g| g.get("id"))
            .cloned()
            .unwrap_or(Value::Null);
        let expires_at = cmd
            .expire
            .as_ref()
            .and_then(|e| e.get("at"))
            .cloned()
            .unwrap_or(Value::Null);
        let expires_type = cmd
            .expire
            .as_ref()
            .and_then(|e| e.get("type"))
            .cloned()
            .unwrap_or(Value::Null);

        let body = json!({
            "name": cmd.name,
            "description": cmd.description,
            "aliases": cmd.aliases,
            "responses": responses,
            "cooldown": cmd.cooldown,
            "cooldown_type": cmd.cooldown_type,
            "enabled": next_enabled,
            "visible": cmd.visible,
            "is_reply": cmd.is_reply,
            "keep_responses_order": cmd.keep_responses_order,
            "denied_users_ids": cmd.denied_users_ids,
            "allowed_users_ids": cmd.allowed_users_ids,
            "roles_ids": cmd.roles_ids,
            "online_only": cmd.online_only,
            "offline_only": cmd.offline_only,
            "enabled_categories": cmd.enabled_categories,
            "required_watch_time": cmd.required_watch_time,
            "required_messages": cmd.required_messages,
            "required_used_channel_points": cmd.required_used_channel_points,
            "group_id": group_id,
            "expires_at": expires_at,
            "expires_type": expires_type,
            "role_cooldowns": role_cooldowns,
            "platforms": cmd.platforms,
        });

        let _: Value = self
            .api_request(
                Method::PATCH,
                &format!("/v1/commands/{command_id}"),
                Some(&body),
            )
            .await?;
        Ok(next_enabled)
    }

    // ---- Timers ----

    pub async fn list_timers(&self) -> Result<Vec<TwirTimer>> {
        self.api_data(Method::GET, "/v1/timers", None).await
    }

    /// Toggles a timer's `enabled` flag while preserving all required PATCH fields.
    pub async fn toggle_timer(&self, timer_id: &str) -> Result<TwirTimer> {
        let timers = self.list_timers().await?;
        let timer = timers
            .into_iter()
            .find(|t| t.id == timer_id)
            .ok_or_else(|| CoreError::Api {
                status: 404,
                message: format!("timer '{timer_id}' not found"),
            })?;

        let responses: Vec<Value> = timer
            .responses
            .iter()
            .map(|r| {
                json!({
                    "text": r.get("text").and_then(Value::as_str).unwrap_or(""),
                    "is_announce": r.get("is_announce").and_then(Value::as_bool).unwrap_or(false),
                    "count": r.get("count").and_then(Value::as_i64),
                    "announce_color": r.get("announce_color").cloned().unwrap_or(Value::Null),
                })
            })
            .collect();

        let body = json!({
            "name": timer.name,
            "enabled": !timer.enabled,
            "offline_enabled": timer.offline_enabled,
            "online_enabled": timer.online_enabled,
            "time_interval": timer.time_interval.max(1),
            "message_interval": timer.message_interval.max(0),
            "responses": responses,
            "platforms": timer.platforms,
        });

        self.api_data(
            Method::PATCH,
            &format!("/v1/timers/{timer_id}"),
            Some(&body),
        )
        .await
    }

    // ---- Variables ----

    pub async fn list_variables(&self) -> Result<Vec<TwirVariable>> {
        self.api_data(Method::GET, "/v1/variables", None).await
    }

    /// Updates a variable's stored value (`response`).
    pub async fn update_variable_response(
        &self,
        variable_id: &str,
        new_value: &str,
    ) -> Result<TwirVariable> {
        let body = json!({
            "name": Value::Null,
            "description": Value::Null,
            "type": Value::Null,
            "eval_value": Value::Null,
            "response": new_value,
            "script_language": Value::Null,
        });
        self.api_data(
            Method::PATCH,
            &format!("/v1/variables/{variable_id}"),
            Some(&body),
        )
        .await
    }

    /// Evaluates a JavaScript variable script via `POST /v1/variables/evaluate`.
    pub async fn evaluate_variable_script(
        &self,
        script: &str,
        test_as_user_name: Option<String>,
        test_context: Option<String>,
    ) -> Result<EvaluateVariableResult> {
        let body = json!({
            "script": script,
            "language": "JAVASCRIPT",
            "test_as_user_name": test_as_user_name,
            "test_context": test_context,
        });
        self.api_request(Method::POST, "/v1/variables/evaluate", Some(&body))
            .await
    }

    // ---- Custom Twir REST Action ----

    /// Executes any custom REST request against the configured Twir instance.
    pub async fn request_custom(
        &self,
        method_str: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value> {
        let method = Method::from_bytes(method_str.trim().to_uppercase().as_bytes())
            .map_err(|_| CoreError::Config(format!("invalid HTTP method '{method_str}'")))?;
        let endpoints = self.config.endpoints().await?;
        let url = endpoints.api_url(path);
        self.send_json_raw(method, &url, body, None).await
    }
}

/// Extracts a scalar string from a JSON value using either a JSON Pointer (`/data/viewers`)
/// or dot-notation (`$.data.viewers` / `data.items.0.title`).
pub fn extract_json_path(value: &Value, expr: &str) -> Option<String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return None;
    }

    let target = if trimmed.starts_with('/') {
        value.pointer(trimmed)?
    } else {
        let cleaned = trimmed.strip_prefix("$.").unwrap_or(trimmed);
        let mut cursor = value;
        for segment in cleaned.split('.') {
            if segment.is_empty() {
                continue;
            }
            if let Ok(idx) = segment.parse::<usize>() {
                cursor = cursor.get(idx)?;
            } else {
                cursor = cursor.get(segment)?;
            }
        }
        cursor
    };

    match target {
        Value::Null => Some("null".into()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

fn extract_error_message(body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        if let Some(detail) = val.get("detail").and_then(Value::as_str) {
            return detail.to_owned();
        }
        if let Some(title) = val.get("title").and_then(Value::as_str) {
            return title.to_owned();
        }
        if let Some(desc) = val.get("error_description").and_then(Value::as_str) {
            return desc.to_owned();
        }
        if let Some(msg) = val.get("message").and_then(Value::as_str) {
            return msg.to_owned();
        }
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "request failed".into()
    } else {
        trimmed.chars().take(240).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::extract::State;
    use axum::http::HeaderMap;
    use axum::routing::{get, put};
    use axum::{Json, Router};
    use tokio::net::TcpListener;

    use super::*;
    use crate::oauth::{MemoryTokenStorage, TokenSet};

    #[derive(Clone)]
    struct MockApiState {
        captured_channel: Arc<tokio::sync::Mutex<Option<String>>>,
        brb_calls: Arc<AtomicUsize>,
    }

    #[tokio::test]
    async fn sends_bearer_and_channel_header_and_parses_twir_responses() {
        let state = MockApiState {
            captured_channel: Arc::new(tokio::sync::Mutex::new(None)),
            brb_calls: Arc::new(AtomicUsize::new(0)),
        };

        let app =
            Router::new()
                .route(
                    "/api/v1/channels/overlays/brb/start",
                    put(
                        |State(s): State<MockApiState>,
                         headers: HeaderMap,
                         Json(body): Json<Value>| async move {
                            assert_eq!(
                                headers.get("authorization").and_then(|v| v.to_str().ok()),
                                Some("Bearer valid_tok")
                            );
                            *s.captured_channel.lock().await = headers
                                .get("x-channel-id")
                                .and_then(|v| v.to_str().ok())
                                .map(str::to_owned);
                            assert_eq!(body["time"], 5);
                            assert_eq!(body["text"], "Coffee break");
                            s.brb_calls.fetch_add(1, Ordering::SeqCst);
                            Json(json!({ "data": { "success": true } }))
                        },
                    ),
                )
                .route(
                    "/api/v1/dashboard/stats",
                    get(|| async {
                        Json(json!({
                            "data": {
                                "stream_category_id": "509658",
                                "stream_category_name": "Just Chatting",
                                "stream_viewers": 142,
                                "stream_started_at": null,
                                "stream_title": "Building Twir Stream Deck",
                                "stream_chat_messages": 88,
                                "followers": 1234,
                                "used_emotes": 42,
                                "requested_songs": 3,
                                "subs": 17
                            }
                        }))
                    }),
                )
                .with_state(state.clone());

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let origin = format!("http://{addr}");
        let tmp = tempfile::tempdir().unwrap();
        let config = ConfigStore::load_or_default(tmp.path().join("config.json")).unwrap();
        config
            .update(|c| {
                c.api_base_url = origin.clone();
                c.active_channel_id = Some("chan-uuid-123".into());
            })
            .await
            .unwrap();

        let storage = Arc::new(MemoryTokenStorage::with_initial(TokenSet {
            access_token: "valid_tok".into(),
            refresh_token: "rt_1".into(),
            expires_at: Utc::now() + chrono::Duration::hours(1),
            scope: "overlays:edit dashboard:read".into(),
            client_id: "cid".into(),
            api_origin: origin,
        }));

        let oauth = OAuthManager::new(reqwest::Client::new(), config.clone(), storage)
            .await
            .unwrap();
        let client = TwirClient::new(reqwest::Client::new(), config, oauth);

        client
            .brb_start(5, Some("Coffee break".into()))
            .await
            .unwrap();
        assert_eq!(state.brb_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            state.captured_channel.lock().await.as_deref(),
            Some("chan-uuid-123")
        );

        let stats = client.dashboard_stats().await.unwrap();
        assert_eq!(stats.stream_viewers, Some(142));
        assert_eq!(stats.followers, 1234);
    }

    #[test]
    fn extracts_json_paths_with_dot_and_pointer_syntax() {
        let doc = json!({
            "data": {
                "viewers": 77,
                "items": [
                    { "title": "Track One" },
                    { "title": "Track Two" }
                ]
            }
        });
        assert_eq!(
            extract_json_path(&doc, "$.data.viewers").as_deref(),
            Some("77")
        );
        assert_eq!(
            extract_json_path(&doc, "data.items.1.title").as_deref(),
            Some("Track Two")
        );
        assert_eq!(
            extract_json_path(&doc, "/data/items/0/title").as_deref(),
            Some("Track One")
        );
        assert_eq!(extract_json_path(&doc, "$.missing"), None);
    }

    #[tokio::test]
    async fn calls_mr577_overlay_alert_stream_and_keyword_endpoints_with_exact_contracts() {
        use axum::routing::{patch, post};

        let app = Router::new()
            .route(
                "/api/v1/channels/overlays/brb/state",
                get(|| async {
                    Json(json!({
                        "data": {
                            "active": true,
                            "started_at": "2026-01-01T10:00:00Z",
                            "ends_at": "2026-01-01T10:05:00Z",
                            "minutes": 5,
                            "text": "AFK"
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/tts",
                get(|| async {
                    Json(json!({
                        "data": {
                            "enabled": true,
                            "voice": "en-US",
                            "pitch": 50,
                            "rate": 50,
                            "volume": 70,
                            "read_chat_messages": false,
                            "read_chat_messages_nicknames": false
                        }
                    }))
                })
                .patch(|Json(body): Json<Value>| async move {
                    assert_eq!(body["enabled"], false);
                    assert!(body.get("volume").is_none());
                    Json(json!({
                        "data": {
                            "enabled": false,
                            "voice": "en-US",
                            "pitch": 50,
                            "rate": 50,
                            "volume": 70,
                            "read_chat_messages": false,
                            "read_chat_messages_nicknames": false
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/donation-goal",
                get(|| async {
                    Json(json!({
                        "data": {
                            "goal": {
                                "id": "g-1",
                                "title": "New Camera",
                                "currency": "USD",
                                "target_amount": "500",
                                "current_amount": "125",
                                "target_amount_minor": 50000,
                                "current_amount_minor": 12500,
                                "progress": 0.25,
                                "status": "ACTIVE",
                                "ends_at": null
                            }
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/donation-goal/g-1/progress",
                post(|Json(body): Json<Value>| async move {
                    assert_eq!(body["mode"], "ADD");
                    assert_eq!(body["amount"], "10.50");
                    Json(json!({
                        "data": {
                            "id": "g-1",
                            "title": "New Camera",
                            "currency": "USD",
                            "target_amount": "500",
                            "current_amount": "135.50",
                            "target_amount_minor": 50000,
                            "current_amount_minor": 13550,
                            "progress": 0.271,
                            "status": "ACTIVE",
                            "ends_at": null
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/end-credits",
                get(|| async {
                    Json(json!({
                        "data": {
                            "enabled": true,
                            "theme": "cinema",
                            "mode": "roll",
                            "title": "Thanks",
                            "subtitle": "Bye"
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/end-credits/roll",
                post(|| async { Json(json!({ "data": { "success": true } })) }),
            )
            .route(
                "/api/v1/alert-boxes",
                get(|| async {
                    Json(json!({
                        "data": [{ "id": "ab-1", "name": "Main", "enabled": true, "revision": 2 }]
                    }))
                }),
            )
            .route(
                "/api/v1/alert-boxes/ab-1",
                patch(|Json(body): Json<Value>| async move {
                    assert_eq!(body["enabled"], false);
                    Json(json!({
                        "data": { "id": "ab-1", "name": "Main", "enabled": false, "revision": 3 }
                    }))
                }),
            )
            .route(
                "/api/v1/alert-boxes/ab-1/preview",
                post(|Json(body): Json<Value>| async move {
                    assert_eq!(body["event_type"], "FOLLOW");
                    assert_eq!(body["deliver_to_overlay"], true);
                    Json(json!({
                        "data": {
                            "box_id": "ab-1",
                            "alert_id": "a-1",
                            "event_type": "FOLLOW",
                            "matched_variation_id": null,
                            "delivered_to_overlay": true
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/stream-info",
                patch(|Json(body): Json<Value>| async move {
                    assert_eq!(body["platform"], "vk_video_live");
                    assert_eq!(body["title"], "Evening Chill");
                    assert_eq!(body["category_id"], "509658");
                    Json(json!({ "data": { "success": true } }))
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let origin = format!("http://{addr}");
        let tmp = tempfile::tempdir().unwrap();
        let config = ConfigStore::load_or_default(tmp.path().join("config.json")).unwrap();
        config
            .update(|c| c.api_base_url = origin.clone())
            .await
            .unwrap();
        let storage = Arc::new(MemoryTokenStorage::with_initial(TokenSet {
            access_token: "tok".into(),
            refresh_token: "rt".into(),
            expires_at: Utc::now() + chrono::Duration::hours(1),
            scope: "overlays:edit alerts:edit dashboard:edit".into(),
            client_id: "cid".into(),
            api_origin: origin,
        }));
        let oauth = OAuthManager::new(reqwest::Client::new(), config.clone(), storage)
            .await
            .unwrap();
        let client = TwirClient::new(reqwest::Client::new(), config, oauth);

        let brb = client.brb_state().await.unwrap();
        assert!(brb.active);
        assert_eq!(brb.minutes, Some(5));

        let tts = client.tts_settings().await.unwrap();
        assert!(tts.enabled);
        let tts = client
            .tts_update(&UpdateTtsOverlayRequest {
                enabled: Some(false),
                ..Default::default()
            })
            .await
            .unwrap();
        assert!(!tts.enabled);

        let goal = client.donation_goal_active().await.unwrap().unwrap();
        assert_eq!(goal.id, "g-1");
        let updated_goal = client
            .donation_goal_adjust_progress("g-1", ProgressAdjustMode::Add, "10.50")
            .await
            .unwrap();
        assert_eq!(updated_goal.current_amount, "135.50");

        let credits = client.end_credits_settings().await.unwrap();
        assert!(credits.enabled);
        client.end_credits_roll().await.unwrap();

        let boxes = client.list_alert_boxes().await.unwrap();
        assert_eq!(boxes.len(), 1);
        let muted = client.set_alert_box_enabled("ab-1", false).await.unwrap();
        assert!(!muted.enabled);
        let preview = client
            .preview_alert_box("ab-1", "follow", true)
            .await
            .unwrap();
        assert!(preview.delivered_to_overlay);

        client
            .update_stream_info(
                StreamPlatform::VkVideoLive,
                Some("Evening Chill"),
                Some("509658"),
            )
            .await
            .unwrap();
    }
}
