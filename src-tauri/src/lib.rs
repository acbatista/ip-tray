//! IPTray — application entry point and composition root.
//!
//! This module wires together all layers (domain, application, infrastructure,
//! presentation) following the Dependency Inversion Principle: high-level
//! modules depend on abstractions, not on concrete implementations.

mod application;
mod domain;
mod infrastructure;
mod presentation;

use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager};

use application::{ConsultaService, IpService};
use infrastructure::{ApiClient, ApiConsultaRepository, ApiCredentials, LocalNetworkRepository};
use presentation::TrayManager;

/// Application bootstrap interval — how often the IP is refreshed.
const REFRESH_INTERVAL_SECS: u64 = 30;

/// Composition root: builds the dependency graph and starts all subsystems.
pub fn run() {
    // --- Security: Camada 1 — Anti-debug ---
    // Must run before any other initialisation so no sensitive data is loaded
    // before the environment is verified as safe.
    infrastructure::require_release_build();
    infrastructure::start_anti_debug_watchdog();

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    tauri::Builder::default()
        .setup(|app| {
            setup(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("fatal: could not start IPTray");
}

/// Wires the dependency graph and starts the background refresh loop.
fn setup(app: &AppHandle) -> tauri::Result<()> {
    // --- Infrastructure: local network ---
    let repository = Arc::new(LocalNetworkRepository::new());

    // --- Application: IP service ---
    let service = IpService::new(repository);

    // --- State registration (makes the service available to event handlers) ---
    app.manage(service.clone());

    // --- Infrastructure + Application: consulta API (optional) ---
    // The feature is enabled only when the required environment variables are
    // present.  Missing credentials are non-fatal: the app continues to work
    // as a plain local-IP tray.
    setup_consulta_service(app);

    // --- Presentation ---
    TrayManager::build(app, service.clone())?;

    // --- Background refresh task ---
    start_refresh_task(app.clone(), service);

    Ok(())
}

/// Initialises the consulta API service if credentials are available.
///
/// Registers the service as managed Tauri state so the presentation layer can
/// retrieve it via `app.try_state::<Arc<ConsultaService>>()`.
fn setup_consulta_service(app: &AppHandle) {
    match ApiCredentials::from_keychain_or_env() {
        Ok(credentials) => {
            let api_client = Arc::new(ApiClient::new(credentials));
            let consulta_repo = Arc::new(ApiConsultaRepository::new(api_client));
            let consulta_service = ConsultaService::new(consulta_repo);
            app.manage(consulta_service);
            log::info!("Consulta API service initialised — 'Consultar API' menu item enabled.");
        }
        Err(reason) => {
            log::info!(
                "Consulta API service disabled: {}. \
                 Set CONSULTA_CLIENT_ID and CONSULTA_CLIENT_SECRET to enable it.",
                reason
            );
        }
    }
}

/// Spawns a background task that periodically fetches the local IP and
/// propagates the result to the tray presentation layer.
fn start_refresh_task(app: AppHandle, service: Arc<IpService>) {
    tauri::async_runtime::spawn(async move {
        // Perform an immediate refresh before the first scheduled tick.
        refresh_and_update(&app, &service).await;

        let mut interval = tokio::time::interval(Duration::from_secs(REFRESH_INTERVAL_SECS));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            interval.tick().await;
            refresh_and_update(&app, &service).await;
        }
    });
}

async fn refresh_and_update(app: &AppHandle, service: &Arc<IpService>) {
    match service.refresh().await {
        Ok(addresses) => {
            log::debug!("IP refresh succeeded: {:?}", addresses);
            TrayManager::update_display(app, &addresses);
        }
        Err(err) => {
            log::warn!("IP refresh failed: {}", err);
            TrayManager::update_display(app, &[]);
        }
    }
}
