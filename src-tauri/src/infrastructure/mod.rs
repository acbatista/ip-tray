//! Infrastructure layer — concrete implementations of application ports.
//!
//! This layer depends on third-party crates and OS APIs.
//! It must NOT be imported by the domain layer (dependency inversion).

pub mod api_client;
pub mod api_consulta_repository;
pub mod api_credentials;
pub mod network_repository;

pub use api_client::ApiClient;
pub use api_consulta_repository::ApiConsultaRepository;
pub use api_credentials::ApiCredentials;
pub use network_repository::LocalNetworkRepository;
