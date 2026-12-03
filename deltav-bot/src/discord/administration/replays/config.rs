use std::sync::Arc;

use reqwest::Url;
use sqlx::{Pool, Sqlite};
use tokio::sync::RwLock;
use tracing::{error, info, warn};

use crate::discord::{
    HandledError,
    administration::{replays::data::ReplayApi, vast_api::Vast},
};

#[derive(Clone)]
pub struct ReplayConfig {
    db: Pool<Sqlite>,
    cache: Arc<RwLock<ReplayConfigCache>>,
}

#[derive(Default)]
struct ReplayConfigCache {
    vast: Option<Vast>,
    replays: Option<ReplayApi>,
}

impl ReplayConfig {
    pub fn empty(db: Pool<Sqlite>) -> Self {
        Self {
            db,
            cache: Arc::new(RwLock::new(ReplayConfigCache::default())),
        }
    }

    pub async fn from_db(db: Pool<Sqlite>) -> Result<Self, Box<dyn std::error::Error>> {
        info!("Loading replay config from database...");
        let Some(row) = sqlx::query!("SELECT * FROM replay_config WHERE id = 1")
            .fetch_optional(&db)
            .await?
        else {
            warn!("Missing replay_config row.");
            return Ok(Self::empty(db));
        };

        let mut cache = ReplayConfigCache::default();

        if let Some(key) = row.vast_api_key {
            cache.vast = Some(Vast::new(key)?);
        }

        if let Some(url) = row.replay_api_url.as_deref() {
            match Url::parse(url) {
                Ok(url) => cache.replays = Some(ReplayApi::new(url)?),
                Err(e) => warn!("Invalid replay_api_url in database: {e}"),
            }
        }

        Ok(Self {
            db,
            cache: Arc::new(RwLock::new(cache)),
        })
    }

    pub async fn set_vast_api_key(&self, key: Option<String>) -> Result<(), HandledError> {
        let vast = match &key {
            Some(k) => Some(Vast::new(k).map_err(|e| {
                error!("Failed to create Vast instance: {e}");
                HandledError::InternalError
            })?),
            None => None,
        };

        sqlx::query!(
            "INSERT INTO replay_config (id, vast_api_key) VALUES (1, ?) ON CONFLICT(id) DO UPDATE SET vast_api_key = excluded.vast_api_key",
            key.as_deref()
        )
        .execute(&self.db)
        .await.map_err(|e| {
            error!("Failed to save vast_api_key: {e}");
            HandledError::InternalError
        })?;

        let mut cache = self.cache.write().await;
        cache.vast = vast;

        Ok(())
    }

    pub async fn set_replay_api_url(&self, url: Option<String>) -> Result<(), HandledError> {
        let parsed = match url {
            Some(u) => Some(Url::parse(&u).map_err(|_| {
                HandledError::UserfacingError(format!("Invalid URL specified for replay API."))
            })?),
            None => None,
        };

        let replay_api = match &parsed {
            Some(u) => Some(ReplayApi::new(u.clone()).map_err(|e| {
                error!("Failed to create ReplayApi: {e}");
                HandledError::InternalError
            })?),
            None => None,
        };

        sqlx::query!(
            "INSERT INTO replay_config (id, replay_api_url) VALUES (1, ?) ON CONFLICT(id) DO UPDATE SET replay_api_url = excluded.replay_api_url",
            parsed.as_ref().map(|u| u.as_str())
        )
        .execute(&self.db)
        .await.map_err(|e| {
            error!("Failed to save replay_api_url: {e}");
            HandledError::InternalError
        })?;

        let mut cache = self.cache.write().await;
        cache.replays = replay_api;

        Ok(())
    }

    pub async fn get_vast(&self) -> Option<Vast> {
        self.cache.read().await.vast.clone()
    }

    pub async fn get_replays(&self) -> Option<ReplayApi> {
        self.cache.read().await.replays.clone()
    }
}
