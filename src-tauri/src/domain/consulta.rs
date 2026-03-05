//! `ConsultaResult` — value object representing a successful response from the
//! external consulta API.
//!
//! The `data` field carries the raw JSON payload returned by the server.
//! Using `serde_json::Value` keeps the domain agnostic of the exact response
//! shape, which may vary between API versions.

use serde::Deserialize;

/// Represents a successful response from `GET /api/v1/consulta`.
///
/// Instances are created by the infrastructure layer after deserialising the
/// HTTP response and are then owned by `ConsultaService`.
#[derive(Debug, Clone, Deserialize)]
pub struct ConsultaResult {
    /// Whether the operation succeeded on the server side.
    pub success: bool,

    /// Arbitrary JSON payload returned by the server.
    #[allow(dead_code)]
    pub data: Option<serde_json::Value>,

    /// Optional human-readable message from the server.
    pub message: Option<String>,
}

impl ConsultaResult {
    /// Returns a short human-readable summary suitable for display in the UI.
    pub fn summary(&self) -> String {
        self.message
            .clone()
            .unwrap_or_else(|| if self.success { "OK".to_string() } else { "Falha".to_string() })
    }
}
