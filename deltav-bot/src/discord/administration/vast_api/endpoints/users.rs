use serde::{Deserialize, Serialize};

use crate::discord::administration::vast_api::{
    Vast,
    VastError::{self, InvalidResponse, ReqwestError},
    endpoints::errors::handle_error_response,
};

// GET /api/v0/users/current/
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct UsersCurrentResponse {
    id: i64,
    key_id: i64,
    email: String,
    credit: f64,
    ssh_key: String,
}

impl Vast {
    pub async fn user_data(&self) -> Result<UsersCurrentResponse, VastError> {
        let api_url = format!("{}/v0/users/current/", self.api_url);

        let resp = self
            .http
            .get(&api_url)
            .send()
            .await
            .map_err(|e| ReqwestError(Box::new(e)))?;

        let resp_status = resp.status();
        let resp_str = resp.text().await.map_err(|e| ReqwestError(Box::new(e)))?;

        if let Some(e) = handle_error_response(&api_url, resp_status, &resp_str).await? {
            return Err(VastError::EndpointError(resp_status.as_u16(), e));
        }

        match serde_json::from_str::<UsersCurrentResponse>(&resp_str) {
            Ok(x) => {
                return Ok(x);
            }
            Err(e) => {
                return Err(InvalidResponse(api_url, e.to_string()));
            }
        };
    }
}
