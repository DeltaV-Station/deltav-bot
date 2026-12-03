use poise::CreateReply;

use crate::discord::{
    Context, Error,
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
) -> Result<(), Error> {
    if !check_permissions_command(&ctx, PermissionFlags::REPLAY_VAST_ADMIN).await? {
        return Ok(());
    }

    let config = &ctx.data().replay_manager.config;

    if let Some(vast_api_key) = vast_api_key {
        if let Err(e) = config.set_vast_api_key(Some(vast_api_key)).await {
            ctx.reply(format!("Failed to set VAST API key: {e}"))
                .await?;
            return Ok(());
        }
    }

    if let Some(replay_api_url) = replay_api_url {
        if let Err(e) = config.set_replay_api_url(Some(replay_api_url)).await {
            ctx.reply(format!("Failed to set replay API URL: {e}"))
                .await?;
            return Ok(());
        }
    }

    ctx.reply("Processed without errors.").await?;
    Ok(())
}

/// Show a replay's details
#[poise::command(slash_command, rename = "show")]
pub async fn replays_show(
    ctx: Context<'_>,
    #[description = "The replay ID to show."] replay_id: u64,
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

    ctx.reply(format!(
        "Replay ID: {}\nServer: {}\nSize: {:.1} MB\nURL: <{}>",
        replay.replay_id,
        replay.replay_server,
        replay.replay_size_bytes as f64 / 1_000_000.0,
        replay.replay_url
    ))
    .await?;

    Ok(())
}
