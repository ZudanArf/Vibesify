use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use tower_cookies::Cookies;
use vibesify_core::models::User;
use vibesify_core::AppError;

use crate::error::ServerError;
use crate::state::AppState;

pub const SESSION_COOKIE: &str = "vibesify_token";

#[derive(Clone, Debug)]
pub struct CurrentUser {
    pub user: User,
}

pub struct OptionalUser(pub Option<CurrentUser>);
pub struct RequiredUser(pub CurrentUser);

impl FromRequestParts<AppState> for OptionalUser {
    type Rejection = ServerError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> std::result::Result<Self, Self::Rejection> {
        let bearer_token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(str::to_string);

        let cookie_token = Cookies::from_request_parts(parts, state)
            .await
            .ok()
            .and_then(|cookies| cookies.get(SESSION_COOKIE).map(|c| c.value().to_string()));

        let Some(token) = bearer_token.or(cookie_token) else {
            return Ok(OptionalUser(None));
        };

        let Ok(claims) = state.auth.verify_token(&token) else {
            return Ok(OptionalUser(None));
        };

        let user = state.db.get_user(&claims.sub).await.unwrap_or(None);
        Ok(OptionalUser(user.map(|u| CurrentUser { user: u })))
    }
}

impl FromRequestParts<AppState> for RequiredUser {
    type Rejection = ServerError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> std::result::Result<Self, Self::Rejection> {
        let OptionalUser(opt) = OptionalUser::from_request_parts(parts, state).await?;
        match opt {
            Some(u) => Ok(RequiredUser(u)),
            None => Err(ServerError(AppError::Unauthorized(
                "Sign in required to perform this action".into(),
            ))),
        }
    }
}
