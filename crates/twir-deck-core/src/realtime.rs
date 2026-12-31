//! Real-time GraphQL WebSocket subscription client (`graphql-transport-ws`).
//!
//! Authenticates with OAuth 2.1 `Bearer` tokens against Twir's `/api/query` endpoint
//! (MR `!577`), dynamically multiplexes subscriptions for active deck topics, handles
//! `ping`/`pong` keep-alives, rotates expired OAuth tokens through [`OAuthManager`],
//! and degrades gracefully to REST polling on older Twir servers that reject OAuth WS.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use futures_util::{SinkExt, StreamExt};
use http::HeaderValue;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{RwLock, broadcast, watch};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error as WsError, Message as WsMessage};

use crate::CoreError;
use crate::api::{
    DashboardStats, DonationGoal, DonationGoalStatus, NowPlayingTrack, SongPlaybackState,
    SongQueueItem, TtsOverlaySettings,
};
use crate::config::ConfigStore;
use crate::oauth::OAuthManager;
use crate::slot::ActionConfig;

/// Subprotocol negotiated with Twir's `/api/query` endpoint.
pub const GRAPHQL_TRANSPORT_WS_SUBPROTOCOL: &str = "graphql-transport-ws";

/// Timeout waiting for `connection_ack` after sending `connection_init`.
const CONNECTION_ACK_TIMEOUT: Duration = Duration::from_secs(10);

/// High-level subscription topic derived from placed button actions.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RealtimeTopic {
    DashboardStats,
    Brb,
    Tts,
    DonationGoal,
    NowPlaying,
    SongRequests,
    GiveawayParticipants { giveaway_id: String },
}

impl RealtimeTopic {
    /// Returns the realtime topics relevant to `action`.
    pub fn required_for_action(action: &ActionConfig) -> Vec<Self> {
        match action {
            ActionConfig::DashboardStats { .. } | ActionConfig::StreamInfoPreset { .. } => {
                vec![Self::DashboardStats]
            }
            ActionConfig::Brb { .. } => vec![Self::Brb],
            ActionConfig::TtsControl { .. } => vec![Self::Tts],
            ActionConfig::DonationGoal { .. } => vec![Self::DonationGoal],
            ActionConfig::SongRequests { .. } => vec![Self::SongRequests, Self::NowPlaying],
            ActionConfig::Giveaway { giveaway_id, .. } if !giveaway_id.trim().is_empty() => {
                vec![Self::GiveawayParticipants {
                    giveaway_id: giveaway_id.trim().to_owned(),
                }]
            }
            _ => Vec::new(),
        }
    }
}

/// Live connection state of the GraphQL WebSocket client.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RealtimeStatus {
    Disconnected,
    Connecting,
    Connected,
    /// Server does not support OAuth GraphQL WebSockets (pre-!577) or rejected credentials.
    /// The client backs off quietly while the REST polling loop keeps buttons updated.
    FallbackPolling,
}

/// Typed live updates broadcast to deck adapters and [`crate::executor::ActionEngine`].
#[derive(Debug, Clone)]
pub enum RealtimeEvent {
    Connected,
    Disconnected {
        fallback_to_polling: bool,
    },
    DashboardStats(DashboardStats),
    BrbStarted {
        minutes: i32,
        text: Option<String>,
        started_at: DateTime<Utc>,
        ends_at: DateTime<Utc>,
    },
    BrbStopped,
    TtsUpdated(TtsOverlaySettings),
    DonationGoalUpdated(Option<DonationGoal>),
    NowPlayingTrack(Option<NowPlayingTrack>),
    SongPlaybackState(Option<SongPlaybackState>),
    SongQueueUpdated(Vec<SongQueueItem>),
    GiveawayParticipant {
        giveaway_id: String,
        user_id: String,
        user_login: String,
        user_display_name: String,
        is_winner: bool,
    },
}

/// Tunable reconnect backoff durations (overrideable in tests for fast execution).
#[derive(Debug, Clone, Copy)]
pub struct RealtimeBackoff {
    pub initial: Duration,
    pub max: Duration,
    pub fallback_initial: Duration,
    pub fallback_max: Duration,
}

impl Default for RealtimeBackoff {
    fn default() -> Self {
        Self {
            initial: Duration::from_secs(1),
            max: Duration::from_secs(30),
            fallback_initial: Duration::from_secs(60),
            fallback_max: Duration::from_secs(300),
        }
    }
}

/// Cloneable control handle to a background GraphQL WebSocket subscription runner.
#[derive(Clone)]
pub struct RealtimeHandle {
    topics_tx: watch::Sender<BTreeSet<RealtimeTopic>>,
    reconnect_tx: watch::Sender<u64>,
    shutdown_tx: watch::Sender<bool>,
    status_rx: watch::Receiver<RealtimeStatus>,
    live_topics: Arc<RwLock<BTreeSet<RealtimeTopic>>>,
    events_tx: broadcast::Sender<RealtimeEvent>,
}

impl RealtimeHandle {
    /// Spawns the background realtime GraphQL WebSocket task with default production backoffs.
    pub fn spawn(config: ConfigStore, oauth: OAuthManager) -> Self {
        Self::spawn_with_backoff(config, oauth, RealtimeBackoff::default())
    }

    /// Spawns the background realtime task with custom backoff timings.
    pub fn spawn_with_backoff(
        config: ConfigStore,
        oauth: OAuthManager,
        backoff: RealtimeBackoff,
    ) -> Self {
        let (topics_tx, topics_rx) = watch::channel(BTreeSet::new());
        let (reconnect_tx, reconnect_rx) = watch::channel(0u64);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (status_tx, status_rx) = watch::channel(RealtimeStatus::Disconnected);
        let (events_tx, _) = broadcast::channel(128);
        let live_topics = Arc::new(RwLock::new(BTreeSet::new()));

        let runner = RealtimeRunner {
            config,
            oauth,
            backoff,
            topics_rx,
            reconnect_rx,
            shutdown_rx,
            status_tx,
            live_topics: Arc::clone(&live_topics),
            events_tx: events_tx.clone(),
        };
        tokio::spawn(runner.run());

        Self {
            topics_tx,
            reconnect_tx,
            shutdown_tx,
            status_rx,
            live_topics,
            events_tx,
        }
    }

    /// Updates the desired set of active subscription topics.
    /// When connected, new operations are subscribed and removed ones are completed in place.
    pub fn set_topics(&self, topics: BTreeSet<RealtimeTopic>) {
        self.topics_tx.send_if_modified(|current| {
            if *current == topics {
                false
            } else {
                *current = topics;
                true
            }
        });
    }

    /// Forces an immediate reconnect (for example after OAuth login, logout, or channel switch).
    pub fn reconnect(&self) {
        self.reconnect_tx
            .send_modify(|seq| *seq = seq.wrapping_add(1));
    }

    /// Stops the background runner cleanly.
    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }

    /// Returns a receiver for typed [`RealtimeEvent`] updates.
    pub fn subscribe(&self) -> broadcast::Receiver<RealtimeEvent> {
        self.events_tx.subscribe()
    }

    /// Returns the current connection status.
    pub fn status(&self) -> RealtimeStatus {
        *self.status_rx.borrow()
    }

    /// Returns `true` if the WebSocket is connected and `topic` is actively subscribed
    /// (not rejected by server scope/permissions).
    pub async fn is_topic_live(&self, topic: &RealtimeTopic) -> bool {
        if self.status() != RealtimeStatus::Connected {
            return false;
        }
        self.live_topics.read().await.contains(topic)
    }
}

/// Concrete GraphQL subscription operation multiplexed over the single WS connection.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum OperationKey {
    DashboardStats,
    BrbStart,
    BrbStop,
    Tts,
    DonationGoal,
    NowPlaying,
    SongPlaybackState,
    SongQueueUpdated,
    GiveawayParticipants(String),
}

impl OperationKey {
    fn topic(&self) -> RealtimeTopic {
        match self {
            Self::DashboardStats => RealtimeTopic::DashboardStats,
            Self::BrbStart | Self::BrbStop => RealtimeTopic::Brb,
            Self::Tts => RealtimeTopic::Tts,
            Self::DonationGoal => RealtimeTopic::DonationGoal,
            Self::NowPlaying => RealtimeTopic::NowPlaying,
            Self::SongPlaybackState | Self::SongQueueUpdated => RealtimeTopic::SongRequests,
            Self::GiveawayParticipants(id) => RealtimeTopic::GiveawayParticipants {
                giveaway_id: id.clone(),
            },
        }
    }

    fn subscribe_payload(&self) -> Value {
        match self {
            Self::DashboardStats => json!({
                "query": "subscription { dashboardStats { categoryId categoryName viewers startedAt title chatMessages followers usedEmotes requestedSongs subs } }"
            }),
            Self::BrbStart => json!({
                "query": "subscription { overlaysBeRightBackStart { time text } }"
            }),
            Self::BrbStop => json!({
                "query": "subscription { overlaysBeRightBackStop }"
            }),
            Self::Tts => json!({
                "query": "subscription { overlaysTTS { enabled voice pitch rate volume readChatMessages readChatMessagesNicknames } }"
            }),
            Self::DonationGoal => json!({
                "query": "subscription { overlaysDonationGoal { activeGoal { id title currency targetAmount currentAmount progress status endsAt } } }"
            }),
            Self::NowPlaying => json!({
                "query": "subscription { nowPlayingCurrentTrack { artist title imageUrl url progressMs durationMs } }"
            }),
            Self::SongPlaybackState => json!({
                "query": "subscription { songRequestPlaybackState { videoId title position isPlaying volume updatedAt } }"
            }),
            Self::SongQueueUpdated => json!({
                "query": "subscription { songRequestQueueUpdated { id title songLink durationSeconds orderedByName orderedByDisplayName queuePosition } }"
            }),
            Self::GiveawayParticipants(giveaway_id) => json!({
                "query": "subscription($giveawayId: String!) { giveawaysParticipants(giveawayId: $giveawayId) { userId userLogin userDisplayName isWinner giveawayId } }",
                "variables": { "giveawayId": giveaway_id }
            }),
        }
    }
}

fn operations_for_topics(topics: &BTreeSet<RealtimeTopic>) -> BTreeSet<OperationKey> {
    let mut ops = BTreeSet::new();
    for topic in topics {
        match topic {
            RealtimeTopic::DashboardStats => {
                ops.insert(OperationKey::DashboardStats);
            }
            RealtimeTopic::Brb => {
                ops.insert(OperationKey::BrbStart);
                ops.insert(OperationKey::BrbStop);
            }
            RealtimeTopic::Tts => {
                ops.insert(OperationKey::Tts);
            }
            RealtimeTopic::DonationGoal => {
                ops.insert(OperationKey::DonationGoal);
            }
            RealtimeTopic::NowPlaying => {
                ops.insert(OperationKey::NowPlaying);
            }
            RealtimeTopic::SongRequests => {
                ops.insert(OperationKey::SongPlaybackState);
                ops.insert(OperationKey::SongQueueUpdated);
            }
            RealtimeTopic::GiveawayParticipants { giveaway_id } => {
                ops.insert(OperationKey::GiveawayParticipants(giveaway_id.clone()));
            }
        }
    }
    ops
}

enum SessionOutcome {
    /// Cleanly asked to reconnect immediately (e.g. config or auth change).
    ReconnectNow,
    /// Transient transport or server disconnect; retry with normal exponential backoff.
    Retry { refresh_token: bool },
    /// Server rejected OAuth GraphQL WS (pre-!577 or unauthorized); enter polling fallback.
    FallbackPolling,
    /// Runner asked to shut down.
    Shutdown,
}

struct RealtimeRunner {
    config: ConfigStore,
    oauth: OAuthManager,
    backoff: RealtimeBackoff,
    topics_rx: watch::Receiver<BTreeSet<RealtimeTopic>>,
    reconnect_rx: watch::Receiver<u64>,
    shutdown_rx: watch::Receiver<bool>,
    status_tx: watch::Sender<RealtimeStatus>,
    live_topics: Arc<RwLock<BTreeSet<RealtimeTopic>>>,
    events_tx: broadcast::Sender<RealtimeEvent>,
}

impl RealtimeRunner {
    async fn run(mut self) {
        let mut retry_attempt: u32 = 0;
        let mut fallback_attempt: u32 = 0;
        let mut fallback_logged = false;

        loop {
            if *self.shutdown_rx.borrow() {
                break;
            }

            // Wait quietly when unauthenticated or when no visible buttons need realtime topics.
            let desired_topics = self.topics_rx.borrow().clone();
            if desired_topics.is_empty() || !self.oauth.status().await.authenticated {
                self.set_status(RealtimeStatus::Disconnected).await;
                retry_attempt = 0;
                fallback_attempt = 0;
                fallback_logged = false;
                tokio::select! {
                    _ = self.shutdown_rx.changed() => break,
                    _ = self.topics_rx.changed() => continue,
                    _ = self.reconnect_rx.changed() => continue,
                }
            }

            let outcome = self.run_single_session().await;
            self.clear_live_topics().await;

            match outcome {
                SessionOutcome::Shutdown => break,
                SessionOutcome::ReconnectNow => {
                    retry_attempt = 0;
                    fallback_attempt = 0;
                    fallback_logged = false;
                    continue;
                }
                SessionOutcome::Retry { refresh_token } => {
                    self.set_status(RealtimeStatus::Disconnected).await;
                    let _ = self.events_tx.send(RealtimeEvent::Disconnected {
                        fallback_to_polling: false,
                    });
                    if refresh_token && let Ok(current) = self.oauth.valid_access_token().await {
                        let _ = self.oauth.refresh_after_unauthorized(&current).await;
                    }
                    let delay =
                        compute_backoff(self.backoff.initial, self.backoff.max, retry_attempt);
                    retry_attempt = retry_attempt.saturating_add(1);
                    if self.sleep_or_wake(delay).await {
                        break;
                    }
                }
                SessionOutcome::FallbackPolling => {
                    self.set_status(RealtimeStatus::FallbackPolling).await;
                    let _ = self.events_tx.send(RealtimeEvent::Disconnected {
                        fallback_to_polling: true,
                    });
                    if !fallback_logged {
                        tracing::info!(
                            "GraphQL OAuth WebSocket unavailable on Twir server; falling back to REST polling"
                        );
                        fallback_logged = true;
                    }
                    let delay = compute_backoff(
                        self.backoff.fallback_initial,
                        self.backoff.fallback_max,
                        fallback_attempt,
                    );
                    fallback_attempt = fallback_attempt.saturating_add(1);
                    if self.sleep_or_wake(delay).await {
                        break;
                    }
                }
            }
        }

        self.clear_live_topics().await;
        self.set_status(RealtimeStatus::Disconnected).await;
    }

    async fn set_status(&self, status: RealtimeStatus) {
        let _ = self.status_tx.send(status);
    }

    async fn clear_live_topics(&self) {
        self.live_topics.write().await.clear();
    }

    /// Sleeps for `delay`, returning `true` if shutdown was requested, or waking early on reconnect.
    async fn sleep_or_wake(&mut self, delay: Duration) -> bool {
        tokio::select! {
            _ = self.shutdown_rx.changed() => *self.shutdown_rx.borrow(),
            _ = self.reconnect_rx.changed() => false,
            () = tokio::time::sleep(delay) => false,
        }
    }

    async fn run_single_session(&mut self) -> SessionOutcome {
        self.set_status(RealtimeStatus::Connecting).await;

        let endpoints = match self.config.endpoints().await {
            Ok(ep) => ep,
            Err(err) => {
                tracing::warn!(error = %err, "invalid Twir endpoint for GraphQL WS");
                return SessionOutcome::FallbackPolling;
            }
        };
        let ws_url = endpoints.graphql_ws_url();
        let active_channel = self
            .config
            .get()
            .await
            .active_channel_id
            .filter(|c| !c.trim().is_empty());

        let mut token = match self.oauth.valid_access_token().await {
            Ok(tok) => tok,
            Err(CoreError::NotAuthenticated) => return SessionOutcome::ReconnectNow,
            Err(err) => {
                tracing::debug!(error = %err, "cannot fetch OAuth access token for WS");
                return SessionOutcome::Retry {
                    refresh_token: false,
                };
            }
        };

        // Attempt upgrade; if HTTP 401 is returned, rotate the OAuth token once and retry.
        let ws_stream = {
            let mut connected = None;
            for attempt in 0..2 {
                let request = match build_ws_request(&ws_url, &token, active_channel.as_deref()) {
                    Ok(req) => req,
                    Err(err) => {
                        tracing::warn!(error = %err, "failed to construct GraphQL WS request");
                        return SessionOutcome::FallbackPolling;
                    }
                };
                match connect_async(request).await {
                    Ok((stream, _response)) => {
                        connected = Some(stream);
                        break;
                    }
                    Err(WsError::Http(resp)) => {
                        let status = resp.status().as_u16();
                        if status == 401 && attempt == 0 {
                            match self.oauth.refresh_after_unauthorized(&token).await {
                                Ok(fresh) => {
                                    token = fresh;
                                    continue;
                                }
                                Err(_) => return SessionOutcome::FallbackPolling,
                            }
                        }
                        if matches!(status, 400 | 401 | 403 | 404 | 405 | 426) {
                            return SessionOutcome::FallbackPolling;
                        }
                        tracing::debug!(status, "GraphQL WS upgrade rejected");
                        return SessionOutcome::Retry {
                            refresh_token: false,
                        };
                    }
                    Err(err) => {
                        tracing::debug!(error = %err, "GraphQL WS connection failed");
                        return SessionOutcome::Retry {
                            refresh_token: false,
                        };
                    }
                }
            }
            match connected {
                Some(stream) => stream,
                None => return SessionOutcome::FallbackPolling,
            }
        };

        let (mut sink, mut stream) = ws_stream.split();

        // Send graphql-transport-ws `connection_init` with OAuth bearer & optional X-Channel-ID.
        let mut init_payload = serde_json::Map::new();
        init_payload.insert(
            "authorization".into(),
            Value::String(format!("Bearer {token}")),
        );
        if let Some(ref ch) = active_channel {
            init_payload.insert("X-Channel-ID".into(), Value::String(ch.clone()));
        }
        let init_msg = json!({
            "type": "connection_init",
            "payload": Value::Object(init_payload),
        });
        if sink
            .send(WsMessage::Text(init_msg.to_string().into()))
            .await
            .is_err()
        {
            return SessionOutcome::Retry {
                refresh_token: false,
            };
        }

        // Wait for `connection_ack`.
        let ack_result = tokio::time::timeout(CONNECTION_ACK_TIMEOUT, async {
            while let Some(frame) = stream.next().await {
                match frame {
                    Ok(WsMessage::Text(text)) => {
                        let Ok(msg) = serde_json::from_str::<ServerMessage>(&text) else {
                            continue;
                        };
                        match msg.msg_type.as_str() {
                            "connection_ack" => return Ok(()),
                            "ping" => {
                                let pong = pong_frame(msg.payload);
                                let _ = sink.send(WsMessage::Text(pong.into())).await;
                            }
                            "error" | "connection_error" => {
                                return Err(InitFailure::Rejected);
                            }
                            _ => {}
                        }
                    }
                    Ok(WsMessage::Ping(data)) => {
                        let _ = sink.send(WsMessage::Pong(data)).await;
                    }
                    Ok(WsMessage::Close(frame)) => {
                        let code = frame.map(|f| u16::from(f.code));
                        return Err(InitFailure::Closed(code));
                    }
                    Err(_) => return Err(InitFailure::Transport),
                    _ => {}
                }
            }
            Err(InitFailure::Closed(None))
        })
        .await;

        match ack_result {
            Ok(Ok(())) => {}
            Ok(Err(InitFailure::Rejected)) => return SessionOutcome::FallbackPolling,
            Ok(Err(InitFailure::Closed(code))) => {
                // Close during connection_init typically indicates invalid/unsupported OAuth init.
                if matches!(code, Some(4401 | 4403 | 1008 | 4400)) || code.is_none() {
                    return SessionOutcome::FallbackPolling;
                }
                return SessionOutcome::Retry {
                    refresh_token: false,
                };
            }
            Ok(Err(InitFailure::Transport)) | Err(_) => {
                return SessionOutcome::Retry {
                    refresh_token: false,
                };
            }
        }

        self.set_status(RealtimeStatus::Connected).await;
        let _ = self.events_tx.send(RealtimeEvent::Connected);

        let mut next_op_id: u64 = 1;
        let mut active_ops: BTreeMap<OperationKey, String> = BTreeMap::new();
        let mut id_to_op: BTreeMap<String, OperationKey> = BTreeMap::new();
        let mut rejected_ops: BTreeSet<OperationKey> = BTreeSet::new();
        let mut received_any_data = false;

        // Subscribe to initial desired topics.
        let initial_topics = self.topics_rx.borrow().clone();
        if sync_subscriptions(
            &mut sink,
            &initial_topics,
            &mut active_ops,
            &mut id_to_op,
            &rejected_ops,
            &mut next_op_id,
        )
        .await
        .is_err()
        {
            return SessionOutcome::Retry {
                refresh_token: false,
            };
        }
        self.update_live_topics(&active_ops, &rejected_ops).await;

        loop {
            tokio::select! {
                _ = self.shutdown_rx.changed() => {
                    if *self.shutdown_rx.borrow() {
                        let _ = sink.send(WsMessage::Close(None)).await;
                        return SessionOutcome::Shutdown;
                    }
                }
                _ = self.reconnect_rx.changed() => {
                    let _ = sink.send(WsMessage::Close(None)).await;
                    return SessionOutcome::ReconnectNow;
                }
                changed = self.topics_rx.changed() => {
                    if changed.is_err() {
                        return SessionOutcome::Shutdown;
                    }
                    let desired = self.topics_rx.borrow().clone();
                    if desired.is_empty() {
                        let _ = sink.send(WsMessage::Close(None)).await;
                        return SessionOutcome::ReconnectNow;
                    }
                    if sync_subscriptions(
                        &mut sink,
                        &desired,
                        &mut active_ops,
                        &mut id_to_op,
                        &rejected_ops,
                        &mut next_op_id,
                    )
                    .await
                    .is_err()
                    {
                        return SessionOutcome::Retry { refresh_token: false };
                    }
                    self.update_live_topics(&active_ops, &rejected_ops).await;
                }
                frame = stream.next() => {
                    let Some(frame) = frame else {
                        return SessionOutcome::Retry { refresh_token: false };
                    };
                    match frame {
                        Ok(WsMessage::Text(text)) => {
                            let Ok(msg) = serde_json::from_str::<ServerMessage>(&text) else {
                                continue;
                            };
                            match msg.msg_type.as_str() {
                                "ping" => {
                                    let pong = pong_frame(msg.payload);
                                    if sink.send(WsMessage::Text(pong.into())).await.is_err() {
                                        return SessionOutcome::Retry { refresh_token: false };
                                    }
                                }
                                "pong" => {}
                                "next" => {
                                    let Some(id) = msg.id.as_deref() else { continue };
                                    let Some(op_key) = id_to_op.get(id).cloned() else { continue };
                                    if let Some(payload) = msg.payload {
                                        if has_auth_or_scope_error(&payload) {
                                            rejected_ops.insert(op_key.clone());
                                            active_ops.remove(&op_key);
                                            id_to_op.remove(id);
                                            self.update_live_topics(&active_ops, &rejected_ops).await;
                                            if !received_any_data && active_ops.is_empty() {
                                                let _ = sink.send(WsMessage::Close(None)).await;
                                                return SessionOutcome::FallbackPolling;
                                            }
                                            continue;
                                        }
                                        if let Some(data) = payload.get("data")
                                            && let Some(event) = parse_operation_data(&op_key, data)
                                        {
                                            received_any_data = true;
                                            let _ = self.events_tx.send(event);
                                        }
                                    }
                                }
                                "error" => {
                                    if let Some(id) = msg.id.as_deref()
                                        && let Some(op_key) = id_to_op.remove(id)
                                    {
                                        active_ops.remove(&op_key);
                                        rejected_ops.insert(op_key);
                                        self.update_live_topics(&active_ops, &rejected_ops).await;
                                        if !received_any_data && active_ops.is_empty() {
                                            let _ = sink.send(WsMessage::Close(None)).await;
                                            return SessionOutcome::FallbackPolling;
                                        }
                                    }
                                }
                                "complete" => {
                                    if let Some(id) = msg.id.as_deref()
                                        && let Some(op_key) = id_to_op.remove(id)
                                    {
                                        active_ops.remove(&op_key);
                                        self.update_live_topics(&active_ops, &rejected_ops).await;
                                    }
                                }
                                _ => {}
                            }
                        }
                        Ok(WsMessage::Ping(data)) => {
                            if sink.send(WsMessage::Pong(data)).await.is_err() {
                                return SessionOutcome::Retry { refresh_token: false };
                            }
                        }
                        Ok(WsMessage::Close(frame)) => {
                            let code = frame.map(|f| u16::from(f.code));
                            let needs_refresh = matches!(code, Some(4401 | 4403));
                            return SessionOutcome::Retry {
                                refresh_token: needs_refresh,
                            };
                        }
                        Err(_) => {
                            return SessionOutcome::Retry {
                                refresh_token: false,
                            };
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    async fn update_live_topics(
        &self,
        active_ops: &BTreeMap<OperationKey, String>,
        rejected_ops: &BTreeSet<OperationKey>,
    ) {
        let mut live = BTreeSet::new();
        for op in active_ops.keys() {
            let topic = op.topic();
            let topic_rejected = rejected_ops.iter().any(|r| r.topic() == topic);
            if !topic_rejected {
                live.insert(topic);
            }
        }
        *self.live_topics.write().await = live;
    }
}

enum InitFailure {
    Rejected,
    Closed(Option<u16>),
    Transport,
}

#[derive(Debug, Deserialize)]
struct ServerMessage {
    #[serde(rename = "type")]
    msg_type: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    payload: Option<Value>,
}

fn build_ws_request(
    ws_url: &str,
    access_token: &str,
    channel_id: Option<&str>,
) -> std::result::Result<http::Request<()>, String> {
    let mut request = ws_url
        .into_client_request()
        .map_err(|e| format!("invalid websocket URI: {e}"))?;
    let headers = request.headers_mut();
    headers.insert(
        "Sec-WebSocket-Protocol",
        HeaderValue::from_static(GRAPHQL_TRANSPORT_WS_SUBPROTOCOL),
    );
    let bearer = HeaderValue::from_str(&format!("Bearer {access_token}"))
        .map_err(|e| format!("invalid authorization header: {e}"))?;
    headers.insert(http::header::AUTHORIZATION, bearer);
    if let Some(ch) = channel_id
        && let Ok(val) = HeaderValue::from_str(ch)
    {
        headers.insert("X-Channel-ID", val);
    }
    Ok(request)
}

fn pong_frame(payload: Option<Value>) -> String {
    match payload {
        Some(p) if !p.is_null() => json!({ "type": "pong", "payload": p }).to_string(),
        _ => r#"{"type":"pong"}"#.to_owned(),
    }
}

async fn sync_subscriptions<S>(
    sink: &mut S,
    desired_topics: &BTreeSet<RealtimeTopic>,
    active_ops: &mut BTreeMap<OperationKey, String>,
    id_to_op: &mut BTreeMap<String, OperationKey>,
    rejected_ops: &BTreeSet<OperationKey>,
    next_op_id: &mut u64,
) -> std::result::Result<(), ()>
where
    S: SinkExt<WsMessage> + Unpin,
{
    let desired_ops = operations_for_topics(desired_topics);

    // Complete operations no longer needed.
    let to_remove: Vec<OperationKey> = active_ops
        .keys()
        .filter(|op| !desired_ops.contains(*op))
        .cloned()
        .collect();
    for op in to_remove {
        if let Some(id) = active_ops.remove(&op) {
            id_to_op.remove(&id);
            let msg = json!({ "type": "complete", "id": id }).to_string();
            sink.send(WsMessage::Text(msg.into()))
                .await
                .map_err(|_| ())?;
        }
    }

    // Subscribe to newly needed operations (skipping ones the server already rejected).
    for op in desired_ops {
        if active_ops.contains_key(&op) || rejected_ops.contains(&op) {
            continue;
        }
        let id = format!("sub-{}", *next_op_id);
        *next_op_id = next_op_id.wrapping_add(1);
        let msg = json!({
            "type": "subscribe",
            "id": id,
            "payload": op.subscribe_payload(),
        })
        .to_string();
        sink.send(WsMessage::Text(msg.into()))
            .await
            .map_err(|_| ())?;
        active_ops.insert(op.clone(), id.clone());
        id_to_op.insert(id, op);
    }

    Ok(())
}

fn has_auth_or_scope_error(payload: &Value) -> bool {
    let errors = payload
        .get("errors")
        .and_then(Value::as_array)
        .or_else(|| payload.as_array());
    let Some(errors) = errors else {
        return false;
    };
    errors.iter().any(|err| {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let code = err
            .get("extensions")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("");
        matches!(code, "FORBIDDEN" | "UNAUTHENTICATED" | "UNAUTHORIZED")
            || msg.contains("not allowed")
            || msg.contains("unauthorized")
            || msg.contains("not authenticated")
            || msg.contains("insufficient oauth scope")
            || msg.contains("no permission")
    })
}

fn parse_operation_data(op: &OperationKey, data: &Value) -> Option<RealtimeEvent> {
    match op {
        OperationKey::DashboardStats => {
            let s = data.get("dashboardStats")?;
            if s.is_null() {
                return None;
            }
            let started_at = s
                .get("startedAt")
                .and_then(Value::as_str)
                .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
                .map(|dt| dt.with_timezone(&Utc));
            Some(RealtimeEvent::DashboardStats(DashboardStats {
                stream_category_id: s
                    .get("categoryId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                stream_category_name: s
                    .get("categoryName")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                stream_viewers: s.get("viewers").and_then(Value::as_i64),
                stream_started_at: started_at,
                stream_title: s
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                stream_chat_messages: s
                    .get("chatMessages")
                    .and_then(Value::as_i64)
                    .unwrap_or_default(),
                followers: s
                    .get("followers")
                    .and_then(Value::as_i64)
                    .unwrap_or_default(),
                used_emotes: s
                    .get("usedEmotes")
                    .and_then(Value::as_i64)
                    .unwrap_or_default(),
                requested_songs: s
                    .get("requestedSongs")
                    .and_then(Value::as_i64)
                    .unwrap_or_default(),
                subs: s.get("subs").and_then(Value::as_i64).unwrap_or_default(),
            }))
        }
        OperationKey::BrbStart => {
            let b = data.get("overlaysBeRightBackStart")?;
            if b.is_null() {
                return None;
            }
            let minutes = b.get("time").and_then(Value::as_i64).unwrap_or(5).max(1) as i32;
            let text = b.get("text").and_then(Value::as_str).map(str::to_owned);
            let started_at = Utc::now();
            let ends_at = started_at + chrono::Duration::minutes(i64::from(minutes));
            Some(RealtimeEvent::BrbStarted {
                minutes,
                text,
                started_at,
                ends_at,
            })
        }
        OperationKey::BrbStop => {
            if data.get("overlaysBeRightBackStop").is_some() {
                Some(RealtimeEvent::BrbStopped)
            } else {
                None
            }
        }
        OperationKey::Tts => {
            let t = data.get("overlaysTTS")?;
            if t.is_null() {
                return None;
            }
            Some(RealtimeEvent::TtsUpdated(TtsOverlaySettings {
                enabled: t.get("enabled").and_then(Value::as_bool).unwrap_or(false),
                voice: t
                    .get("voice")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                pitch: t.get("pitch").and_then(Value::as_i64).unwrap_or_default() as i32,
                rate: t.get("rate").and_then(Value::as_i64).unwrap_or_default() as i32,
                volume: t.get("volume").and_then(Value::as_i64).unwrap_or_default() as i32,
                read_chat_messages: t
                    .get("readChatMessages")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                read_chat_messages_nicknames: t
                    .get("readChatMessagesNicknames")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            }))
        }
        OperationKey::DonationGoal => {
            let wrapper = data.get("overlaysDonationGoal")?;
            if wrapper.is_null() {
                return None;
            }
            let active = wrapper.get("activeGoal");
            let goal = active.and_then(|g| {
                if g.is_null() {
                    return None;
                }
                let status = match g.get("status").and_then(Value::as_str) {
                    Some("CLOSED") => DonationGoalStatus::Closed,
                    _ => DonationGoalStatus::Active,
                };
                let ends_at = g
                    .get("endsAt")
                    .and_then(Value::as_str)
                    .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
                    .map(|dt| dt.with_timezone(&Utc));
                Some(DonationGoal {
                    id: g.get("id")?.as_str()?.to_owned(),
                    title: g
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    currency: g
                        .get("currency")
                        .and_then(Value::as_str)
                        .unwrap_or("USD")
                        .to_owned(),
                    target_amount: g
                        .get("targetAmount")
                        .and_then(Value::as_str)
                        .unwrap_or("0")
                        .to_owned(),
                    current_amount: g
                        .get("currentAmount")
                        .and_then(Value::as_str)
                        .unwrap_or("0")
                        .to_owned(),
                    target_amount_minor: 0,
                    current_amount_minor: 0,
                    progress: g.get("progress").and_then(Value::as_f64).unwrap_or(0.0),
                    status,
                    ends_at,
                })
            });
            Some(RealtimeEvent::DonationGoalUpdated(goal))
        }
        OperationKey::NowPlaying => {
            let raw = data.get("nowPlayingCurrentTrack")?;
            if raw.is_null() {
                return Some(RealtimeEvent::NowPlayingTrack(None));
            }
            Some(RealtimeEvent::NowPlayingTrack(Some(NowPlayingTrack {
                artist: raw
                    .get("artist")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                title: raw
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                image_url: raw
                    .get("imageUrl")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                url: raw.get("url").and_then(Value::as_str).map(str::to_owned),
                progress_ms: raw.get("progressMs").and_then(Value::as_i64),
                duration_ms: raw.get("durationMs").and_then(Value::as_i64),
            })))
        }
        OperationKey::SongPlaybackState => {
            let raw = data.get("songRequestPlaybackState")?;
            if raw.is_null() {
                return Some(RealtimeEvent::SongPlaybackState(None));
            }
            let updated_at = raw
                .get("updatedAt")
                .and_then(Value::as_str)
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.timestamp())
                .unwrap_or_else(|| Utc::now().timestamp());
            Some(RealtimeEvent::SongPlaybackState(Some(SongPlaybackState {
                video_id: raw
                    .get("videoId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                title: raw
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                position: raw.get("position").and_then(Value::as_f64).unwrap_or(0.0),
                is_playing: raw
                    .get("isPlaying")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                volume: raw.get("volume").and_then(Value::as_i64).unwrap_or(50),
                updated_at,
            })))
        }
        OperationKey::SongQueueUpdated => {
            let items = data.get("songRequestQueueUpdated")?.as_array()?;
            let parsed = items
                .iter()
                .filter_map(|item| {
                    Some(SongQueueItem {
                        id: item.get("id")?.as_str()?.to_owned(),
                        title: item
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        song_link: item
                            .get("songLink")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        duration_seconds: item
                            .get("durationSeconds")
                            .and_then(Value::as_i64)
                            .unwrap_or_default(),
                        ordered_by_name: item
                            .get("orderedByName")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        ordered_by_display_name: item
                            .get("orderedByDisplayName")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        queue_position: item
                            .get("queuePosition")
                            .and_then(Value::as_i64)
                            .unwrap_or_default(),
                    })
                })
                .collect();
            Some(RealtimeEvent::SongQueueUpdated(parsed))
        }
        OperationKey::GiveawayParticipants(expected_id) => {
            let p = data.get("giveawaysParticipants")?;
            if p.is_null() {
                return None;
            }
            Some(RealtimeEvent::GiveawayParticipant {
                giveaway_id: p
                    .get("giveawayId")
                    .and_then(Value::as_str)
                    .unwrap_or(expected_id)
                    .to_owned(),
                user_id: p
                    .get("userId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                user_login: p
                    .get("userLogin")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                user_display_name: p
                    .get("userDisplayName")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                is_winner: p.get("isWinner").and_then(Value::as_bool).unwrap_or(false),
            })
        }
    }
}

/// Exponential backoff with ±20% jitter capped at `max`.
fn compute_backoff(base: Duration, max: Duration, attempt: u32) -> Duration {
    let shift = attempt.min(10);
    let factor = 1u32.checked_shl(shift).unwrap_or(u32::MAX);
    let raw = base.saturating_mul(factor).min(max);
    let raw_ms = raw.as_millis() as f64;
    let jitter: f64 = rand::rng().random_range(0.8..=1.2);
    Duration::from_millis((raw_ms * jitter).max(1.0) as u64)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::Router;
    use axum::extract::State;
    use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
    use axum::http::{HeaderMap, StatusCode};
    use axum::response::IntoResponse;
    use axum::routing::get;
    use tokio::net::TcpListener;
    use tokio::sync::Mutex;

    use super::*;
    use crate::oauth::{MemoryTokenStorage, TokenSet};

    fn fast_backoff() -> RealtimeBackoff {
        RealtimeBackoff {
            initial: Duration::from_millis(25),
            max: Duration::from_millis(80),
            fallback_initial: Duration::from_millis(250),
            fallback_max: Duration::from_millis(500),
        }
    }

    async fn setup_oauth(origin: &str, channel_id: Option<&str>) -> (ConfigStore, OAuthManager) {
        let tmp = tempfile::tempdir().unwrap();
        let config = ConfigStore::load_or_default(tmp.keep().join("config.json")).unwrap();
        config
            .update(|c| {
                c.api_base_url = origin.to_owned();
                c.active_channel_id = channel_id.map(str::to_owned);
            })
            .await
            .unwrap();
        let storage = Arc::new(MemoryTokenStorage::with_initial(TokenSet {
            access_token: "live-access-token".into(),
            refresh_token: "live-refresh-token".into(),
            expires_at: Utc::now() + chrono::Duration::hours(1),
            scope: "dashboard:read overlays:read song_requests:read giveaways:read".into(),
            client_id: "cid".into(),
            api_origin: origin.to_owned(),
        }));
        let oauth = OAuthManager::new(reqwest::Client::new(), config.clone(), storage)
            .await
            .unwrap();
        (config, oauth)
    }

    #[derive(Clone, Default)]
    struct MockWsState {
        connections: Arc<AtomicUsize>,
        pongs_received: Arc<AtomicUsize>,
        captured_init: Arc<Mutex<Option<Value>>>,
        captured_upgrade_auth: Arc<Mutex<Option<String>>>,
        captured_upgrade_channel: Arc<Mutex<Option<String>>>,
        drop_first_after_event: bool,
    }

    async fn mock_graphql_ws(
        State(state): State<MockWsState>,
        headers: HeaderMap,
        ws: WebSocketUpgrade,
    ) -> impl IntoResponse {
        *state.captured_upgrade_auth.lock().await = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        *state.captured_upgrade_channel.lock().await = headers
            .get("x-channel-id")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        ws.protocols([GRAPHQL_TRANSPORT_WS_SUBPROTOCOL])
            .on_upgrade(move |socket| handle_mock_ws(state, socket))
    }

    async fn handle_mock_ws(state: MockWsState, mut socket: WebSocket) {
        let conn_num = state.connections.fetch_add(1, Ordering::SeqCst) + 1;
        while let Some(Ok(frame)) = socket.recv().await {
            let Message::Text(text) = frame else { continue };
            let Ok(msg) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            match msg.get("type").and_then(Value::as_str) {
                Some("connection_init") => {
                    *state.captured_init.lock().await = msg.get("payload").cloned();
                    let _ = socket
                        .send(Message::Text(r#"{"type":"connection_ack"}"#.into()))
                        .await;
                    // Send a server ping right away to verify client replies with pong.
                    let _ = socket
                        .send(Message::Text(r#"{"type":"ping","payload":{"n":1}}"#.into()))
                        .await;
                }
                Some("pong") => {
                    state.pongs_received.fetch_add(1, Ordering::SeqCst);
                }
                Some("subscribe") => {
                    let id = msg["id"].as_str().unwrap_or("1").to_owned();
                    let query = msg["payload"]["query"].as_str().unwrap_or("");
                    if query.contains("overlaysBeRightBackStart") {
                        let event = json!({
                            "type": "next",
                            "id": id,
                            "payload": {
                                "data": {
                                    "overlaysBeRightBackStart": {
                                        "time": 7,
                                        "text": "Coffee break"
                                    }
                                }
                            }
                        });
                        let _ = socket.send(Message::Text(event.to_string().into())).await;
                        if state.drop_first_after_event && conn_num == 1 {
                            let _ = socket.send(Message::Close(None)).await;
                            return;
                        }
                    } else if query.contains("dashboardStats") {
                        let event = json!({
                            "type": "next",
                            "id": id,
                            "payload": {
                                "data": {
                                    "dashboardStats": {
                                        "categoryId": "509658",
                                        "categoryName": "Just Chatting",
                                        "viewers": 250,
                                        "startedAt": "2026-01-01T10:00:00Z",
                                        "title": "Live Stream",
                                        "chatMessages": 120,
                                        "followers": 999,
                                        "usedEmotes": 45,
                                        "requestedSongs": 2,
                                        "subs": 12
                                    }
                                }
                            }
                        });
                        let _ = socket.send(Message::Text(event.to_string().into())).await;
                    }
                }
                _ => {}
            }
        }
    }

    #[tokio::test]
    async fn authenticates_receives_events_answers_ping_and_reconnects_after_drop() {
        let state = MockWsState {
            drop_first_after_event: true,
            ..Default::default()
        };
        let app = Router::new()
            .route("/api/query", get(mock_graphql_ws))
            .with_state(state.clone());

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let origin = format!("http://{addr}");
        let (config, oauth) = setup_oauth(&origin, Some("chan-uuid-42")).await;
        let handle = RealtimeHandle::spawn_with_backoff(config, oauth, fast_backoff());
        let mut rx = handle.subscribe();

        let mut topics = BTreeSet::new();
        topics.insert(RealtimeTopic::Brb);
        topics.insert(RealtimeTopic::DashboardStats);
        handle.set_topics(topics);

        let mut saw_brb = false;
        let mut saw_stats = false;
        let mut connects = 0usize;

        tokio::time::timeout(Duration::from_secs(3), async {
            while let Ok(ev) = rx.recv().await {
                match ev {
                    RealtimeEvent::Connected => connects += 1,
                    RealtimeEvent::BrbStarted { minutes, text, .. } => {
                        assert_eq!(minutes, 7);
                        assert_eq!(text.as_deref(), Some("Coffee break"));
                        saw_brb = true;
                    }
                    RealtimeEvent::DashboardStats(stats) => {
                        assert_eq!(stats.stream_viewers, Some(250));
                        assert_eq!(stats.stream_category_name, "Just Chatting");
                        saw_stats = true;
                    }
                    _ => {}
                }
                if saw_brb && saw_stats && connects >= 2 {
                    break;
                }
            }
        })
        .await
        .expect("timed out waiting for realtime events and reconnect");

        assert!(saw_brb);
        assert!(saw_stats);
        assert!(
            connects >= 2,
            "expected automatic reconnect after server drop"
        );
        // Allow the client's `pong` frame from the latest connection to reach the mock server.
        tokio::time::timeout(Duration::from_secs(1), async {
            while state.pongs_received.load(Ordering::SeqCst) == 0 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("expected at least one pong frame in response to server ping");
        assert_eq!(
            state.captured_upgrade_auth.lock().await.as_deref(),
            Some("Bearer live-access-token")
        );
        assert_eq!(
            state.captured_upgrade_channel.lock().await.as_deref(),
            Some("chan-uuid-42")
        );
        let init = state.captured_init.lock().await.clone().unwrap();
        assert_eq!(init["authorization"], "Bearer live-access-token");
        assert_eq!(init["X-Channel-ID"], "chan-uuid-42");

        handle.shutdown();
    }

    #[tokio::test]
    async fn falls_back_when_connection_init_is_closed_on_pre_577_server() {
        async fn close_on_init(ws: WebSocketUpgrade) -> impl IntoResponse {
            ws.protocols([GRAPHQL_TRANSPORT_WS_SUBPROTOCOL]).on_upgrade(
                |mut socket: WebSocket| async move {
                    if let Some(Ok(Message::Text(_))) = socket.recv().await {
                        let _ = socket.send(Message::Close(None)).await;
                    }
                },
            )
        }

        let app = Router::new().route("/api/query", get(close_on_init));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let origin = format!("http://{addr}");
        let (config, oauth) = setup_oauth(&origin, None).await;
        let handle = RealtimeHandle::spawn_with_backoff(config, oauth, fast_backoff());
        let mut rx = handle.subscribe();

        let mut topics = BTreeSet::new();
        topics.insert(RealtimeTopic::Brb);
        handle.set_topics(topics);

        let fell_back = tokio::time::timeout(Duration::from_secs(2), async {
            while let Ok(ev) = rx.recv().await {
                if let RealtimeEvent::Disconnected {
                    fallback_to_polling: true,
                } = ev
                {
                    return true;
                }
            }
            false
        })
        .await
        .expect("timed out waiting for fallback after connection_init close");

        assert!(fell_back);
        assert_eq!(handle.status(), RealtimeStatus::FallbackPolling);
        handle.shutdown();
    }

    #[tokio::test]
    async fn falls_back_when_all_subscriptions_return_forbidden() {
        async fn forbid_subs(ws: WebSocketUpgrade) -> impl IntoResponse {
            ws.protocols([GRAPHQL_TRANSPORT_WS_SUBPROTOCOL]).on_upgrade(
                |mut socket: WebSocket| async move {
                    while let Some(Ok(Message::Text(text))) = socket.recv().await {
                        let Ok(msg) = serde_json::from_str::<Value>(&text) else {
                            continue;
                        };
                        match msg.get("type").and_then(Value::as_str) {
                            Some("connection_init") => {
                                let _ = socket
                                    .send(Message::Text(r#"{"type":"connection_ack"}"#.into()))
                                    .await;
                            }
                            Some("subscribe") => {
                                let id = msg["id"].as_str().unwrap_or("1");
                                let err = json!({
                                    "type": "next",
                                    "id": id,
                                    "payload": {
                                        "errors": [{
                                            "message": "operation is not allowed for OAuth tokens",
                                            "extensions": { "code": "FORBIDDEN" }
                                        }]
                                    }
                                });
                                let _ = socket.send(Message::Text(err.to_string().into())).await;
                            }
                            _ => {}
                        }
                    }
                },
            )
        }

        let app = Router::new().route("/api/query", get(forbid_subs));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let origin = format!("http://{addr}");
        let (config, oauth) = setup_oauth(&origin, None).await;
        let handle = RealtimeHandle::spawn_with_backoff(config, oauth, fast_backoff());
        let mut rx = handle.subscribe();

        let mut topics = BTreeSet::new();
        topics.insert(RealtimeTopic::Tts);
        handle.set_topics(topics);

        let fell_back = tokio::time::timeout(Duration::from_secs(2), async {
            while let Ok(ev) = rx.recv().await {
                if let RealtimeEvent::Disconnected {
                    fallback_to_polling: true,
                } = ev
                {
                    return true;
                }
            }
            false
        })
        .await
        .expect("timed out waiting for fallback after forbidden subscribe");

        assert!(fell_back);
        assert_eq!(handle.status(), RealtimeStatus::FallbackPolling);
        handle.shutdown();
    }

    #[tokio::test]
    async fn falls_back_gracefully_to_polling_when_server_rejects_oauth_ws() {
        let app = Router::new().route("/api/query", get(|| async { StatusCode::FORBIDDEN }));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let origin = format!("http://{addr}");
        let (config, oauth) = setup_oauth(&origin, None).await;
        let handle = RealtimeHandle::spawn_with_backoff(config, oauth, fast_backoff());
        let mut rx = handle.subscribe();

        let mut topics = BTreeSet::new();
        topics.insert(RealtimeTopic::DashboardStats);
        handle.set_topics(topics);

        let fallback = tokio::time::timeout(Duration::from_secs(2), async {
            while let Ok(ev) = rx.recv().await {
                if let RealtimeEvent::Disconnected {
                    fallback_to_polling: true,
                } = ev
                {
                    return true;
                }
            }
            false
        })
        .await
        .expect("timed out waiting for polling fallback event");

        assert!(fallback);
        assert_eq!(handle.status(), RealtimeStatus::FallbackPolling);
        assert!(!handle.is_topic_live(&RealtimeTopic::DashboardStats).await);

        handle.shutdown();
    }
}
