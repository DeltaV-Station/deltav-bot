use crate::discord::administration::replays::{
    data::TrackedSession,
    manager::{ChangedSessions, ReplayManager},
};

pub async fn update_status_message(ctx: poise::serenity_prelude::Context, session: TrackedSession) {
    let Some((status_channel, status_message)) = session.status_message else {
        return;
    };

    let _ = status_channel
        .edit_message(&ctx, status_message, session.get_status_message_update())
        .await;
}

impl ReplayManager {
    pub async fn update_status_messages(
        &self,
        ctx: poise::serenity_prelude::Context,
        changed: ChangedSessions,
    ) {
        let mut to_update: Vec<TrackedSession> = changed.ended;
        {
            let sessions = self.sessions.read().await;
            for updated_id in changed.updated {
                let Some(session) = sessions.get(&updated_id) else {
                    // Should never happen
                    continue;
                };
                to_update.push(session.clone());
            }
        }

        for updated in to_update {
            update_status_message(ctx.clone(), updated).await;
        }
    }
}
