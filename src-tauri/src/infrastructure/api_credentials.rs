//! `ApiCredentials` — configuration for the external consulta API.
//!
//! Credentials are loaded exclusively from environment variables so that
//! secrets are never hardcoded or committed to the repository.
//!
//! # Required environment variables
//!
//! | Variable                | Description                              |
//! |-------------------------|------------------------------------------|
//! | `CONSULTA_CLIENT_ID`    | OAuth 2.0 client identifier              |
//! | `CONSULTA_CLIENT_SECRET`| OAuth 2.0 client secret                  |
//!
//! # Optional environment variables
//!
//! | Variable                | Default                  | Description        |
//! |-------------------------|--------------------------|--------------------|
//! | `CONSULTA_BASE_URL`     | `https://app.com`        | API base URL       |
//! | `CONSULTA_TOKEN_PATH`   | `/oauth/token`           | Token endpoint     |

/// Holds the credentials and base URL required to authenticate and call the
/// external consulta API.
///
/// Constructed once at startup via [`ApiCredentials::from_env`] and then
/// shared via `Arc` with the `ApiClient`.
#[derive(Debug, Clone)]
pub struct ApiCredentials {
    /// OAuth 2.0 client identifier (`CONSULTA_CLIENT_ID`).
    pub client_id: String,
    /// OAuth 2.0 client secret (`CONSULTA_CLIENT_SECRET`).
    ///
    /// Stored as a plain `String` inside `ApiClient` which is never
    /// serialised or logged; callers should treat this value as sensitive.
    pub client_secret: String,
    /// Scheme + host of the API (e.g. `https://app.com`).
    pub base_url: String,
    /// Path of the OAuth 2.0 token endpoint (e.g. `/oauth/token`).
    pub token_path: String,
}

impl ApiCredentials {
    /// Attempts to build credentials from environment variables.
    ///
    /// Returns `Err` if any **required** variable is absent so the caller can
    /// gracefully disable the feature rather than crashing.
    pub fn from_env() -> Result<Self, String> {
        let client_id = std::env::var("CONSULTA_CLIENT_ID")
            .map_err(|_| "env var CONSULTA_CLIENT_ID is not set".to_string())?;

        let client_secret = std::env::var("CONSULTA_CLIENT_SECRET")
            .map_err(|_| "env var CONSULTA_CLIENT_SECRET is not set".to_string())?;

        let base_url = std::env::var("CONSULTA_BASE_URL")
            .unwrap_or_else(|_| "https://app.com".to_string());

        let token_path = std::env::var("CONSULTA_TOKEN_PATH")
            .unwrap_or_else(|_| "/oauth/token".to_string());

        Ok(Self {
            client_id,
            client_secret,
            base_url,
            token_path,
        })
    }

    /// Full URL of the OAuth 2.0 token endpoint.
    pub fn token_url(&self) -> String {
        format!("{}{}", self.base_url, self.token_path)
    }
}
