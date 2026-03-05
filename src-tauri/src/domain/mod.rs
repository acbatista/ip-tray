//! Domain layer — pure business logic with no framework dependencies.
//!
//! Contains value objects, entities, and domain errors that model the
//! problem space (local network IP addresses).

pub mod error;
pub mod ip_address;

pub use error::DomainError;
pub use ip_address::IpAddressInfo;
