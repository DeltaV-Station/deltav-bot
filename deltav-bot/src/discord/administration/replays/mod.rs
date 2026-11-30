use chrono::{DateTime, Utc};
use poise::serenity_prelude::UserId;

#[derive(Clone, Debug)]
struct ReplaySession {
    id: i64,
    vast_instance: i64,
    started_at: DateTime<Utc>,
    started_by: UserId,
    active: bool,
    replay_url: String,
    replay_id: u64,
    replay_size_bytes: usize,
}
