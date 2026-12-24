use poise::CreateReply;

use crate::{
    Context, Error,
    utils::command::{ConfirmStyle, get_confirmation_poise},
};

/// 管理人のみ: VC呑み告知を取得し、使用回数を増やします。
#[poise::command(slash_command, required_permissions = "ADMINISTRATOR")]
pub async fn get_vc_announcement(ctx: Context<'_>) -> Result<(), Error> {
    // canister の update は Discord の応答期限（3秒）を超えることがある
    ctx.defer().await?;

    let (_, content) = ctx
        .data()
        .db
        .next_announcement()
        .await?
        .ok_or("告知がまだ登録されていません")?;

    ctx.say(content).await?;

    Ok(())
}

/// 管理人のみ: VC呑み告知を追加します。
#[poise::command(slash_command, required_permissions = "ADMINISTRATOR")]
pub async fn add_vc_announcement(
    ctx: Context<'_>,
    #[description = "追加する告知"] content: String,
) -> Result<(), Error> {
    ctx.defer().await?;

    ctx.data().db.create_announcement(&content).await?;

    ctx.say("追加しました。").await?;

    Ok(())
}

/// 管理人のみ: VC呑み告知をすべて削除します。
#[poise::command(slash_command, required_permissions = "ADMINISTRATOR")]
pub async fn delete_all_vc_announcements(ctx: Context<'_>) -> Result<(), Error> {
    let mut proceed = get_confirmation_poise(
        &ctx,
        "本当にすべての告知を削除してよろしいですか？",
        ConfirmStyle::DangerOkCancel,
    )
    .await?;

    if proceed {
        proceed =
            get_confirmation_poise(&ctx, "本当の本当に？", ConfirmStyle::DangerOkCancel).await?;
    }

    if proceed {
        let reply = ctx.say("削除中...").await?;

        ctx.data().db.clear_announcements().await?;

        reply
            .edit(ctx, CreateReply::default().content("削除しました。"))
            .await?;
    } else {
        ctx.say("キャンセルしました。").await?;
    }

    Ok(())
}

/// 管理人のみ: VC呑み告知のリストを表示します。
#[poise::command(slash_command, required_permissions = "ADMINISTRATOR")]
pub async fn list_vc_announcements(ctx: Context<'_>) -> Result<(), Error> {
    ctx.defer().await?;

    let rows = ctx.data().db.list_announcements_by_usage().await?;

    let mut message = "VC呑み告知リスト:\n".to_string();
    for (i, (_id, ann)) in rows.iter().enumerate() {
        message.push_str(&format!(
            "{}. [{}] {}\n",
            i + 1,
            ann.usage_count,
            ann.content
        ));
    }

    ctx.say(message).await?;

    Ok(())
}
