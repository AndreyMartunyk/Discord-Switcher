//! OAuth2 token handling for the `rpc` scope.
//!
//! Flow: Discord's local `AUTHORIZE` command (shows the consent dialog once) returns a `code`,
//! which we exchange at `/oauth2/token` for an access + refresh token. Tokens are persisted so
//! later launches skip the dialog, and the refresh token is used when the access token expires
//! (Discord tokens live ~7 days).

use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Unix seconds at which `access_token` expires.
    pub expires_at: u64,
}

impl Tokens {
    pub fn is_expired(&self, now: u64, skew_secs: u64) -> bool {
        now + skew_secs >= self.expires_at
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub trait TokenStore: Send + Sync {
    fn load(&self) -> Option<Tokens>;
    fn save(&self, tokens: &Tokens);
    fn clear(&self);
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct AuthError(pub String);

pub trait OAuth: Send + Sync {
    fn exchange_code(&self, code: String) -> BoxFuture<'_, Result<Tokens, AuthError>>;
    fn refresh(&self, refresh_token: String) -> BoxFuture<'_, Result<Tokens, AuthError>>;
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
}

pub struct HttpOAuth {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    api_base: String,
    http: reqwest::Client,
}

impl HttpOAuth {
    pub fn new(client_id: &str, client_secret: &str, redirect_uri: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("reqwest client");
        Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            redirect_uri: redirect_uri.into(),
            api_base: "https://discord.com/api".into(),
            http,
        }
    }

    async fn token_request(&self, form: &[(&str, &str)]) -> Result<Tokens, AuthError> {
        let resp = self
            .http
            .post(format!("{}/oauth2/token", self.api_base))
            .form(form)
            .send()
            .await
            .map_err(|e| AuthError(format!("token request failed: {e}")))?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AuthError(format!("token endpoint returned {status}: {body}")));
        }
        let t: TokenResponse = resp
            .json()
            .await
            .map_err(|e| AuthError(format!("bad token response: {e}")))?;
        Ok(Tokens {
            access_token: t.access_token,
            refresh_token: t.refresh_token,
            expires_at: now_secs() + t.expires_in.unwrap_or(7 * 24 * 3600),
        })
    }
}

impl OAuth for HttpOAuth {
    fn exchange_code(&self, code: String) -> BoxFuture<'_, Result<Tokens, AuthError>> {
        Box::pin(async move {
            self.token_request(&[
                ("client_id", &self.client_id),
                ("client_secret", &self.client_secret),
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", &self.redirect_uri),
            ])
            .await
        })
    }

    fn refresh(&self, refresh_token: String) -> BoxFuture<'_, Result<Tokens, AuthError>> {
        Box::pin(async move {
            self.token_request(&[
                ("client_id", &self.client_id),
                ("client_secret", &self.client_secret),
                ("grant_type", "refresh_token"),
                ("refresh_token", &refresh_token),
            ])
            .await
        })
    }
}
