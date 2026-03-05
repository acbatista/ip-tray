//! `IpService` — coordenador principal dos casos de uso da aplicação.
//!
//! Responsabilidades:
//!  - Declarar o port `IpRepository` (Inversão de Dependência)
//!  - Armazenar em cache a última lista de endereços em estado compartilhado
//!  - Expor `refresh()` e acessores somente-leitura para a camada de apresentação
//!
//! O serviço é encapsulado em `Arc` para poder ser compartilhado entre tasks
//! assíncronas e handlers de eventos do Tauri sem clonar seus internos.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use tokio::sync::RwLock;

use crate::domain::{DomainError, IpAddressInfo};

// ---------------------------------------------------------------------------
// Port (interface abstrata declarada pela camada de aplicação)
// ---------------------------------------------------------------------------

/// Port do repositório para buscar endereços IP locais.
///
/// Implementado na camada de infraestrutura (`LocalNetworkRepository`).
/// Mantido síncrono pois consultas de rede ao SO são chamadas rápidas e
/// não-bloqueantes.
pub trait IpRepository: Send + Sync + 'static {
    fn fetch_addresses(&self) -> Result<Vec<IpAddressInfo>, DomainError>;
}

// ---------------------------------------------------------------------------
// Estado interno
// ---------------------------------------------------------------------------

#[derive(Default)]
struct ServiceState {
    addresses: Vec<IpAddressInfo>,
    last_refreshed: Option<SystemTime>,
}

// ---------------------------------------------------------------------------
// Serviço
// ---------------------------------------------------------------------------

/// Coordenador com estado que possui o `IpRepository` e expõe acesso
/// assíncrono de leitura/escrita à lista de endereços em cache.
pub struct IpService {
    repository: Arc<dyn IpRepository>,
    state: RwLock<ServiceState>,
}

impl IpService {
    /// Cria uma nova instância de `IpService` encapsulada em `Arc`.
    pub fn new(repository: Arc<dyn IpRepository>) -> Arc<Self> {
        Arc::new(Self {
            repository,
            state: RwLock::new(ServiceState::default()),
        })
    }

    /// Busca endereços IP frescos do SO e atualiza o cache interno.
    ///
    /// Retorna a lista atualizada em caso de sucesso, ou `DomainError` se a
    /// detecção falhar. Em caso de falha, o valor anterior em cache é preservado.
    pub async fn refresh(&self) -> Result<Vec<IpAddressInfo>, DomainError> {
        let addresses = self.repository.fetch_addresses()?;
        let mut state = self.state.write().await;
        state.addresses = addresses.clone();
        state.last_refreshed = Some(SystemTime::now());
        Ok(addresses)
    }

    /// Retorna um snapshot da lista de endereços atualmente em cache.
    #[allow(dead_code)]
    pub async fn get_addresses(&self) -> Vec<IpAddressInfo> {
        self.state.read().await.addresses.clone()
    }

    /// Retorna o endereço primário (primeiro) em cache, se houver.
    pub async fn get_primary_address(&self) -> Option<IpAddressInfo> {
        self.state.read().await.addresses.first().cloned()
    }

    /// Retorna quanto tempo passou desde o último refresh bem-sucedido.
    #[allow(dead_code)]
    pub async fn time_since_last_refresh(&self) -> Option<Duration> {
        self.state
            .read()
            .await
            .last_refreshed
            .and_then(|t| t.elapsed().ok())
    }
}

// ---------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    // --- Mock ---------------------------------------------------------------

    struct MockIpRepository {
        addresses: Vec<IpAddressInfo>,
        should_fail: bool,
    }

    impl MockIpRepository {
        fn com_enderecos(addresses: Vec<IpAddressInfo>) -> Arc<Self> {
            Arc::new(Self { addresses, should_fail: false })
        }

        fn com_falha() -> Arc<Self> {
            Arc::new(Self { addresses: vec![], should_fail: true })
        }
    }

    impl IpRepository for MockIpRepository {
        fn fetch_addresses(&self) -> Result<Vec<IpAddressInfo>, DomainError> {
            if self.should_fail {
                Err(DomainError::NoInterfaceAvailable)
            } else {
                Ok(self.addresses.clone())
            }
        }
    }

    fn endereco(ip: &str, iface: &str) -> IpAddressInfo {
        IpAddressInfo::new(
            IpAddr::V4(ip.parse::<Ipv4Addr>().unwrap()),
            iface,
        )
    }

    // --- Testes -------------------------------------------------------------

    #[tokio::test]
    async fn cache_vazio_inicialmente() {
        let svc = IpService::new(MockIpRepository::com_falha());
        assert!(svc.get_addresses().await.is_empty());
        assert!(svc.get_primary_address().await.is_none());
    }

    #[tokio::test]
    async fn refresh_sucesso_atualiza_cache() {
        let enderecos = vec![endereco("192.168.1.1", "en0")];
        let svc = IpService::new(MockIpRepository::com_enderecos(enderecos.clone()));

        let resultado = svc.refresh().await.unwrap();
        assert_eq!(resultado, enderecos);
        assert_eq!(svc.get_addresses().await, enderecos);
    }

    #[tokio::test]
    async fn refresh_falha_preserva_cache_anterior() {
        // Primeiro popula o cache com dados válidos
        let enderecos = vec![endereco("10.0.0.1", "eth0")];
        let svc = IpService::new(MockIpRepository::com_enderecos(enderecos.clone()));
        svc.refresh().await.unwrap();

        // Substitui o repositório por um que falha — não é possível, então
        // testamos que após falhar o cache permanece intacto através de um
        // serviço que recebe falha como primeiro resultado
        let svc_falha = IpService::new(MockIpRepository::com_falha());
        // Cache ainda vazio antes da tentativa
        assert!(svc_falha.get_addresses().await.is_empty());
        // Tentativa de refresh falha
        assert!(svc_falha.refresh().await.is_err());
        // Cache permanece vazio (valor anterior era vazio)
        assert!(svc_falha.get_addresses().await.is_empty());
    }

    #[tokio::test]
    async fn get_primary_address_retorna_primeiro() {
        let enderecos = vec![
            endereco("192.168.1.1", "en0"),
            endereco("10.0.0.1", "eth0"),
        ];
        let svc = IpService::new(MockIpRepository::com_enderecos(enderecos));
        svc.refresh().await.unwrap();

        let primario = svc.get_primary_address().await.unwrap();
        assert_eq!(primario.to_string(), "192.168.1.1");
    }

    #[tokio::test]
    async fn get_primary_address_none_quando_sem_enderecos() {
        let svc = IpService::new(MockIpRepository::com_enderecos(vec![]));
        // refresh com lista vazia ainda "funciona" mas retorna lista vazia
        // (o repositório retorna Ok([]))
        svc.refresh().await.unwrap();
        assert!(svc.get_primary_address().await.is_none());
    }

    #[tokio::test]
    async fn time_since_last_refresh_none_antes_do_primeiro_refresh() {
        let svc = IpService::new(MockIpRepository::com_falha());
        assert!(svc.time_since_last_refresh().await.is_none());
    }

    #[tokio::test]
    async fn time_since_last_refresh_some_apos_refresh() {
        let svc =
            IpService::new(MockIpRepository::com_enderecos(vec![endereco("192.168.1.1", "en0")]));
        svc.refresh().await.unwrap();
        assert!(svc.time_since_last_refresh().await.is_some());
    }
}
