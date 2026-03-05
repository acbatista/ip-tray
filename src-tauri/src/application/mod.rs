//! Camada de aplicação — orquestração dos casos de uso.
//!
//! Esta camada coordena objetos de domínio e ports de infraestrutura
//! (interfaces). Não contém regras de negócio próprias; delega ao domínio
//! e declara os ports abstratos de que necessita (traits de repositório).

pub mod consulta_service;
pub mod ip_service;

pub use consulta_service::{ConsultaRepository, ConsultaService};
pub use ip_service::{IpRepository, IpService};
