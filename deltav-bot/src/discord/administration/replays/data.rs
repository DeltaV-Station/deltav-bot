use std::sync::LazyLock;

use chrono::{DateTime, Utc};
use poise::serenity_prelude::{ChannelId, MessageId};
use regex::Regex;
use reqwest::Url;

use crate::discord::administration::replays::replay_api::Replay;

const REPLAY_LABEL_PREFIX: &str = "deltav-replay:";
static REPLAY_LABEL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^deltav-replay:(?P<replay_id>\d+)$").unwrap());

#[derive(Clone, Debug)]
pub enum SessionStatus {
    Provisioning { status_message: Option<String> },
    Running { url: Url },
}

#[derive(Clone, Debug)]
pub struct TrackedSession {
    pub instance_id: i64,
    pub replay: Replay,
    pub started_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub status: SessionStatus,
    pub status_message: Option<(ChannelId, MessageId)>,
}

pub fn get_replay_id_from_label(label: &str) -> Option<i64> {
    let captures = REPLAY_LABEL_RE.captures(label)?;
    let replay_id_str = captures.name("replay_id")?.as_str();
    replay_id_str.parse::<i64>().ok()
}

pub fn format_replay_label(replay_id: i64) -> String {
    format!("{REPLAY_LABEL_PREFIX}{replay_id}")
}
