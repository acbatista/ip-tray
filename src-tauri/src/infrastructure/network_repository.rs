//! `LocalNetworkRepository` — implementação concreta de `IpRepository`.
//!
//! Usa a crate `local-ip-address`, que encapsula APIs específicas de plataforma:
//!   - macOS / iOS : `getifaddrs(3)`
//!   - Windows     : `GetAdaptersAddresses`
//!   - Linux / Android: `getifaddrs(3)` via libc
//!
//! Estratégia de filtragem (ver ADR-002):
//!   1. Excluir endereços de loopback (`127.x`, `::1`)
//!   2. Excluir interfaces virtuais comuns (docker*, br-*, veth*, virbr*, lo*)
//!   3. Ordenar IPv4 privado primeiro, depois por nome de interface

use std::net::IpAddr;

use local_ip_address::list_afinet_netifas;

use crate::application::IpRepository;
use crate::domain::{DomainError, IpAddressInfo};

/// Repositório sem estado — todo estado vive na pilha de rede do SO.
pub struct LocalNetworkRepository;

impl LocalNetworkRepository {
    /// Cria uma nova instância de `LocalNetworkRepository`.
    pub fn new() -> Self {
        Self
    }
}

impl IpRepository for LocalNetworkRepository {
    fn fetch_addresses(&self) -> Result<Vec<IpAddressInfo>, DomainError> {
        let ifas = list_afinet_netifas().map_err(|e| DomainError::IpDetectionFailed {
            reason: e.to_string(),
        })?;

        let mut addresses: Vec<IpAddressInfo> = ifas
            .into_iter()
            .filter(|(iface, addr)| should_include(iface, addr))
            .map(|(iface, addr)| IpAddressInfo::new(addr, iface))
            .collect();

        if addresses.is_empty() {
            return Err(DomainError::NoInterfaceAvailable);
        }

        // Ordena: IPv4 privado primeiro, depois por nome de interface para
        // garantir ordenação estável.
        addresses.sort_by(|a, b| {
            let a_priv = a.is_private() as u8;
            let b_priv = b.is_private() as u8;
            b_priv.cmp(&a_priv).then(a.interface.cmp(&b.interface))
        });

        Ok(addresses)
    }
}

/// Retorna `true` se a interface e o endereço devem ser incluídos na lista.
///
/// Extraída como função separada para facilitar os testes unitários da lógica
/// de filtragem sem depender de chamadas ao SO.
fn should_include(iface: &str, addr: &IpAddr) -> bool {
    !addr.is_loopback()
        && !iface.starts_with("docker")
        && !iface.starts_with("br-")
        && !iface.starts_with("veth")
        && !iface.starts_with("virbr")
        && !iface.starts_with("lo")
}

// ---------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    fn ipv4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(a, b, c, d))
    }

    fn loopback_v4() -> IpAddr {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    }

    fn loopback_v6() -> IpAddr {
        IpAddr::V6(Ipv6Addr::LOCALHOST)
    }

    // --- Testes de filtragem ------------------------------------------------

    #[test]
    fn exclui_loopback_ipv4() {
        assert!(!should_include("lo0", &loopback_v4()));
    }

    #[test]
    fn exclui_loopback_ipv6() {
        assert!(!should_include("lo0", &loopback_v6()));
    }

    #[test]
    fn exclui_interface_docker() {
        assert!(!should_include("docker0", &ipv4(172, 17, 0, 1)));
    }

    #[test]
    fn exclui_interface_docker_com_sufixo() {
        assert!(!should_include("docker1", &ipv4(172, 18, 0, 1)));
    }

    #[test]
    fn exclui_interface_br_dash() {
        assert!(!should_include("br-abc123", &ipv4(172, 20, 0, 1)));
    }

    #[test]
    fn exclui_interface_veth() {
        assert!(!should_include("veth0a1b2c", &ipv4(172, 19, 0, 5)));
    }

    #[test]
    fn exclui_interface_virbr() {
        assert!(!should_include("virbr0", &ipv4(192, 168, 122, 1)));
    }

    #[test]
    fn exclui_interface_lo_generico() {
        assert!(!should_include("lo", &loopback_v4()));
    }

    #[test]
    fn inclui_interface_ethernet() {
        assert!(should_include("eth0", &ipv4(192, 168, 1, 5)));
    }

    #[test]
    fn inclui_interface_wifi_macos() {
        assert!(should_include("en0", &ipv4(192, 168, 1, 10)));
    }

    #[test]
    fn inclui_interface_wifi_linux() {
        assert!(should_include("wlan0", &ipv4(10, 0, 0, 2)));
    }

    #[test]
    fn inclui_ip_publico_em_interface_valida() {
        assert!(should_include("eth0", &ipv4(8, 8, 8, 8)));
    }

    // --- Testes de ordenação ------------------------------------------------

    #[test]
    fn ordena_ipv4_privado_antes_de_publico() {
        use crate::domain::IpAddressInfo;

        let mut enderecos = vec![
            IpAddressInfo::new(ipv4(8, 8, 8, 8), "eth0"),      // público
            IpAddressInfo::new(ipv4(192, 168, 1, 1), "en0"),   // privado
        ];

        enderecos.sort_by(|a, b| {
            let ap = a.is_private() as u8;
            let bp = b.is_private() as u8;
            bp.cmp(&ap).then(a.interface.cmp(&b.interface))
        });

        assert_eq!(enderecos[0].to_string(), "192.168.1.1");
        assert_eq!(enderecos[1].to_string(), "8.8.8.8");
    }

    #[test]
    fn ordena_por_nome_de_interface_quando_mesmo_tipo() {
        use crate::domain::IpAddressInfo;

        let mut enderecos = vec![
            IpAddressInfo::new(ipv4(192, 168, 2, 1), "eth0"),
            IpAddressInfo::new(ipv4(192, 168, 1, 1), "en0"),
        ];

        enderecos.sort_by(|a, b| {
            let ap = a.is_private() as u8;
            let bp = b.is_private() as u8;
            bp.cmp(&ap).then(a.interface.cmp(&b.interface))
        });

        // "en0" < "eth0" lexicograficamente
        assert_eq!(enderecos[0].interface, "en0");
        assert_eq!(enderecos[1].interface, "eth0");
    }
}
