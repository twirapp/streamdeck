//! Cross-deck action execution and live state synchronization engine.
//!
//! Translates `SlotConfig` + `SlotEvent` into Twir API operations, merges live
//! updates pushed over GraphQL WebSocket subscriptions (`RealtimeEvent`), and
//! computes fresh `SlotRuntimeState` snapshots for rendering on any deck adapter.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use tokio::sync::RwLock;

use crate::api::{
    BrbState, DashboardStats, DonationGoal, NowPlayingTrack, ProgressAdjustMode, SongPlaybackState,
    TtsOverlaySettings, TwirClient, UpdateTtsOverlayRequest, extract_json_path,
};
use crate::realtime::RealtimeEvent;
use crate::slot::{
    ActionConfig, AlertBoxMode, ButtonStateKind, DashboardMetric, GiveawayMode, SlotConfig,
    SlotEvent, SlotId, SlotRuntimeState, SongRequestMode, ToggleTargetKind, TtsControlMode,
    VariableMode,
};
use crate::{CoreError, Result};

/// Live snapshots shared across buttons (fed by GraphQL WS subscriptions and REST hydration).
#[derive(Debug, Default)]
struct LiveStateCache {
    brb: Option<BrbState>,
    dashboard_stats: Option<DashboardStats>,
    tts: Option<TtsOverlaySettings>,
    donation_goal: Option<Option<DonationGoal>>,
    now_playing: Option<Option<NowPlayingTrack>>,
    song_playback: Option<Option<SongPlaybackState>>,
    song_queue_len: Option<usize>,
    giveaway_participants: BTreeMap<String, HashSet<String>>,
    giveaway_participant_counts: BTreeMap<String, usize>,
}

/// Cached runtime snapshots shared across deck adapters and the Web Configurator.
#[derive(Clone)]
pub struct ActionEngine {
    client: TwirClient,
    runtime: Arc<RwLock<BTreeMap<SlotId, SlotRuntimeState>>>,
    live: Arc<RwLock<LiveStateCache>>,
}

impl ActionEngine {
    pub fn new(client: TwirClient) -> Self {
        Self {
            client,
            runtime: Arc::new(RwLock::new(BTreeMap::new())),
            live: Arc::new(RwLock::new(LiveStateCache::default())),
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

    /// Returns `true` when the cached BRB state is currently running an active countdown.
    pub async fn has_active_brb(&self) -> bool {
        self.live
            .read()
            .await
            .brb
            .as_ref()
            .is_some_and(|b| b.active)
    }

    /// Clears cached live snapshots (for example after logout or channel switch).
    pub async fn clear_live_cache(&self) {
        *self.live.write().await = LiveStateCache::default();
    }

    /// Merges a real-time GraphQL subscription event into the live cache.
    pub async fn apply_realtime_event(&self, event: &RealtimeEvent) {
        let mut live = self.live.write().await;
        match event {
            RealtimeEvent::Connected | RealtimeEvent::Disconnected { .. } => {}
            RealtimeEvent::DashboardStats(stats) => {
                live.dashboard_stats = Some(stats.clone());
            }
            RealtimeEvent::BrbStarted {
                minutes,
                text,
                started_at,
                ends_at,
            } => {
                live.brb = Some(BrbState {
                    active: true,
                    started_at: Some(*started_at),
                    ends_at: Some(*ends_at),
                    minutes: Some(*minutes),
                    text: text.clone(),
                });
            }
            RealtimeEvent::BrbStopped => {
                live.brb = Some(BrbState {
                    active: false,
                    started_at: None,
                    ends_at: None,
                    minutes: None,
                    text: None,
                });
            }
            RealtimeEvent::TtsUpdated(tts) => {
                live.tts = Some(tts.clone());
            }
            RealtimeEvent::DonationGoalUpdated(goal) => {
                live.donation_goal = Some(goal.clone());
            }
            RealtimeEvent::NowPlayingTrack(track) => {
                live.now_playing = Some(track.clone());
            }
            RealtimeEvent::SongPlaybackState(playback) => {
                live.song_playback = Some(playback.clone());
            }
            RealtimeEvent::SongQueueUpdated(queue) => {
                live.song_queue_len = Some(queue.len());
            }
            RealtimeEvent::GiveawayParticipant {
                giveaway_id,
                user_id,
                ..
            } => {
                let (inserted, seen_len) = {
                    let entry = live
                        .giveaway_participants
                        .entry(giveaway_id.clone())
                        .or_default();
                    let inserted = entry.insert(user_id.clone());
                    (inserted, entry.len())
                };
                let count = live
                    .giveaway_participant_counts
                    .entry(giveaway_id.clone())
                    .or_insert(0);
                if inserted {
                    *count = (*count).saturating_add(1).max(seen_len);
                }
            }
        }
    }

    /// Recomputes a slot's runtime state strictly from cached live data (zero network I/O).
    /// Returns `Some(updated)` if live data exists for this slot's action type.
    pub async fn sync_slot_from_live(
        &self,
        slot_id: &str,
        config: &SlotConfig,
    ) -> Option<SlotRuntimeState> {
        let live = self.live.read().await;
        let mut next = self.get_runtime(slot_id).await;
        let updated = match &config.action {
            ActionConfig::Brb { minutes, .. } => {
                let brb = live.brb.as_ref()?;
                apply_brb_state(&mut next, *minutes, brb, Utc::now());
                true
            }
            ActionConfig::DashboardStats { metric } => {
                let stats = live.dashboard_stats.as_ref()?;
                apply_dashboard_stats(&mut next, *metric, stats, Utc::now());
                true
            }
            ActionConfig::StreamInfoPreset {
                title,
                category_id,
                category_name,
                ..
            } => {
                let stats = live.dashboard_stats.as_ref()?;
                apply_stream_info_state(&mut next, title, category_id, category_name, stats);
                true
            }
            ActionConfig::TtsControl { mode, .. } => {
                let tts = live.tts.as_ref()?;
                apply_tts_state(&mut next, *mode, tts);
                true
            }
            ActionConfig::DonationGoal { .. } => {
                let goal = live.donation_goal.as_ref()?;
                apply_donation_goal_state(&mut next, goal.as_ref());
                true
            }
            ActionConfig::SongRequests { mode, .. } => {
                if live.song_playback.is_none()
                    && live.now_playing.is_none()
                    && live.song_queue_len.is_none()
                {
                    return None;
                }
                apply_song_live_state(
                    &mut next,
                    *mode,
                    live.song_playback.as_ref().and_then(Option::as_ref),
                    live.now_playing.as_ref().and_then(Option::as_ref),
                    live.song_queue_len,
                );
                true
            }
            ActionConfig::Giveaway { giveaway_id, .. } if !giveaway_id.trim().is_empty() => {
                let count = *live.giveaway_participant_counts.get(giveaway_id.trim())?;
                next.vars
                    .insert("giveaway.participants".into(), count.to_string());
                next.primary_value = Some(format_compact_number(count as i64));
                true
            }
            _ => false,
        };
        drop(live);

        if updated {
            self.set_runtime(slot_id, next.clone()).await;
            Some(next)
        } else {
            None
        }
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
                    let brb = BrbState {
                        active: false,
                        started_at: None,
                        ends_at: None,
                        minutes: None,
                        text: None,
                    };
                    self.live.write().await.brb = Some(brb.clone());
                    apply_brb_state(&mut next, *minutes, &brb, Utc::now());
                } else {
                    let opt_text = if text.trim().is_empty() {
                        None
                    } else {
                        Some(text.clone())
                    };
                    self.client.brb_start(*minutes, opt_text.clone()).await?;
                    let now = Utc::now();
                    let brb = BrbState {
                        active: true,
                        started_at: Some(now),
                        ends_at: Some(
                            now + chrono::Duration::minutes(i64::from((*minutes).max(1))),
                        ),
                        minutes: Some((*minutes).max(1)),
                        text: opt_text,
                    };
                    self.live.write().await.brb = Some(brb.clone());
                    apply_brb_state(&mut next, *minutes, &brb, now);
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
                        self.live.write().await.song_queue_len = Some(0);
                        next.vars.insert("song.queue".into(), "0".into());
                        next.state = ButtonStateKind::Idle;
                    }
                    SongRequestMode::CurrentTrack => {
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

            ActionConfig::TtsControl {
                mode,
                volume_step,
                long_press_mode,
            } => {
                let effective_mode = match event {
                    SlotEvent::LongPress => long_press_mode.unwrap_or(*mode),
                    SlotEvent::DialRotate { ticks, .. } => {
                        let cur = self.client.tts_settings().await?;
                        let delta = i32::from(ticks) * (*volume_step).max(1);
                        let target = (cur.volume + delta).clamp(0, 100);
                        let updated = self
                            .client
                            .tts_update(&UpdateTtsOverlayRequest {
                                volume: Some(target),
                                ..Default::default()
                            })
                            .await?;
                        self.live.write().await.tts = Some(updated.clone());
                        apply_tts_state(&mut next, TtsControlMode::VolumeUp, &updated);
                        self.set_runtime(slot_id, next.clone()).await;
                        return Ok(next);
                    }
                    SlotEvent::DialPress => TtsControlMode::ToggleEnabled,
                    SlotEvent::ShortPress | SlotEvent::KeyUp => *mode,
                    SlotEvent::KeyDown => return Ok(next),
                };

                let current = self.client.tts_settings().await?;
                let patch = match effective_mode {
                    TtsControlMode::ToggleEnabled => UpdateTtsOverlayRequest {
                        enabled: Some(!current.enabled),
                        ..Default::default()
                    },
                    TtsControlMode::ToggleAutoRead => UpdateTtsOverlayRequest {
                        read_chat_messages: Some(!current.read_chat_messages),
                        ..Default::default()
                    },
                    TtsControlMode::VolumeUp => UpdateTtsOverlayRequest {
                        volume: Some((current.volume + (*volume_step).max(1)).clamp(0, 100)),
                        ..Default::default()
                    },
                    TtsControlMode::VolumeDown => UpdateTtsOverlayRequest {
                        volume: Some((current.volume - (*volume_step).max(1)).clamp(0, 100)),
                        ..Default::default()
                    },
                };
                let updated = self.client.tts_update(&patch).await?;
                self.live.write().await.tts = Some(updated.clone());
                apply_tts_state(&mut next, *mode, &updated);
                Ok(())
            }

            ActionConfig::StreamInfoPreset {
                platform,
                title,
                category_id,
                category_name,
            } => {
                if !matches!(
                    event,
                    SlotEvent::ShortPress | SlotEvent::LongPress | SlotEvent::KeyUp
                ) {
                    return Ok(next);
                }
                let opt_title = (!title.trim().is_empty()).then_some(title.as_str());
                let opt_category = (!category_id.trim().is_empty()).then_some(category_id.as_str());
                self.client
                    .update_stream_info(*platform, opt_title, opt_category)
                    .await?;
                next.state = ButtonStateKind::Active;
                next.is_on = Some(true);
                if let Some(t) = opt_title {
                    next.vars.insert("stream.title".into(), t.to_owned());
                }
                if !category_name.trim().is_empty() {
                    next.vars
                        .insert("stream.category".into(), category_name.clone());
                } else if let Some(cid) = opt_category {
                    next.vars.insert("stream.category".into(), cid.to_owned());
                }
                next.vars.insert("stream.status".into(), "APPLIED".into());
                Ok(())
            }

            ActionConfig::DonationGoal {
                step,
                long_press_subtracts,
            } => {
                let (mode, amount_str) = match event {
                    SlotEvent::ShortPress | SlotEvent::KeyUp => {
                        (ProgressAdjustMode::Add, normalize_step(step, 1))
                    }
                    SlotEvent::LongPress if *long_press_subtracts => {
                        (ProgressAdjustMode::Subtract, normalize_step(step, 1))
                    }
                    SlotEvent::DialRotate { ticks, .. } if ticks != 0 => {
                        let m = if ticks > 0 {
                            ProgressAdjustMode::Add
                        } else {
                            ProgressAdjustMode::Subtract
                        };
                        (m, normalize_step(step, i64::from(ticks.unsigned_abs())))
                    }
                    SlotEvent::DialPress => (ProgressAdjustMode::Add, normalize_step(step, 1)),
                    _ => return Ok(next),
                };

                let Some(active_goal) = self.client.donation_goal_active().await? else {
                    self.live.write().await.donation_goal = Some(None);
                    apply_donation_goal_state(&mut next, None);
                    return Err(CoreError::Config("no active donation goal".into()));
                };

                let updated = self
                    .client
                    .donation_goal_adjust_progress(&active_goal.id, mode, &amount_str)
                    .await?;
                self.live.write().await.donation_goal = Some(Some(updated.clone()));
                apply_donation_goal_state(&mut next, Some(&updated));
                Ok(())
            }

            ActionConfig::EndCredits => {
                if !matches!(
                    event,
                    SlotEvent::ShortPress | SlotEvent::LongPress | SlotEvent::KeyUp
                ) {
                    return Ok(next);
                }
                self.client.end_credits_roll().await?;
                next.state = ButtonStateKind::Active;
                next.is_on = Some(true);
                next.vars.insert("credits.status".into(), "ROLLING".into());
                Ok(())
            }

            ActionConfig::AlertBox {
                alert_box_id,
                alert_box_name,
                mode,
                event_type,
                long_press_preview,
            } => {
                if !matches!(
                    event,
                    SlotEvent::ShortPress | SlotEvent::LongPress | SlotEvent::KeyUp
                ) {
                    return Ok(next);
                }
                if alert_box_id.trim().is_empty() {
                    return Err(CoreError::Config(
                        "select an Alert Box in Configurator".into(),
                    ));
                }
                let do_preview = match event {
                    SlotEvent::LongPress if *long_press_preview => true,
                    _ => *mode == AlertBoxMode::Preview,
                };

                if do_preview {
                    let ev = if event_type.trim().is_empty() {
                        "FOLLOW"
                    } else {
                        event_type.as_str()
                    };
                    let preview = self
                        .client
                        .preview_alert_box(alert_box_id, ev, true)
                        .await?;
                    next.state = ButtonStateKind::Active;
                    next.vars.insert(
                        "alertbox.name".into(),
                        if alert_box_name.is_empty() {
                            "Alert Box".into()
                        } else {
                            alert_box_name.clone()
                        },
                    );
                    next.vars.insert(
                        "alertbox.status".into(),
                        if preview.delivered_to_overlay {
                            format!("SENT {}", preview.event_type)
                        } else {
                            "TESTED".into()
                        },
                    );
                } else {
                    let detail = self.client.get_alert_box(alert_box_id).await?;
                    let updated = self
                        .client
                        .set_alert_box_enabled(alert_box_id, !detail.alert_box.enabled)
                        .await?;
                    next.is_on = Some(updated.enabled);
                    next.state = if updated.enabled {
                        ButtonStateKind::Active
                    } else {
                        ButtonStateKind::Idle
                    };
                    next.vars.insert("alertbox.name".into(), updated.name);
                    next.vars.insert(
                        "alertbox.status".into(),
                        if updated.enabled { "LIVE" } else { "MUTED" }.into(),
                    );
                }
                Ok(())
            }

            ActionConfig::Giveaway {
                giveaway_id,
                giveaway_name,
                mode,
                long_press_choose_winner,
            } => {
                if !matches!(
                    event,
                    SlotEvent::ShortPress | SlotEvent::LongPress | SlotEvent::KeyUp
                ) {
                    return Ok(next);
                }

                let target_id = if !giveaway_id.trim().is_empty() {
                    giveaway_id.trim().to_owned()
                } else {
                    self.client
                        .list_giveaways()
                        .await?
                        .into_iter()
                        .next()
                        .map(|g| g.id)
                        .ok_or_else(|| CoreError::Config("no giveaways found on channel".into()))?
                };

                let pick_winner = match event {
                    SlotEvent::LongPress if *long_press_choose_winner => true,
                    _ => *mode == GiveawayMode::ChooseWinner,
                };

                if pick_winner {
                    let winners = self.client.giveaway_choose_winners(&target_id).await?;
                    let winner_name = winners
                        .first()
                        .map(|w| w.display_name.clone())
                        .unwrap_or_else(|| "No entries".into());
                    next.state = ButtonStateKind::Active;
                    next.primary_value = Some(truncate_chars(&winner_name, 10));
                    next.vars.insert("giveaway.winner".into(), winner_name);
                    next.vars.insert("giveaway.status".into(), "WINNER".into());
                    if !giveaway_name.is_empty() {
                        next.vars
                            .insert("giveaway.name".into(), giveaway_name.clone());
                    }
                } else {
                    let current = self.client.get_giveaway(&target_id).await?;
                    let is_running = current.started_at.is_some() && current.stopped_at.is_none();
                    let updated = if is_running {
                        self.client.giveaway_stop(&target_id).await?
                    } else {
                        self.client.giveaway_start(&target_id).await?
                    };
                    let now_running = updated.started_at.is_some() && updated.stopped_at.is_none();
                    next.is_on = Some(now_running);
                    next.state = if now_running {
                        ButtonStateKind::Active
                    } else {
                        ButtonStateKind::Idle
                    };
                    let label = updated
                        .keyword
                        .clone()
                        .filter(|k| !k.is_empty())
                        .unwrap_or_else(|| {
                            if giveaway_name.is_empty() {
                                "Giveaway".into()
                            } else {
                                giveaway_name.clone()
                            }
                        });
                    next.vars.insert("giveaway.name".into(), label);
                    next.vars.insert(
                        "giveaway.status".into(),
                        if now_running { "ACTIVE" } else { "STOPPED" }.into(),
                    );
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
                        "select an Event, Command, Timer, or Keyword in Configurator".into(),
                    ));
                }
                let enabled = match target_kind {
                    ToggleTargetKind::Event => self.client.toggle_event(target_id).await?.enabled,
                    ToggleTargetKind::Command => self.client.toggle_command(target_id).await?,
                    ToggleTargetKind::Timer => self.client.toggle_timer(target_id).await?.enabled,
                    ToggleTargetKind::Keyword => {
                        self.client.toggle_keyword(target_id).await?.enabled
                    }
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
                let extracted =
                    extract_json_path(&resp, value_json_path).unwrap_or_else(|| "OK".to_owned());
                next.state = ButtonStateKind::Active;
                next.primary_value = Some(extracted.clone());
                next.vars.insert("custom.value".into(), extracted);
                Ok(())
            }

            ActionConfig::DashboardStats { metric } => {
                let stats = self.client.dashboard_stats().await?;
                self.live.write().await.dashboard_stats = Some(stats.clone());
                apply_dashboard_stats(&mut next, *metric, &stats, Utc::now());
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

    /// Polls Twir for the latest live state of a slot (non-mutating), updating the live cache.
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
            ActionConfig::Brb { minutes, .. } => match self.client.brb_state().await {
                Ok(brb) => {
                    self.live.write().await.brb = Some(brb.clone());
                    apply_brb_state(&mut next, *minutes, &brb, Utc::now());
                    Ok(())
                }
                // Pre-!577 Twir instances return 404 for `/brb/state`: keep local state functional.
                Err(CoreError::Api { status: 404, .. }) => {
                    if next.state == ButtonStateKind::Offline {
                        next.state = ButtonStateKind::Idle;
                    }
                    next.vars.insert("brb.minutes".into(), minutes.to_string());
                    next.vars
                        .entry("brb.status".into())
                        .or_insert_with(|| format!("{minutes}m"));
                    Ok(())
                }
                Err(e) => Err(e),
            },

            ActionConfig::SongRequests { mode, .. } => match self.client.song_current().await {
                Ok(playback) => {
                    let queue_len = self.client.song_queue().await.ok().map(|q| q.len());
                    {
                        let mut live = self.live.write().await;
                        live.song_playback = Some(playback.clone());
                        if let Some(len) = queue_len {
                            live.song_queue_len = Some(len);
                        }
                    }
                    let live = self.live.read().await;
                    apply_song_live_state(
                        &mut next,
                        *mode,
                        playback.as_ref(),
                        live.now_playing.as_ref().and_then(Option::as_ref),
                        queue_len.or(live.song_queue_len),
                    );
                    Ok(())
                }
                Err(e) => Err(e),
            },

            ActionConfig::TtsControl { mode, .. } => match self.client.tts_settings().await {
                Ok(tts) => {
                    self.live.write().await.tts = Some(tts.clone());
                    apply_tts_state(&mut next, *mode, &tts);
                    Ok(())
                }
                Err(e) => Err(e),
            },

            ActionConfig::StreamInfoPreset {
                title,
                category_id,
                category_name,
                ..
            } => match self.client.dashboard_stats().await {
                Ok(stats) => {
                    self.live.write().await.dashboard_stats = Some(stats.clone());
                    apply_stream_info_state(&mut next, title, category_id, category_name, &stats);
                    Ok(())
                }
                Err(e) => Err(e),
            },

            ActionConfig::DonationGoal { .. } => match self.client.donation_goal_active().await {
                Ok(goal) => {
                    self.live.write().await.donation_goal = Some(goal.clone());
                    apply_donation_goal_state(&mut next, goal.as_ref());
                    Ok(())
                }
                Err(e) => Err(e),
            },

            ActionConfig::EndCredits => match self.client.end_credits_settings().await {
                Ok(settings) => {
                    next.is_on = Some(settings.enabled);
                    next.state = if settings.enabled {
                        ButtonStateKind::Idle
                    } else {
                        ButtonStateKind::Offline
                    };
                    next.vars.insert(
                        "credits.status".into(),
                        if settings.enabled {
                            "READY"
                        } else {
                            "DISABLED"
                        }
                        .into(),
                    );
                    if !settings.title.is_empty() {
                        next.vars.insert("credits.title".into(), settings.title);
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            },

            ActionConfig::AlertBox {
                alert_box_id,
                alert_box_name,
                mode,
                event_type,
                ..
            } => {
                if alert_box_id.trim().is_empty() {
                    next.state = ButtonStateKind::Idle;
                    next.vars.insert("alertbox.status".into(), "SETUP".into());
                    next.vars.insert("alertbox.name".into(), "Alert Box".into());
                    Ok(())
                } else {
                    match self.client.get_alert_box(alert_box_id).await {
                        Ok(detail) => {
                            let enabled = detail.alert_box.enabled;
                            next.is_on = Some(enabled);
                            next.state = match mode {
                                AlertBoxMode::ToggleEnabled => {
                                    if enabled {
                                        ButtonStateKind::Active
                                    } else {
                                        ButtonStateKind::Idle
                                    }
                                }
                                AlertBoxMode::Preview => ButtonStateKind::Idle,
                            };
                            next.vars
                                .insert("alertbox.name".into(), detail.alert_box.name);
                            next.vars.insert(
                                "alertbox.status".into(),
                                match mode {
                                    AlertBoxMode::ToggleEnabled => {
                                        if enabled { "LIVE" } else { "MUTED" }.into()
                                    }
                                    AlertBoxMode::Preview => {
                                        if event_type.is_empty() {
                                            "TEST".into()
                                        } else {
                                            event_type.clone()
                                        }
                                    }
                                },
                            );
                            if !alert_box_name.is_empty() {
                                next.vars
                                    .entry("alertbox.name".into())
                                    .or_insert_with(|| alert_box_name.clone());
                            }
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                }
            }

            ActionConfig::Giveaway {
                giveaway_id,
                giveaway_name,
                ..
            } => {
                let giveaway = if !giveaway_id.trim().is_empty() {
                    self.client.get_giveaway(giveaway_id).await.map(Some)
                } else {
                    self.client
                        .list_giveaways()
                        .await
                        .map(|list| list.into_iter().next())
                };
                match giveaway {
                    Ok(Some(g)) => {
                        let running = g.started_at.is_some() && g.stopped_at.is_none();
                        let count = match self.client.giveaway_participants(&g.id).await {
                            Ok(participants) => {
                                let ids: HashSet<String> =
                                    participants.iter().map(|p| p.user_id.clone()).collect();
                                let n = participants.len();
                                let mut live = self.live.write().await;
                                live.giveaway_participants.insert(g.id.clone(), ids);
                                live.giveaway_participant_counts.insert(g.id.clone(), n);
                                n
                            }
                            Err(_) => self
                                .live
                                .read()
                                .await
                                .giveaway_participant_counts
                                .get(&g.id)
                                .copied()
                                .unwrap_or(0),
                        };
                        next.is_on = Some(running);
                        next.state = if running {
                            ButtonStateKind::Active
                        } else {
                            ButtonStateKind::Idle
                        };
                        next.primary_value = Some(format_compact_number(count as i64));
                        let name = g.keyword.filter(|k| !k.is_empty()).unwrap_or_else(|| {
                            if giveaway_name.is_empty() {
                                "Giveaway".into()
                            } else {
                                giveaway_name.clone()
                            }
                        });
                        next.vars.insert("giveaway.name".into(), name);
                        next.vars
                            .insert("giveaway.participants".into(), count.to_string());
                        next.vars.insert(
                            "giveaway.status".into(),
                            if running { "ACTIVE" } else { "STOPPED" }.into(),
                        );
                        Ok(())
                    }
                    Ok(None) => {
                        next.is_on = Some(false);
                        next.state = ButtonStateKind::Idle;
                        next.primary_value = Some("0".into());
                        next.vars.insert("giveaway.status".into(), "NONE".into());
                        next.vars.insert("giveaway.participants".into(), "0".into());
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }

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
                        ToggleTargetKind::Event => self.client.list_events().await.map(|list| {
                            list.into_iter()
                                .find(|e| e.id == *target_id)
                                .map(|e| e.enabled)
                        }),
                        ToggleTargetKind::Command => self
                            .client
                            .get_command(target_id)
                            .await
                            .map(|c| Some(c.enabled)),
                        ToggleTargetKind::Timer => self.client.list_timers().await.map(|list| {
                            list.into_iter()
                                .find(|t| t.id == *target_id)
                                .map(|t| t.enabled)
                        }),
                        ToggleTargetKind::Keyword => {
                            self.client.list_keywords().await.map(|list| {
                                list.into_iter()
                                    .find(|k| k.id == *target_id)
                                    .map(|k| k.enabled)
                            })
                        }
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
                    self.live.write().await.dashboard_stats = Some(stats.clone());
                    apply_dashboard_stats(&mut next, *metric, &stats, Utc::now());
                    Ok(())
                }
                Err(e) => Err(e),
            },
        };

        if let Err(err) = result {
            next.state = match err {
                CoreError::NotAuthenticated => ButtonStateKind::Offline,
                // 404 on newer MR !577 endpoints on older servers degrades gracefully to Offline.
                CoreError::Api { status: 404, .. } => ButtonStateKind::Offline,
                _ => ButtonStateKind::Error,
            };
            next.vars.insert("error".into(), err.to_string());
        }

        self.set_runtime(slot_id, next.clone()).await;
        next
    }
}

fn apply_brb_state(
    runtime: &mut SlotRuntimeState,
    default_minutes: i32,
    brb: &BrbState,
    now: DateTime<Utc>,
) {
    let mins = brb.minutes.unwrap_or(default_minutes).max(1);
    runtime.vars.insert("brb.minutes".into(), mins.to_string());
    if brb.active {
        runtime.state = ButtonStateKind::Active;
        runtime.is_on = Some(true);
        if let Some(ends_at) = brb.ends_at {
            let remaining_secs = (ends_at - now).num_seconds();
            let display = if remaining_secs >= 0 {
                format_mm_ss(remaining_secs)
            } else {
                format!("+{}", format_mm_ss(-remaining_secs))
            };
            let total_secs = i64::from(mins) * 60;
            let progress = if total_secs > 0 {
                (remaining_secs.max(0) as f32 / total_secs as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            runtime.progress = Some(progress);
            runtime.primary_value = Some(display.clone());
            runtime.vars.insert("brb.status".into(), display.clone());
            runtime.vars.insert("brb.remaining".into(), display);
        } else {
            let label = format!("{mins}m");
            runtime.primary_value = Some(label.clone());
            runtime.vars.insert("brb.status".into(), label);
        }
    } else {
        runtime.state = ButtonStateKind::Idle;
        runtime.is_on = Some(false);
        runtime.progress = Some(0.0);
        runtime.primary_value = Some(format!("{mins}m"));
        runtime.vars.insert("brb.status".into(), "OFF".into());
        runtime
            .vars
            .insert("brb.remaining".into(), format!("{mins}m"));
    }
}

fn apply_dashboard_stats(
    runtime: &mut SlotRuntimeState,
    metric: DashboardMetric,
    stats: &DashboardStats,
    now: DateTime<Utc>,
) {
    let viewers = stats.stream_viewers.unwrap_or(0);
    let is_live = stats.stream_started_at.is_some();
    let uptime = stats
        .stream_started_at
        .map(|started| format_uptime((now - started).num_seconds().max(0)))
        .unwrap_or_else(|| "OFF".into());

    runtime
        .vars
        .insert("stats.viewers".into(), viewers.to_string());
    runtime.vars.insert("stats.uptime".into(), uptime.clone());
    runtime.vars.insert(
        "stats.live".into(),
        if is_live { "LIVE" } else { "OFFLINE" }.into(),
    );
    runtime
        .vars
        .insert("stats.followers".into(), stats.followers.to_string());
    runtime.vars.insert(
        "stats.messages".into(),
        stats.stream_chat_messages.to_string(),
    );
    runtime
        .vars
        .insert("stats.subs".into(), stats.subs.to_string());
    runtime
        .vars
        .insert("stats.emotes".into(), stats.used_emotes.to_string());
    runtime
        .vars
        .insert("stats.title".into(), stats.stream_title.clone());
    runtime
        .vars
        .insert("stats.category".into(), stats.stream_category_name.clone());

    runtime.primary_value = Some(match metric {
        DashboardMetric::Viewers => format_compact_number(viewers),
        DashboardMetric::Uptime => uptime,
        DashboardMetric::Followers => format_compact_number(stats.followers),
        DashboardMetric::Messages => format_compact_number(stats.stream_chat_messages),
        DashboardMetric::Subs => format_compact_number(stats.subs),
        DashboardMetric::Emotes => format_compact_number(stats.used_emotes),
    });
    runtime.is_on = Some(is_live);
    runtime.state = if is_live {
        ButtonStateKind::Active
    } else {
        ButtonStateKind::Idle
    };
}

fn apply_stream_info_state(
    runtime: &mut SlotRuntimeState,
    preset_title: &str,
    preset_category_id: &str,
    preset_category_name: &str,
    stats: &DashboardStats,
) {
    let want_title = preset_title.trim();
    let want_cat = preset_category_id.trim();

    let title_matches = want_title.is_empty() || stats.stream_title.trim() == want_title;
    let cat_matches = want_cat.is_empty() || stats.stream_category_id.trim() == want_cat;
    let is_active =
        (!want_title.is_empty() || !want_cat.is_empty()) && title_matches && cat_matches;

    runtime.is_on = Some(is_active);
    runtime.state = if is_active {
        ButtonStateKind::Active
    } else {
        ButtonStateKind::Idle
    };
    runtime
        .vars
        .insert("stream.title".into(), stats.stream_title.clone());
    runtime.vars.insert(
        "stream.category".into(),
        if !stats.stream_category_name.is_empty() {
            stats.stream_category_name.clone()
        } else {
            preset_category_name.to_owned()
        },
    );
    runtime.vars.insert(
        "stream.status".into(),
        if is_active { "ACTIVE" } else { "APPLY" }.into(),
    );
}

fn apply_tts_state(runtime: &mut SlotRuntimeState, mode: TtsControlMode, tts: &TtsOverlaySettings) {
    let is_active = match mode {
        TtsControlMode::ToggleEnabled => tts.enabled,
        TtsControlMode::ToggleAutoRead => tts.read_chat_messages,
        TtsControlMode::VolumeUp | TtsControlMode::VolumeDown => tts.enabled && tts.volume > 0,
    };
    runtime.is_on = Some(is_active);
    runtime.state = if is_active {
        ButtonStateKind::Active
    } else {
        ButtonStateKind::Idle
    };
    runtime.progress = Some(tts.volume.clamp(0, 100) as f32 / 100.0);
    runtime.primary_value = Some(format!("{}%", tts.volume));
    runtime.vars.insert(
        "tts.status".into(),
        if tts.enabled { "ON" } else { "OFF" }.into(),
    );
    runtime.vars.insert(
        "tts.auto_read".into(),
        if tts.read_chat_messages {
            "AUTO ON"
        } else {
            "AUTO OFF"
        }
        .into(),
    );
    runtime
        .vars
        .insert("tts.volume".into(), tts.volume.to_string());
    runtime.vars.insert("tts.voice".into(), tts.voice.clone());
}

fn apply_donation_goal_state(runtime: &mut SlotRuntimeState, goal: Option<&DonationGoal>) {
    let Some(goal) = goal else {
        runtime.state = ButtonStateKind::Idle;
        runtime.is_on = Some(false);
        runtime.progress = Some(0.0);
        runtime.primary_value = Some("No Goal".into());
        runtime.vars.insert("goal.title".into(), "Goal".into());
        runtime.vars.insert("goal.current".into(), "0".into());
        runtime.vars.insert("goal.target".into(), "0".into());
        runtime.vars.insert("goal.percent".into(), "0%".into());
        runtime.vars.insert("goal.currency".into(), String::new());
        return;
    };

    let pct_ratio = goal.progress.clamp(0.0, 1.0) as f32;
    let pct_int = (goal.progress * 100.0).round().max(0.0) as i64;
    let summary = format!("{}/{}", goal.current_amount, goal.target_amount);

    runtime.state = if goal.progress >= 1.0 {
        ButtonStateKind::Active
    } else {
        ButtonStateKind::Idle
    };
    runtime.is_on = Some(goal.progress >= 1.0);
    runtime.progress = Some(pct_ratio);
    runtime.primary_value = Some(truncate_chars(&summary, 10));
    runtime.vars.insert("goal.title".into(), goal.title.clone());
    runtime
        .vars
        .insert("goal.current".into(), goal.current_amount.clone());
    runtime
        .vars
        .insert("goal.target".into(), goal.target_amount.clone());
    runtime
        .vars
        .insert("goal.currency".into(), goal.currency.clone());
    runtime
        .vars
        .insert("goal.percent".into(), format!("{pct_int}%"));
}

fn apply_song_live_state(
    runtime: &mut SlotRuntimeState,
    mode: SongRequestMode,
    playback: Option<&SongPlaybackState>,
    now_playing: Option<&NowPlayingTrack>,
    queue_len: Option<usize>,
) {
    if let Some(len) = queue_len {
        runtime.vars.insert("song.queue".into(), len.to_string());
    }
    if let Some(song) = playback {
        runtime.is_on = Some(song.is_playing);
        runtime.state = if song.is_playing {
            ButtonStateKind::Active
        } else {
            ButtonStateKind::Idle
        };
        runtime.progress = Some(song.volume.clamp(0, 100) as f32 / 100.0);
        runtime.vars.insert("song.title".into(), song.title.clone());
        runtime
            .vars
            .insert("song.volume".into(), song.volume.to_string());
        runtime.vars.insert(
            "song.status".into(),
            if song.is_playing { "PLAY" } else { "PAUSE" }.into(),
        );
        if matches!(
            mode,
            SongRequestMode::VolumeUp | SongRequestMode::VolumeDown
        ) {
            runtime.primary_value = Some(format!("{}%", song.volume));
        } else if matches!(mode, SongRequestMode::CurrentTrack) {
            runtime.primary_value = Some(truncate_chars(&song.title, 14));
        }
    } else if let Some(track) = now_playing {
        runtime.is_on = Some(true);
        runtime.state = ButtonStateKind::Active;
        runtime
            .vars
            .insert("song.title".into(), track.title.clone());
        runtime
            .vars
            .insert("song.artist".into(), track.artist.clone());
        runtime.vars.insert("song.status".into(), "NOW".into());
        if matches!(mode, SongRequestMode::CurrentTrack) {
            runtime.primary_value = Some(truncate_chars(&track.title, 14));
        }
    } else {
        runtime.is_on = Some(false);
        runtime.state = ButtonStateKind::Idle;
        runtime.vars.insert("song.title".into(), "No track".into());
        runtime.vars.insert("song.status".into(), "IDLE".into());
    }
}

fn normalize_step(step: &str, multiplier: i64) -> String {
    let base = step.trim().parse::<f64>().unwrap_or(5.0).abs();
    let total = if base <= 0.0 {
        5.0 * (multiplier.max(1) as f64)
    } else {
        base * (multiplier.max(1) as f64)
    };
    if (total - total.round()).abs() < 1e-6 {
        format!("{}", total.round() as i64)
    } else {
        format!("{total:.2}")
    }
}

fn format_mm_ss(total_secs: i64) -> String {
    let secs = total_secs.max(0);
    let mins = secs / 60;
    let rem = secs % 60;
    format!("{mins:02}:{rem:02}")
}

fn format_uptime(total_secs: i64) -> String {
    let secs = total_secs.max(0);
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    if hours > 0 {
        format!("{hours}h{mins:02}m")
    } else {
        format!("{mins}m")
    }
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
    use crate::slot::StreamPlatform;

    #[derive(Clone)]
    struct FakeTwir {
        brb_active: Arc<Mutex<bool>>,
        brb_ends_at: Arc<Mutex<Option<DateTime<Utc>>>>,
        dudes_safe: Arc<Mutex<bool>>,
        var_value: Arc<Mutex<String>>,
        song_playing: Arc<Mutex<bool>>,
        song_volume: Arc<Mutex<i64>>,
        tts_enabled: Arc<Mutex<bool>>,
        tts_auto_read: Arc<Mutex<bool>>,
        tts_volume: Arc<Mutex<i32>>,
        goal_current: Arc<Mutex<f64>>,
        credits_rolls: Arc<Mutex<usize>>,
        alert_box_enabled: Arc<Mutex<bool>>,
        alert_previews: Arc<Mutex<Vec<String>>>,
        stream_title: Arc<Mutex<String>>,
        stream_category_id: Arc<Mutex<String>>,
        giveaway_running: Arc<Mutex<bool>>,
        keyword_enabled: Arc<Mutex<bool>>,
    }

    impl Default for FakeTwir {
        fn default() -> Self {
            Self {
                brb_active: Arc::new(Mutex::new(false)),
                brb_ends_at: Arc::new(Mutex::new(None)),
                dudes_safe: Arc::new(Mutex::new(false)),
                var_value: Arc::new(Mutex::new("3".into())),
                song_playing: Arc::new(Mutex::new(false)),
                song_volume: Arc::new(Mutex::new(40)),
                tts_enabled: Arc::new(Mutex::new(true)),
                tts_auto_read: Arc::new(Mutex::new(false)),
                tts_volume: Arc::new(Mutex::new(60)),
                goal_current: Arc::new(Mutex::new(25.0)),
                credits_rolls: Arc::new(Mutex::new(0)),
                alert_box_enabled: Arc::new(Mutex::new(true)),
                alert_previews: Arc::new(Mutex::new(Vec::new())),
                stream_title: Arc::new(Mutex::new("Old Title".into())),
                stream_category_id: Arc::new(Mutex::new("100".into())),
                giveaway_running: Arc::new(Mutex::new(false)),
                keyword_enabled: Arc::new(Mutex::new(true)),
            }
        }
    }

    async fn spawn_engine(fake: FakeTwir) -> ActionEngine {
        let app = Router::new()
            .route(
                "/api/v1/channels/overlays/brb/state",
                get(|State(f): State<FakeTwir>| async move {
                    let active = *f.brb_active.lock().await;
                    let ends_at = *f.brb_ends_at.lock().await;
                    Json(json!({
                        "data": {
                            "active": active,
                            "started_at": active.then_some(Utc::now()),
                            "ends_at": ends_at,
                            "minutes": active.then_some(5),
                            "text": active.then_some("Coffee")
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/brb/start",
                put(|State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                    let mins = body["time"].as_i64().unwrap_or(5);
                    *f.brb_active.lock().await = true;
                    *f.brb_ends_at.lock().await =
                        Some(Utc::now() + chrono::Duration::minutes(mins));
                    Json(json!({ "data": { "success": true } }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/brb/stop",
                put(|State(f): State<FakeTwir>| async move {
                    *f.brb_active.lock().await = false;
                    *f.brb_ends_at.lock().await = None;
                    Json(json!({ "data": { "success": true } }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/tts",
                get(|State(f): State<FakeTwir>| async move {
                    Json(json!({
                        "data": {
                            "enabled": *f.tts_enabled.lock().await,
                            "voice": "en-US",
                            "pitch": 50,
                            "rate": 50,
                            "volume": *f.tts_volume.lock().await,
                            "read_chat_messages": *f.tts_auto_read.lock().await,
                            "read_chat_messages_nicknames": false
                        }
                    }))
                })
                .patch(|State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                    if let Some(en) = body.get("enabled").and_then(Value::as_bool) {
                        *f.tts_enabled.lock().await = en;
                    }
                    if let Some(ar) = body.get("read_chat_messages").and_then(Value::as_bool) {
                        *f.tts_auto_read.lock().await = ar;
                    }
                    if let Some(vol) = body.get("volume").and_then(Value::as_i64) {
                        *f.tts_volume.lock().await = vol as i32;
                    }
                    Json(json!({
                        "data": {
                            "enabled": *f.tts_enabled.lock().await,
                            "voice": "en-US",
                            "pitch": 50,
                            "rate": 50,
                            "volume": *f.tts_volume.lock().await,
                            "read_chat_messages": *f.tts_auto_read.lock().await,
                            "read_chat_messages_nicknames": false
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/donation-goal",
                get(|State(f): State<FakeTwir>| async move {
                    let cur = *f.goal_current.lock().await;
                    Json(json!({
                        "data": {
                            "goal": {
                                "id": "goal-1",
                                "title": "New Mic",
                                "currency": "USD",
                                "target_amount": "100",
                                "current_amount": format!("{cur:.0}"),
                                "target_amount_minor": 10000,
                                "current_amount_minor": (cur * 100.0) as i64,
                                "progress": cur / 100.0,
                                "status": "ACTIVE",
                                "ends_at": null
                            }
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/donation-goal/goal-1/progress",
                post(|State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                    let amount: f64 = body["amount"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
                    let mut cur = f.goal_current.lock().await;
                    match body["mode"].as_str() {
                        Some("ADD") => *cur += amount,
                        Some("SUBTRACT") => *cur = (*cur - amount).max(0.0),
                        Some("SET") => *cur = amount,
                        _ => {}
                    }
                    let val = *cur;
                    Json(json!({
                        "data": {
                            "id": "goal-1",
                            "title": "New Mic",
                            "currency": "USD",
                            "target_amount": "100",
                            "current_amount": format!("{val:.0}"),
                            "target_amount_minor": 10000,
                            "current_amount_minor": (val * 100.0) as i64,
                            "progress": val / 100.0,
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
                            "title": "Thanks!",
                            "subtitle": "See you soon"
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/overlays/end-credits/roll",
                post(|State(f): State<FakeTwir>| async move {
                    *f.credits_rolls.lock().await += 1;
                    Json(json!({ "data": { "success": true } }))
                }),
            )
            .route(
                "/api/v1/alert-boxes/box-1",
                get(|State(f): State<FakeTwir>| async move {
                    let enabled = *f.alert_box_enabled.lock().await;
                    Json(json!({
                        "data": {
                            "box": {
                                "id": "box-1",
                                "name": "Main Alerts",
                                "enabled": enabled,
                                "revision": 3
                            },
                            "alerts": []
                        }
                    }))
                })
                .patch(|State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                    let enabled = body["enabled"].as_bool().unwrap_or(true);
                    *f.alert_box_enabled.lock().await = enabled;
                    Json(json!({
                        "data": {
                            "id": "box-1",
                            "name": "Main Alerts",
                            "enabled": enabled,
                            "revision": 4
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/alert-boxes/box-1/preview",
                post(|State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                    let ev = body["event_type"].as_str().unwrap_or("FOLLOW").to_owned();
                    f.alert_previews.lock().await.push(ev.clone());
                    Json(json!({
                        "data": {
                            "box_id": "box-1",
                            "alert_id": "alert-1",
                            "event_type": ev,
                            "matched_variation_id": null,
                            "delivered_to_overlay": true
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/channels/stream-info",
                patch(|State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                    if let Some(t) = body.get("title").and_then(Value::as_str) {
                        *f.stream_title.lock().await = t.to_owned();
                    }
                    if let Some(c) = body.get("category_id").and_then(Value::as_str) {
                        *f.stream_category_id.lock().await = c.to_owned();
                    }
                    Json(json!({ "data": { "success": true } }))
                }),
            )
            .route(
                "/api/v1/dashboard/stats",
                get(|State(f): State<FakeTwir>| async move {
                    let title = f.stream_title.lock().await.clone();
                    let cat_id = f.stream_category_id.lock().await.clone();
                    Json(json!({
                        "data": {
                            "stream_category_id": cat_id,
                            "stream_category_name": "Just Chatting",
                            "stream_viewers": 120,
                            "stream_started_at": Utc::now() - chrono::Duration::minutes(95),
                            "stream_title": title,
                            "stream_chat_messages": 50,
                            "followers": 500,
                            "used_emotes": 10,
                            "requested_songs": 1,
                            "subs": 9
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/giveaways/gw-1",
                get(|State(f): State<FakeTwir>| async move {
                    let running = *f.giveaway_running.lock().await;
                    Json(json!({
                        "data": {
                            "id": "gw-1",
                            "type": "KEYWORD",
                            "keyword": "!join",
                            "started_at": running.then_some(Utc::now()),
                            "stopped_at": None::<DateTime<Utc>>
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/giveaways/gw-1/participants",
                get(|| async {
                    Json(json!({
                        "data": [
                            { "id": "p1", "user_id": "u1", "user_login": "alice", "display_name": "Alice", "is_winner": false, "giveaway_id": "gw-1" }
                        ]
                    }))
                }),
            )
            .route(
                "/api/v1/giveaways/gw-1/start",
                post(|State(f): State<FakeTwir>| async move {
                    *f.giveaway_running.lock().await = true;
                    Json(json!({
                        "data": {
                            "id": "gw-1",
                            "type": "KEYWORD",
                            "keyword": "!join",
                            "started_at": Utc::now(),
                            "stopped_at": null
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/giveaways/gw-1/stop",
                post(|State(f): State<FakeTwir>| async move {
                    *f.giveaway_running.lock().await = false;
                    Json(json!({
                        "data": {
                            "id": "gw-1",
                            "type": "KEYWORD",
                            "keyword": "!join",
                            "started_at": Utc::now(),
                            "stopped_at": Utc::now()
                        }
                    }))
                }),
            )
            .route(
                "/api/v1/giveaways/gw-1/choose-winners",
                post(|| async {
                    Json(json!({
                        "data": [{ "display_name": "Alice", "user_id": "u1", "user_login": "alice" }]
                    }))
                }),
            )
            .route(
                "/api/v1/keywords",
                get(|State(f): State<FakeTwir>| async move {
                    let en = *f.keyword_enabled.lock().await;
                    Json(json!({
                        "data": [{
                            "id": "kw-1",
                            "text": "hello",
                            "response": "hi!",
                            "enabled": en,
                            "cooldown": 5,
                            "is_reply": true,
                            "is_regular_expression": false,
                            "usage_count": 3,
                            "roles_ids": [],
                            "platforms": ["TWITCH"]
                        }]
                    }))
                }),
            )
            .route(
                "/api/v1/keywords/kw-1",
                patch(|State(f): State<FakeTwir>, Json(body): Json<Value>| async move {
                    let en = body["enabled"].as_bool().unwrap_or(false);
                    *f.keyword_enabled.lock().await = en;
                    Json(json!({
                        "data": {
                            "id": "kw-1",
                            "text": "hello",
                            "response": "hi!",
                            "enabled": en,
                            "cooldown": 5,
                            "is_reply": true,
                            "is_regular_expression": false,
                            "usage_count": 3,
                            "roles_ids": [],
                            "platforms": ["TWITCH"]
                        }
                    }))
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
                "/api/v1/song-requests/queue",
                get(|| async { Json(json!({ "data": [] })) }),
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
        let config = ConfigStore::load_or_default(tmp.keep().join("config.json")).unwrap();
        config
            .update(|c| c.api_base_url = origin.clone())
            .await
            .unwrap();
        let storage = Arc::new(MemoryTokenStorage::with_initial(TokenSet {
            access_token: "tok".into(),
            refresh_token: "rt".into(),
            expires_at: Utc::now() + chrono::Duration::hours(1),
            scope: "overlays:edit variables:edit song_requests:edit alerts:edit giveaways:edit dashboard:edit keywords:edit".into(),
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
        let fake = FakeTwir::default();
        let engine = spawn_engine(fake.clone()).await;

        // 1. BRB short press starts with countdown, long press stops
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
        assert!(engine.has_active_brb().await);
        assert!(*fake.brb_active.lock().await);
        assert!(st.vars["brb.remaining"].contains(':'));

        let st = engine
            .handle_event("slot-brb", &brb_cfg, SlotEvent::LongPress)
            .await
            .unwrap();
        assert_eq!(st.state, ButtonStateKind::Idle);
        assert!(!engine.has_active_brb().await);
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

    #[tokio::test]
    async fn executes_mr577_tts_goal_credits_alerts_stream_info_giveaway_and_keyword() {
        let fake = FakeTwir::default();
        let engine = spawn_engine(fake.clone()).await;

        // 1. TTS: short press toggles enabled, long press toggles auto-read, dial adjusts volume
        let tts_cfg = SlotConfig {
            action: ActionConfig::TtsControl {
                mode: TtsControlMode::ToggleEnabled,
                volume_step: 10,
                long_press_mode: Some(TtsControlMode::ToggleAutoRead),
            },
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-tts", &tts_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.is_on, Some(false));
        assert!(!*fake.tts_enabled.lock().await);

        let _ = engine
            .handle_event("slot-tts", &tts_cfg, SlotEvent::LongPress)
            .await
            .unwrap();
        assert!(*fake.tts_auto_read.lock().await);

        let st = engine
            .handle_event(
                "slot-tts",
                &tts_cfg,
                SlotEvent::DialRotate {
                    ticks: 2,
                    pressed: false,
                },
            )
            .await
            .unwrap();
        assert_eq!(st.primary_value.as_deref(), Some("80%"));
        assert_eq!(*fake.tts_volume.lock().await, 80);

        // 2. Donation Goal: short press +10, long press -10, dial +20
        let goal_cfg = SlotConfig {
            action: ActionConfig::DonationGoal {
                step: "10".into(),
                long_press_subtracts: true,
            },
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-goal", &goal_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.vars["goal.current"], "35");
        assert_eq!(st.vars["goal.percent"], "35%");

        let st = engine
            .handle_event("slot-goal", &goal_cfg, SlotEvent::LongPress)
            .await
            .unwrap();
        assert_eq!(st.vars["goal.current"], "25");

        let st = engine
            .handle_event(
                "slot-goal",
                &goal_cfg,
                SlotEvent::DialRotate {
                    ticks: 2,
                    pressed: false,
                },
            )
            .await
            .unwrap();
        assert_eq!(st.vars["goal.current"], "45");

        // 3. End Credits roll
        let credits_cfg = SlotConfig {
            action: ActionConfig::EndCredits,
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-credits", &credits_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.state, ButtonStateKind::Active);
        assert_eq!(st.vars["credits.status"], "ROLLING");
        assert_eq!(*fake.credits_rolls.lock().await, 1);

        // 4. Alert Box: short press mutes, long press fires preview
        let alert_cfg = SlotConfig {
            action: ActionConfig::AlertBox {
                alert_box_id: "box-1".into(),
                alert_box_name: "Main Alerts".into(),
                mode: AlertBoxMode::ToggleEnabled,
                event_type: "DONATE".into(),
                long_press_preview: true,
            },
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-alert", &alert_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.is_on, Some(false));
        assert_eq!(st.vars["alertbox.status"], "MUTED");

        let st = engine
            .handle_event("slot-alert", &alert_cfg, SlotEvent::LongPress)
            .await
            .unwrap();
        assert_eq!(st.vars["alertbox.status"], "SENT DONATE");
        assert_eq!(fake.alert_previews.lock().await.as_slice(), ["DONATE"]);

        // 5. Stream Info Preset: apply + refresh detects active match
        let stream_cfg = SlotConfig {
            action: ActionConfig::StreamInfoPreset {
                platform: StreamPlatform::Twitch,
                title: "Coding Rust!".into(),
                category_id: "509658".into(),
                category_name: "Just Chatting".into(),
            },
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-stream", &stream_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.state, ButtonStateKind::Active);
        assert_eq!(*fake.stream_title.lock().await, "Coding Rust!");

        let refreshed = engine.refresh_slot("slot-stream", &stream_cfg).await;
        assert_eq!(refreshed.state, ButtonStateKind::Active);
        assert_eq!(refreshed.vars["stream.status"], "ACTIVE");

        // 6. Giveaway: short press starts, realtime participant increments count, long press picks winner
        let gw_cfg = SlotConfig {
            action: ActionConfig::Giveaway {
                giveaway_id: "gw-1".into(),
                giveaway_name: "!join".into(),
                mode: GiveawayMode::ToggleStartStop,
                long_press_choose_winner: true,
            },
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-gw", &gw_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.state, ButtonStateKind::Active);
        assert!(*fake.giveaway_running.lock().await);

        let refreshed = engine.refresh_slot("slot-gw", &gw_cfg).await;
        assert_eq!(refreshed.vars["giveaway.participants"], "1");

        engine
            .apply_realtime_event(&RealtimeEvent::GiveawayParticipant {
                giveaway_id: "gw-1".into(),
                user_id: "u2".into(),
                user_login: "bob".into(),
                user_display_name: "Bob".into(),
                is_winner: false,
            })
            .await;
        let live_st = engine
            .sync_slot_from_live("slot-gw", &gw_cfg)
            .await
            .expect("live giveaway state");
        assert_eq!(live_st.vars["giveaway.participants"], "2");

        let st = engine
            .handle_event("slot-gw", &gw_cfg, SlotEvent::LongPress)
            .await
            .unwrap();
        assert_eq!(st.vars["giveaway.winner"], "Alice");

        // 7. Keyword toggle via ToggleResource
        let kw_cfg = SlotConfig {
            action: ActionConfig::ToggleResource {
                target_kind: ToggleTargetKind::Keyword,
                target_id: "kw-1".into(),
                target_name: "hello".into(),
            },
            ..Default::default()
        };
        let st = engine
            .handle_event("slot-kw", &kw_cfg, SlotEvent::ShortPress)
            .await
            .unwrap();
        assert_eq!(st.is_on, Some(false));
        assert!(!*fake.keyword_enabled.lock().await);
    }
}
