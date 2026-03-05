//! `ConsultaResult` — objeto de valor que representa uma resposta bem-sucedida
//! da API externa de consulta.
//!
//! O campo `data` carrega o payload JSON bruto retornado pelo servidor.
//! O uso de `serde_json::Value` mantém o domínio agnóstico ao formato exato
//! da resposta, que pode variar entre versões da API.

use serde::Deserialize;

/// Representa a resposta de `GET /api/v1/consulta`.
///
/// Instâncias são criadas pela camada de infraestrutura após deserializar a
/// resposta HTTP, sendo então gerenciadas pelo `ConsultaService`.
#[derive(Debug, Clone, Deserialize)]
pub struct ConsultaResult {
    /// Indica se a operação foi bem-sucedida no lado do servidor.
    pub success: bool,

    /// Payload JSON arbitrário retornado pelo servidor.
    #[allow(dead_code)]
    pub data: Option<serde_json::Value>,

    /// Mensagem legível opcional retornada pelo servidor.
    pub message: Option<String>,
}

impl ConsultaResult {
    /// Retorna um resumo curto e legível adequado para exibição na interface.
    pub fn summary(&self) -> String {
        self.message
            .clone()
            .unwrap_or_else(|| if self.success { "OK".to_string() } else { "Falha".to_string() })
    }
}

// ---------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn resultado(success: bool, message: Option<&str>) -> ConsultaResult {
        ConsultaResult {
            success,
            data: None,
            message: message.map(str::to_string),
        }
    }

    #[test]
    fn summary_retorna_mensagem_quando_presente() {
        let r = resultado(true, Some("Consulta realizada"));
        assert_eq!(r.summary(), "Consulta realizada");
    }

    #[test]
    fn summary_retorna_ok_quando_sucesso_sem_mensagem() {
        let r = resultado(true, None);
        assert_eq!(r.summary(), "OK");
    }

    #[test]
    fn summary_retorna_falha_quando_insucesso_sem_mensagem() {
        let r = resultado(false, None);
        assert_eq!(r.summary(), "Falha");
    }

    #[test]
    fn deserializa_json_completo() {
        let json = r#"{"success":true,"data":{"id":1},"message":"tudo ok"}"#;
        let r: ConsultaResult = serde_json::from_str(json).unwrap();
        assert!(r.success);
        assert_eq!(r.message.unwrap(), "tudo ok");
        assert!(r.data.is_some());
    }

    #[test]
    fn deserializa_json_com_campos_opcionais_ausentes() {
        let json = r#"{"success":false}"#;
        let r: ConsultaResult = serde_json::from_str(json).unwrap();
        assert!(!r.success);
        assert!(r.message.is_none());
        assert!(r.data.is_none());
    }
}
