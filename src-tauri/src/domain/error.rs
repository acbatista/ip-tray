//! Tipos de erro do domínio.
//!
//! O uso de `thiserror` mantém as definições concisas e garante que as
//! implementações de `Display` e `Error` sejam geradas automaticamente.

use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum DomainError {
    // -----------------------------------------------------------------------
    // Erros de rede local
    // -----------------------------------------------------------------------
    #[error("não foi possível detectar o endereço IP local: {reason}")]
    IpDetectionFailed { reason: String },

    #[error("nenhuma interface de rede está disponível")]
    NoInterfaceAvailable,

    // -----------------------------------------------------------------------
    // Erros da API externa
    // -----------------------------------------------------------------------

    /// Credenciais (client_id / client_secret) não foram fornecidas.
    #[allow(dead_code)]
    #[error("credenciais da API não configuradas (defina CONSULTA_CLIENT_ID e CONSULTA_CLIENT_SECRET)")]
    ApiCredentialsMissing,

    /// O endpoint de token rejeitou as credenciais ou retornou resposta inesperada.
    #[error("autenticação na API falhou: {reason}")]
    ApiAuthFailed { reason: String },

    /// A API retornou código HTTP não-2xx.
    #[error("requisição à API falhou (HTTP {status}): {reason}")]
    ApiRequestFailed { status: u16, reason: String },

    /// O corpo da resposta da API não pôde ser deserializado no tipo esperado.
    #[error("resposta da API inválida: {reason}")]
    ApiResponseInvalid { reason: String },
}

// ---------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ip_detection_failed_exibe_razao() {
        let err = DomainError::IpDetectionFailed { reason: "timeout".to_string() };
        assert_eq!(err.to_string(), "não foi possível detectar o endereço IP local: timeout");
    }

    #[test]
    fn no_interface_available_exibe_mensagem() {
        let err = DomainError::NoInterfaceAvailable;
        assert_eq!(err.to_string(), "nenhuma interface de rede está disponível");
    }

    #[test]
    fn api_auth_failed_exibe_razao() {
        let err = DomainError::ApiAuthFailed { reason: "401 Unauthorized".to_string() };
        assert!(err.to_string().contains("401 Unauthorized"));
    }

    #[test]
    fn api_request_failed_exibe_status_e_razao() {
        let err = DomainError::ApiRequestFailed {
            status: 503,
            reason: "Service Unavailable".to_string(),
        };
        let msg = err.to_string();
        assert!(msg.contains("503"));
        assert!(msg.contains("Service Unavailable"));
    }

    #[test]
    fn api_response_invalid_exibe_razao() {
        let err = DomainError::ApiResponseInvalid { reason: "campo ausente".to_string() };
        assert!(err.to_string().contains("campo ausente"));
    }

    #[test]
    fn domain_error_e_clonavel() {
        let original = DomainError::IpDetectionFailed { reason: "erro".to_string() };
        let cloned = original.clone();
        assert_eq!(original.to_string(), cloned.to_string());
    }
}
