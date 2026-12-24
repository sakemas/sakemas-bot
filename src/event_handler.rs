use poise::serenity_prelude as serenity;
use std::sync::Once;

use crate::scheduled_events::schedule_vc_announcement;
use crate::{Data, Error};

mod guild;
mod message;

/// Ready は再接続のたびに届くので、告知の予約は最初の1回だけ始める
static SCHEDULER_STARTED: Once = Once::new();

pub async fn event_handler(
    ctx: &serenity::Context,
    event: &serenity::FullEvent,
    _framework: poise::FrameworkContext<'_, Data, Error>,
    data: &Data,
) -> Result<(), Error> {
    match event {
        serenity::FullEvent::Ready { data_about_bot, .. } => {
            println!("Logged in as {}", data_about_bot.user.name);

            SCHEDULER_STARTED.call_once(|| {
                tokio::spawn(schedule_vc_announcement(ctx.http.clone()));
            });
        }
        serenity::FullEvent::Message { new_message } => {
            message::tweet::post(ctx, new_message, data).await;
        }
        serenity::FullEvent::GuildMemberAddition { new_member } => {
            guild::member::addition(ctx, new_member).await;
        }
        _ => {}
    }
    Ok(())
}
