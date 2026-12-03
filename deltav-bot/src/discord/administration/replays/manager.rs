use sqlx::{Pool, Sqlite};
use tracing::error;

use crate::discord::{
    HandledError,
    administration::replays::{config::ReplayConfig, data::Replay},
};

#[derive(Clone)]
pub struct ReplayManager {
    db: Pool<Sqlite>,
    pub config: ReplayConfig,
}

impl ReplayManager {
    pub async fn from_db(db: Pool<Sqlite>) -> Self {
        let config = ReplayConfig::from_db(db.clone()).await.unwrap_or_else(|e| {
            error!("Failed to load replays config from database: {e}");
            ReplayConfig::empty(db.clone())
        });

        Self { db, config }
    }

    pub async fn get_replay(&self, replay_id: u64) -> Result<Option<Replay>, HandledError> {
        let replays = self
            .config
            .get_replays()
            .await
            .ok_or_else(|| {
                HandledError::UserfacingError("Replay API URL has not been configured.".into())
            })?
            .get_replays()
            .await
            .map_err(|e| {
                error!("Failed to fetch replay list from the Replay API: {e}");
                HandledError::UserfacingError(
                    "Failed to fetch replay list from the Replay API.".into(),
                )
            })?;
        Ok(replays.into_iter().find(|r| r.replay_id == replay_id))
    }
}
