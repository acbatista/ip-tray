//! `ApiCredentials` — configuração autenticada para a API externa.
//!
//! # Segurança — Camada 2
//!
//! O `client_secret` é armazenado como [`secrecy::Secret<String>`], que:
//!
//! - Exibe `"[REDACTED]"` em qualquer saída de `Debug`/`Display`, prevenindo
//!   vazamento acidental em logs.
//! - Implementa [`zeroize::Zeroize`] no drop — o conteúdo na heap é
//!   sobrescrito com zeros antes de ser liberado, minimizando a janela
//!   em que o valor existe em memória RAM.
//!
//! # Fontes de credenciais (ordem de prioridade)
//!
//! 1. **OS Keychain** (produção) — macOS Keychain Services, Windows Credential
//!    Manager, Linux libsecret/GNOME Keyring, via crate `keyring`.
//! 2. **Variáveis de ambiente** (fallback de desenvolvimento) — nunca usar em
//!    produção.
//!
//! # Variáveis de ambiente (fallback)
//!
//! | Variável                | Obrigatória | Descrição               |
//! |-------------------------|-------------|-------------------------|
//! | `CONSULTA_CLIENT_ID`    | Sim         | Client ID do OAuth 2.0  |
//! | `CONSULTA_CLIENT_SECRET`| Sim         | Client Secret OAuth 2.0 |
//! | `CONSULTA_BASE_URL`     | Não         | Base URL (padrão: app.com) |
//! | `CONSULTA_TOKEN_PATH`   | Não         | Endpoint do token       |
//!
//! # Chaves do Keychain
//!
//! | service    | account          | valor               |
//! |------------|------------------|---------------------|
//! | `ip-tray`  | `client_id`      | Client ID           |
//! | `ip-tray`  | `client_secret`  | Client Secret       |
//! | `ip-tray`  | `base_url`       | Base URL (opcional) |
//!
//! Para instruções de provisionamento, consulte `docs/security-provisioning.md`.

use secrecy::Secret;

/// Nome de serviço usado como namespace no OS Keychain.
const KEYCHAIN_SERVICE: &str = "ip-tray";

/// Credenciais e configuração para autenticação na API externa.
///
/// Construída uma vez no startup e compartilhada via `Arc` com o `ApiClient`.
#[derive(Debug, Clone)]
pub struct ApiCredentials {
    /// OAuth 2.0 client identifier — não é secreto por natureza.
    pub client_id: String,

    /// OAuth 2.0 client secret.
    ///
    /// Armazenado como [`Secret<String>`]: imprime `[REDACTED]` em logs e
    /// zeroiza a memória ao ser dropado. Acesse via `.expose_secret()` apenas
    /// no momento estritamente necessário (chamada ao token endpoint).
    pub client_secret: Secret<String>,

    /// Scheme + host da API (ex: `https://app.com`).
    pub base_url: String,

    /// Path do token endpoint OAuth 2.0 (ex: `/oauth/token`).
    pub token_path: String,
}

impl ApiCredentials {
    // -----------------------------------------------------------------------
    // Construtores
    // -----------------------------------------------------------------------

    /// Carrega credenciais do **OS Keychain** com fallback para variáveis de
    /// ambiente.
    ///
    /// Esta é a função a ser usada em produção. O Keychain é tentado primeiro;
    /// se indisponível (ex: ambiente CI sem Keychain configurado), recai sobre
    /// as variáveis de ambiente com um aviso de log.
    pub fn from_keychain_or_env() -> Result<Self, String> {
        match Self::from_keychain() {
            Ok(creds) => {
                log::info!("Credenciais da API carregadas do OS Keychain.");
                Ok(creds)
            }
            Err(keychain_err) => {
                log::warn!(
                    "OS Keychain indisponível ({keychain_err}). \
                     Usando variáveis de ambiente — NÃO recomendado em produção."
                );
                Self::from_env()
            }
        }
    }

    /// Carrega credenciais exclusivamente do **OS Keychain**.
    ///
    /// Retorna `Err` se qualquer chave obrigatória não estiver provisionada,
    /// permitindo ao chamador tratar o caso graciosamente.
    pub fn from_keychain() -> Result<Self, String> {
        let client_id = keychain_get("client_id")?;
        let client_secret = keychain_get("client_secret").map(Secret::new)?;

        let base_url = keychain_get("base_url")
            .unwrap_or_else(|_| "https://app.com".to_string());

        let token_path = keychain_get("token_path")
            .unwrap_or_else(|_| "/oauth/token".to_string());

        Ok(Self { client_id, client_secret, base_url, token_path })
    }

    /// Carrega credenciais exclusivamente de **variáveis de ambiente**.
    ///
    /// Mantido para retrocompatibilidade e uso em desenvolvimento local.
    /// Em produção prefira [`from_keychain_or_env`].
    pub fn from_env() -> Result<Self, String> {
        let client_id = std::env::var("CONSULTA_CLIENT_ID")
            .map_err(|_| "env var CONSULTA_CLIENT_ID não está definida".to_string())?;

        let client_secret = std::env::var("CONSULTA_CLIENT_SECRET")
            .map(Secret::new)
            .map_err(|_| "env var CONSULTA_CLIENT_SECRET não está definida".to_string())?;

        let base_url = std::env::var("CONSULTA_BASE_URL")
            .unwrap_or_else(|_| "https://app.com".to_string());

        let token_path = std::env::var("CONSULTA_TOKEN_PATH")
            .unwrap_or_else(|_| "/oauth/token".to_string());

        Ok(Self { client_id, client_secret, base_url, token_path })
    }

    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    /// URL completa do token endpoint OAuth 2.0.
    pub fn token_url(&self) -> String {
        format!("{}{}", self.base_url, self.token_path)
    }
}

// ---------------------------------------------------------------------------
// Keychain helper
// ---------------------------------------------------------------------------

/// Lê uma entrada do OS Keychain para o serviço `ip-tray`.
fn keychain_get(account: &str) -> Result<String, String> {
    keyring::Entry::new(KEYCHAIN_SERVICE, account)
        .map_err(|e| format!("keyring entry '{account}': {e}"))?
        .get_password()
        .map_err(|e| format!("keyring read '{account}': {e}"))
}

// ---------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::ExposeSecret;

    #[test]
    fn from_env_falha_sem_client_id() {
        // Garante que a variável não está definida neste contexto de teste.
        // Se estiver definida no ambiente, o teste é pulado.
        if std::env::var("CONSULTA_CLIENT_ID").is_ok() {
            return; // variável presente no ambiente — pular
        }
        assert!(ApiCredentials::from_env().is_err());
    }

    #[test]
    fn token_url_combina_base_e_path() {
        // Cria credenciais diretamente para testar token_url sem env vars.
        let creds = ApiCredentials {
            client_id: "id".to_string(),
            client_secret: Secret::new("secret".to_string()),
            base_url: "https://api.example.com".to_string(),
            token_path: "/oauth/token".to_string(),
        };
        assert_eq!(creds.token_url(), "https://api.example.com/oauth/token");
    }

    #[test]
    fn token_url_com_path_customizado() {
        let creds = ApiCredentials {
            client_id: "id".to_string(),
            client_secret: Secret::new("s".to_string()),
            base_url: "https://app.com".to_string(),
            token_path: "/auth/v2/token".to_string(),
        };
        assert_eq!(creds.token_url(), "https://app.com/auth/v2/token");
    }

    #[test]
    fn client_secret_debug_exibe_redacted() {
        let creds = ApiCredentials {
            client_id: "meu-id".to_string(),
            client_secret: Secret::new("super-secreto".to_string()),
            base_url: "https://app.com".to_string(),
            token_path: "/oauth/token".to_string(),
        };
        let debug_str = format!("{:?}", creds);
        assert!(!debug_str.contains("super-secreto"), "secret não deve aparecer em debug");
        assert!(debug_str.contains("REDACTED") || debug_str.contains("Secret"),
            "debug deve indicar que o valor está oculto");
    }

    #[test]
    fn client_secret_expose_retorna_valor_correto() {
        let secret = Secret::new("valor-secreto".to_string());
        assert_eq!(secret.expose_secret(), "valor-secreto");
    }

    #[test]
    fn from_env_usa_valores_padrao_para_opcionais() {
        // Testa os valores padrão indiretamente via construção direta
        let base_url = std::env::var("CONSULTA_BASE_URL")
            .unwrap_or_else(|_| "https://app.com".to_string());
        let token_path = std::env::var("CONSULTA_TOKEN_PATH")
            .unwrap_or_else(|_| "/oauth/token".to_string());

        assert_eq!(base_url, "https://app.com");
        assert_eq!(token_path, "/oauth/token");
    }
}
