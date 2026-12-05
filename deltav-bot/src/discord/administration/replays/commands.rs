use poise::{
    CreateReply,
    serenity_prelude::{ButtonStyle, CreateActionRow, CreateButton},
};
use reqwest::Url;

use crate::discord::{
    Context, Error,
    administration::replays::consts::{BUTTON_ID_ACTION_START_REPLAY, INTERACTION_ID_PREFIX},
    permissions::{check_permissions_command, data::PermissionFlags},
};

#[poise::command(slash_command, subcommands("replays_config", "replays_show"))]
pub async fn replays(_ctx: Context<'_>) -> Result<(), Error> {
    // dummy command
    Ok(())
}

/// Set config values for the Replays module.
#[poise::command(slash_command, rename = "config", ephemeral)]
pub async fn replays_config(
    ctx: Context<'_>,
    #[description = "The Vast.ai API key to use for provisioning."] vast_api_key: Option<String>,
    #[description = "The URL of the replay caddy file_server API for replay downloads."]
    replay_api_url: Option<String>,
    #[description = "The Docker image to use for playing back the replay."] docker_image: Option<
        String,
    >,
    #[description = "The maximum cost in USD per hour to allow for provisioning a replay playback server."]
    #[min = 0.01]
    max_cost_usd: Option<f64>,
    #[description = "The default time-to-live (TTL) in minutes for a replay playback server."]
    #[min = 1]
    default_ttl_minutes: Option<i64>,
) -> Result<(), Error> {
    if !check_permissions_command(&ctx, PermissionFlags::REPLAY_VAST_ADMIN).await? {
        return Ok(());
    }

    let config = &ctx.data().replay_manager.config;
    let mut settings = config.get_settings().await;

    if let Some(vast_api_key) = vast_api_key {
        settings.vast_api_key = Some(vast_api_key.clone());
    }

    if let Some(replay_api_url) = replay_api_url {
        if let Ok(url) = Url::parse(&replay_api_url) {
            settings.replay_api_url = Some(url);
        } else {
            ctx.reply("Invalid replay API URL.").await?;
            return Ok(());
        }
    }

    if let Some(docker_image) = docker_image {
        settings.docker_image = Some(docker_image.clone());
    }

    if let Some(max_cost_usd) = max_cost_usd {
        settings.max_cost_usd = Some(max_cost_usd);
    }

    if let Some(default_ttl_minutes) = default_ttl_minutes {
        settings.default_ttl_minutes = Some(default_ttl_minutes);
    }

    match config.update_settings(settings).await {
        Ok(()) => ctx.reply("Processed without errors.").await?,
        Err(e) => ctx.reply(format!("Failed to update config: {e}")).await?,
    };
    Ok(())
}

/// Show a replay's details
#[poise::command(slash_command, rename = "show")]
pub async fn replays_show(
    ctx: Context<'_>,
    #[description = "The replay ID to show."] replay_id: i64,
) -> Result<(), Error> {
    if !check_permissions_command(&ctx, PermissionFlags::REPLAY_VAST_PROVISIONING).await? {
        return Ok(());
    }

    // No ctx.defer here is a deliberate choice since the command being
    // ephemeral or not depends on if we return an error or not.

    let replay = match ctx.data().replay_manager.get_replay(replay_id).await {
        Ok(Some(r)) => r,
        Ok(None) => {
            ctx.send(
                CreateReply::default()
                    .content(format!("No replay found with ID {replay_id}."))
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
        Err(e) => {
            ctx.send(
                CreateReply::default()
                    .content(format!("Failed to fetch replay: {e}"))
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    };

    let button = CreateButton::new(format!(
        "{INTERACTION_ID_PREFIX}_{BUTTON_ID_ACTION_START_REPLAY}_{}",
        replay.replay_id
    ))
    .label("Start Remote Replay")
    .style(ButtonStyle::Primary);

    ctx.send(
        CreateReply::default()
            .content(format!(
                "Replay ID: {}\nServer: {}\nSize: {:.1} MB\nURL: <{}>",
                replay.replay_id,
                replay.replay_server,
                replay.replay_size_bytes as f64 / 1_000_000.0,
                replay.replay_url
            ))
            .components(vec![CreateActionRow::Buttons(vec![button])]),
    )
    .await?;

    Ok(())
}
