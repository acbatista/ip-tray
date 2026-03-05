//! Domain-level error types.
//!
//! Using `thiserror` keeps the error definitions concise and ensures
//! `Display` / `Error` implementations are generated automatically.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    // -----------------------------------------------------------------------
    // Local network errors
    // -----------------------------------------------------------------------
    #[error("could not detect a local IP address: {reason}")]
    IpDetectionFailed { reason: String },

    #[error("no network interface is available")]
    NoInterfaceAvailable,

    // -----------------------------------------------------------------------
    // External API errors
    // -----------------------------------------------------------------------

    /// API credentials (client_id / client_secret) were not provided.
    #[allow(dead_code)]
    #[error("API credentials not configured (set CONSULTA_CLIENT_ID and CONSULTA_CLIENT_SECRET)")]
    ApiCredentialsMissing,

    /// The token endpoint rejected the credentials or returned an unexpected
    /// response.
    #[error("API authentication failed: {reason}")]
    ApiAuthFailed { reason: String },

    /// The API returned a non-2xx HTTP status code.
    #[error("API request failed (HTTP {status}): {reason}")]
    ApiRequestFailed { status: u16, reason: String },

    /// The API response body could not be deserialised into the expected type.
    #[error("API response is invalid: {reason}")]
    ApiResponseInvalid { reason: String },
}
