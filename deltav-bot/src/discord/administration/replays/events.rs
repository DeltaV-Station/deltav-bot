use std::time::Duration;

use poise::serenity_prelude::{
    ButtonStyle, Colour, ComponentInteraction, ComponentInteractionCollector,
    ComponentInteractionDataKind, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, EditInteractionResponse,
};
use tracing::{error, info};

use crate::discord::{
    administration::{
        replays::{
            consts::{
                BUTTON_ID_ACTION_DESTROY_INSTANCE, BUTTON_ID_ACTION_EXTEND_SESSION,
                BUTTON_ID_ACTION_SHOW_PASSWORD, BUTTON_ID_ACTION_START_REPLAY,
                IMAGE_DEFAULT_USERNAME, INTERACTION_ID_PREFIX, SELECTOR_ID_ACTION_SELECT_REGION,
            },
            data::SessionStatus,
            manager::{ReplayManager, messages::update_status_message},
        },
        vast_api::regions::RegionType,
    },
    permissions::{
        check_permissions_component,
        data::{PermissionFlags, Permissions},
    },
};

pub async fn replay_component_task(
    ctx: poise::serenity_prelude::Context,
    permissions: Permissions,
    replay_manager: ReplayManager,
) {
    while let Some(ci) = ComponentInteractionCollector::new(&ctx)
        .filter(|ci| {
            ci.data
                .custom_id
                .starts_with(&format!("{INTERACTION_ID_PREFIX}_"))
        })
        .await
    {
        let custom_id = ci.data.custom_id.clone();

        // Reject non button events for now
        if !matches!(ci.data.kind, ComponentInteractionDataKind::Button) {
            continue;
        }

        let error_response = CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new().content("An internal error occurred."),
        );

        // Each action has a replay_id that it is referenced against
        let id_parts: Vec<&str> = ci.data.custom_id.split("_").collect();
        if id_parts.len() != 3 {
            error!("Received invalid button press with ID {id_parts:?}.");
            let _ = ci.create_response(&ctx, error_response).await;

            continue;
        }

        let Ok(replay_id) = id_parts[2].parse::<i64>() else {
            error!(
                "Received invalid button press with replay_id='{}' ({id_parts:?}).",
                id_parts[2]
            );
            let _ = ci.create_response(&ctx, error_response).await;

            continue;
        };

        // For now, check permissions here
        let check = check_permissions_component(
            &ctx,
            &ci,
            &permissions,
            PermissionFlags::REPLAY_VAST_PROVISIONING,
        )
        .await;
        if check.is_err() || !check.unwrap() {
            continue;
        }

        match id_parts[1] {
            BUTTON_ID_ACTION_START_REPLAY => {
                tokio::spawn(start_replay(
                    ci,
                    ctx.clone(),
                    replay_manager.clone(),
                    replay_id,
                    permissions.clone(),
                ));
            }
            BUTTON_ID_ACTION_DESTROY_INSTANCE => {
                tokio::spawn(destroy_replay(
                    ci,
                    ctx.clone(),
                    replay_manager.clone(),
                    replay_id,
                ));
            }
            BUTTON_ID_ACTION_EXTEND_SESSION => {
                tokio::spawn(extend_replay(
                    ci,
                    ctx.clone(),
                    replay_manager.clone(),
                    replay_id,
                ));
            }
            BUTTON_ID_ACTION_SHOW_PASSWORD => {
                tokio::spawn(show_password(
                    ci,
                    ctx.clone(),
                    replay_manager.clone(),
                    replay_id,
                ));
            }
            _ => {
                error!("Received invalid button press with ID {custom_id:?}.");
                let _ = ci.create_response(&ctx, error_response).await;
            }
        }
    }
}

async fn show_password(
    ci: ComponentInteraction,
    ctx: poise::serenity_prelude::prelude::Context,
    replay_manager: ReplayManager,
    replay_id: i64,
) {
    let session = match replay_manager.get_replay_session(replay_id).await {
        Some(x) => x,
        None => {
            let _ = ci
                .create_response(
                    &ctx,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content("There is no ongoing session for this replay.")
                            .ephemeral(true),
                    ),
                )
                .await;
            return;
        }
    };

    let message = CreateInteractionResponseMessage::new()
        .content(format!(
            "**Credentials for replay #{replay_id}**\nUsername: `{IMAGE_DEFAULT_USERNAME}`\nPassword: `{}`",
            session.password
        ))
        .ephemeral(true);

    let response = match &session.status {
        SessionStatus::Running { url } => {
            let mut auth_url = url.clone();
            auth_url.set_username(IMAGE_DEFAULT_USERNAME).ok();
            auth_url.set_password(Some(&session.password)).ok();
            message.components(vec![CreateActionRow::Buttons(vec![
                CreateButton::new_link(auth_url.to_string())
                    .label("View")
                    .style(ButtonStyle::Primary),
            ])])
        }
        _ => message,
    };

    let _ = ci
        .create_response(&ctx, CreateInteractionResponse::Message(response))
        .await;
}

async fn start_replay(
    ci: ComponentInteraction,
    ctx: poise::serenity_prelude::Context,
    replay_manager: ReplayManager,
    replay_id: i64,
    permissions: Permissions,
) {
    let selection_id = format!(
        "{INTERACTION_ID_PREFIX}_{SELECTOR_ID_ACTION_SELECT_REGION}_{}_{replay_id}",
        ci.user.id
    );

    if let Err(e) = ci
        .create_response(
            &ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("In what region would you like to provision a server for replay #{replay_id}?"))
                    .components(vec![CreateActionRow::SelectMenu(CreateSelectMenu::new(&selection_id, CreateSelectMenuKind::String { options: RegionType::select_menu_options() }).min_values(1).max_values(1))]).ephemeral(true),
            ),
        )
        .await
    {
        error!("Failed to respond to replay event: {e}");
        return;
    }

    let selection = match ComponentInteractionCollector::new(&ctx)
        .filter(move |ci| ci.data.custom_id == selection_id)
        .timeout(Duration::from_mins(2))
        .await
    {
        Some(ci) => {
            match check_permissions_component(
                &ctx,
                &ci,
                &permissions,
                PermissionFlags::REPLAY_VAST_PROVISIONING,
            )
            .await
            {
                Ok(true) => (),
                Ok(false) => {
                    error!(
                        "Uh-oh, {} sent a replay region selection event but is lacking permissions.",
                        ci.user.id
                    );
                    return;
                }
                Err(_) => {
                    // Already handled by the check function, it just returns the error as well.
                    return;
                }
            }
            ci
        }
        None => {
            let _ = ci
                .create_response(
                    &ctx,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content("Selection timed out. Start over."),
                    ),
                )
                .await;
            return;
        }
    };

    let ComponentInteractionDataKind::StringSelect { values } = &selection.data.kind else {
        let _ = ci
            .edit_response(
                &ctx,
                EditInteractionResponse::new()
                    .content("Invalid interaction response. What are you doing?!"),
            )
            .await;
        return;
    };

    if values.len() != 1 {
        let _ = ci
            .edit_response(
                &ctx,
                EditInteractionResponse::new().content("You must select exactly one region."),
            )
            .await;
        return;
    }

    let Some(region) = u8::from_str_radix(&values[0], 10)
        .ok()
        .and_then(|x| RegionType::from_repr(x))
    else {
        let _ = ci
            .edit_response(
                &ctx,
                EditInteractionResponse::new().content("Invalid selection."),
            )
            .await;
        return;
    };

    let _ = ci.delete_response(&ctx).await;

    let _ = selection
        .create_response(
            &ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().embed(
                    CreateEmbed::new()
                        .title(format!("Replay #{replay_id}: Provisioning"))
                        .description("Finding the cheapest offer...")
                        .colour(Colour::from_rgb(111, 156, 227)),
                ),
            ),
        )
        .await;

    let response = match selection.get_response(&ctx).await {
        Ok(msg) => Some((msg.channel_id, msg.id)),
        Err(e) => {
            error!("Failed to get response message: {e}");
            return;
        }
    };

    let result = async {
        let replay = replay_manager
            .get_replay(replay_id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Replay {} not found", replay_id))?;

        info!(
            "User {} is provisioning a server in region {} for replay #{} ({} MB).",
            ci.user.id,
            region.to_string(),
            replay_id,
            replay.replay_size_bytes / 1000
        );

        replay_manager
            .start_instance(&replay, response, region)
            .await
            .map_err(|e| e.to_string())
    }
    .await;

    if let Err(err) = result {
        if let Err(e) = selection
            .edit_response(
                &ctx,
                EditInteractionResponse::new().embed(
                    CreateEmbed::new()
                        .title(format!("Replay #{replay_id}: Error"))
                        .description(format!("Failed to start replay viewer: `{}`", err)),
                ),
            )
            .await
        {
            error!("Failed to edit replay error response: {e}");
        }
    }
}

async fn destroy_replay(
    ci: ComponentInteraction,
    ctx: poise::serenity_prelude::Context,
    replay_manager: ReplayManager,
    replay_id: i64,
) {
    let _ = ci.defer_ephemeral(&ctx).await;
    if let Err(e) = replay_manager.stop_session(replay_id).await {
        error!("Failed to destroy replay: {}", e);

        let _ = ci
            .edit_response(
                &ctx,
                EditInteractionResponse::new()
                    .content(format!("Destroying replay viewer instance failed: {}", e)),
            )
            .await;
    }

    let _ = ci
        .edit_response(
            &ctx,
            EditInteractionResponse::new()
                .content(format!("Replay viewer instance shutting down!")),
        )
        .await;
}

async fn extend_replay(
    ci: ComponentInteraction,
    ctx: poise::serenity_prelude::Context,
    replay_manager: ReplayManager,
    replay_id: i64,
) {
    let _ = ci.defer_ephemeral(&ctx).await;

    let Some(ttl) = replay_manager
        .config
        .get_settings()
        .await
        .default_ttl_minutes
    else {
        // This should never happen
        error!("TTL is undefined");
        return;
    };

    let session = match replay_manager.extend_session(replay_id, ttl).await {
        Ok(session) => session,
        Err(e) => {
            error!("Failed to extend replay: {}", e);

            let _ = ci
                .edit_response(
                    &ctx,
                    EditInteractionResponse::new()
                        .content(format!("Extending replay viewer instance failed: {}", e)),
                )
                .await;
            return;
        }
    };

    update_status_message(ctx.clone(), session).await;

    let _ = ci
        .edit_response(
            &ctx,
            EditInteractionResponse::new().content(format!("Replay viewer instance extended!")),
        )
        .await;
}
