use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::Platform;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub email: String,
    pub display_name: String,
    pub display_name_lower: String,
    pub photo_url: String,
    pub bio: Option<String>,
    pub spotify_url: Option<String>,
    pub youtube_url: Option<String>,
    pub connected_platforms: Vec<ConnectedPlatform>,
    pub follower_ids: Vec<String>,
    pub following_ids: Vec<String>,
    pub is_admin: bool,
    pub is_setup_complete: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPublic {
    pub id: String,
    pub display_name: String,
    pub photo_url: String,
    pub bio: Option<String>,
    pub spotify_url: Option<String>,
    pub youtube_url: Option<String>,
    pub follower_count: usize,
    pub following_count: usize,
    pub follower_ids: Vec<String>,
    pub following_ids: Vec<String>,
    pub is_admin: bool,
    pub created_at: DateTime<Utc>,
}

impl From<&User> for UserPublic {
    fn from(u: &User) -> Self {
        Self {
            id: u.id.clone(),
            display_name: u.display_name.clone(),
            photo_url: u.photo_url.clone(),
            bio: u.bio.clone(),
            spotify_url: u.spotify_url.clone(),
            youtube_url: u.youtube_url.clone(),
            follower_count: u.follower_ids.len(),
            following_count: u.following_ids.len(),
            follower_ids: u.follower_ids.clone(),
            following_ids: u.following_ids.clone(),
            is_admin: u.is_admin,
            created_at: u.created_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectedPlatform {
    pub platform: Platform,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: i64,
    pub username: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct UserUpdate {
    pub display_name: Option<String>,
    pub bio: Option<String>,
    pub photo_url: Option<String>,
    pub spotify_url: Option<String>,
    pub youtube_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetupProfileRequest {
    pub username: String,
    pub bio: Option<String>,
    pub photo_url: Option<String>,
    pub spotify_url: Option<String>,
    pub youtube_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub email: String,
    pub name: String,
    pub is_admin: bool,
    pub exp: i64,
    pub iat: i64,
}
