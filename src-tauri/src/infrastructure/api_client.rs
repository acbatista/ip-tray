//! `ApiClient` — authenticated HTTP client for the external consulta API.
//!
//! # Authentication flow
//!
//! Implements the **OAuth 2.0 Client Credentials** grant (RFC 6749 §4.4):
//!
//! 1. POST `client_id` + `client_secret` to the token endpoint.
//! 2. Receive `access_token` + `expires_in` in the response.
//! 3. Attach `Authorization: Bearer <token>` to every subsequent request.
//! 4. Automatically renew the token before it expires.
//!
//! # Token caching
//!
//! The token is cached in memory behind a `tokio::sync::RwLock`.  The common
//! path (token still valid) only requires a read lock.  A write lock is
//! acquired only when the token must be refreshed, with a double-check guard
//! to prevent redundant refreshes under concurrent load.
//!
//! A configurable safety margin (`TOKEN_REFRESH_MARGIN_SECS`) ensures the
//! token is refreshed slightly before its nominal expiry, avoiding race
//! conditions caused by clock skew or network latency.

use std::time::{Duration, Instant};

use serde::Deserialize;
use tokio::sync::RwLock;

use crate::domain::DomainError;
use crate::infrastructure::api_credentials::ApiCredentials;

/// Seconds before nominal token expiry at which a proactive refresh is
/// triggered.  Capped at half the token lifetime to handle very short tokens.
const TOKEN_REFRESH_MARGIN_SECS: u64 = 30;

// ---------------------------------------------------------------------------
// Internal token cache
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    /// Lifetime in seconds, as reported by the server.
    expires_in: u64,
}

struct CachedToken {
    value: String,
    /// Monotonic deadline after which the token must be refreshed.
    expires_at: Instant,
}

// ---------------------------------------------------------------------------
// ApiClient
// ---------------------------------------------------------------------------

/// Shared, thread-safe HTTP client that transparently handles OAuth 2.0
/// authentication for the consulta API.
///
/// Wrap in `Arc` and share across tasks — all internal state is protected by
/// async-aware locks.
pub struct ApiClient {
    credentials: ApiCredentials,
    http: reqwest::Client,
    token: RwLock<Option<CachedToken>>,
}

impl ApiClient {
    /// Creates a new client.  No network calls are made at construction time;
    /// the first token is fetched lazily on the first request.
    pub fn new(credentials: ApiCredentials) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("failed to build reqwest::Client");

        Self {
            credentials,
            http,
            token: RwLock::new(None),
        }
    }

    // -----------------------------------------------------------------------
    // Token management
    // -----------------------------------------------------------------------

    /// Returns a valid bearer token, fetching a new one if necessary.
    async fn bearer_token(&self) -> Result<String, DomainError> {
        // --- Fast path: token is cached and still valid (read lock only) ---
        {
            let guard = self.token.read().await;
            if let Some(ref cached) = *guard {
                if cached.expires_at > Instant::now() {
                    return Ok(cached.value.clone());
                }
            }
        }

        // --- Slow path: fetch a new token (write lock) ---
        let mut guard = self.token.write().await;

        // Double-check: another task might have refreshed while we waited.
        if let Some(ref cached) = *guard {
            if cached.expires_at > Instant::now() {
                return Ok(cached.value.clone());
            }
        }

        log::debug!("Requesting new access token from {}", self.credentials.token_url());

        let response = self
            .http
            .post(self.credentials.token_url())
            .form(&[
                ("grant_type", "client_credentials"),
                ("client_id", &self.credentials.client_id),
                ("client_secret", &self.credentials.client_secret),
            ])
            .send()
            .await
            .map_err(|e| DomainError::ApiAuthFailed {
                reason: format!("token request failed: {e}"),
            })?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(DomainError::ApiAuthFailed {
                reason: format!("token endpoint returned HTTP {status}: {body}"),
            });
        }

        let token_resp: TokenResponse =
            response.json().await.map_err(|e| DomainError::ApiAuthFailed {
                reason: format!("could not parse token response: {e}"),
            })?;

        // Apply safety margin so we never use an almost-expired token.
        let margin = TOKEN_REFRESH_MARGIN_SECS.min(token_resp.expires_in / 2);
        let effective_lifetime = token_resp.expires_in.saturating_sub(margin);

        log::debug!(
            "Access token acquired (expires in ~{}s, refreshing after {}s)",
            token_resp.expires_in,
            effective_lifetime,
        );

        *guard = Some(CachedToken {
            value: token_resp.access_token.clone(),
            expires_at: Instant::now() + Duration::from_secs(effective_lifetime),
        });

        Ok(token_resp.access_token)
    }

    // -----------------------------------------------------------------------
    // HTTP helpers
    // -----------------------------------------------------------------------

    /// Performs an authenticated `GET` request to `path` (relative to
    /// `base_url`) and returns the raw [`reqwest::Response`].
    ///
    /// Automatically injects a valid `Authorization: Bearer` header.
    pub async fn get(&self, path: &str) -> Result<reqwest::Response, DomainError> {
        let token = self.bearer_token().await?;
        let url = format!("{}{}", self.credentials.base_url, path);

        log::debug!("GET {}", url);

        self.http
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| DomainError::ApiRequestFailed {
                status: e.status().map(|s| s.as_u16()).unwrap_or(0),
                reason: e.to_string(),
            })
    }

    /// Performs an authenticated `POST` request to `path` with a JSON body.
    #[allow(dead_code)]
    pub async fn post<B: serde::Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<reqwest::Response, DomainError> {
        let token = self.bearer_token().await?;
        let url = format!("{}{}", self.credentials.base_url, path);

        log::debug!("POST {}", url);

        self.http
            .post(&url)
            .bearer_auth(token)
            .json(body)
            .send()
            .await
            .map_err(|e| DomainError::ApiRequestFailed {
                status: e.status().map(|s| s.as_u16()).unwrap_or(0),
                reason: e.to_string(),
            })
    }
}
