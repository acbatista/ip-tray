//! `ApiConsultaRepository` — concrete implementation of `ConsultaRepository`.
//!
//! Hits `GET /api/v1/consulta` using the shared [`ApiClient`] and maps the
//! HTTP response to the domain type [`ConsultaResult`].
//!
//! If the server returns a non-2xx status code the error body is captured and
//! surfaced as [`DomainError::ApiRequestFailed`].  Deserialisation failures
//! become [`DomainError::ApiResponseInvalid`].

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::application::ConsultaRepository;
use crate::domain::{ConsultaResult, DomainError};
use crate::infrastructure::api_client::ApiClient;

/// Path of the consulta endpoint, relative to `base_url`.
const CONSULTA_PATH: &str = "/api/v1/consulta";

/// Stateless repository — all state lives in [`ApiClient`] (token cache).
pub struct ApiConsultaRepository {
    client: Arc<ApiClient>,
}

impl ApiConsultaRepository {
    pub fn new(client: Arc<ApiClient>) -> Self {
        Self { client }
    }
}

impl ConsultaRepository for ApiConsultaRepository {
    /// Issues `GET /api/v1/consulta` and returns the deserialised response.
    ///
    /// Returns a boxed future to satisfy the object-safety requirement of
    /// `dyn ConsultaRepository` without the `async-trait` crate.
    fn fetch(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<ConsultaResult, DomainError>> + Send + '_>> {
        Box::pin(async move {
            let response = self.client.get(CONSULTA_PATH).await?;

            let status = response.status();

            if !status.is_success() {
                let body = response.text().await.unwrap_or_default();
                return Err(DomainError::ApiRequestFailed {
                    status: status.as_u16(),
                    reason: body,
                });
            }

            response.json::<ConsultaResult>().await.map_err(|e| {
                DomainError::ApiResponseInvalid {
                    reason: e.to_string(),
                }
            })
        })
    }
}
