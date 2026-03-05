//! Camada de domínio — lógica de negócio pura sem dependências de framework.
//!
//! Contém objetos de valor, entidades e erros de domínio que modelam
//! o espaço do problema (endereços IP de rede local e consultas à API externa).

pub mod consulta;
pub mod error;
pub mod ip_address;

pub use consulta::ConsultaResult;
pub use error::DomainError;
pub use ip_address::IpAddressInfo;
