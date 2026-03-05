//! Application layer — use-case orchestration.
//!
//! This layer coordinates domain objects and infrastructure ports
//! (interfaces). It contains no business rules itself; it delegates to the
//! domain and declares the abstract ports it needs (Repository trait).

pub mod ip_service;

pub use ip_service::IpService;
pub use ip_service::IpRepository;
