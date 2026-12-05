use std::sync::LazyLock;

use chrono::{DateTime, Utc};
use poise::serenity_prelude::{
    ButtonStyle, ChannelId, Colour, CreateActionRow, CreateButton, CreateEmbed, EditMessage,
    MessageId,
};
use regex::Regex;
use reqwest::Url;

use crate::discord::administration::replays::{
    consts::{
        BUTTON_ID_ACTION_DESTROY_INSTANCE, BUTTON_ID_ACTION_EXTEND_SESSION,
        BUTTON_ID_ACTION_SHOW_PASSWORD, INTERACTION_ID_PREFIX,
    },
    replay_api::Replay,
};

const REPLAY_LABEL_PREFIX: &str = "deltav-replay:";
static REPLAY_LABEL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^deltav-replay:(?P<replay_id>\d+)$").unwrap());

#[derive(Clone, Debug)]
pub enum SessionStatus {
    Provisioning { status_message: Option<String> },
    Running { url: Url },
    Ended,
}

#[derive(Clone, Debug)]
pub struct TrackedSession {
    pub instance_id: i64,
    pub replay: Replay,
    pub started_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub status: SessionStatus,
    pub status_message: Option<(ChannelId, MessageId)>,
    pub password: String,
}

pub fn get_replay_id_from_label(label: &str) -> Option<i64> {
    let captures = REPLAY_LABEL_RE.captures(label)?;
    let replay_id_str = captures.name("replay_id")?.as_str();
    replay_id_str.parse::<i64>().ok()
}

pub fn format_replay_label(replay_id: i64) -> String {
    format!("{REPLAY_LABEL_PREFIX}{replay_id}")
}

impl TrackedSession {
    fn edit_provisioning(&self, status_message: Option<String>) -> EditMessage {
        EditMessage::new()
            .embed(
                CreateEmbed::new()
                    .title(format!(
                        "Replay #{}: Booting container",
                        self.replay.replay_id
                    ))
                    .description(status_message.unwrap_or("Unknown".into()))
                    .colour(Colour::from_rgb(111, 156, 227)),
            )
            .components(vec![CreateActionRow::Buttons(vec![
                CreateButton::new(format!(
                    "{INTERACTION_ID_PREFIX}_{BUTTON_ID_ACTION_DESTROY_INSTANCE}_{}",
                    self.replay.replay_id
                ))
                .label("Abort")
                .style(ButtonStyle::Danger),
            ])])
    }

    fn edit_running(&self, url: &Url) -> EditMessage {
        EditMessage::new()
            .embed(
                CreateEmbed::new()
                    .title(format!("Replay #{}: Running", self.replay.replay_id))
                    .description(format!(
                        "Originally played on `{}`.",
                        self.replay.replay_server
                    ))
                    .fields(vec![(
                        "Expires",
                        format!("<t:{}:R>", self.expires_at.timestamp()),
                        true,
                    )])
                    .colour(Colour::from_rgb(111, 227, 148)),
            )
            .components(vec![CreateActionRow::Buttons(vec![
                CreateButton::new_link(url.to_string())
                    .label("View")
                    .style(ButtonStyle::Primary),
                CreateButton::new(format!(
                    "{INTERACTION_ID_PREFIX}_{BUTTON_ID_ACTION_SHOW_PASSWORD}_{}",
                    self.replay.replay_id
                ))
                .style(ButtonStyle::Secondary)
                .label("Credentials"),
                CreateButton::new(format!(
                    "{INTERACTION_ID_PREFIX}_{BUTTON_ID_ACTION_EXTEND_SESSION}_{}",
                    self.replay.replay_id
                ))
                .style(ButtonStyle::Secondary)
                .label("Extend"),
                CreateButton::new(format!(
                    "{INTERACTION_ID_PREFIX}_{BUTTON_ID_ACTION_DESTROY_INSTANCE}_{}",
                    self.replay.replay_id
                ))
                .label("Stop")
                .style(ButtonStyle::Danger),
            ])])
    }

    fn edit_ended(&self) -> EditMessage {
        EditMessage::new().embed(
            CreateEmbed::new()
                .title(format!("Replay #{}: Stopped", self.replay.replay_id))
                .description("This viewing session has ended.\nIf you want to view the replay again, provision another instance.")
                .colour(Colour::from_rgb(245, 71, 74)),
        ).components(vec![])
    }

    pub fn get_status_message_update(&self) -> EditMessage {
        match &self.status {
            SessionStatus::Provisioning { status_message } => {
                self.edit_provisioning(status_message.clone())
            }
            SessionStatus::Running { url } => self.edit_running(url),
            SessionStatus::Ended => self.edit_ended(),
        }
    }
}
