use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::discord::administration::vast_api::VastError;

#[derive(Serialize, Deserialize, Debug)]
pub struct Vast429Response {
    pub detail: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Vast401Response {
    pub error: String,
    pub msg: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct VastBasicErrorResponse {
    pub success: bool,
    pub error: String,
    pub msg: String,
}

#[derive(Debug)]
pub struct VastEndpointError {
    success: bool,
    error_kind: String,
    message: String,
}

pub async fn handle_error_response(
    api_url: impl Into<String>,
    status_code: StatusCode,
    response_text: impl AsRef<str>,
) -> Result<Option<VastEndpointError>, VastError> {
    let api_url = api_url.into();
    let response_text = response_text.as_ref();

    match status_code {
        StatusCode::OK => Ok(None),
        StatusCode::TOO_MANY_REQUESTS => {
            let data = serde_json::from_str::<Vast429Response>(response_text)
                .map_err(|e| VastError::InvalidResponse(api_url, e.to_string()))?;
            Ok(Some(VastEndpointError {
                success: false,
                error_kind: "Too many request".into(),
                message: data.detail,
            }))
        }
        StatusCode::UNAUTHORIZED => {
            let data = serde_json::from_str::<Vast401Response>(response_text)
                .map_err(|e| VastError::InvalidResponse(api_url, e.to_string()))?;
            Ok(Some(VastEndpointError {
                success: false,
                error_kind: data.error,
                message: data.msg,
            }))
        }
        _ => {
            let data = serde_json::from_str::<VastBasicErrorResponse>(response_text)
                .map_err(|e| VastError::InvalidResponse(api_url, e.to_string()))?;
            Ok(Some(VastEndpointError {
                success: data.success,
                error_kind: data.error,
                message: data.msg,
            }))
        }
    }
}
