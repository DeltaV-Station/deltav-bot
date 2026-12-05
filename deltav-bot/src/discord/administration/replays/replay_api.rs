use poise::serenity_prelude::CreateEmbed;
use regex::Regex;
use reqwest::{
    Url,
    header::{ACCEPT, HeaderMap, HeaderValue},
};
use serde::Deserialize;
use std::sync::LazyLock;
use thiserror::Error;

// Lazylock since statics cannot be initialized with non-const code
static REPLAY_FILENAME_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?<server>.+)-\d{4}_\d{2}_\d{2}-\d{2}_\d{2}-round_(?<round>\d+)\.zip$").unwrap()
});

#[derive(Clone, Debug)]
pub struct Replay {
    pub replay_id: i64,
    pub replay_server: String,
    pub replay_size_bytes: u64,
    pub replay_url: Url,
}

#[derive(Clone)]
pub struct ReplayApi {
    base_url: Url,
    client: reqwest::Client,
}

#[derive(Deserialize, Debug)]
struct CaddyJsonDirectoryItem {
    name: String,
    size: u64,
    url: String,
    is_dir: bool,
}

impl ReplayApi {
    pub fn new(base_url: Url) -> Result<Self, ReplayError> {
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));

        Ok(Self {
            base_url,
            client: reqwest::ClientBuilder::new()
                .default_headers(headers)
                .build()?,
        })
    }

    pub async fn get_replays(&self) -> Result<Vec<Replay>, ReplayError> {
        let resp = self.client.get(self.base_url.clone()).send().await?;

        let resp_status = resp.status();
        let resp_str = resp.text().await?;

        if !resp_status.is_success() {
            return Err(ReplayError::EndpointError(resp_status.as_u16()));
        }

        let items: Vec<CaddyJsonDirectoryItem> = serde_json::from_str(&resp_str)
            .map_err(|e| ReplayError::InvalidResponse(e.to_string()))?;

        let replays: Vec<Replay> = items
            .into_iter()
            .filter_map(|item| {
                if item.is_dir {
                    return None;
                }

                let captures = REPLAY_FILENAME_RE.captures(&item.name)?;
                Some(Replay {
                    replay_id: captures["round"].parse::<i64>().ok()?,
                    replay_server: captures["server"].to_string(),
                    replay_size_bytes: item.size,
                    replay_url: self.base_url.join(&item.url).ok()?,
                })
            })
            .collect();

        Ok(replays)
    }
}

impl Replay {
    pub fn get_embed(&self) -> CreateEmbed {
        CreateEmbed::new()
            .title(format!("Replay #{}", self.replay_id))
            .url(self.replay_url.clone())
            .description(format!("Originally played on `{}`.", self.replay_server))
            .fields(vec![(
                "Size",
                format!("{} MB", self.replay_size_bytes / 1_000_000),
                true,
            )])
    }
}

#[derive(Debug, Error)]
pub enum ReplayError {
    #[error("Internal error (reqwest): {0}")]
    ReqwestError(#[from] reqwest::Error),
    #[error("Replay API returned {0}")]
    EndpointError(u16),
    #[error("Replay API call returned invalid response: {0}")]
    InvalidResponse(String),
}
