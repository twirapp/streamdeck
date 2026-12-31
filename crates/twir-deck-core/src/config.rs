//! Persistent plugin configuration and Twir origin normalization.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use url::Url;

use crate::slot::SlotConfig;
use crate::{CoreError, Result};

/// Default production Twir instance URL.
pub const DEFAULT_API_BASE_URL: &str = "https://twir.app";

/// Default local HTTP configurator port (0 lets the OS assign one, or fixed default 38417).
pub const DEFAULT_LOCAL_SERVER_PORT: u16 = 38417;

/// Top-level user configuration persisted in `config.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Base origin of the Twir instance (e.g. `https://twir.app` or `http://localhost:3005`).
    #[serde(default = "default_api_base_url")]
    pub api_base_url: String,

    /// Public OAuth 2.1 client ID. If empty, dynamic client registration (`POST /api/oauth/register`)
    /// is used automatically on first login and cached here.
    #[serde(default)]
    pub client_id: Option<String>,

    /// Selected channel UUID sent via `X-Channel-ID` (None = authenticated user's own channel).
    #[serde(default)]
    pub active_channel_id: Option<String>,

    /// Preferred local port for the embedded Web Configurator server.
    #[serde(default = "default_local_server_port")]
    pub local_server_port: u16,

    /// Default long-press threshold in milliseconds.
    #[serde(default = "default_long_press_ms")]
    pub long_press_ms: u64,

    /// Background polling interval in milliseconds for live button state sync.
    #[serde(default = "default_poll_interval_ms")]
    pub poll_interval_ms: u64,

    /// Saved slot configurations keyed by slot ID (e.g. OpenAction context ID or virtual deck slot).
    #[serde(default, deserialize_with = "deserialize_slots_lenient")]
    pub slots: BTreeMap<String, SlotConfig>,
}

/// Deserializes `slots` while gracefully skipping entries whose action variant was removed
/// (for example legacy `bot_toggle` buttons from pre-0.2 configs) so startup never fails.
fn deserialize_slots_lenient<'de, D>(
    deserializer: D,
) -> std::result::Result<BTreeMap<String, SlotConfig>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = BTreeMap::<String, serde_json::Value>::deserialize(deserializer)?;
    let mut out = BTreeMap::new();
    for (slot_id, value) in raw {
        match serde_json::from_value::<SlotConfig>(value) {
            Ok(cfg) => {
                out.insert(slot_id, cfg);
            }
            Err(err) => {
                tracing::warn!(
                    slot_id = %slot_id,
                    error = %err,
                    "skipping unsupported or legacy slot config entry"
                );
            }
        }
    }
    Ok(out)
}

fn default_api_base_url() -> String {
    DEFAULT_API_BASE_URL.to_owned()
}

fn default_local_server_port() -> u16 {
    DEFAULT_LOCAL_SERVER_PORT
}

fn default_long_press_ms() -> u64 {
    550
}

fn default_poll_interval_ms() -> u64 {
    3500
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            api_base_url: default_api_base_url(),
            client_id: None,
            active_channel_id: None,
            local_server_port: default_local_server_port(),
            long_press_ms: default_long_press_ms(),
            poll_interval_ms: default_poll_interval_ms(),
            slots: BTreeMap::new(),
        }
    }
}

/// Normalized Twir endpoints derived from `api_base_url`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwirEndpoints {
    origin: String,
}

impl TwirEndpoints {
    /// Parses and normalizes any Twir base URL (stripping trailing slashes or `/api` suffix).
    pub fn from_base_url(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Config("api_base_url must not be empty".into()));
        }
        let parsed = Url::parse(trimmed)?;
        let scheme = parsed.scheme();
        if scheme != "https" && scheme != "http" {
            return Err(CoreError::Config(format!(
                "unsupported URL scheme '{scheme}', expected http or https"
            )));
        }
        let host = parsed
            .host_str()
            .ok_or_else(|| CoreError::Config("api_base_url must contain a host".into()))?;
        let origin = match parsed.port() {
            Some(port) => format!("{scheme}://{host}:{port}"),
            None => format!("{scheme}://{host}"),
        };
        Ok(Self { origin })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// OAuth 2.1 `resource` indicator for Twir REST API (`<origin>/api`).
    pub fn api_resource(&self) -> String {
        format!("{}/api", self.origin)
    }

    pub fn oauth_authorize_url(&self) -> String {
        format!("{}/api/oauth/authorize", self.origin)
    }

    pub fn oauth_token_url(&self) -> String {
        format!("{}/api/oauth/token", self.origin)
    }

    pub fn oauth_revoke_url(&self) -> String {
        format!("{}/api/oauth/revoke", self.origin)
    }

    pub fn oauth_register_url(&self) -> String {
        format!("{}/api/oauth/register", self.origin)
    }

    pub fn oauth_userinfo_url(&self) -> String {
        format!("{}/api/oauth/userinfo", self.origin)
    }

    /// Builds an API URL for a path like `/v1/events` or `/api/v1/events`.
    pub fn api_url(&self, path: &str) -> String {
        let clean = path.trim();
        if clean.starts_with("/api/") {
            format!("{}{}", self.origin, clean)
        } else if clean.starts_with('/') {
            format!("{}/api{}", self.origin, clean)
        } else {
            format!("{}/api/{}", self.origin, clean)
        }
    }

    /// GraphQL WebSocket endpoint (`wss://<host>/api/query` or `ws://<host>/api/query`)
    /// for `graphql-transport-ws` subscriptions.
    pub fn graphql_ws_url(&self) -> String {
        let ws_origin = if let Some(rest) = self.origin.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = self.origin.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            self.origin.clone()
        };
        format!("{ws_origin}/api/query")
    }
}

/// Resolves the platform-specific config directory for Twir Stream Deck.
pub fn default_config_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("TWIR_STREAMDECK_CONFIG_DIR")
        && !override_dir.trim().is_empty()
    {
        return PathBuf::from(override_dir);
    }
    if let Some(dirs) = ProjectDirs::from("app", "twir", "twir-streamdeck") {
        return dirs.config_dir().to_path_buf();
    }
    PathBuf::from(".twir-streamdeck")
}

/// Atomically writes bytes to `path` via a sibling temp file + fsync + rename.
/// On Unix, restricts file permissions to `0600`.
pub fn atomic_write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("state.json");
    let tmp_name = format!(".{file_name}.{}.tmp", uuid::Uuid::new_v4());
    let tmp_path = path.with_file_name(tmp_name);

    {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }

    std::fs::rename(&tmp_path, path)?;
    Ok(())
}

/// Thread-safe, persisted store for `AppConfig`.
#[derive(Clone)]
pub struct ConfigStore {
    path: PathBuf,
    state: Arc<RwLock<AppConfig>>,
}

impl ConfigStore {
    pub fn load_or_default(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        let config = if path.exists() {
            let raw = std::fs::read(&path)?;
            serde_json::from_slice(&raw)?
        } else {
            AppConfig::default()
        };
        Ok(Self {
            path,
            state: Arc::new(RwLock::new(config)),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub async fn get(&self) -> AppConfig {
        self.state.read().await.clone()
    }

    pub async fn endpoints(&self) -> Result<TwirEndpoints> {
        let cfg = self.state.read().await;
        TwirEndpoints::from_base_url(&cfg.api_base_url)
    }

    pub async fn update<F>(&self, mutate: F) -> Result<AppConfig>
    where
        F: FnOnce(&mut AppConfig),
    {
        let mut guard = self.state.write().await;
        mutate(&mut guard);
        let snapshot = guard.clone();
        let bytes = serde_json::to_vec_pretty(&snapshot)?;
        atomic_write_private(&self.path, &bytes)?;
        Ok(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_twir_base_urls() {
        let ep = TwirEndpoints::from_base_url("https://twir.app/nested/path/").unwrap();
        assert_eq!(ep.origin(), "https://twir.app");
        assert_eq!(ep.api_resource(), "https://twir.app/api");
        assert_eq!(ep.oauth_token_url(), "https://twir.app/api/oauth/token");
        assert_eq!(ep.api_url("/v1/events"), "https://twir.app/api/v1/events");
        assert_eq!(
            ep.api_url("/api/v1/events"),
            "https://twir.app/api/v1/events"
        );
        assert_eq!(ep.graphql_ws_url(), "wss://twir.app/api/query");

        let local = TwirEndpoints::from_base_url("http://127.0.0.1:3005").unwrap();
        assert_eq!(local.origin(), "http://127.0.0.1:3005");
        assert_eq!(local.api_resource(), "http://127.0.0.1:3005/api");
        assert_eq!(local.graphql_ws_url(), "ws://127.0.0.1:3005/api/query");
    }

    #[test]
    fn skips_legacy_bot_toggle_slots_on_deserialize() {
        let raw = r#"{
            "api_base_url": "https://twir.app",
            "slots": {
                "legacy-bot": {
                    "action": { "kind": "bot_toggle", "platform": "TWITCH" },
                    "visual": { "label": "Bot" }
                },
                "valid-brb": {
                    "action": { "kind": "brb", "minutes": 5 },
                    "visual": { "label": "BRB" }
                }
            }
        }"#;
        let parsed: AppConfig = serde_json::from_str(raw).unwrap();
        assert!(!parsed.slots.contains_key("legacy-bot"));
        assert!(parsed.slots.contains_key("valid-brb"));
    }

    #[test]
    fn rejects_invalid_schemes() {
        assert!(TwirEndpoints::from_base_url("ftp://twir.app").is_err());
        assert!(TwirEndpoints::from_base_url("").is_err());
    }
}
