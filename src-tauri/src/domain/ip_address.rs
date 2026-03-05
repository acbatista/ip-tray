//! `IpAddressInfo` — objeto de valor central do domínio.
//!
//! Um objeto de valor é imutável e identificado pelo seu conteúdo, não por um ID.
//! A igualdade é determinada estruturalmente.

use std::fmt;
use std::net::IpAddr;

/// Representa um endereço IP local descoberto junto com a interface de rede
/// na qual foi encontrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpAddressInfo {
    /// O endereço IP (IPv4 ou IPv6).
    pub address: IpAddr,
    /// O nome da interface de rede (ex: `en0`, `eth0`, `Wi-Fi`).
    pub interface: String,
}

impl IpAddressInfo {
    /// Cria uma nova instância de `IpAddressInfo`.
    pub fn new(address: IpAddr, interface: impl Into<String>) -> Self {
        Self {
            address,
            interface: interface.into(),
        }
    }

    /// Retorna `true` se o endereço for um endereço IPv4 privado
    /// (10.x, 172.16-31.x ou 192.168.x).
    pub fn is_private(&self) -> bool {
        match self.address {
            IpAddr::V4(v4) => v4.is_private(),
            IpAddr::V6(_) => false,
        }
    }

    /// Representação legível utilizada na interface do tray.
    pub fn display_label(&self) -> String {
        format!("{} ({})", self.address, self.interface)
    }
}

impl fmt::Display for IpAddressInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.address)
    }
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

    fn ipv6_loopback() -> IpAddr {
        IpAddr::V6(Ipv6Addr::LOCALHOST)
    }

    #[test]
    fn new_armazena_endereco_e_interface() {
        let ip = ipv4(192, 168, 1, 10);
        let info = IpAddressInfo::new(ip, "en0");
        assert_eq!(info.address, ip);
        assert_eq!(info.interface, "en0");
    }

    #[test]
    fn is_private_verdadeiro_para_192_168() {
        let info = IpAddressInfo::new(ipv4(192, 168, 0, 1), "en0");
        assert!(info.is_private());
    }

    #[test]
    fn is_private_verdadeiro_para_10_x() {
        let info = IpAddressInfo::new(ipv4(10, 0, 0, 1), "eth0");
        assert!(info.is_private());
    }

    #[test]
    fn is_private_verdadeiro_para_172_16_a_31() {
        let info = IpAddressInfo::new(ipv4(172, 16, 0, 1), "eth0");
        assert!(info.is_private());

        let info_31 = IpAddressInfo::new(ipv4(172, 31, 255, 255), "eth0");
        assert!(info_31.is_private());
    }

    #[test]
    fn is_private_falso_para_172_fora_do_intervalo() {
        // 172.32.x não é privado (fora do bloco 172.16–172.31)
        let info = IpAddressInfo::new(ipv4(172, 32, 0, 1), "eth0");
        assert!(!info.is_private());
    }

    #[test]
    fn is_private_falso_para_ip_publico() {
        let info = IpAddressInfo::new(ipv4(8, 8, 8, 8), "en0");
        assert!(!info.is_private());
    }

    #[test]
    fn is_private_falso_para_ipv6() {
        let info = IpAddressInfo::new(ipv6_loopback(), "lo0");
        assert!(!info.is_private());
    }

    #[test]
    fn display_label_formato_correto() {
        let info = IpAddressInfo::new(ipv4(192, 168, 1, 5), "en0");
        assert_eq!(info.display_label(), "192.168.1.5 (en0)");
    }

    #[test]
    fn display_exibe_apenas_o_endereco() {
        let info = IpAddressInfo::new(ipv4(10, 0, 0, 1), "eth0");
        assert_eq!(info.to_string(), "10.0.0.1");
    }

    #[test]
    fn igualdade_estrutural() {
        let a = IpAddressInfo::new(ipv4(192, 168, 1, 1), "en0");
        let b = IpAddressInfo::new(ipv4(192, 168, 1, 1), "en0");
        let c = IpAddressInfo::new(ipv4(192, 168, 1, 2), "en0");
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
