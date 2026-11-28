use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::models::{JwtClaims, User};

#[derive(Clone)]
pub struct AuthService {
    jwt_secret: String,
    google_client_id: Option<String>,
    admin_user_ids: Vec<String>,
    http: reqwest::Client,
}

#[derive(Debug, Deserialize)]
struct GoogleTokenInfo {
    sub: String,
    email: Option<String>,
    name: Option<String>,
    picture: Option<String>,
    aud: Option<String>,
}

impl AuthService {
    pub fn new(
        jwt_secret: String,
        google_client_id: Option<String>,
        admin_user_ids: Vec<String>,
        http: reqwest::Client,
    ) -> Self {
        Self {
            jwt_secret,
            google_client_id,
            admin_user_ids,
            http,
        }
    }

    pub fn is_admin_id(&self, user_id: &str) -> bool {
        self.admin_user_ids.iter().any(|id| id == user_id)
    }

    pub fn sign_access_token(&self, user: &User) -> Result<String> {
        let now = Utc::now();
        let exp = now + Duration::days(7);
        let claims = JwtClaims {
            sub: user.id.clone(),
            email: user.email.clone(),
            name: user.display_name.clone(),
            is_admin: user.is_admin || self.is_admin_id(&user.id),
            iat: now.timestamp(),
            exp: exp.timestamp(),
        };

        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.jwt_secret.as_bytes()),
        )
        .map_err(|e| AppError::Internal(e.into()))
    }

    pub fn verify_token(&self, token: &str) -> Result<JwtClaims> {
        decode::<JwtClaims>(
            token,
            &DecodingKey::from_secret(self.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .map(|data| data.claims)
        .map_err(|e| AppError::Unauthorized(format!("Invalid token: {e}")))
    }

    /// Verify a Google ID token when GOOGLE_CLIENT_ID is configured.
    pub async fn verify_google_id_token(&self, id_token: &str) -> Result<(String, String, String, String)> {
        let res = self
            .http
            .get("https://oauth2.googleapis.com/tokeninfo")
            .query(&[("id_token", id_token)])
            .send()
            .await
            .map_err(|e| AppError::ExternalService(format!("Google token verification failed: {e}")))?;

        if !res.status().is_success() {
            return Err(AppError::Unauthorized("Invalid Google ID token".into()));
        }

        let info: GoogleTokenInfo = res
            .json()
            .await
            .map_err(|e| AppError::ExternalService(format!("Invalid Google token payload: {e}")))?;

        if let Some(expected_aud) = &self.google_client_id {
            if !expected_aud.is_empty() && info.aud.as_deref() != Some(expected_aud.as_str()) {
                return Err(AppError::Unauthorized("Google token audience mismatch".into()));
            }
        }

        let email = info.email.unwrap_or_else(|| format!("{}@google.local", info.sub));
        let name = info.name.unwrap_or_else(|| "Vibesify Listener".to_string());
        let photo = info.picture.unwrap_or_default();

        Ok((info.sub, email, name, photo))
    }

    pub fn google_oauth_enabled(&self) -> bool {
        self.google_client_id
            .as_ref()
            .is_some_and(|id| !id.trim().is_empty())
    }
}
