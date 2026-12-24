use std::time::{Duration, Instant};
use twapi_v2::{api::post_2_oauth2_token_refresh_token, headers::Headers};

use super::TwitterError;
use crate::{Data, db::TwitterToken};

pub async fn refresh_access_token(
    token: &mut post_2_oauth2_token_refresh_token::Response,
    data: &Data,
) -> Result<(post_2_oauth2_token_refresh_token::Response, Headers), TwitterError> {
    let client_id = &data.twitter_client_id;
    let client_secret = &data.twitter_client_secret;

    let api = post_2_oauth2_token_refresh_token::Api::new(
        client_id,
        client_secret,
        token.refresh_token.as_ref().unwrap(),
    );

    api.execute().await.map_err(TwitterError::ApiError)
}

pub async fn get_access_token(
    data: &Data,
) -> Result<post_2_oauth2_token_refresh_token::Response, Box<dyn std::error::Error + Send + Sync>> {
    let row = data
        .db
        .get_twitter_token()
        .await?
        .ok_or("X のトークンがまだ保存されていません")?;

    let mut token = post_2_oauth2_token_refresh_token::Response {
        token_type: row.token_type,
        expires_in: row.expires_in,
        access_token: Some(row.access_token),
        scope: row.scope,
        refresh_token: Some(row.refresh_token),
        extra: Default::default(),
    };

    {
        let now = Instant::now();
        let mut twitter_token_refreshed_at = data.twitter_token_refreshed_at.lock().unwrap();

        if let Some(refreshed_at) = twitter_token_refreshed_at.as_ref() {
            // if token is not expired, return it
            let duration = now.duration_since(*refreshed_at);
            let expires_in = token.expires_in.unwrap_or(7200);
            if duration < Duration::from_secs(expires_in as u64) {
                return Ok(token);
            }
        }

        let _ = twitter_token_refreshed_at.replace(now);
    }

    let response = refresh_access_token(&mut token, data).await?.0;

    data.db
        .put_twitter_token(&TwitterToken {
            token_type: response.token_type.clone(),
            expires_in: response.expires_in,
            access_token: response.access_token.clone().unwrap(),
            scope: response.scope.clone(),
            refresh_token: response.refresh_token.clone().unwrap(),
        })
        .await?;

    Ok(response)
}
