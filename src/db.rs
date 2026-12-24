use anyhow::{Context, Result, anyhow, bail};
use candid::{CandidType, Decode, Deserialize, Encode, Principal};
use ic_agent::identity::{BasicIdentity, Secp256k1Identity};
use ic_agent::{Agent, Identity};

use crate::utils::secret::get_secret;

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct Announcement {
    pub content: String,
    pub specified_date: Option<String>,
    pub created_at: u64,
    pub usage_count: u32,
    pub idol_ids: Vec<u64>,
}

/// 読み出せるのは admin principal だけ
#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct TwitterToken {
    pub token_type: Option<String>,
    pub expires_in: Option<i64>,
    pub access_token: String,
    pub scope: Option<String>,
    pub refresh_token: String,
}

#[derive(Clone)]
pub struct Db {
    agent: Agent,
    canister: Principal,
}

/// SDL では PEM を1行で渡すので、文字としての `\n` を改行に戻す
///
/// PEM に `\` は現れないため、本物の改行で渡された値は変わらない
fn unescape_newlines(pem: &str) -> String {
    pem.replace("\\n", "\n")
}

fn identity_from_pem(pem: &[u8]) -> Result<Box<dyn Identity>> {
    if let Ok(id) = Secp256k1Identity::from_pem(pem) {
        return Ok(Box::new(id));
    }
    if let Ok(id) = BasicIdentity::from_pem(pem) {
        return Ok(Box::new(id));
    }
    bail!("BOT_IDENTITY_PEM is neither a secp256k1 nor an ed25519 PEM")
}

impl Db {
    pub async fn from_env() -> Result<Self> {
        let host = std::env::var("IC_HOST").unwrap_or_else(|_| "https://icp-api.io".to_string());
        let canister: Principal = get_secret("DATA_CANISTER_ID")?
            .parse()
            .context("DATA_CANISTER_ID must be a principal")?;
        let pem = unescape_newlines(&get_secret("BOT_IDENTITY_PEM")?);

        let agent = Agent::builder()
            .with_url(host.as_str())
            .with_identity(identity_from_pem(pem.as_bytes())?)
            .build()
            .context("failed to build ic-agent")?;

        // メインネット以外（ローカルレプリカなど）では root key を取り直す
        if !host.contains("icp-api.io") && !host.contains("ic0.app") {
            agent.fetch_root_key().await.context("fetch_root_key")?;
        }

        Ok(Self { agent, canister })
    }

    pub fn canister_id(&self) -> Principal {
        self.canister
    }

    async fn call_update<T>(&self, method: &str, args: Vec<u8>) -> Result<T>
    where
        T: CandidType + for<'de> Deserialize<'de>,
    {
        let bytes = self
            .agent
            .update(&self.canister, method)
            .with_arg(args)
            .call_and_wait()
            .await
            .with_context(|| format!("canister update failed: {method}"))?;
        Decode!(&bytes, T).with_context(|| format!("candid decode failed: {method}"))
    }

    async fn call_query<T>(&self, method: &str, args: Vec<u8>) -> Result<T>
    where
        T: CandidType + for<'de> Deserialize<'de>,
    {
        let bytes = self
            .agent
            .query(&self.canister, method)
            .with_arg(args)
            .call()
            .await
            .with_context(|| format!("canister query failed: {method}"))?;
        Decode!(&bytes, T).with_context(|| format!("candid decode failed: {method}"))
    }

    pub async fn create_idol(&self, name: &str) -> Result<u64> {
        let result: Result<u64, String> = self
            .call_update("create_idol", Encode!(&name.to_string())?)
            .await?;
        result.map_err(|e| anyhow!("create_idol: {e}"))
    }

    /// アイドルとの紐づけは予定機能なので、いまは空で作る
    pub async fn create_announcement(&self, content: &str) -> Result<u64> {
        let result: Result<u64, String> = self
            .call_update(
                "create_announcement",
                Encode!(
                    &content.to_string(),
                    &Option::<String>::None,
                    &Vec::<u64>::new()
                )?,
            )
            .await?;
        result.map_err(|e| anyhow!("create_announcement: {e}"))
    }

    /// 使用回数が最も少ないお知らせを1件返す
    ///
    /// 加算は canister 側で行う
    pub async fn next_announcement(&self) -> Result<Option<(u64, String)>> {
        let result: Result<Option<(u64, String)>, String> =
            self.call_update("next_announcement", Encode!()?).await?;
        result.map_err(|e| anyhow!("next_announcement: {e}"))
    }

    /// 件数が少ないのでクライアント側で並べ替える
    pub async fn list_announcements_by_usage(&self) -> Result<Vec<(u64, Announcement)>> {
        let mut rows: Vec<(u64, Announcement)> = self
            .call_query(
                "list_announcements",
                Encode!(&Option::<u64>::None, &u32::MAX)?,
            )
            .await?;
        rows.sort_by_key(|(_, ann)| std::cmp::Reverse(ann.usage_count));
        Ok(rows)
    }

    pub async fn clear_announcements(&self) -> Result<u64> {
        let result: Result<u64, String> =
            self.call_update("clear_announcements", Encode!()?).await?;
        result.map_err(|e| anyhow!("clear_announcements: {e}"))
    }

    pub async fn put_twitter_token(&self, token: &TwitterToken) -> Result<()> {
        let result: Result<(), String> = self
            .call_update("put_twitter_token", Encode!(token)?)
            .await?;
        result.map_err(|e| anyhow!("put_twitter_token: {e}"))
    }

    pub async fn get_twitter_token(&self) -> Result<Option<TwitterToken>> {
        let result: Result<Option<TwitterToken>, String> =
            self.call_update("get_twitter_token", Encode!()?).await?;
        result.map_err(|e| anyhow!("get_twitter_token: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaped_newlines_become_real_ones() {
        assert_eq!(
            unescape_newlines(r"BEGIN\nbody\nEND\n"),
            "BEGIN\nbody\nEND\n"
        );
    }

    #[test]
    fn real_newlines_are_kept() {
        assert_eq!(
            unescape_newlines("BEGIN\nbody\nEND\n"),
            "BEGIN\nbody\nEND\n"
        );
    }
}
