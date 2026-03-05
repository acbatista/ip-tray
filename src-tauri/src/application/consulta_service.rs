//! `ConsultaService` — use-case coordinator for the external consulta API.
//!
//! Responsibilities:
//!  - Declare the `ConsultaRepository` port (Dependency Inversion)
//!  - Execute the consulta query and cache the last result
//!  - Expose a synchronous display label so the presentation layer can read
//!    the latest status without entering an async context

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use tokio::sync::RwLock;

use crate::domain::{ConsultaResult, DomainError};

// ---------------------------------------------------------------------------
// Port (abstract interface declared by the application layer)
// ---------------------------------------------------------------------------

/// Repository port for querying the external consulta API.
///
/// Returns a boxed `Future` so the trait is object-safe (`dyn ConsultaRepository`)
/// without requiring the `async-trait` crate.
pub trait ConsultaRepository: Send + Sync + 'static {
    fn fetch(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<ConsultaResult, DomainError>> + Send + '_>>;
}

// ---------------------------------------------------------------------------
// Internal state
// ---------------------------------------------------------------------------

struct ConsultaState {
    last_result: Option<ConsultaResult>,
}

impl Default for ConsultaState {
    fn default() -> Self {
        Self { last_result: None }
    }
}

// ---------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------

/// Stateful coordinator for the consulta API use-case.
///
/// `display_label` uses a standard `Mutex` (not tokio) so it can be read
/// synchronously from the tray menu builder without requiring an async context.
pub struct ConsultaService {
    repository: Arc<dyn ConsultaRepository>,
    state: RwLock<ConsultaState>,
    /// Human-readable status shown in the tray menu. Updated after every query.
    display_label: Mutex<String>,
}

impl ConsultaService {
    pub fn new(repository: Arc<dyn ConsultaRepository>) -> Arc<Self> {
        Arc::new(Self {
            repository,
            state: RwLock::new(ConsultaState::default()),
            display_label: Mutex::new("Aguardando consulta...".to_string()),
        })
    }

    /// Executes a fresh consulta query against the external API.
    ///
    /// Updates the cached result and the synchronous display label regardless
    /// of success or failure, then returns the raw outcome.
    pub async fn consultar(&self) -> Result<ConsultaResult, DomainError> {
        // Signal to the UI that a request is in flight.
        self.set_label("Consultando...");

        let outcome = self.repository.fetch().await;

        match &outcome {
            Ok(result) => {
                let label = format!("Resultado: {}", result.summary());
                self.set_label(&label);

                let mut state = self.state.write().await;
                state.last_result = Some(result.clone());

                log::info!("Consulta API succeeded: {}", result.summary());
            }
            Err(err) => {
                let label = format!("Erro: {}", err);
                self.set_label(&label);

                log::warn!("Consulta API failed: {}", err);
            }
        }

        outcome
    }

    /// Returns the cached result of the last successful query, if any.
    #[allow(dead_code)]
    pub async fn last_result(&self) -> Option<ConsultaResult> {
        self.state.read().await.last_result.clone()
    }

    /// Returns the current display label synchronously.
    ///
    /// Designed to be called from non-async tray menu builder code.
    pub fn get_display_label(&self) -> String {
        self.display_label
            .lock()
            .expect("display_label mutex poisoned")
            .clone()
    }

    fn set_label(&self, label: &str) {
        *self
            .display_label
            .lock()
            .expect("display_label mutex poisoned") = label.to_string();
    }
}
