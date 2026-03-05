//! `IpAddressInfo` — core value object of the domain.
//!
//! A value object is immutable and identified by its content, not by an ID.
//! Equality is determined structurally.

use std::fmt;
use std::net::IpAddr;

/// Represents a discovered local IP address together with the network
/// interface on which it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpAddressInfo {
    /// The IP address (IPv4 or IPv6).
    pub address: IpAddr,
    /// The name of the network interface (e.g. `en0`, `eth0`, `Wi-Fi`).
    pub interface: String,
}

impl IpAddressInfo {
    pub fn new(address: IpAddr, interface: impl Into<String>) -> Self {
        Self {
            address,
            interface: interface.into(),
        }
    }

    /// Returns `true` if the address is an IPv4 private address
    /// (10.x, 172.16-31.x, or 192.168.x).
    pub fn is_private(&self) -> bool {
        match self.address {
            IpAddr::V4(v4) => v4.is_private(),
            IpAddr::V6(_) => false,
        }
    }

    /// Human-readable representation used in the tray UI.
    pub fn display_label(&self) -> String {
        format!("{} ({})", self.address, self.interface)
    }
}

impl fmt::Display for IpAddressInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.address)
    }
}
