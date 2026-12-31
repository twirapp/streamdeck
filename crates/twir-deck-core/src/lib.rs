//! Hardware-independent core engine for Twir Stream Deck.
//!
//! Provides OAuth 2.1 PKCE authentication with strict single-flight token refresh,
//! a typed Twir REST API client, persistent configuration, and a cross-deck
//! `ButtonSlot` abstraction decoupled from any specific hardware adapter.

pub mod api;
pub mod config;
pub mod executor;
pub mod oauth;
pub mod realtime;
pub mod slot;

use thiserror::Error;

/// Unified error type returned by `twir-deck-core`.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid URL: {0}")]
    InvalidUrl(#[from] url::ParseError),

    #[error("configuration error: {0}")]
    Config(String),

    #[error("not authenticated with Twir")]
    NotAuthenticated,

    #[error("OAuth error ({code}): {description}")]
    OAuth { code: String, description: String },

    #[error("Twir API error (HTTP {status}): {message}")]
    Api { status: u16, message: String },

    #[error("HTTP transport error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, CoreError>;
