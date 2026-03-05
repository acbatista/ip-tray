//! `IpService` — primary application use-case coordinator.
//!
//! Responsibilities:
//!  - Declare the `IpRepository` port (Dependency Inversion)
//!  - Cache the last-known list of addresses in shared state
//!  - Expose `refresh()` and read-only accessors to the presentation layer
//!
//! The service is `Arc`-wrapped so it can be shared across async tasks and
//! Tauri event handlers without cloning its internals.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use tokio::sync::RwLock;

use crate::domain::{DomainError, IpAddressInfo};

// ---------------------------------------------------------------------------
// Port (abstract interface declared by the application layer)
// ---------------------------------------------------------------------------

/// Repository port for fetching local IP addresses.
///
/// Implemented in the infrastructure layer (`LocalNetworkRepository`).
/// Kept synchronous because OS network queries are fast, non-blocking calls.
pub trait IpRepository: Send + Sync + 'static {
    fn fetch_addresses(&self) -> Result<Vec<IpAddressInfo>, DomainError>;
}

// ---------------------------------------------------------------------------
// Internal state
// ---------------------------------------------------------------------------

struct ServiceState {
    addresses: Vec<IpAddressInfo>,
    last_refreshed: Option<SystemTime>,
}

impl Default for ServiceState {
    fn default() -> Self {
        Self {
            addresses: Vec::new(),
            last_refreshed: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------

/// Stateful coordinator that owns the `IpRepository` and exposes async
/// read/write access to the cached address list.
pub struct IpService {
    repository: Arc<dyn IpRepository>,
    state: RwLock<ServiceState>,
}

impl IpService {
    pub fn new(repository: Arc<dyn IpRepository>) -> Arc<Self> {
        Arc::new(Self {
            repository,
            state: RwLock::new(ServiceState::default()),
        })
    }

    /// Fetches fresh IP addresses from the OS and updates the internal cache.
    ///
    /// Returns the updated list on success, or a `DomainError` if detection
    /// fails. On failure the previous cached value is preserved.
    pub async fn refresh(&self) -> Result<Vec<IpAddressInfo>, DomainError> {
        let addresses = self.repository.fetch_addresses()?;
        let mut state = self.state.write().await;
        state.addresses = addresses.clone();
        state.last_refreshed = Some(SystemTime::now());
        Ok(addresses)
    }

    /// Returns a snapshot of the currently cached address list.
    #[allow(dead_code)]
    pub async fn get_addresses(&self) -> Vec<IpAddressInfo> {
        self.state.read().await.addresses.clone()
    }

    /// Returns the primary (first) cached address, if any.
    pub async fn get_primary_address(&self) -> Option<IpAddressInfo> {
        self.state.read().await.addresses.first().cloned()
    }

    /// Returns how long ago the last successful refresh occurred.
    #[allow(dead_code)]
    pub async fn time_since_last_refresh(&self) -> Option<Duration> {
        self.state
            .read()
            .await
            .last_refreshed
            .and_then(|t| t.elapsed().ok())
    }
}
