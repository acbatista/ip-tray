//! Domain-level error types.
//!
//! Using `thiserror` keeps the error definitions concise and ensures
//! `Display` / `Error` implementations are generated automatically.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("could not detect a local IP address: {reason}")]
    IpDetectionFailed { reason: String },

    #[error("no network interface is available")]
    NoInterfaceAvailable,
}
