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
use twir_deck_render::ButtonRenderer;
use twir_deck_server::{ServerNotification, start_server};

use crate::actions::{
    BotToggleAction, BrbAction, CustomApiAction, DashboardStatsAction, DudesSafeModeAction,
    PluginRuntime, SongRequestsAction, ToggleResourceAction, VariableAction,
};
use crate::presets::ALL_ACTION_UUIDS;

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
    let client = TwirClient::new(http, config.clone(), oauth);
    let engine = ActionEngine::new(client.clone());
    let renderer = ButtonRenderer::new();

    let server = start_server(
        config.clone(),
        client,
        engine.clone(),
        renderer.clone(),
    )
    .await
    .context("failed to start embedded Web Configurator server")?;

    tracing::info!(url = %server.base_url, "Twir Stream Deck Studio server listening");

    if studio_only {
        println!("Twir Stream Deck Studio running at {}", server.base_url);
        tokio::signal::ctrl_c().await?;
        return Ok(());
    }

    let app_cfg = config.get().await;
    let runtime = PluginRuntime::new(
        config.clone(),
        engine,
        renderer,
        app_cfg.long_press_ms,
        server.base_url.clone(),
    );

    openaction::register_action(BrbAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(SongRequestsAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(DudesSafeModeAction {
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
    openaction::register_action(CustomApiAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(DashboardStatsAction {
        runtime: runtime.clone(),
    })
    .await;
    openaction::register_action(BotToggleAction {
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
                    if let Some(instance) = openaction::get_instance(slot_id.clone()).await {
                        let _ = instance.set_settings(config.as_ref()).await;
                        let _ = rt_notify.sync_instance(&instance, true).await;
                    }
                }
                Ok(ServerNotification::AuthChanged | ServerNotification::ConfigChanged) => {
                    refresh_all_visible(&rt_notify, true).await;
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    refresh_all_visible(&rt_notify, false).await;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    // Periodic live state polling loop (hash-deduplicated via SlotFrameCache).
    let rt_poll = runtime.clone();
    tokio::spawn(async move {
        loop {
            let interval_ms = rt_poll.config.get().await.poll_interval_ms.clamp(1000, 60_000);
            tokio::time::sleep(Duration::from_millis(interval_ms)).await;
            refresh_all_visible(&rt_poll, false).await;
        }
    });

    openaction::run(args)
        .await
        .context("OpenAction event loop terminated with error")
}

async fn refresh_all_visible(runtime: &PluginRuntime, force: bool) {
    for &uuid in ALL_ACTION_UUIDS {
        let instances = openaction::visible_instances(uuid).await;
        for instance in instances {
            if let Err(err) = runtime.sync_instance(&instance, force).await {
                tracing::debug!(slot = %instance.instance_id, error = %err, "background sync skipped");
            }
        }
    }
}
