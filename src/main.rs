#[macro_use]
extern crate tracing;

use anyhow::Context as _;
use poise::serenity_prelude::{ClientBuilder, GatewayIntents};
use songbird::SerenityInit;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tracing_subscriber::EnvFilter;

use self::{commands::*, db::Db, event_handler::event_handler, utils::secret::get_secret};

mod commands;
mod db;
mod event_handler;
mod scheduled_events;
pub mod utils;
mod x_auth;

pub struct Data {
    pub db: Db,
    twitter_client_id: String,
    twitter_client_secret: String,
    twitter_token_refreshed_at: Arc<Mutex<Option<Instant>>>,
}
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Context<'a> = poise::Context<'a, Data, Error>;

const CHANNEL_ENV: &[&str] = &[
    "VC_ANNOUNCEMENT_CHANNEL",
    "WELCOME_CHANNEL",
    "CAUTION_CHANNEL",
    "INTRODUCTION_CHANNEL",
    "X_POSTER_CHANNEL",
];

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    install_tls_provider();

    if std::env::args().nth(1).as_deref() == Some("x-auth") {
        return Ok(x_auth::run().await?);
    }

    // チャンネルIDは使うときに読むので、渡し忘れにここで気付けるようにする
    for name in CHANNEL_ENV {
        get_secret(name)?;
    }

    let discord_token = get_secret("DISCORD_TOKEN")?;
    let twitter_client_id = get_secret("TWITTER_CLIENT_ID")?;
    let twitter_client_secret = get_secret("TWITTER_CLIENT_SECRET")?;

    let db = Db::from_env().await?;
    info!(canister = %db.canister_id(), "データ層に接続しました");

    let intents = GatewayIntents::non_privileged()
        | GatewayIntents::MESSAGE_CONTENT
        | GatewayIntents::GUILD_MEMBERS;

    let framework = poise::Framework::builder()
        .setup(|ctx, _ready, framework| {
            Box::pin(async move {
                poise::builtins::register_globally(ctx, &framework.options().commands).await?;
                Ok(Data {
                    db,
                    twitter_client_id,
                    twitter_client_secret,
                    twitter_token_refreshed_at: Arc::new(Mutex::new(None)),
                })
            })
        })
        .options(poise::FrameworkOptions {
            commands: vec![
                // VC Announcement
                get_vc_announcement(),
                list_vc_announcements(),
                add_vc_announcement(),
                delete_all_vc_announcements(),
                // Twitter
                delete_tweet(),
                set_twitter_tokens(),
                // Voice
                join(),
                leave(),
                play_url(),
                play_file(),
                stop(),
            ],
            event_handler: |framework, event| Box::pin(event_handler(framework, event)),
            ..Default::default()
        })
        .build();

    let mut client = ClientBuilder::new(discord_token, intents)
        .framework(framework)
        .register_songbird()
        .await
        .context("failed to build Discord client")?;

    info!("Discord に接続します");
    client.start().await.context("client exited with error")?;
    Ok(())
}

/// 依存クレートが ring と aws-lc-rs の両方を有効にするので、使う側を決めておく
///
/// 決めないと、songbird が VC に接続するときに panic する
fn install_tls_provider() {
    // 設定済みのときだけ失敗するので、結果は見なくてよい
    let _ = rustls::crypto::ring::default_provider().install_default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_config_can_be_built() {
        install_tls_provider();
        let _ = rustls::ClientConfig::builder();
    }
}
