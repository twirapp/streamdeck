//! Twir Stream Deck OpenAction / Elgato Stream Deck `.sdPlugin` native binary.
//!
//! Run normally by OpenDeck / Stream Deck (`-port`, `-pluginUUID`, `-registerEvent`, `-info`),
//! or run with `--studio` to launch the standalone Web Configurator & Virtual Web Deck.

mod actions;
mod presets;

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use tracing_subscriber::EnvFilter;
use twir_deck_core::api::TwirClient;
use twir_deck_core::config::{ConfigStore, default_config_dir};
use twir_deck_core::executor::ActionEngine;
use twir_deck_core::oauth::{AtomicFileTokenStorage, OAuthManager};
use twir_deck_core::realtime::{RealtimeEvent, RealtimeHandle};
use twir_deck_render::ButtonRenderer;
use twir_deck_server::{ServerNotification, start_server};

use crate::actions::{
    AlertBoxAction, BrbAction, CustomApiAction, DashboardStatsAction, DonationGoalAction,
    DudesSafeModeAction, EndCreditsAction, GiveawayAction, PluginRuntime, SongRequestsAction,
    StreamInfoPresetAction, ToggleResourceAction, TtsControlAction, VariableAction,
};
use crate::presets::{
    ALL_ACTION_UUIDS, UUID_BRB, UUID_DASHBOARD_STATS, UUID_DONATION_GOAL, UUID_GIVEAWAY,
    UUID_SONG_REQUESTS, UUID_STREAM_INFO, UUID_TTS,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let args: Vec<String> = std::env::args().collect();
    let studio_only = args.iter().any(|a| a == "--studio");

    let config_dir = default_config_dir();
    let config = ConfigStore::load_or_default(config_dir.join("config.json"))
        .context("failed to load plugin config")?;
    let storage = Arc::new(AtomicFileTokenStorage::new(config_dir.join("tokens.json")));

    let http = reqwest::Client::builder()
        .user_agent(format!("twir-streamdeck/{}", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(15))
        .build()
        .context("failed to construct HTTP client")?;

    let oauth = OAuthManager::new(http.clone(), config.clone(), storage)
        .await
        .context("failed to initialize OAuth manager")?;
    let realtime = RealtimeHandle::spawn(config.clone(), oauth.clone());
    let client = TwirClient::new(http, config.clone(), oauth);
    let engine = ActionEngine::new(client.clone());
    let renderer = ButtonRenderer::new();

    let server = start_server(
        config.clone(),
        client,
        engine.clone(),
        renderer.clone(),
        Some(realtime.clone()),
    )
    .await
    .context("failed to start embedded Web Configurator server")?;

    tracing::info!(url = %server.base_url, "Twir Stream Deck Studio server listening");

    if studio_only {
        println!("Twir Stream Deck Studio running at {}", server.base_url);
        tokio::signal::ctrl_c().await?;
        realtime.shutdown();
        return Ok(());
    }

    let app_cfg = config.get().await;
    let runtime = PluginRuntime::new(
        config.clone(),
        engine,
        renderer,
        realtime.clone(),
        app_cfg.long_press_ms,
        server.base_url.clone(),
    );

    openaction::register_action(DashboardStatsAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(BrbAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(SongRequestsAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(TtsControlAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(StreamInfoPresetAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(DonationGoalAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(EndCreditsAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(AlertBoxAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(GiveawayAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(ToggleResourceAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(VariableAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(DudesSafeModeAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(CustomApiAction {
        runtime: runtime.clone(),
    })
    .await;

    // Subscribe to notifications from the embedded Web Configurator to push live edits immediately.
    let mut rx = server.notifications.subscribe();
    let rt_notify = runtime.clone();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(ServerNotification::SlotUpdated { slot_id, config }) => {
                    rt_notify.sync_realtime_topics().await;
                    if let Some(instance) = openaction::get_instance(slot_id.clone()).await {
                        let _ = instance.set_settings(config.as_ref()).await;
                        let _ = rt_notify.sync_instance(&instance, true).await;
                    }
                }
                Ok(ServerNotification::AuthChanged | ServerNotification::ConfigChanged) => {
                    rt_notify.engine.clear_live_cache().await;
                    rt_notify.sync_realtime_topics().await;
                    rt_notify.realtime.reconnect();
                    refresh_all_visible(&rt_notify, true, true).await;
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    refresh_all_visible(&rt_notify, false, false).await;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    // Dispatch live GraphQL WebSocket subscription events immediately to visible buttons.
    let mut rt_rx = realtime.subscribe();
    let rt_live = runtime.clone();
    tokio::spawn(async move {
        loop {
            match rt_rx.recv().await {
                Ok(ev) => {
                    rt_live.engine.apply_realtime_event(&ev).await;
                    match &ev {
                        RealtimeEvent::Connected => {
                            // Hydrate all live-subscribed slots via REST once per (re)connect
                            // so initial snapshots (e.g. BRB ends_at, TTS, Goal) are accurate.
                            refresh_uuids(
                                &rt_live,
                                &[
                                    UUID_BRB,
                                    UUID_DASHBOARD_STATS,
                                    UUID_STREAM_INFO,
                                    UUID_TTS,
                                    UUID_DONATION_GOAL,
                                    UUID_SONG_REQUESTS,
                                    UUID_GIVEAWAY,
                                ],
                                false,
                                true,
                            )
                            .await;
                        }
                        RealtimeEvent::Disconnected { .. } => {}
                        RealtimeEvent::DashboardStats(_) => {
                            render_live_uuids(&rt_live, &[UUID_DASHBOARD_STATS, UUID_STREAM_INFO])
                                .await;
                        }
                        RealtimeEvent::BrbStarted { .. } | RealtimeEvent::BrbStopped => {
                            render_live_uuids(&rt_live, &[UUID_BRB]).await;
                        }
                        RealtimeEvent::TtsUpdated(_) => {
                            render_live_uuids(&rt_live, &[UUID_TTS]).await;
                        }
                        RealtimeEvent::DonationGoalUpdated(_) => {
                            render_live_uuids(&rt_live, &[UUID_DONATION_GOAL]).await;
                        }
                        RealtimeEvent::NowPlayingTrack(_)
                        | RealtimeEvent::SongPlaybackState(_)
                        | RealtimeEvent::SongQueueUpdated(_) => {
                            render_live_uuids(&rt_live, &[UUID_SONG_REQUESTS]).await;
                        }
                        RealtimeEvent::GiveawayParticipant { .. } => {
                            render_live_uuids(&rt_live, &[UUID_GIVEAWAY]).await;
                        }
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    refresh_all_visible(&rt_live, false, true).await;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    // 1-second local countdown tick for active BRB timers (zero network I/O).
    let rt_brb_tick = runtime.clone();
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            if rt_brb_tick.engine.has_active_brb().await {
                render_live_uuids(&rt_brb_tick, &[UUID_BRB]).await;
            }
        }
    });

    // Periodic REST polling loop (skips slots already covered by live GraphQL WS subscriptions).
    let rt_poll = runtime.clone();
    tokio::spawn(async move {
        loop {
            let interval_ms = rt_poll
                .config
                .get()
                .await
                .poll_interval_ms
                .clamp(1000, 60_000);
            tokio::time::sleep(Duration::from_millis(interval_ms)).await;
            refresh_all_visible(&rt_poll, false, false).await;
        }
    });

    let res = openaction::run(args)
        .await
        .context("OpenAction event loop terminated with error");
    realtime.shutdown();
    res
}

async fn render_live_uuids(runtime: &PluginRuntime, uuids: &[&'static str]) {
    for &uuid in uuids {
        for instance in openaction::visible_instances(uuid).await {
            if let Err(err) = runtime.sync_instance_from_live(&instance, false).await {
                tracing::debug!(slot = %instance.instance_id, error = %err, "live render skipped");
            }
        }
    }
}

async fn refresh_uuids(
    runtime: &PluginRuntime,
    uuids: &[&'static str],
    force: bool,
    ignore_realtime: bool,
) {
    for &uuid in uuids {
        for instance in openaction::visible_instances(uuid).await {
            if !ignore_realtime {
                let slot_cfg = runtime.slot_config_for(&instance).await;
                if runtime.is_slot_covered_by_realtime(&slot_cfg).await {
                    // Refresh live-derived timers (e.g. stream uptime) locally without REST.
                    let _ = runtime.sync_instance_from_live(&instance, false).await;
                    continue;
                }
            }
            if let Err(err) = runtime.sync_instance(&instance, force).await {
                tracing::debug!(slot = %instance.instance_id, error = %err, "background sync skipped");
            }
        }
    }
}

async fn refresh_all_visible(runtime: &PluginRuntime, force: bool, ignore_realtime: bool) {
    refresh_uuids(runtime, ALL_ACTION_UUIDS, force, ignore_realtime).await;
}
