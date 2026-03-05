//! `ConsultaService` — coordenador do caso de uso da API externa de consulta.
//!
//! Responsabilidades:
//!  - Declarar o port `ConsultaRepository` (Inversão de Dependência)
//!  - Executar a consulta e armazenar o último resultado em cache
//!  - Expor um rótulo de exibição síncrono para que a camada de apresentação
//!    possa ler o status mais recente sem entrar em contexto assíncrono

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use tokio::sync::RwLock;

use crate::domain::{ConsultaResult, DomainError};

// ---------------------------------------------------------------------------
// Port (interface abstrata declarada pela camada de aplicação)
// ---------------------------------------------------------------------------

/// Port do repositório para consultar a API externa.
///
/// Retorna um `Future` encaixotado para que a trait seja object-safe
/// (`dyn ConsultaRepository`) sem exigir a crate `async-trait`.
pub trait ConsultaRepository: Send + Sync + 'static {
    fn fetch(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<ConsultaResult, DomainError>> + Send + '_>>;
}

// ---------------------------------------------------------------------------
// Estado interno
// ---------------------------------------------------------------------------

#[derive(Default)]
struct ConsultaState {
    last_result: Option<ConsultaResult>,
}

// ---------------------------------------------------------------------------
// Serviço
// ---------------------------------------------------------------------------

/// Coordenador com estado para o caso de uso da API de consulta.
///
/// `display_label` utiliza um `Mutex` padrão (não tokio) para que possa ser
/// lido de forma síncrona pelo construtor de menu do tray, sem necessitar de
/// contexto assíncrono.
pub struct ConsultaService {
    repository: Arc<dyn ConsultaRepository>,
    state: RwLock<ConsultaState>,
    /// Status legível exibido no menu do tray. Atualizado após cada consulta.
    display_label: Mutex<String>,
}

impl ConsultaService {
    /// Cria uma nova instância de `ConsultaService` encapsulada em `Arc`.
    pub fn new(repository: Arc<dyn ConsultaRepository>) -> Arc<Self> {
        Arc::new(Self {
            repository,
            state: RwLock::new(ConsultaState::default()),
            display_label: Mutex::new("Aguardando consulta...".to_string()),
        })
    }

    /// Executa uma nova consulta contra a API externa.
    ///
    /// Atualiza o cache e o rótulo de exibição independentemente do sucesso ou
    /// falha, retornando o resultado bruto ao chamador.
    pub async fn consultar(&self) -> Result<ConsultaResult, DomainError> {
        self.set_label("Consultando...");

        let outcome = self.repository.fetch().await;

        match &outcome {
            Ok(result) => {
                let label = format!("Resultado: {}", result.summary());
                self.set_label(&label);

                let mut state = self.state.write().await;
                state.last_result = Some(result.clone());

                log::info!("Consulta API bem-sucedida: {}", result.summary());
            }
            Err(err) => {
                let label = format!("Erro: {}", err);
                self.set_label(&label);

                log::warn!("Consulta API falhou: {}", err);
            }
        }

        outcome
    }

    /// Retorna o resultado em cache da última consulta bem-sucedida, se houver.
    #[allow(dead_code)]
    pub async fn last_result(&self) -> Option<ConsultaResult> {
        self.state.read().await.last_result.clone()
    }

    /// Retorna o rótulo de exibição atual de forma síncrona.
    ///
    /// Projetado para ser chamado pelo construtor de menu do tray (código não-async).
    pub fn get_display_label(&self) -> String {
        self.display_label
            .lock()
            .expect("mutex display_label envenenado")
            .clone()
    }

    fn set_label(&self, label: &str) {
        *self
            .display_label
            .lock()
            .expect("mutex display_label envenenado") = label.to_string();
    }
}

// ---------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ConsultaResult;

    // --- Mock ---------------------------------------------------------------

    struct MockConsultaRepository(Result<ConsultaResult, DomainError>);

    impl ConsultaRepository for MockConsultaRepository {
        fn fetch(
            &self,
        ) -> Pin<Box<dyn Future<Output = Result<ConsultaResult, DomainError>> + Send + '_>>
        {
            let result = self.0.clone();
            Box::pin(async move { result })
        }
    }

    fn resultado_ok(mensagem: &str) -> ConsultaResult {
        ConsultaResult {
            success: true,
            data: None,
            message: Some(mensagem.to_string()),
        }
    }

    fn servico_sucesso(mensagem: &str) -> Arc<ConsultaService> {
        ConsultaService::new(Arc::new(MockConsultaRepository(Ok(resultado_ok(mensagem)))))
    }

    fn servico_falha() -> Arc<ConsultaService> {
        ConsultaService::new(Arc::new(MockConsultaRepository(Err(
            DomainError::ApiAuthFailed { reason: "token inválido".to_string() },
        ))))
    }

    // --- Testes -------------------------------------------------------------

    #[test]
    fn label_inicial_e_aguardando() {
        let svc = servico_sucesso("ok");
        assert_eq!(svc.get_display_label(), "Aguardando consulta...");
    }

    #[tokio::test]
    async fn last_result_none_antes_de_consultar() {
        let svc = servico_sucesso("ok");
        assert!(svc.last_result().await.is_none());
    }

    #[tokio::test]
    async fn consultar_sucesso_atualiza_label() {
        let svc = servico_sucesso("dados recebidos");
        svc.consultar().await.unwrap();

        let label = svc.get_display_label();
        assert!(label.contains("dados recebidos"), "label: {label}");
    }

    #[tokio::test]
    async fn consultar_sucesso_armazena_resultado_em_cache() {
        let svc = servico_sucesso("dados recebidos");
        svc.consultar().await.unwrap();

        let cached = svc.last_result().await.unwrap();
        assert_eq!(cached.message.unwrap(), "dados recebidos");
    }

    #[tokio::test]
    async fn consultar_falha_atualiza_label_com_erro() {
        let svc = servico_falha();
        assert!(svc.consultar().await.is_err());

        let label = svc.get_display_label();
        assert!(label.starts_with("Erro:"), "label: {label}");
    }

    #[tokio::test]
    async fn consultar_falha_nao_armazena_cache() {
        let svc = servico_falha();
        svc.consultar().await.ok();
        assert!(svc.last_result().await.is_none());
    }
}
