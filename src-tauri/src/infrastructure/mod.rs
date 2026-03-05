//! Infrastructure layer — concrete implementations of application ports.
//!
//! This layer depends on third-party crates and OS APIs.
//! It must NOT be imported by the domain layer (dependency inversion).

pub mod network_repository;

pub use network_repository::LocalNetworkRepository;
