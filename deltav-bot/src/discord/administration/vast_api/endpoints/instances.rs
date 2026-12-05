use std::collections::HashMap;

use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;
use tracing::error;

use crate::discord::administration::vast_api::{
    Vast,
    VastError::{self, InvalidResponse, ReqwestError},
    endpoints::errors::handle_error_response,
};

#[skip_serializing_none]
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct InstanceCreateRequest {
    pub client_id: Option<String>,
    pub image: String,
    pub disk: Option<f64>, // In GB
    pub label: Option<String>,
    pub env: Option<HashMap<String, String>>,
    pub cancel_unavail: Option<bool>,
    pub runtype: Option<String>,
    pub args_str: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InstanceCreateResponse {
    pub success: bool,
    pub new_contract: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct VastInstancePortMapping {
    #[serde(rename = "HostPort")]
    pub host_port: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct VastInstance {
    pub id: i64,
    pub label: Option<String>,
    pub actual_status: Option<String>,
    pub intended_status: Option<String>,
    pub status_msg: Option<String>,
    pub public_ipaddr: Option<String>,
    pub ports: Option<HashMap<String, Vec<VastInstancePortMapping>>>,
    pub dph_total: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct VastInstanceGetResponse {
    pub instances: VastInstance,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct VastInstanceListResponse {
    pub instances: Vec<VastInstance>,
}

impl VastInstance {
    // Helper function to quickly construct the URL for the selkies interface
    pub fn get_url(&self) -> Option<Url> {
        let Some(ip) = &self.public_ipaddr else {
            return None;
        };
        let Some(ports) = &self.ports else {
            return None;
        };
        let Some(mappings) = ports.get("8080/tcp") else {
            return None;
        };
        let Some(mapping) = mappings.first() else {
            return None;
        };
        Url::parse(&format!("https://{}:{}", ip, mapping.host_port)).ok()
    }
}

impl Vast {
    pub async fn create_instance(
        &self,
        offer_id: i64,
        request: InstanceCreateRequest,
    ) -> Result<InstanceCreateResponse, VastError> {
        let api_url = format!("{}/v0/asks/{offer_id}/", self.api_url);

        let resp = self
            .http
            .put(&api_url)
            .json::<InstanceCreateRequest>(&request)
            .send()
            .await
            .map_err(|e| ReqwestError(e))?;

        let resp_status = resp.status();
        let resp_str = resp.text().await.map_err(|e| ReqwestError(e))?;

        if let Some(e) = handle_error_response(&api_url, resp_status, &resp_str).await? {
            error!(
                "Vast create_instance failed \nRequest: {}\nResponse: {resp_str}",
                serde_json::to_string(&request).unwrap_or_else(|_| "failed to serialize".into())
            );
            return Err(VastError::EndpointError(resp_status.as_u16(), e));
        }

        match serde_json::from_str::<InstanceCreateResponse>(&resp_str) {
            Ok(x) => {
                return Ok(x);
            }
            Err(e) => {
                return Err(InvalidResponse(api_url, e.to_string()));
            }
        };
    }

    pub async fn get_instance(&self, instance_id: i64) -> Result<VastInstance, VastError> {
        let api_url = format!("{}/v1/instances/{instance_id}/", self.api_url);

        let resp = self
            .http
            .get(&api_url)
            .send()
            .await
            .map_err(|e| ReqwestError(e))?;

        let resp_status = resp.status();
        let resp_str = resp.text().await.map_err(|e| ReqwestError(e))?;

        if let Some(e) = handle_error_response(&api_url, resp_status, &resp_str).await? {
            return Err(VastError::EndpointError(resp_status.as_u16(), e));
        }

        match serde_json::from_str::<VastInstanceGetResponse>(&resp_str) {
            Ok(x) => {
                return Ok(x.instances);
            }
            Err(e) => {
                return Err(InvalidResponse(api_url, e.to_string()));
            }
        };
    }

    pub async fn list_instances(&self) -> Result<VastInstanceListResponse, VastError> {
        let api_url = format!("{}/v1/instances/", self.api_url);

        let resp = self
            .http
            .get(&api_url)
            .send()
            .await
            .map_err(|e| ReqwestError(e))?;

        let resp_status = resp.status();
        let resp_str = resp.text().await.map_err(|e| ReqwestError(e))?;

        if let Some(e) = handle_error_response(&api_url, resp_status, &resp_str).await? {
            return Err(VastError::EndpointError(resp_status.as_u16(), e));
        }

        match serde_json::from_str::<VastInstanceListResponse>(&resp_str) {
            Ok(x) => {
                return Ok(x);
            }
            Err(e) => {
                return Err(InvalidResponse(api_url, e.to_string()));
            }
        };
    }

    pub async fn delete_instance(&self, instance_id: i64) -> Result<(), VastError> {
        let api_url = format!("{}/v0/instances/{instance_id}/", self.api_url);

        let resp = self
            .http
            .delete(&api_url)
            .send()
            .await
            .map_err(|e| ReqwestError(e))?;

        let resp_status = resp.status();
        let resp_str = resp.text().await.map_err(|e| ReqwestError(e))?;

        if let Some(e) = handle_error_response(&api_url, resp_status, &resp_str).await? {
            return Err(VastError::EndpointError(resp_status.as_u16(), e));
        }

        Ok(())
    }
}
