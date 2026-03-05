//! IPTray — ponto de entrada e raiz de composição da aplicação.
//!
//! Este módulo conecta todas as camadas (domínio, aplicação, infraestrutura,
//! apresentação) seguindo o Princípio de Inversão de Dependência: módulos
//! de alto nível dependem de abstrações, não de implementações concretas.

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

/// Intervalo de atualização da aplicação — frequência de refresh do IP.
const REFRESH_INTERVAL_SECS: u64 = 30;

/// Raiz de composição: constrói o grafo de dependências e inicia todos os subsistemas.
pub fn run() {
    // --- Segurança: Camada 1 — Anti-debug ---
    // Deve ser executado antes de qualquer outra inicialização para que nenhum
    // dado sensível seja carregado antes de o ambiente ser verificado como seguro.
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

/// Conecta o grafo de dependências e inicia o loop de refresh em background.
fn setup(app: &AppHandle) -> tauri::Result<()> {
    // --- Infraestrutura: rede local ---
    let repository = Arc::new(LocalNetworkRepository::new());

    // --- Aplicação: serviço de IP ---
    let service = IpService::new(repository);

    // --- Registro de estado (disponibiliza o serviço para os handlers de eventos) ---
    app.manage(service.clone());

    // --- Infraestrutura + Aplicação: API de consulta (opcional) ---
    // A feature é habilitada somente quando as variáveis de ambiente necessárias
    // estão presentes. Credenciais ausentes não são fatais: o app continua
    // funcionando como um tray de IP local simples.
    setup_consulta_service(app);

    // --- Apresentação ---
    TrayManager::build(app, service.clone())?;

    // --- Task de refresh em background ---
    start_refresh_task(app.clone(), service);

    Ok(())
}

/// Inicializa o serviço da API de consulta se as credenciais estiverem disponíveis.
///
/// Registra o serviço como estado gerenciado do Tauri para que a camada de
/// apresentação possa recuperá-lo via `app.try_state::<Arc<ConsultaService>>()`.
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
                "Serviço da API de consulta desabilitado: {}. \
                 Defina CONSULTA_CLIENT_ID e CONSULTA_CLIENT_SECRET para habilitá-lo.",
                reason
            );
        }
    }
}

/// Inicia uma task em background que busca periodicamente o IP local e
/// propaga o resultado para a camada de apresentação do tray.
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
