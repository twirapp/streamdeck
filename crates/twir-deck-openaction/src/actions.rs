//! OpenAction `Action` implementations backed by the shared `twir-deck-core` engine.

use std::sync::Arc;
use std::time::{Duration, Instant};

use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use twir_deck_core::config::ConfigStore;
use twir_deck_core::executor::ActionEngine;
use twir_deck_core::slot::{
    ButtonRenderInput, PressDetector, SlotCapabilities, SlotConfig, SlotEvent, SlotFrameCache,
    SlotRuntimeState,
};
use twir_deck_render::ButtonRenderer;

use crate::presets::{
    UUID_BOT_TOGGLE, UUID_BRB, UUID_CUSTOM_API, UUID_DASHBOARD_STATS, UUID_DUDES_SAFE_MODE,
    UUID_SONG_REQUESTS, UUID_TOGGLE, UUID_VARIABLE, default_config_for_uuid,
};

/// Shared runtime state injected into every OpenAction handler.
#[derive(Clone)]
pub struct PluginRuntime {
    pub config: ConfigStore,
    pub engine: ActionEngine,
    pub renderer: ButtonRenderer,
    pub frame_cache: Arc<Mutex<SlotFrameCache>>,
    pub press_detector: Arc<Mutex<PressDetector>>,
    pub configurator_base_url: String,
}

impl PluginRuntime {
    pub fn new(
        config: ConfigStore,
        engine: ActionEngine,
        renderer: ButtonRenderer,
        long_press_ms: u64,
        configurator_base_url: String,
    ) -> Self {
        Self {
            config,
            engine,
            renderer,
            frame_cache: Arc::new(Mutex::new(SlotFrameCache::default())),
            press_detector: Arc::new(Mutex::new(PressDetector::new(Duration::from_millis(
                long_press_ms,
            )))),
            configurator_base_url,
        }
    }

    /// Resolves the `SlotConfig` for an OpenAction instance, preferring persisted config
    /// (edited via Web Configurator), falling back to OpenDeck settings or the action's default preset.
    pub async fn ensure_slot_config(&self, instance: &Instance, raw_settings: &Value) -> SlotConfig {
        let existing = self.config.get().await.slots.get(&instance.instance_id).cloned();
        if let Some(cfg) = existing {
            return cfg;
        }

        let parsed = serde_json::from_value::<SlotConfig>(raw_settings.clone())
            .ok()
            .unwrap_or_else(|| default_config_for_uuid(&instance.action_uuid));

        let _ = self
            .config
            .update(|c| {
                c.slots
                    .entry(instance.instance_id.clone())
                    .or_insert_with(|| parsed.clone());
            })
            .await;

        parsed
    }

    /// Renders `slot_cfg` + `runtime` and pushes the PNG frame to the host only if changed.
    pub async fn push_frame(
        &self,
        instance: &Instance,
        slot_cfg: &SlotConfig,
        runtime: SlotRuntimeState,
        force: bool,
    ) -> OpenActionResult<()> {
        let input = ButtonRenderInput {
            visual: slot_cfg.visual.clone(),
            runtime,
            capabilities: SlotCapabilities {
                pixel_size: 144,
                supports_dial: instance.controller.eq_ignore_ascii_case("encoder"),
                image_format: twir_deck_core::slot::ImageFormat::Png,
            },
        };

        let frame = match self.renderer.render(&input) {
            Ok(f) => f,
            Err(err) => {
                tracing::warn!(slot = %instance.instance_id, error = %err, "failed to render button");
                return Ok(());
            }
        };

        let should_push = {
            let mut cache = self.frame_cache.lock().await;
            if force {
                cache.invalidate(&instance.instance_id);
            }
            cache.should_push(&instance.instance_id, frame.hash)
        };

        if should_push {
            // Clear native title so our rendered SVG typography isn't obscured.
            let _ = instance.set_title(Some(""), None).await;
            instance.set_image(Some(frame.data_uri), None).await?;
        }

        Ok(())
    }

    /// Polls live Twir state for `instance` and pushes a fresh frame if needed.
    pub async fn sync_instance(&self, instance: &Instance, force: bool) -> OpenActionResult<()> {
        let slot_cfg = match self
            .config
            .get()
            .await
            .slots
            .get(&instance.instance_id)
            .cloned()
        {
            Some(c) => c,
            None => default_config_for_uuid(&instance.action_uuid),
        };
        let runtime = self
            .engine
            .refresh_slot(&instance.instance_id, &slot_cfg)
            .await;
        self.push_frame(instance, &slot_cfg, runtime, force).await
    }

    /// Sends current plugin status and configurator URL to the Property Inspector.
    pub async fn notify_pi(&self, instance: &Instance) -> OpenActionResult<()> {
        let auth = self.engine.client().oauth().status().await;
        let cfg = self.config.get().await;
        let slot_cfg = cfg
            .slots
            .get(&instance.instance_id)
            .cloned()
            .unwrap_or_else(|| default_config_for_uuid(&instance.action_uuid));

        let url = format!(
            "{}/?slot={}",
            self.configurator_base_url, instance.instance_id
        );

        instance
            .send_to_property_inspector(json!({
                "type": "status",
                "authenticated": auth.authenticated,
                "apiBaseUrl": cfg.api_base_url,
                "activeChannelId": cfg.active_channel_id,
                "configuratorUrl": url,
                "slotId": instance.instance_id,
                "slotConfig": slot_cfg,
            }))
            .await
    }

    async fn handle_will_appear(&self, instance: &Instance, settings: &Value) -> OpenActionResult<()> {
        let slot_cfg = self.ensure_slot_config(instance, settings).await;
        let runtime = self
            .engine
            .refresh_slot(&instance.instance_id, &slot_cfg)
            .await;
        self.push_frame(instance, &slot_cfg, runtime, true).await?;
        let _ = self.notify_pi(instance).await;
        Ok(())
    }

    async fn handle_will_disappear(&self, instance: &Instance) -> OpenActionResult<()> {
        self.frame_cache.lock().await.invalidate(&instance.instance_id);
        Ok(())
    }

    async fn handle_key_down(&self, instance: &Instance) -> OpenActionResult<()> {
        self.press_detector
            .lock()
            .await
            .on_key_down(&instance.instance_id, Instant::now());
        Ok(())
    }

    async fn handle_key_up(&self, instance: &Instance, settings: &Value) -> OpenActionResult<()> {
        let event = self
            .press_detector
            .lock()
            .await
            .on_key_up(&instance.instance_id, Instant::now());
        self.execute_and_render(instance, settings, event).await
    }

    async fn handle_dial_rotate(
        &self,
        instance: &Instance,
        settings: &Value,
        ticks: i16,
        pressed: bool,
    ) -> OpenActionResult<()> {
        self.execute_and_render(instance, settings, SlotEvent::DialRotate { ticks, pressed })
            .await
    }

    async fn handle_dial_down(&self, instance: &Instance, settings: &Value) -> OpenActionResult<()> {
        self.execute_and_render(instance, settings, SlotEvent::DialPress)
            .await
    }

    async fn handle_did_receive_settings(
        &self,
        instance: &Instance,
        settings: &Value,
    ) -> OpenActionResult<()> {
        if let Ok(parsed) = serde_json::from_value::<SlotConfig>(settings.clone()) {
            let _ = self
                .config
                .update(|c| {
                    c.slots.insert(instance.instance_id.clone(), parsed.clone());
                })
                .await;
            let runtime = self
                .engine
                .refresh_slot(&instance.instance_id, &parsed)
                .await;
            self.push_frame(instance, &parsed, runtime, true).await?;
        }
        Ok(())
    }

    async fn handle_send_to_plugin(
        &self,
        instance: &Instance,
        payload: &Value,
    ) -> OpenActionResult<()> {
        let cmd = payload
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or("");
        match cmd {
            "openConfigurator" => {
                let url = format!(
                    "{}/?slot={}",
                    self.configurator_base_url, instance.instance_id
                );
                openaction::open_url(url).await?;
            }
            "getStatus" => {
                self.notify_pi(instance).await?;
            }
            "quickLabel" => {
                if let Some(label) = payload.get("label").and_then(Value::as_str) {
                    let mut cfg = self
                        .config
                        .get()
                        .await
                        .slots
                        .get(&instance.instance_id)
                        .cloned()
                        .unwrap_or_else(|| default_config_for_uuid(&instance.action_uuid));
                    cfg.visual.label = label.to_owned();
                    let _ = self
                        .config
                        .update(|c| {
                            c.slots.insert(instance.instance_id.clone(), cfg.clone());
                        })
                        .await;
                    let runtime = self.engine.get_runtime(&instance.instance_id).await;
                    self.push_frame(instance, &cfg, runtime, true).await?;
                    let _ = instance.set_settings(&cfg).await;
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn execute_and_render(
        &self,
        instance: &Instance,
        settings: &Value,
        event: SlotEvent,
    ) -> OpenActionResult<()> {
        let slot_cfg = self.ensure_slot_config(instance, settings).await;
        match self
            .engine
            .handle_event(&instance.instance_id, &slot_cfg, event)
            .await
        {
            Ok(runtime) => {
                self.push_frame(instance, &slot_cfg, runtime, false).await?;
            }
            Err(err) => {
                tracing::warn!(slot = %instance.instance_id, error = %err, "Twir action execution failed");
                let runtime = self.engine.get_runtime(&instance.instance_id).await;
                self.push_frame(instance, &slot_cfg, runtime, false).await?;
                let _ = instance.show_alert().await;
            }
        }
        Ok(())
    }
}

macro_rules! define_twir_action {
    ($struct_name:ident, $uuid:expr) => {
        pub struct $struct_name {
            pub runtime: PluginRuntime,
        }

        #[async_trait]
        impl Action for $struct_name {
            const UUID: &'static str = $uuid;
            type Settings = Value;

            async fn will_appear(
                &self,
                instance: &Instance,
                settings: &Self::Settings,
            ) -> OpenActionResult<()> {
                self.runtime.handle_will_appear(instance, settings).await
            }

            async fn will_disappear(
                &self,
                instance: &Instance,
                _settings: &Self::Settings,
            ) -> OpenActionResult<()> {
                self.runtime.handle_will_disappear(instance).await
            }

            async fn key_down(
                &self,
                instance: &Instance,
                _settings: &Self::Settings,
            ) -> OpenActionResult<()> {
                self.runtime.handle_key_down(instance).await
            }

            async fn key_up(
                &self,
                instance: &Instance,
                settings: &Self::Settings,
            ) -> OpenActionResult<()> {
                self.runtime.handle_key_up(instance, settings).await
            }

            async fn dial_rotate(
                &self,
                instance: &Instance,
                settings: &Self::Settings,
                ticks: i16,
                pressed: bool,
            ) -> OpenActionResult<()> {
                self.runtime
                    .handle_dial_rotate(instance, settings, ticks, pressed)
                    .await
            }

            async fn dial_down(
                &self,
                instance: &Instance,
                settings: &Self::Settings,
            ) -> OpenActionResult<()> {
                self.runtime.handle_dial_down(instance, settings).await
            }

            async fn did_receive_settings(
                &self,
                instance: &Instance,
                settings: &Self::Settings,
            ) -> OpenActionResult<()> {
                self.runtime
                    .handle_did_receive_settings(instance, settings)
                    .await
            }

            async fn property_inspector_did_appear(
                &self,
                instance: &Instance,
                _settings: &Self::Settings,
            ) -> OpenActionResult<()> {
                self.runtime.notify_pi(instance).await
            }

            async fn send_to_plugin(
                &self,
                instance: &Instance,
                _settings: &Self::Settings,
                payload: &Value,
            ) -> OpenActionResult<()> {
                self.runtime.handle_send_to_plugin(instance, payload).await
            }
        }
    };
}

define_twir_action!(BrbAction, UUID_BRB);
define_twir_action!(SongRequestsAction, UUID_SONG_REQUESTS);
define_twir_action!(DudesSafeModeAction, UUID_DUDES_SAFE_MODE);
define_twir_action!(ToggleResourceAction, UUID_TOGGLE);
define_twir_action!(VariableAction, UUID_VARIABLE);
define_twir_action!(CustomApiAction, UUID_CUSTOM_API);
define_twir_action!(DashboardStatsAction, UUID_DASHBOARD_STATS);
define_twir_action!(BotToggleAction, UUID_BOT_TOGGLE);
