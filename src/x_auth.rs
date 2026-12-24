//! X の最初のトークンを取得する
//!
//! 投稿用アカウントでの認可をブラウザで受け、canister に直接保存する。
//! トークンは表示もファイルへの書き出しもしない

use anyhow::{Context, Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, io::Write, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use twapi_v2::api::{BearerAuthentication, get_2_users_me};

use crate::{
    db::{Db, TwitterToken},
    utils::secret::get_secret,
};

/// Developer Console に登録するものと完全に一致させる
const REDIRECT_URI: &str = "http://127.0.0.1:8739/callback";
const LISTEN_ADDR: &str = "127.0.0.1:8739";
const AUTHORIZE_URL: &str = "https://x.com/i/oauth2/authorize";
/// `offline.access` がないと refresh token が発行されない
const SCOPE: &str = "tweet.read tweet.write users.read media offline.access";
const WAIT: Duration = Duration::from_secs(300);

pub async fn run() -> Result<()> {
    let client_id = get_secret("TWITTER_CLIENT_ID")?;
    let client_secret = get_secret("TWITTER_CLIENT_SECRET")?;

    // 認可の後で保存に失敗しないよう、先に読めることを確かめる
    let db = Db::from_env().await?;
    if db.get_twitter_token().await?.is_some() {
        println!("保存済みのトークンがあります。最後まで進めると上書きします。");
    }

    let listener = TcpListener::bind(LISTEN_ADDR)
        .await
        .with_context(|| format!("{LISTEN_ADDR} で待ち受けできません"))?;

    let state = random_string()?;
    let verifier = random_string()?;
    let url = authorize_url(&client_id, &state, &verifier)?;

    println!("ブラウザで、投稿用アカウントにログインして認可してください。");
    println!("開かないときは、次の URL を開いてください。\n\n{url}\n");
    open_browser(&url);

    let code = timeout(WAIT, wait_for_code(&listener, &state))
        .await
        .map_err(|_| anyhow!("5分以内に認可されませんでした"))??;
    let token = exchange_code(&client_id, &client_secret, &code, &verifier).await?;

    let username = fetch_username(&token.access_token).await?;
    if !confirm(&format!("@{username} のトークンを保存しますか？ [y/N] "))? {
        println!("保存しませんでした。");
        return Ok(());
    }

    db.put_twitter_token(&token).await?;
    println!("保存しました。");
    Ok(())
}

fn random_string() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow!("乱数を取得できません: {e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn authorize_url(client_id: &str, state: &str, verifier: &str) -> Result<String> {
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier));
    let url = Url::parse_with_params(
        AUTHORIZE_URL,
        [
            ("response_type", "code"),
            ("client_id", client_id),
            ("redirect_uri", REDIRECT_URI),
            ("scope", SCOPE),
            ("state", state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ],
    )?;
    // X のドキュメントに合わせ、scope の空白を `+` でなく `%20` で送る
    Ok(url.as_str().replace('+', "%20"))
}

fn open_browser(url: &str) {
    let command = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    // 開けなくても、表示した URL から進められる
    let _ = std::process::Command::new(command).arg(url).status();
}

enum Callback {
    Code(String),
    Denied(String),
    /// favicon の要求や、state が合わない要求
    Unrelated,
}

fn parse_callback(target: &str, expected_state: &str) -> Callback {
    let Ok(url) = Url::parse(&format!("http://{LISTEN_ADDR}{target}")) else {
        return Callback::Unrelated;
    };
    let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
    if url.path() != "/callback" || query.get("state").is_none_or(|s| s != expected_state) {
        return Callback::Unrelated;
    }
    match (query.get("code"), query.get("error")) {
        (Some(code), _) => Callback::Code(code.clone()),
        (None, Some(error)) => Callback::Denied(error.clone()),
        (None, None) => Callback::Unrelated,
    }
}

async fn wait_for_code(listener: &TcpListener, state: &str) -> Result<String> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        // 何も送らない接続に、待ち受けを塞がせない
        let Ok(Ok(target)) = timeout(Duration::from_secs(5), read_target(&mut stream)).await else {
            continue;
        };
        match parse_callback(&target, state) {
            Callback::Code(code) => {
                respond(
                    &mut stream,
                    "200 OK",
                    "認可を受け取りました。ターミナルに戻ってください。",
                )
                .await;
                return Ok(code);
            }
            Callback::Denied(error) => {
                respond(
                    &mut stream,
                    "200 OK",
                    "認可されませんでした。ターミナルに戻ってください。",
                )
                .await;
                bail!("X で認可されませんでした: {error}");
            }
            Callback::Unrelated => respond(&mut stream, "404 Not Found", "Not Found").await,
        }
    }
}

/// リクエスト行からパスとクエリを取り出す
async fn read_target(stream: &mut TcpStream) -> Result<String> {
    let mut request = Vec::new();
    let mut chunk = [0u8; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut chunk).await?;
        if n == 0 || request.len() > 16 * 1024 {
            bail!("invalid request");
        }
        request.extend_from_slice(&chunk[..n]);
    }
    let request = String::from_utf8_lossy(&request);
    let mut words = request.lines().next().unwrap_or_default().split(' ');
    match (words.next(), words.next()) {
        (Some("GET"), Some(target)) => Ok(target.to_string()),
        _ => bail!("invalid request"),
    }
}

async fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    // 画面に出せなくても、認可の結果は変わらない
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// 認可コードは30秒で切れるので、受け取ったらすぐに呼ぶ
async fn exchange_code(
    client_id: &str,
    client_secret: &str,
    code: &str,
    verifier: &str,
) -> Result<TwitterToken> {
    // twapi-v2 と同じ変数で、接続先を差し替えられるようにする
    let base = std::env::var("TWAPI_V2_TWITTER_API_PREFIX_API")
        .unwrap_or_else(|_| "https://api.x.com".to_string());
    let response = reqwest::Client::new()
        .post(format!("{base}/2/oauth2/token"))
        .basic_auth(client_id, Some(client_secret))
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", verifier),
        ])
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .context("トークンの取得に失敗しました")?;

    let status = response.status();
    let body: serde_json::Value = response
        .json()
        .await
        .with_context(|| format!("トークンの応答を読めません (HTTP {status})"))?;
    if !status.is_success() {
        bail!(
            "トークンの取得に失敗しました (HTTP {status}): {} {}",
            body["error"].as_str().unwrap_or_default(),
            body["error_description"].as_str().unwrap_or_default()
        );
    }

    let text = |key: &str| body[key].as_str().map(str::to_string);
    Ok(TwitterToken {
        token_type: text("token_type"),
        // 起動中の bot が次に使うとき、必ず更新させる
        expires_in: Some(0),
        access_token: text("access_token").context("access token がありません")?,
        scope: text("scope"),
        refresh_token: text("refresh_token")
            .context("refresh token がありません。offline.access の許可を確認してください")?,
    })
}

async fn fetch_username(access_token: &str) -> Result<String> {
    let auth = BearerAuthentication::new(access_token);
    let (response, _) = get_2_users_me::Api::new()
        .execute(&auth)
        .await
        .map_err(|e| anyhow!("アカウントを確認できません: {e}"))?;
    Ok(response
        .data
        .context("アカウントを確認できません")?
        .username)
}

fn confirm(prompt: &str) -> Result<bool> {
    print!("{prompt}");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorize_url_carries_pkce_challenge() {
        // RFC 7636 Appendix B の例
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let url = Url::parse(&authorize_url("id", "st", verifier).unwrap()).unwrap();
        let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(
            query["code_challenge"],
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(query["redirect_uri"], REDIRECT_URI);
        assert_eq!(query["scope"], SCOPE);
        assert!(!url.as_str().contains('+'));
        assert!(!url.as_str().contains(verifier));
    }

    #[test]
    fn callback_requires_matching_state() {
        assert!(matches!(
            parse_callback("/callback?state=st&code=a%2Fb", "st"),
            Callback::Code(code) if code == "a/b"
        ));
        assert!(matches!(
            parse_callback("/callback?state=st&error=access_denied", "st"),
            Callback::Denied(_)
        ));
        for target in [
            "/callback?state=xx&code=a",
            "/callback?code=a",
            "/favicon.ico",
            "/?state=st&code=a",
        ] {
            assert!(matches!(parse_callback(target, "st"), Callback::Unrelated));
        }
    }
}
