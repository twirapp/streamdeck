//! Cross-deck action execution and live state synchronization engine.
//!
//! Translates `SlotConfig` + `SlotEvent` into Twir API operations and computes
//! fresh `SlotRuntimeState` snapshots for rendering on any deck adapter.

use std::collections::BTreeMap;
use std::sync::Arc;

use tokio::sync::RwLock;

use crate::api::{TwirClient, extract_json_path};
use crate::slot::{
    ActionConfig, ButtonStateKind, DashboardMetric, SlotConfig, SlotEvent, SlotId,
    SlotRuntimeState, SongRequestMode, ToggleTargetKind, VariableMode,
};
use crate::{CoreError, Result};

/// Cached runtime snapshots shared across deck adapters and the Web Configurator.
#[derive(Clone)]
pub struct ActionEngine {
    client: TwirClient,
    /// Ephemeral local state (e.g. BRB running toggle until MR 2/4 adds live BRB endpoint,
    /// last evaluated script result, last custom API value).
    runtime: Arc<RwLock<BTreeMap<SlotId, SlotRuntimeState>>>,
}

impl ActionEngine {
    pub fn new(client: TwirClient) -> Self {
        Self {
            client,
            runtime: Arc::new(RwLock::new(BTreeMap::new())),
        }
    }

    pub fn client(&self) -> &TwirClient {
        &self.client
    }

    pub async fn get_runtime(&self, slot_id: &str) -> SlotRuntimeState {
        self.runtime
            .read()
            .await
            .get(slot_id)
            .cloned()
            .unwrap_or_default()
    }

    pub async fn set_runtime(&self, slot_id: &str, state: SlotRuntimeState) {
        self.runtime.write().await.insert(slot_id.to_owned(), state);
    }

    /// Executes a `SlotEvent` for `slot_id` and returns the updated `SlotRuntimeState`.
    pub async fn handle_event(
        &self,
        slot_id: &str,
        config: &SlotConfig,
        event: SlotEvent,
    ) -> Result<SlotRuntimeState> {
        let mut next = self.get_runtime(slot_id).await;

        let res = match &config.action {
            ActionConfig::Brb {
                minutes,
                text,
                long_press_stops,
            } => {
                let stop = match event {
                    SlotEvent::LongPress if *long_press_stops => true,
                    SlotEvent::ShortPress | SlotEvent::KeyUp => next.is_on == Some(true),
                    _ => return Ok(next),
                };
                if stop {
                    self.client.brb_stop().await?;
                    next.state = ButtonStateKind::Idle;
                    next.is_on = Some(false);
                    next.vars.insert("brb.status".into(), "OFF".into());
                    next.vars.insert("brb.minutes".into(), minutes.to_string());
                } else {
                    let opt_text = if text.trim().is_empty() {
                        None
                    } else {
                        Some(text.clone())
                    };
                    self.client.brb_start(*minutes, opt_text).await?;
                    next.state = ButtonStateKind::Active;
                    next.is_on = Some(true);
                    next.vars.insert("brb.status".into(), format!("{minutes}m"));
                    next.vars.insert("brb.minutes".into(), minutes.to_string());
                }
                Ok(())
            }

            ActionConfig::SongRequests {
                mode,
                volume_step,
                long_press_mode,
            } => {
                let effective_mode = match event {
                    SlotEvent::LongPress => long_press_mode.unwrap_or(*mode),
                    SlotEvent::DialRotate { ticks, .. } => {
                        let cur = self
                            .client
                            .song_current()
                            .await?
                            .map(|s| s.volume)
                            .unwrap_or(50);
                        let delta = i64::from(ticks) * (*volume_step).max(1);
                        let target = (cur + delta).clamp(0, 100);
                        self.client.song_set_volume(target).await?;
                        next.state = ButtonStateKind::Active;
                        next.progress = Some(target as f32 / 100.0);
                        next.primary_value = Some(format!("{target}%"));
                        next.vars.insert("song.volume".into(), target.to_string());
                        self.set_runtime(slot_id, next.clone()).await;
                        return Ok(next);
                    }
                    SlotEvent::DialPress => SongRequestMode::PlayPause,
                    SlotEvent::ShortPress | SlotEvent::KeyUp => *mode,
                    SlotEvent::KeyDown => return Ok(next),
                };

                match effective_mode {
                    SongRequestMode::PlayPause => {
                        let playing = self.client.song_toggle_play_pause().await?;
                        next.state = if playing {
                            ButtonStateKind::Active
                        } else {
                            ButtonStateKind::Idle
                        };
                        next.is_on = Some(playing);
                        next.vars.insert(
                            "song.status".into(),
                            if playing { "PLAYING" } else { "PAUSED" }.into(),
                        );
                    }
                    SongRequestMode::Skip => {
                        self.client.song_skip().await?;
                        next.state = ButtonStateKind::Active;
                    }
                    SongRequestMode::PlayNext => {
                        self.client.song_play_next().await?;
                        next.state = ButtonStateKind::Active;
                    }
                    SongRequestMode::VolumeUp => {
                        let cur = self
                            .client
                            .song_current()
                            .await?
                            .map(|s| s.volume)
                            .unwrap_or(50);
                        let target = (cur + (*volume_step).max(1)).clamp(0, 100);
                        self.client.song_set_volume(target).await?;
                        next.progress = Some(target as f32 / 100.0);
                        next.primary_value = Some(format!("{target}%"));
                        next.vars.insert("song.volume".into(), target.to_string());
                        next.state = ButtonStateKind::Active;
                    }
                    SongRequestMode::VolumeDown => {
                        let cur = self
                            .client
                            .song_current()
                            .await?
                            .map(|s| s.volume)
                            .unwrap_or(50);
                        let target = (cur - (*volume_step).max(1)).clamp(0, 100);
                        self.client.song_set_volume(target).await?;
                        next.progress = Some(target as f32 / 100.0);
                        next.primary_value = Some(format!("{target}%"));
                        next.vars.insert("song.volume".into(), target.to_string());
                        next.state = ButtonStateKind::Idle;
                    }
                    SongRequestMode::ClearQueue => {
                        self.client.song_clear_queue().await?;
                        next.vars.insert("song.queue".into(), "0".into());
                        next.state = ButtonStateKind::Idle;
                    }
                    SongRequestMode::CurrentTrack => {
                        // Pressing current-track widget refreshes + toggles play/pause.
                        let playing = self.client.song_toggle_play_pause().await?;
                        next.is_on = Some(playing);
                        next.state = if playing {
                            ButtonStateKind::Active
                        } else {
                            ButtonStateKind::Idle
                        };
                    }
                }
                Ok(())
            }

            ActionConfig::DudesSafeMode => {
                if !matches!(
                    event,
                    SlotEvent::ShortPress | SlotEvent::LongPress | SlotEvent::KeyUp
                ) {
                    return Ok(next);
                }
                let policy = self.client.dudes_policy().await?;
                let updated = self.client.dudes_set_safe_mode(!policy.safe_mode).await?;
                next.is_on = Some(updated.safe_mode);
                next.state = if updated.safe_mode {
                    ButtonStateKind::Active
                } else {
                    ButtonStateKind::Idle
                };
                next.vars.insert(
                    "dudes.safe_mode".into(),
                    if updated.safe_mode { "SAFE ON" } else { "OFF" }.into(),
                );
                Ok(())
            }

            ActionConfig::ToggleResource {
                target_kind,
                target_id,
                target_name,
            } => {
                if !matches!(
                    event,
                    SlotEvent::ShortPress | SlotEvent::LongPress | SlotEvent::KeyUp
                ) {
                    return Ok(next);
                }
                if target_id.trim().is_empty() {
                    return Err(CoreError::Config(
                        "select an Event, Command, or Timer in Configurator".into(),
                    ));
                }
                let enabled = match target_kind {
                    ToggleTargetKind::Event => self.client.toggle_event(target_id).await?.enabled,
                    ToggleTargetKind::Command => self.client.toggle_command(target_id).await?,
                    ToggleTargetKind::Timer => self.client.toggle_timer(target_id).await?.enabled,
                };
                next.is_on = Some(enabled);
                next.state = if enabled {
                    ButtonStateKind::Active
                } else {
                    ButtonStateKind::Idle
                };
                next.vars.insert("target.name".into(), target_name.clone());
                next.vars.insert(
                    "target.state".into(),
                    if enabled { "ON" } else { "OFF" }.into(),
                );
                Ok(())
            }

            ActionConfig::Variable {
                mode,
                variable_id,
                variable_name,
                step,
                set_value,
                script,
                long_press_reset,
            } => {
                let is_dial = matches!(event, SlotEvent::DialRotate { .. });
                if !is_dial
                    && !matches!(
                        event,
                        SlotEvent::ShortPress
                            | SlotEvent::LongPress
                            | SlotEvent::KeyUp
                            | SlotEvent::DialPress
                    )
                {
                    return Ok(next);
                }

                match mode {
                    VariableMode::EvaluateScript => {
                        let source = if !script.trim().is_empty() {
                            script.clone()
                        } else if !variable_id.trim().is_empty() {
                            let vars = self.client.list_variables().await?;
                            vars.into_iter()
                                .find(|v| v.id == *variable_id)
                                .map(|v| v.eval_value)
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        if source.trim().is_empty() {
                            return Err(CoreError::Config("no script configured".into()));
                        }
                        let evaluated = self
                            .client
                            .evaluate_variable_script(&source, None, None)
                            .await?;
                        next.state = ButtonStateKind::Active;
                        next.primary_value = Some(evaluated.result.clone());
                        next.vars.insert("var.value".into(), evaluated.result);
                        next.vars.insert("var.name".into(), variable_name.clone());
                        Ok(())
                    }
                    VariableMode::SetValue => {
                        if variable_id.trim().is_empty() {
                            return Err(CoreError::Config("variable_id is required".into()));
                        }
                        let updated = self
                            .client
                            .update_variable_response(variable_id, set_value)
                            .await?;
                        next.state = ButtonStateKind::Active;
                        next.primary_value = Some(updated.response.clone());
                        next.vars.insert("var.value".into(), updated.response);
                        next.vars.insert("var.name".into(), updated.name);
                        Ok(())
                    }
                    VariableMode::Increment | VariableMode::Decrement => {
                        if variable_id.trim().is_empty() {
                            return Err(CoreError::Config("variable_id is required".into()));
                        }
                        let vars = self.client.list_variables().await?;
                        let current_var = vars
                            .into_iter()
                            .find(|v| v.id == *variable_id)
                            .ok_or_else(|| CoreError::Api {
                                status: 404,
                                message: format!("variable '{variable_id}' not found"),
                            })?;

                        let current_num = current_var.response.trim().parse::<i64>().unwrap_or(0);
                        let next_num = match event {
                            SlotEvent::LongPress if *long_press_reset => 0,
                            SlotEvent::DialRotate { ticks, .. } => {
                                current_num + i64::from(ticks) * (*step).max(1)
                            }
                            _ => {
                                let delta = (*step).max(1);
                                if *mode == VariableMode::Increment {
                                    current_num + delta
                                } else {
                                    current_num - delta
                                }
                            }
                        };

                        let next_str = next_num.to_string();
                        let updated = self
                            .client
                            .update_variable_response(variable_id, &next_str)
                            .await?;
                        next.state = ButtonStateKind::Active;
                        next.primary_value = Some(updated.response.clone());
                        next.vars.insert("var.value".into(), updated.response);
                        next.vars.insert("var.name".into(), updated.name);
                        Ok(())
                    }
                }
            }

            ActionConfig::CustomApi {
                method,
                path,
                body_json,
                value_json_path,
            } => {
                if !matches!(
                    event,
                    SlotEvent::ShortPress | SlotEvent::LongPress | SlotEvent::KeyUp
                ) {
                    return Ok(next);
                }
                let parsed_body = if body_json.trim().is_empty() {
                    None
                } else {
                    Some(serde_json::from_str(body_json)?)
                };
                let resp = self
                    .client
                    .request_custom(method, path, parsed_body.as_ref())
                    .await?;
                let extracted = extract_json_path(&resp, value_json_path)
                    .unwrap_or_else(|| "OK".to_owned());
                next.state = ButtonStateKind::Active;
                next.primary_value = Some(extracted.clone());
                next.vars.insert("custom.value".into(), extracted);
                Ok(())
            }

            ActionConfig::DashboardStats { metric } => {
                let stats = self.client.dashboard_stats().await?;
                apply_dashboard_stats(&mut next, *metric, &stats);
                Ok(())
            }

            ActionConfig::BotToggle { platform } => {
                if !matches!(
                    event,
                    SlotEvent::ShortPress | SlotEvent::LongPress | SlotEvent::KeyUp
                ) {
                    return Ok(next);
                }
                let statuses = self.client.bot_status().await?;
                let current_enabled = statuses
                    .iter()
                    .find(|s| s.platform.eq_ignore_ascii_case(platform))
                    .map(|s| s.enabled)
                    .unwrap_or(false);
                self.client
                    .set_bot_platform_enabled(platform, !current_enabled)
                    .await?;
                next.is_on = Some(!current_enabled);
                next.state = if !current_enabled {
                    ButtonStateKind::Active
                } else {
                    ButtonStateKind::Idle
                };
                next.vars.insert(
                    "bot.state".into(),
                    if !current_enabled { "ON" } else { "OFF" }.into(),
                );
                Ok(())
            }
        };

        if let Err(err) = res {
            next.state = match err {
                CoreError::NotAuthenticated => ButtonStateKind::Offline,
                _ => ButtonStateKind::Error,
            };
            next.vars.insert("error".into(), err.to_string());
            self.set_runtime(slot_id, next.clone()).await;
            return Err(err);
        }

        self.set_runtime(slot_id, next.clone()).await;
        Ok(next)
    }

    /// Polls Twir for the latest live state of a slot (non-mutating).
    pub async fn refresh_slot(&self, slot_id: &str, config: &SlotConfig) -> SlotRuntimeState {
        if !self.client.oauth().status().await.authenticated {
            let mut offline = self.get_runtime(slot_id).await;
            offline.state = ButtonStateKind::Offline;
            offline.vars.insert("status".into(), "SIGN IN".into());
            self.set_runtime(slot_id, offline.clone()).await;
            return offline;
        }

        let mut next = self.get_runtime(slot_id).await;
        let result: Result<()> = match &config.action {
            ActionConfig::Brb { minutes, .. } => {
                // Live BRB runtime status arrives in MR 2/4; keep local state until then.
                if next.state == ButtonStateKind::Offline {
                    next.state = ButtonStateKind::Idle;
                }
                next.vars.insert("brb.minutes".into(), minutes.to_string());
                next.vars
                    .entry("brb.status".into())
                    .or_insert_with(|| format!("{minutes}m"));
                Ok(())
            }
            ActionConfig::SongRequests { mode, .. } => match self.client.song_current().await {
                Ok(Some(song)) => {
                    next.is_on = Some(song.is_playing);
                    next.state = if song.is_playing {
                        ButtonStateKind::Active
                    } else {
                        ButtonStateKind::Idle
                    };
                    next.progress = Some(song.volume.clamp(0, 100) as f32 / 100.0);
                    next.vars.insert("song.title".into(), song.title.clone());
                    next.vars
                        .insert("song.volume".into(), song.volume.to_string());
                    next.vars.insert(
                        "song.status".into(),
                        if song.is_playing { "PLAY" } else { "PAUSE" }.into(),
                    );
                    if matches!(
                        mode,
                        SongRequestMode::VolumeUp | SongRequestMode::VolumeDown
                    ) {
                        next.primary_value = Some(format!("{}%", song.volume));
                    } else if matches!(mode, SongRequestMode::CurrentTrack) {
                        next.primary_value = Some(truncate_chars(&song.title, 14));
                    }
                    Ok(())
                }
                Ok(None) => {
                    next.is_on = Some(false);
                    next.state = ButtonStateKind::Idle;
                    next.vars.insert("song.title".into(), "No track".into());
                    next.vars.insert("song.status".into(), "IDLE".into());
                    Ok(())
                }
                Err(e) => Err(e),
            },
            ActionConfig::DudesSafeMode => match self.client.dudes_policy().await {
                Ok(policy) => {
                    next.is_on = Some(policy.safe_mode);
                    next.state = if policy.safe_mode {
                        ButtonStateKind::Active
                    } else {
                        ButtonStateKind::Idle
                    };
                    next.vars.insert(
                        "dudes.safe_mode".into(),
                        if policy.safe_mode { "SAFE ON" } else { "OFF" }.into(),
                    );
                    Ok(())
                }
                Err(e) => Err(e),
            },
            ActionConfig::ToggleResource {
                target_kind,
                target_id,
                target_name,
            } => {
                if target_id.trim().is_empty() {
                    next.state = ButtonStateKind::Idle;
                    next.vars.insert("target.state".into(), "SETUP".into());
                    Ok(())
                } else {
                    let enabled = match target_kind {
                        ToggleTargetKind::Event => self
                            .client
                            .list_events()
                            .await
                            .map(|list| list.into_iter().find(|e| e.id == *target_id).map(|e| e.enabled)),
                        ToggleTargetKind::Command => self
                            .client
                            .get_command(target_id)
                            .await
                            .map(|c| Some(c.enabled)),
                        ToggleTargetKind::Timer => self
                            .client
                            .list_timers()
                            .await
                            .map(|list| list.into_iter().find(|t| t.id == *target_id).map(|t| t.enabled)),
                    };
                    match enabled {
                        Ok(Some(is_on)) => {
                            next.is_on = Some(is_on);
                            next.state = if is_on {
                                ButtonStateKind::Active
                            } else {
                                ButtonStateKind::Idle
                            };
                            next.vars.insert("target.name".into(), target_name.clone());
                            next.vars.insert(
                                "target.state".into(),
                                if is_on { "ON" } else { "OFF" }.into(),
                            );
                            Ok(())
                        }
                        Ok(None) => {
                            next.state = ButtonStateKind::Error;
                            next.vars.insert("target.state".into(), "404".into());
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                }
            }
            ActionConfig::Variable {
                mode,
                variable_id,
                variable_name,
                ..
            } => {
                if matches!(mode, VariableMode::EvaluateScript) || variable_id.trim().is_empty() {
                    if next.state == ButtonStateKind::Offline {
                        next.state = ButtonStateKind::Idle;
                    }
                    Ok(())
                } else {
                    match self.client.list_variables().await {
                        Ok(vars) => {
                            if let Some(var) = vars.into_iter().find(|v| v.id == *variable_id) {
                                next.state = ButtonStateKind::Idle;
                                next.primary_value = Some(var.response.clone());
                                next.vars.insert("var.value".into(), var.response);
                                next.vars.insert("var.name".into(), var.name);
                            } else {
                                next.vars.insert("var.name".into(), variable_name.clone());
                            }
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                }
            }
            ActionConfig::CustomApi { .. } => {
                if next.state == ButtonStateKind::Offline {
                    next.state = ButtonStateKind::Idle;
                }
                Ok(())
            }
            ActionConfig::DashboardStats { metric } => match self.client.dashboard_stats().await {
                Ok(stats) => {
                    apply_dashboard_stats(&mut next, *metric, &stats);
                    Ok(())
                }
                Err(e) => Err(e),
            },
            ActionConfig::BotToggle { platform } => match self.client.bot_status().await {
                Ok(list) => {
                    let enabled = list
                        .iter()
                        .find(|s| s.platform.eq_ignore_ascii_case(platform))
                        .map(|s| s.enabled)
                        .unwrap_or(false);
                    next.is_on = Some(enabled);
                    next.state = if enabled {
                        ButtonStateKind::Active
                    } else {
                        ButtonStateKind::Idle
                    };
                    next.vars
                        .insert("bot.state".into(), if enabled { "ON" } else { "OFF" }.into());
                    Ok(())
                }
                Err(e) => Err(e),
            },
        };

        if let Err(err) = result {
            next.state = match err {
                CoreError::NotAuthenticated => ButtonStateKind::Offline,
                // 404 on MR !574 routes on older server degrades gracefully to Offline.
                CoreError::Api { status: 404, .. } => ButtonStateKind::Offline,
                _ => ButtonStateKind::Error,
            };
            next.vars.insert("error".into(), err.to_string());
        }

        self.set_runtime(slot_id, next.clone()).await;
        next
    }
}

fn apply_dashboard_stats(
    runtime: &mut SlotRuntimeState,
    metric: DashboardMetric,
    stats: &crate::api::DashboardStats,
) {
    let viewers = stats.stream_viewers.unwrap_or(0);
    runtime
        .vars
        .insert("stats.viewers".into(), viewers.to_string());
    runtime
        .vars
        .insert("stats.followers".into(), stats.followers.to_string());
    runtime
        .vars
        .insert("stats.messages".into(), stats.stream_chat_messages.to_string());
    runtime.vars.insert("stats.subs".into(), stats.subs.to_string());
    runtime
        .vars
        .insert("stats.emotes".into(), stats.used_emotes.to_string());
    runtime
        .vars
        .insert("stats.title".into(), stats.stream_title.clone());
    runtime
        .vars
        .insert("stats.category".into(), stats.stream_category_name.clone());

    let val = match metric {
        DashboardMetric::Viewers => viewers,
        DashboardMetric::Followers => stats.followers,
        DashboardMetric::Messages => stats.stream_chat_messages,
        DashboardMetric::Subs => stats.subs,
        DashboardMetric::Emotes => stats.used_emotes,
    };
    runtime.primary_value = Some(format_compact_number(val));
    runtime.state = if stats.stream_started_at.is_some() {
        ButtonStateKind::Active
    } else {
        ButtonStateKind::Idle
    };
}

fn format_compact_number(n: i64) -> String {
    if n.abs() >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n.abs() >= 10_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::extract::State;
    use axum::routing::{get, patch, post, put};
    use axum::{Json, Router};
    use chrono::Utc;
    use serde_json::{Value, json};
    use tokio::net::TcpListener;
    use tokio::sync::Mutex;

    use super::*;
    use crate::config::ConfigStore;
    use crate::oauth::{MemoryTokenStorage, OAuthManager, TokenSet};

    #[derive(Clone, Default)]
    struct FakeTwir {
        brb_active: Arc<Mutex<bool>>,
        dudes_safe: Arc<Mutex<bool>>,
        var_value: Arc<Mutex<String>>,
        song_playing: Arc<Mutex<bool>>,
        song_volume: Arc<Mutex<i64>>,
    }

    async fn spawn_engine(fake: FakeTwir) -> ActionEngine {
        let app = Router::new()
            .route(
                "/api/v1/channels/overlays/brb/start",
                put(|State(f): State<FakeTwir>| async move {
                    *f.brb_active.lock().await = true;
                    Json(json!({ "data": { "success": true } }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/brb/stop",
                put(|State(f): State<FakeTwir>| async move {
                    *f.brb_active.lock().await = false;
                    Json(json!({ "data": { "success": true } }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/dudes/policy",
                get(|State(f): State<FakeTwir>| async move {
                    let safe = *f.dudes_safe.lock().await;
                    Json(json!({ "data": { "custom_sprites_enabled": true, "safe_mode": safe } }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/dudes/safe-mode",
                put(
                    |State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                        let enabled = body["enabled"].as_bool().unwrap_or(false);
                        *f.dudes_safe.lock().await = enabled;
                        Json(json!({ "data": { "custom_sprites_enabled": true, "safe_mode": enabled } }))
                    },
                ),
            )
            .route(
                "/api/v1/variables",
                get(|State(f): State<FakeTwir>| async move {
                    let v = f.var_value.lock().await.clone();
                    Json(json!({
                        "data": [{
                            "id": "var-1",
                            "name": "deaths",
                            "description": null,
                            "type": "NUMBER",
                            "eval_value": "",
                            "response": v,
                            "script_language": "JAVASCRIPT"
                        }]
                    }))
                }),
            )
            .route(
                "/api/v1/variables/var-1",
                patch(
                    |State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                        let next = body["response"].as_str().unwrap_or("0").to_owned();
                        *f.var_value.lock().await = next.clone();
                        Json(json!({
                            "data": {
                                "id": "var-1",
                                "name": "deaths",
                                "description": null,
                                "type": "NUMBER",
                                "eval_value": "",
                                "response": next,
                                "script_language": "JAVASCRIPT"
                            }
                        }))
                    },
                ),
            )
            .route(
                "/api/v1/song-requests/current",
                get(|State(f): State<FakeTwir>| async move {
                    let playing = *f.song_playing.lock().await;
                    let vol = *f.song_volume.lock().await;
                    Json(json!({
                        "current": {
                            "video_id": "abc123",
                            "title": "Lofi Beats",
                            "position": 12.0,
                            "is_playing": playing,
                            "volume": vol,
                            "updated_at": 100
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/song-requests/volume",
                post(
                    |State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                        let vol = body["volume"].as_i64().unwrap_or(50);
                        *f.song_volume.lock().await = vol;
                        Json(json!({ "success": true }))
                    },
                ),
            )
            .with_state(fake);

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
            scope: "overlays:edit variables:edit song_requests:edit".into(),
            client_id: "cid".into(),
            api_origin: origin,
        }));
        let oauth = OAuthManager::new(reqwest::Client::new(), config.clone(), storage)
            .await
            .unwrap();
        let client = TwirClient::new(reqwest::Client::new(), config, oauth);
        ActionEngine::new(client)
    }

    #[tokio::test]
    async fn executes_brb_dudes_variable_and_song_dial_flows() {
        let fake = FakeTwir {
            var_value: Arc::new(Mutex::new("3".into())),
            song_volume: Arc::new(Mutex::new(40)),
            ..Default::default()
        };
        let engine = spawn_engine(fake.clone()).await;

        // 1. BRB short press starts, long press stops
        let brb_cfg = SlotConfig {
            action: ActionConfig::Brb {
                minutes: 7,
                text: "Coffee".into(),
                long_press_stops: true,
            },
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-brb", &brb_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.state, ButtonStateKind::Active);
        assert!(*fake.brb_active.lock().await);

        let st = engine
            .handle_event("slot-brb", &brb_cfg, SlotEvent::LongPress)
            .await
            .unwrap();
        assert_eq!(st.state, ButtonStateKind::Idle);
        assert!(!*fake.brb_active.lock().await);

        // 2. Dudes Safe Mode toggle
        let dudes_cfg = SlotConfig {
            action: ActionConfig::DudesSafeMode,
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-dudes", &dudes_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.is_on, Some(true));
        assert!(*fake.dudes_safe.lock().await);

        // 3. Variable counter +2 and long-press reset to 0
        let var_cfg = SlotConfig {
            action: ActionConfig::Variable {
                mode: VariableMode::Increment,
                variable_id: "var-1".into(),
                variable_name: "deaths".into(),
                step: 2,
                set_value: "0".into(),
                script: String::new(),
                long_press_reset: true,
            },
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-var", &var_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.primary_value.as_deref(), Some("5"));

        let st = engine
            .handle_event("slot-var", &var_cfg, SlotEvent::LongPress)
            .await
            .unwrap();
        assert_eq!(st.primary_value.as_deref(), Some("0"));

        // 4. Song Requests dial rotate adjusts volume
        let song_cfg = SlotConfig {
            action: ActionConfig::SongRequests {
                mode: SongRequestMode::PlayPause,
                volume_step: 5,
                long_press_mode: None,
            },
            ..Default::default()
        };
        let st = engine
            .handle_event(
                "slot-song",
                &song_cfg,
                SlotEvent::DialRotate {
                    ticks: 3,
                    pressed: false,
                },
            )
            .await
            .unwrap();
        assert_eq!(st.primary_value.as_deref(), Some("55%"));
        assert_eq!(*fake.song_volume.lock().await, 55);
    }
}
