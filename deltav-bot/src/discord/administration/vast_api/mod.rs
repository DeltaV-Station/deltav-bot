use reqwest::header::HeaderMap;
use reqwest::header::HeaderValue;
use thiserror::Error;

use crate::discord::administration::vast_api::VastError::InvalidApiKey;
use crate::discord::administration::vast_api::VastError::ReqwestError;
use crate::discord::administration::vast_api::endpoints::errors::VastEndpointError;

#[derive(Clone)]
pub struct Vast {
    api_url: String,
    http: reqwest::Client,
}

pub mod endpoints;
pub mod errors;

impl Vast {
    pub fn new(api_key: impl Into<String>) -> Result<Self, VastError> {
        let api_key = api_key.into();
        let mut auth_value =
            HeaderValue::from_str(&format!("Bearer {api_key}")).map_err(|_| InvalidApiKey)?;
        auth_value.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert("Authorization", auth_value);

        Ok(Self {
            api_url: "https://console.vast.ai/api".into(),
            http: reqwest::ClientBuilder::new()
                .default_headers(headers)
                .build()
                .map_err(|e| ReqwestError(Box::new(e)))?,
        })
    }
}

#[derive(Debug, Error)]
pub enum VastError {
    #[error("Provided API key vas invalid.")]
    InvalidApiKey,
    #[error("Internal error (reqwest): {0}")]
    ReqwestError(Box<dyn std::error::Error>),
    #[error("Vast API returned {0} response: {1:#?}")]
    EndpointError(u16, VastEndpointError),
    #[error("Vast API call to {0} returned invalid response: {1}")]
    InvalidResponse(String, String),
}
