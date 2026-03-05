//! `LocalNetworkRepository` — concrete implementation of `IpRepository`.
//!
//! Uses the `local-ip-address` crate, which wraps platform-specific APIs:
//!   - macOS / iOS : `getifaddrs(3)`
//!   - Windows     : `GetAdaptersAddresses`
//!   - Linux / Android: `getifaddrs(3)` via libc
//!
//! Filtering strategy (see ADR-002):
//!   1. Exclude loopback addresses (`127.x`, `::1`)
//!   2. Prefer IPv4 private addresses over link-local
//!   3. Sort by interface name for stable ordering

use local_ip_address::list_afinet_netifas;

use crate::application::IpRepository;
use crate::domain::{DomainError, IpAddressInfo};

/// Stateless repository — all state lives in the OS network stack.
pub struct LocalNetworkRepository;

impl LocalNetworkRepository {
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
            .filter(|(iface, addr)| {
                // Exclude loopback interfaces
                !addr.is_loopback()
                    // Exclude virtual/docker interfaces by common prefix patterns
                    && !iface.starts_with("docker")
                    && !iface.starts_with("br-")
                    && !iface.starts_with("veth")
                    && !iface.starts_with("virbr")
                    && !iface.starts_with("lo")
            })
            .map(|(iface, addr)| IpAddressInfo::new(addr, iface))
            .collect();

        if addresses.is_empty() {
            return Err(DomainError::NoInterfaceAvailable);
        }

        // Sort: private IPv4 first, then by interface name for stability
        addresses.sort_by(|a, b| {
            let a_priv = a.is_private() as u8;
            let b_priv = b.is_private() as u8;
            b_priv.cmp(&a_priv).then(a.interface.cmp(&b.interface))
        });

        Ok(addresses)
    }
}
