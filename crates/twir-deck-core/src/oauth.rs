//! OAuth 2.1 + PKCE (`S256`) public native client for Twir API.
//!
//! # Refresh Token Rotation Safety
//!
//! Twir strictly rotates refresh tokens **without a grace window**: presenting an
//! already-rotated refresh token revokes the entire token family immediately.
//! [`OAuthManager`] enforces:
//! 1. A single-flight [`tokio::sync::Mutex`] around all refresh operations.
//! 2. Re-checking the stored token snapshot after acquiring the mutex so concurrent
//!    callers reuse the freshly rotated access token without re-submitting the old
//!    refresh token.
//! 3. Atomic persistence of the new `(access_token, refresh_token)` pair to
//!    [`TokenStorage`] *before* releasing the refresh mutex.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, RwLock, oneshot};
use url::Url;

use crate::config::{ConfigStore, TwirEndpoints, atomic_write_private};
use crate::{CoreError, Result};

/// Default OAuth scopes requested by Twir Stream Deck during OAuth consent
/// (covering REST actions and GraphQL WebSocket subscriptions).
pub const DEFAULT_OAUTH_SCOPES: &str = "\
dashboard:read dashboard:edit \
overlays:read overlays:edit \
song_requests:read song_requests:edit \
events:read events:edit \
commands:read commands:edit \
timers:read timers:edit \
keywords:read keywords:edit \
variables:read variables:edit \
giveaways:read giveaways:edit \
moderation:read moderation:edit \
rewards:read rewards:edit \
alerts:read alerts:edit \
games:read games:edit \
quotes:read quotes:edit";

/// Refresh tokens proactively when fewer than this many seconds remain.
const REFRESH_SKEW_SECS: i64 = 60;

/// Stored OAuth token pair and metadata.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: DateTime<Utc>,
    pub scope: String,
    pub client_id: String,
    pub api_origin: String,
}

impl TokenSet {
    /// Returns true if the access token still has at least `REFRESH_SKEW_SECS` left.
    pub fn is_fresh(&self, now: DateTime<Utc>) -> bool {
        self.expires_at > now + Duration::seconds(REFRESH_SKEW_SECS)
    }
}

/// Abstract atomic persistence backend for OAuth tokens.
#[async_trait]
pub trait TokenStorage: Send + Sync {
    async fn load(&self) -> Result<Option<TokenSet>>;
    async fn save(&self, tokens: &TokenSet) -> Result<()>;
    async fn clear(&self) -> Result<()>;
}

/// Atomic file-backed token storage (`0600` permissions + fsync + atomic rename).
pub struct AtomicFileTokenStorage {
    path: PathBuf,
}

impl AtomicFileTokenStorage {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

#[async_trait]
impl TokenStorage for AtomicFileTokenStorage {
    async fn load(&self) -> Result<Option<TokenSet>> {
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || {
            if !path.exists() {
                return Ok(None);
            }
            let bytes = std::fs::read(&path)?;
            let parsed = serde_json::from_slice::<TokenSet>(&bytes)?;
            Ok(Some(parsed))
        })
        .await
        .map_err(|e| CoreError::Config(format!("token load task failed: {e}")))?
    }

    async fn save(&self, tokens: &TokenSet) -> Result<()> {
        let path = self.path.clone();
        let bytes = serde_json::to_vec_pretty(tokens)?;
        tokio::task::spawn_blocking(move || atomic_write_private(&path, &bytes))
            .await
            .map_err(|e| CoreError::Config(format!("token save task failed: {e}")))?
    }

    async fn clear(&self) -> Result<()> {
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || {
            if path.exists() {
                std::fs::remove_file(&path)?;
            }
            Ok(())
        })
        .await
        .map_err(|e| CoreError::Config(format!("token clear task failed: {e}")))?
    }
}

/// In-memory token storage useful for unit tests.
#[derive(Default)]
pub struct MemoryTokenStorage {
    inner: RwLock<Option<TokenSet>>,
}

impl MemoryTokenStorage {
    pub fn with_initial(tokens: TokenSet) -> Self {
        Self {
            inner: RwLock::new(Some(tokens)),
        }
    }
}

#[async_trait]
impl TokenStorage for MemoryTokenStorage {
    async fn load(&self) -> Result<Option<TokenSet>> {
        Ok(self.inner.read().await.clone())
    }

    async fn save(&self, tokens: &TokenSet) -> Result<()> {
        *self.inner.write().await = Some(tokens.clone());
        Ok(())
    }

    async fn clear(&self) -> Result<()> {
        *self.inner.write().await = None;
        Ok(())
    }
}

/// PKCE S256 verifier + challenge pair.
#[derive(Debug, Clone)]
pub struct PkcePair {
    pub verifier: String,
    pub challenge: String,
}

/// Generates a fresh cryptographically random PKCE verifier and S256 challenge.
pub fn generate_pkce_pair() -> PkcePair {
    let mut bytes = [0u8; 64];
    rand::rng().fill_bytes(&mut bytes);
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let challenge = pkce_s256_challenge(&verifier);
    PkcePair {
        verifier,
        challenge,
    }
}

/// Computes the RFC 7636 S256 code challenge for a verifier.
pub fn pkce_s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

/// Generates a fresh unpredictable OAuth `state` parameter.
pub fn generate_state() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

#[derive(Debug, Deserialize)]
struct TokenEndpointResponse {
    access_token: String,
    #[serde(default)]
    #[allow(dead_code)]
    token_type: String,
    expires_in: i64,
    refresh_token: String,
    #[serde(default)]
    scope: String,
}

#[derive(Debug, Deserialize)]
struct OAuthErrorBody {
    error: String,
    #[serde(default)]
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DynamicRegisterResponse {
    client_id: String,
}

/// Result of initiating a loopback OAuth login flow.
pub struct LoopbackAuthFlow {
    /// Browser authorization URL to open via `openUrl` or user click.
    pub authorize_url: String,
    /// Redirect URI bound on loopback (`http://127.0.0.1:<port>/callback`).
    pub redirect_uri: String,
    /// Client ID used for this flow.
    pub client_id: String,
    /// Receives the final result once the browser redirects back (or times out).
    pub completion: oneshot::Receiver<Result<TokenSet>>,
}

/// Snapshot of the current authentication status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatus {
    pub authenticated: bool,
    pub api_origin: Option<String>,
    pub client_id: Option<String>,
    pub scope: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
}

/// Thread-safe OAuth 2.1 manager with strict single-flight refresh protection.
#[derive(Clone)]
pub struct OAuthManager {
    http: reqwest::Client,
    config: ConfigStore,
    storage: Arc<dyn TokenStorage>,
    tokens: Arc<RwLock<Option<TokenSet>>>,
    /// Single-flight mutex guarding all refresh-token exchanges and atomic writes.
    refresh_lock: Arc<Mutex<()>>,
}

impl OAuthManager {
    pub async fn new(
        http: reqwest::Client,
        config: ConfigStore,
        storage: Arc<dyn TokenStorage>,
    ) -> Result<Self> {
        let initial = storage.load().await?;
        Ok(Self {
            http,
            config,
            storage,
            tokens: Arc::new(RwLock::new(initial)),
            refresh_lock: Arc::new(Mutex::new(())),
        })
    }

    /// Returns current authentication metadata without exposing secret tokens.
    pub async fn status(&self) -> AuthStatus {
        let guard = self.tokens.read().await;
        match guard.as_ref() {
            Some(tok) => AuthStatus {
                authenticated: true,
                api_origin: Some(tok.api_origin.clone()),
                client_id: Some(tok.client_id.clone()),
                scope: Some(tok.scope.clone()),
                expires_at: Some(tok.expires_at),
            },
            None => AuthStatus {
                authenticated: false,
                api_origin: None,
                client_id: None,
                scope: None,
                expires_at: None,
            },
        }
    }

    /// Returns the current valid access token, transparently refreshing via single-flight
    /// lock if expired or close to expiration.
    pub async fn valid_access_token(&self) -> Result<String> {
        let snapshot = {
            let guard = self.tokens.read().await;
            let Some(tok) = guard.as_ref() else {
                return Err(CoreError::NotAuthenticated);
            };
            if tok.is_fresh(Utc::now()) {
                return Ok(tok.access_token.clone());
            }
            tok.clone()
        };

        self.refresh_single_flight(&snapshot.refresh_token, false)
            .await
    }

    /// Forces a single-flight refresh after receiving an HTTP `401` for `failed_access_token`.
    /// If another concurrent request already refreshed the token, returns the new token directly
    /// without re-sending the stale refresh token.
    pub async fn refresh_after_unauthorized(&self, failed_access_token: &str) -> Result<String> {
        let snapshot = {
            let guard = self.tokens.read().await;
            let Some(tok) = guard.as_ref() else {
                return Err(CoreError::NotAuthenticated);
            };
            if tok.access_token != failed_access_token {
                // Another task already rotated the tokens.
                return Ok(tok.access_token.clone());
            }
            tok.clone()
        };

        self.refresh_single_flight(&snapshot.refresh_token, true)
            .await
    }

    /// Performs a strict single-flight token refresh.
    async fn refresh_single_flight(
        &self,
        expected_refresh_token: &str,
        force: bool,
    ) -> Result<String> {
        let _guard = self.refresh_lock.lock().await;

        // Re-check under the mutex in case another task completed the rotation while we waited.
        let current = {
            let guard = self.tokens.read().await;
            let Some(tok) = guard.as_ref() else {
                return Err(CoreError::NotAuthenticated);
            };
            if tok.refresh_token != expected_refresh_token {
                return Ok(tok.access_token.clone());
            }
            if !force && tok.is_fresh(Utc::now()) {
                return Ok(tok.access_token.clone());
            }
            tok.clone()
        };

        let endpoints = TwirEndpoints::from_base_url(&current.api_origin)?;
        let form = [
            ("grant_type", "refresh_token"),
            ("client_id", current.client_id.as_str()),
            ("refresh_token", current.refresh_token.as_str()),
        ];

        let response = self
            .http
            .post(endpoints.oauth_token_url())
            .form(&form)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            if let Ok(err) = serde_json::from_str::<OAuthErrorBody>(&body) {
                // If the refresh token was revoked/invalidated, clear local tokens so UI prompts re-login.
                if err.error == "invalid_grant" {
                    let _ = self.storage.clear().await;
                    *self.tokens.write().await = None;
                }
                return Err(CoreError::OAuth {
                    code: err.error,
                    description: err
                        .error_description
                        .unwrap_or_else(|| "token refresh failed".into()),
                });
            }
            return Err(CoreError::Api {
                status: status.as_u16(),
                message: body,
            });
        }

        let parsed: TokenEndpointResponse = serde_json::from_str(&body)?;
        let next = TokenSet {
            access_token: parsed.access_token,
            refresh_token: parsed.refresh_token,
            expires_at: Utc::now() + Duration::seconds(parsed.expires_in.max(1)),
            scope: if parsed.scope.is_empty() {
                current.scope
            } else {
                parsed.scope
            },
            client_id: current.client_id,
            api_origin: current.api_origin,
        };

        // CRITICAL: persist atomically BEFORE releasing `refresh_lock`.
        self.storage.save(&next).await?;
        let access_token = next.access_token.clone();
        *self.tokens.write().await = Some(next);
        Ok(access_token)
    }

    /// Revokes the active token on Twir (best-effort) and clears local storage.
    pub async fn logout(&self) -> Result<()> {
        let _guard = self.refresh_lock.lock().await;
        let existing = self.tokens.write().await.take();
        self.storage.clear().await?;

        if let Some(tok) = existing
            && let Ok(endpoints) = TwirEndpoints::from_base_url(&tok.api_origin)
        {
            let _ = self
                .http
                .post(endpoints.oauth_revoke_url())
                .form(&[
                    ("token", tok.refresh_token.as_str()),
                    ("client_id", tok.client_id.as_str()),
                ])
                .send()
                .await;
        }
        Ok(())
    }

    /// Ensures a public OAuth `client_id` exists in config, using RFC 7591 dynamic registration
    /// against `POST /api/oauth/register` if none is configured.
    pub async fn ensure_client_id(&self, endpoints: &TwirEndpoints) -> Result<String> {
        let cfg = self.config.get().await;
        if let Some(id) = cfg.client_id.filter(|s| !s.trim().is_empty()) {
            return Ok(id);
        }

        let payload = serde_json::json!({
            "client_name": "Twir Stream Deck",
            "client_uri": "https://github.com/twirapp/streamdeck",
            "redirect_uris": ["http://127.0.0.1/callback"],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "token_endpoint_auth_method": "none"
        });

        let response = self
            .http
            .post(endpoints.oauth_register_url())
            .json(&payload)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            if let Ok(err) = serde_json::from_str::<OAuthErrorBody>(&body) {
                return Err(CoreError::OAuth {
                    code: err.error,
                    description: err
                        .error_description
                        .unwrap_or_else(|| "dynamic client registration failed".into()),
                });
            }
            return Err(CoreError::Api {
                status: status.as_u16(),
                message: body,
            });
        }

        let registered: DynamicRegisterResponse = serde_json::from_str(&body)?;
        let client_id = registered.client_id;
        self.config
            .update(|c| {
                c.client_id = Some(client_id.clone());
            })
            .await?;
        Ok(client_id)
    }

    /// Starts an OAuth 2.1 + PKCE (`S256`) login flow on an ephemeral `127.0.0.1` loopback port.
    pub async fn start_loopback_auth(&self, scopes: Option<&str>) -> Result<LoopbackAuthFlow> {
        let endpoints = self.config.endpoints().await?;
        let client_id = self.ensure_client_id(&endpoints).await?;

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let redirect_uri = format!("http://127.0.0.1:{port}/callback");

        let pkce = generate_pkce_pair();
        let state = generate_state();
        let scope = scopes.unwrap_or(DEFAULT_OAUTH_SCOPES).to_owned();

        let mut authorize_url = Url::parse(&endpoints.oauth_authorize_url())?;
        authorize_url
            .query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &client_id)
            .append_pair("redirect_uri", &redirect_uri)
            .append_pair("scope", &scope)
            .append_pair("resource", &endpoints.api_resource())
            .append_pair("state", &state)
            .append_pair("code_challenge", &pkce.challenge)
            .append_pair("code_challenge_method", "S256");

        let (tx, rx) = oneshot::channel();
        let manager = self.clone();
        let expected_state = state;
        let verifier = pkce.verifier;
        let redirect_clone = redirect_uri.clone();
        let client_id_clone = client_id.clone();

        tokio::spawn(async move {
            let outcome = tokio::time::timeout(
                std::time::Duration::from_secs(300),
                wait_for_loopback_callback(
                    listener,
                    &manager,
                    &endpoints,
                    &client_id_clone,
                    &redirect_clone,
                    &expected_state,
                    &verifier,
                ),
            )
            .await
            .unwrap_or_else(|_| {
                Err(CoreError::OAuth {
                    code: "timeout".into(),
                    description: "OAuth login timed out after 5 minutes".into(),
                })
            });
            let _ = tx.send(outcome);
        });

        Ok(LoopbackAuthFlow {
            authorize_url: authorize_url.into(),
            redirect_uri,
            client_id,
            completion: rx,
        })
    }

    /// Exchanges an authorization code + PKCE verifier for tokens and persists them atomically.
    pub async fn exchange_code(
        &self,
        endpoints: &TwirEndpoints,
        client_id: &str,
        code: &str,
        redirect_uri: &str,
        code_verifier: &str,
    ) -> Result<TokenSet> {
        let _guard = self.refresh_lock.lock().await;
        let resource = endpoints.api_resource();
        let form = [
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", code_verifier),
            ("resource", resource.as_str()),
        ];

        let response = self
            .http
            .post(endpoints.oauth_token_url())
            .form(&form)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            if let Ok(err) = serde_json::from_str::<OAuthErrorBody>(&body) {
                return Err(CoreError::OAuth {
                    code: err.error,
                    description: err
                        .error_description
                        .unwrap_or_else(|| "authorization code exchange failed".into()),
                });
            }
            return Err(CoreError::Api {
                status: status.as_u16(),
                message: body,
            });
        }

        let parsed: TokenEndpointResponse = serde_json::from_str(&body)?;
        let token_set = TokenSet {
            access_token: parsed.access_token,
            refresh_token: parsed.refresh_token,
            expires_at: Utc::now() + Duration::seconds(parsed.expires_in.max(1)),
            scope: parsed.scope,
            client_id: client_id.to_owned(),
            api_origin: endpoints.origin().to_owned(),
        };

        self.storage.save(&token_set).await?;
        *self.tokens.write().await = Some(token_set.clone());
        Ok(token_set)
    }
}

async fn wait_for_loopback_callback(
    listener: TcpListener,
    manager: &OAuthManager,
    endpoints: &TwirEndpoints,
    client_id: &str,
    redirect_uri: &str,
    expected_state: &str,
    code_verifier: &str,
) -> Result<TokenSet> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        let mut buf = [0u8; 8192];
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            continue;
        }
        let req_str = String::from_utf8_lossy(&buf[..n]);
        let Some(request_line) = req_str.lines().next() else {
            continue;
        };
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let target = parts.next().unwrap_or("/");
        if method != "GET" {
            let _ = write_html_response(
                &mut stream,
                405,
                "Method Not Allowed",
                "Expected GET callback.",
            )
            .await;
            continue;
        }
        let full_url = Url::parse(&format!("http://127.0.0.1{target}"))?;
        if full_url.path() != "/callback" {
            let _ = write_html_response(&mut stream, 404, "Not Found", "Callback not found.").await;
            continue;
        }

        let params: HashMap<String, String> = full_url
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();

        if let Some(error) = params.get("error") {
            let desc = params
                .get("error_description")
                .cloned()
                .unwrap_or_else(|| "Authorization denied".into());
            let _ = write_html_response(
                &mut stream,
                400,
                "Twir Authorization Failed",
                &format!("Error: {error} — {desc}"),
            )
            .await;
            return Err(CoreError::OAuth {
                code: error.clone(),
                description: desc,
            });
        }

        let got_state = params.get("state").map(String::as_str).unwrap_or("");
        if got_state != expected_state {
            let _ = write_html_response(
                &mut stream,
                400,
                "Invalid State",
                "OAuth state mismatch. Please retry login from Twir Stream Deck.",
            )
            .await;
            return Err(CoreError::OAuth {
                code: "invalid_state".into(),
                description: "callback state did not match initiated session".into(),
            });
        }

        let Some(code) = params.get("code") else {
            let _ = write_html_response(
                &mut stream,
                400,
                "Missing Code",
                "Authorization callback did not include a code.",
            )
            .await;
            return Err(CoreError::OAuth {
                code: "missing_code".into(),
                description: "callback missing authorization code".into(),
            });
        };

        match manager
            .exchange_code(endpoints, client_id, code, redirect_uri, code_verifier)
            .await
        {
            Ok(tokens) => {
                let _ = write_html_response(
                    &mut stream,
                    200,
                    "Connected to Twir!",
                    "Your Twir account is now linked to Twir Stream Deck. You can close this tab.",
                )
                .await;
                return Ok(tokens);
            }
            Err(err) => {
                let _ = write_html_response(
                    &mut stream,
                    500,
                    "Token Exchange Failed",
                    &format!("Could not complete sign-in: {err}"),
                )
                .await;
                return Err(err);
            }
        }
    }
}

async fn write_html_response(
    stream: &mut tokio::net::TcpStream,
    status: u16,
    title: &str,
    message: &str,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Internal Server Error",
    };
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title>\
         <style>body{{font-family:system-ui,sans-serif;background:#111318;color:#eef1f6;\
         display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;}}\
         .card{{background:#191c24;border:1px solid #2b3040;border-radius:14px;padding:32px;\
         max-width:440px;text-align:center;box-shadow:0 12px 32px rgba(0,0,0,.4);}}\
         h1{{margin:0 0 12px;font-size:22px;color:#9b8cff;}}p{{margin:0;line-height:1.5;color:#c7cedb;}}\
         </style></head><body><div class=\"card\"><h1>{title}</h1><p>{message}</p></div></body></html>"
    );
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{html}",
        html.len()
    );
    stream.write_all(resp.as_bytes()).await?;
    stream.shutdown().await
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::extract::State;
    use axum::routing::post;
    use axum::{Form, Json, Router};
    use serde_json::json;

    use super::*;

    #[derive(Clone)]
    struct MockOAuthState {
        expected_refresh: Arc<Mutex<String>>,
        refresh_calls: Arc<AtomicUsize>,
        revoked: Arc<AtomicUsize>,
    }

    async fn mock_token_handler(
        State(state): State<MockOAuthState>,
        Form(params): Form<HashMap<String, String>>,
    ) -> (http::StatusCode, Json<serde_json::Value>) {
        // Simulate network latency so concurrent callers contend on the single-flight mutex.
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;

        let calls = state.refresh_calls.fetch_add(1, Ordering::SeqCst) + 1;
        let got_refresh = params.get("refresh_token").cloned().unwrap_or_default();
        let mut expected = state.expected_refresh.lock().await;

        if got_refresh != *expected {
            state.revoked.fetch_add(1, Ordering::SeqCst);
            return (
                http::StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": "invalid_grant",
                    "error_description": "refresh token reuse detected: family revoked"
                })),
            );
        }

        let next_refresh = format!("rt_v{}", calls + 1);
        let next_access = format!("at_v{}", calls + 1);
        *expected = next_refresh.clone();

        (
            http::StatusCode::OK,
            Json(json!({
                "access_token": next_access,
                "token_type": "Bearer",
                "expires_in": 3600,
                "refresh_token": next_refresh,
                "scope": "dashboard:read"
            })),
        )
    }

    #[test]
    fn pkce_s256_matches_rfc7636_vector() {
        // RFC 7636 Appendix B test vector
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let expected = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(pkce_s256_challenge(verifier), expected);

        let pair = generate_pkce_pair();
        assert!(pair.verifier.len() >= 43 && pair.verifier.len() <= 128);
        assert_eq!(pair.challenge, pkce_s256_challenge(&pair.verifier));
    }

    #[tokio::test]
    async fn single_flight_refresh_prevents_concurrent_token_reuse() {
        let state = MockOAuthState {
            expected_refresh: Arc::new(Mutex::new("rt_v1".into())),
            refresh_calls: Arc::new(AtomicUsize::new(0)),
            revoked: Arc::new(AtomicUsize::new(0)),
        };

        let app = Router::new()
            .route("/api/oauth/token", post(mock_token_handler))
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
            .update(|c| c.api_base_url = origin.clone())
            .await
            .unwrap();

        let storage = Arc::new(AtomicFileTokenStorage::new(tmp.path().join("tokens.json")));
        let expired = TokenSet {
            access_token: "at_v1".into(),
            refresh_token: "rt_v1".into(),
            expires_at: Utc::now() - Duration::seconds(10),
            scope: "dashboard:read".into(),
            client_id: "client_test".into(),
            api_origin: origin,
        };
        storage.save(&expired).await.unwrap();

        let manager = OAuthManager::new(reqwest::Client::new(), config, storage.clone())
            .await
            .unwrap();

        // Fire 12 concurrent callers all noticing the expired access token at the same instant.
        let mut handles = Vec::new();
        for _ in 0..12 {
            let mgr = manager.clone();
            handles.push(tokio::spawn(async move { mgr.valid_access_token().await }));
        }

        for handle in handles {
            let token = handle.await.unwrap().unwrap();
            assert_eq!(token, "at_v2");
        }

        // Exactly ONE refresh request reached the server, zero revocations!
        assert_eq!(state.refresh_calls.load(Ordering::SeqCst), 1);
        assert_eq!(state.revoked.load(Ordering::SeqCst), 0);

        // And the atomically persisted file contains the rotated refresh token.
        let persisted = storage.load().await.unwrap().unwrap();
        assert_eq!(persisted.access_token, "at_v2");
        assert_eq!(persisted.refresh_token, "rt_v2");
    }

    #[tokio::test]
    async fn refresh_after_unauthorized_deduplicates_across_callers() {
        let state = MockOAuthState {
            expected_refresh: Arc::new(Mutex::new("rt_v1".into())),
            refresh_calls: Arc::new(AtomicUsize::new(0)),
            revoked: Arc::new(AtomicUsize::new(0)),
        };

        let app = Router::new()
            .route("/api/oauth/token", post(mock_token_handler))
            .with_state(state.clone());

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let origin = format!("http://{addr}");
        let tmp = tempfile::tempdir().unwrap();
        let config = ConfigStore::load_or_default(tmp.path().join("config.json")).unwrap();
        let storage = Arc::new(MemoryTokenStorage::with_initial(TokenSet {
            access_token: "at_v1".into(),
            refresh_token: "rt_v1".into(),
            expires_at: Utc::now() + Duration::seconds(1800),
            scope: "dashboard:read".into(),
            client_id: "client_test".into(),
            api_origin: origin,
        }));

        let manager = OAuthManager::new(reqwest::Client::new(), config, storage)
            .await
            .unwrap();

        let mut handles = Vec::new();
        for _ in 0..8 {
            let mgr = manager.clone();
            handles.push(tokio::spawn(async move {
                mgr.refresh_after_unauthorized("at_v1").await
            }));
        }

        for handle in handles {
            assert_eq!(handle.await.unwrap().unwrap(), "at_v2");
        }
        assert_eq!(state.refresh_calls.load(Ordering::SeqCst), 1);
        assert_eq!(state.revoked.load(Ordering::SeqCst), 0);
    }
}
