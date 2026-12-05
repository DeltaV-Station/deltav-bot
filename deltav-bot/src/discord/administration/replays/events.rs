use poise::serenity_prelude::{
    ComponentInteraction, ComponentInteractionCollector, ComponentInteractionDataKind,
    CreateInteractionResponse, CreateInteractionResponseMessage, EditInteractionResponse,
};
use tracing::error;

use crate::discord::{
    administration::replays::{
        consts::{BUTTON_ID_ACTION_START_REPLAY, INTERACTION_ID_PREFIX},
        manager::ReplayManager,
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
                ));
            }
            _ => {
                error!("Received invalid button press with ID {custom_id:?}.");
                let _ = ci.create_response(&ctx, error_response).await;
            }
        }
    }
}

async fn start_replay(
    ci: ComponentInteraction,
    ctx: poise::serenity_prelude::Context,
    replay_manager: ReplayManager,
    replay_id: i64,
) {
    if let Err(e) = ci
        .create_response(
            &ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(format!("Starting replay viewer for round {replay_id}...")),
            ),
        )
        .await
    {
        error!("Failed to respond to replay event: {e}");
        return;
    }

    let response = match ci.get_response(&ctx).await {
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

        replay_manager
            .start_instance(&replay, response)
            .await
            .map_err(|e| e.to_string())
    }
    .await;

    if let Err(err) = result {
        if let Err(e) = ci
            .edit_response(
                &ctx,
                EditInteractionResponse::new()
                    .content(format!("Failed to start replay viewer: {}", err)),
            )
            .await
        {
            error!("Failed to edit replay error response: {e}");
        }
    }
}
