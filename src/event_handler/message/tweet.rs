use poise::serenity_prelude::{self as serenity, EditMessage};
use serenity::{Context, Message};
use twitter_text::extractor::Extractor;

use crate::{
    Data,
    utils::{
        channel::Channel,
        command::{ConfirmStyle, get_confirmation_serenity},
        twitter::{self, get_access_token},
    },
};

/// X API は URL 付きの投稿だけ高い（2026年12月時点。URL なしは $0.015）
///
/// https://docs.x.com/x-api/getting-started/pricing
const URL_POST_COST: &str = "約0.2ドル";

fn confirm_message(content: &str, weighted_length: i32) -> String {
    let mut text =
        format!("この内容でポストしてよろしいですか？\n`weighted length: {weighted_length}/280`");
    if !Extractor::new().extract_urls(content).is_empty() {
        text.push_str(&format!("\n⚠️ URL付きのため、{URL_POST_COST}かかります。"));
    }
    text
}

pub async fn post(ctx: &Context, message: &Message, data: &Data) {
    if message.channel_id == Channel::XPoster.id() && !message.author.bot {
        let parse_result =
            twitter_text::parse(&message.content, twitter_text_config::config_v3(), true);

        if parse_result.is_valid {
            if message.attachments.len() > 4 {
                message
                    .reply(&ctx.http, "画像は4枚までです。")
                    .await
                    .unwrap();
                return;
            }

            let (proceed, mut reply) = get_confirmation_serenity(
                ctx,
                message,
                &confirm_message(&message.content, parse_result.weighted_length),
                ConfirmStyle::OkCancel,
            )
            .await
            .unwrap();

            if proceed {
                reply
                    .edit(
                        &ctx.http,
                        EditMessage::new()
                            .content("ポスト中...")
                            .components(Vec::new()),
                    )
                    .await
                    .unwrap();

                let token = match get_access_token(data).await {
                    Ok(token) => token,
                    Err(e) => {
                        reply
                            .edit(
                                &ctx.http,
                                EditMessage::new()
                                    .content("トークンの取得に失敗しました。")
                                    .components(Vec::new()),
                            )
                            .await
                            .unwrap();
                        info!("Failed to get access token: {e:?}");
                        return;
                    }
                };
                let result = twitter::tweet(&token, &message.content, &message.attachments).await;

                match result {
                    Ok(result) => {
                        if let Some(data) = result.data {
                            let id = data.id.clone();
                            let message = match id {
                                Some(id) => format!(
                                    "ポストしました。\nid: `{id}`\nhttps://x.com/sakemasdiscord/status/{id}"
                                ),
                                None => "ポストしました。".to_string(),
                            };

                            reply
                                .edit(&ctx.http, EditMessage::new().content(message))
                                .await
                                .unwrap();

                            info!("Tweet successfully\n{:?}", data);
                        }
                    }
                    Err(e) => {
                        reply
                            .edit(
                                &ctx.http,
                                EditMessage::new()
                                    .content(format!("ポストに失敗しました。\n```{e:?}```"))
                                    .components(Vec::new()),
                            )
                            .await
                            .unwrap();

                        info!("Failed to tweet: {:?}", e);
                    }
                }
            } else {
                reply
                    .edit(
                        &ctx.http,
                        EditMessage::new()
                            .content("ポストをキャンセルしました。")
                            .components(Vec::new()),
                    )
                    .await
                    .unwrap();
            }
        } else if parse_result.weighted_length > 280 {
            message
                .reply(
                    &ctx.http,
                    format!(
                        "テキストが長すぎます。\n`weighted length: {}/280`",
                        parse_result.weighted_length
                    ),
                )
                .await
                .unwrap();
        } else if parse_result.weighted_length == 0 {
            message
                .reply(&ctx.http, "テキストが空です。")
                .await
                .unwrap();
        } else {
            message
                .reply(&ctx.http, "無効な文字が含まれています。")
                .await
                .unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cost_is_shown_only_for_posts_with_url() {
        for content in ["配信はこちら https://example.com/a", "example.com を見てね"] {
            assert!(
                confirm_message(content, 10).contains(URL_POST_COST),
                "{content}"
            );
        }
        for content in [
            "今夜22時からVC呑み！",
            "乾杯 #SAKEMAS @sakemasdiscord",
            "3.5%のお酒",
        ] {
            assert!(
                !confirm_message(content, 10).contains(URL_POST_COST),
                "{content}"
            );
        }
    }
}
