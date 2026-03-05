//! Camada de infraestrutura — implementações concretas dos ports da aplicação.
//!
//! Esta camada depende de crates de terceiros e APIs do SO.
//! NÃO deve ser importada pela camada de domínio (inversão de dependência).

pub mod anti_debug;
pub mod api_client;
pub mod api_consulta_repository;
pub mod api_credentials;
pub mod network_repository;

pub use anti_debug::{require_release_build, start_anti_debug_watchdog};
#[allow(unused_imports)]
pub use anti_debug::is_debugger_present;
pub use api_client::ApiClient;
pub use api_consulta_repository::ApiConsultaRepository;
pub use api_credentials::ApiCredentials;
pub use network_repository::LocalNetworkRepository;
