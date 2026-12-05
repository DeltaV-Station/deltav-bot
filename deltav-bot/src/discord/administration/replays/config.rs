use std::sync::Arc;

use reqwest::Url;
use sqlx::{Pool, Sqlite};
use tokio::sync::RwLock;
use tracing::{error, info, warn};

use crate::discord::{
    HandledError,
    administration::{replays::replay_api::ReplayApi, vast_api::Vast},
};

#[derive(Clone)]
pub struct ReplayConfig {
    db: Pool<Sqlite>,
    cache: Arc<RwLock<ReplayConfigCache>>,
}

#[derive(Clone, Default)]
pub struct ReplaySettings {
    pub vast_api_key: Option<String>,
    pub replay_api_url: Option<Url>,
    pub docker_image: Option<String>,
    pub max_cost_usd: Option<f64>,
    pub default_ttl_minutes: Option<i64>,
}

#[derive(Default)]
struct ReplayConfigCache {
    settings: ReplaySettings,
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

        cache.settings.docker_image = row.docker_image.clone();
        cache.settings.max_cost_usd = row.max_cost_usd;
        cache.settings.default_ttl_minutes = row.default_ttl_minutes;

        if let Some(key) = row.vast_api_key {
            cache.vast = Some(Vast::new(key.clone())?);
            cache.settings.vast_api_key = Some(key);
        } else {
            cache.settings.vast_api_key = None;
        }

        if let Some(url) = row.replay_api_url.as_deref() {
            match Url::parse(url) {
                Ok(url) => {
                    cache.replays = Some(ReplayApi::new(url.clone())?);
                    cache.settings.replay_api_url = Some(url);
                }
                Err(e) => warn!("Invalid replay_api_url in database: {e}"),
            }
        } else {
            cache.settings.replay_api_url = None;
        }

        Ok(Self {
            db,
            cache: Arc::new(RwLock::new(cache)),
        })
    }

    pub async fn get_settings(&self) -> ReplaySettings {
        self.cache.read().await.settings.clone()
    }

    pub async fn update_settings(&self, settings: ReplaySettings) -> Result<(), HandledError> {
        let mut cache = self.cache.write().await;

        let vast = if settings.vast_api_key != cache.settings.vast_api_key {
            match &settings.vast_api_key {
                Some(k) => Some(Vast::new(k).map_err(|e| {
                    error!("Failed to create Vast instance: {e}");
                    HandledError::InternalError
                })?),
                None => None,
            }
        } else {
            cache.vast.clone()
        };

        let replays = if settings.replay_api_url != cache.settings.replay_api_url {
            match &settings.replay_api_url {
                Some(u) => Some(ReplayApi::new(u.clone()).map_err(|e| {
                    error!("Failed to create ReplayApi: {e}");
                    HandledError::InternalError
                })?),
                None => None,
            }
        } else {
            cache.replays.clone()
        };

        sqlx::query!(
            "INSERT INTO replay_config (id, vast_api_key, replay_api_url, docker_image, max_cost_usd, default_ttl_minutes) VALUES (1, ?, ?, ?, ?, ?) ON CONFLICT(id) DO UPDATE SET vast_api_key = excluded.vast_api_key, replay_api_url = excluded.replay_api_url, docker_image = excluded.docker_image, max_cost_usd = excluded.max_cost_usd, default_ttl_minutes = excluded.default_ttl_minutes",
            settings.vast_api_key.as_deref(),
            settings.replay_api_url.as_ref().map(|u| u.as_str()),
            settings.docker_image.as_deref(),
            settings.max_cost_usd,
            settings.default_ttl_minutes
        )
        .execute(&self.db)
        .await.map_err(|e| {
            error!("Failed to save replay config: {e}");
            HandledError::InternalError
        })?;

        cache.vast = vast;
        cache.replays = replays;
        cache.settings = settings.clone();

        Ok(())
    }

    pub async fn get_vast(&self) -> Option<Vast> {
        self.cache.read().await.vast.clone()
    }

    pub async fn get_replays(&self) -> Option<ReplayApi> {
        self.cache.read().await.replays.clone()
    }
}
