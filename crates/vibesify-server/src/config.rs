use std::env;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub environment: String,
    pub jwt_secret: String,
    pub google_client_id: Option<String>,
    pub spotify_client_id: Option<String>,
    pub spotify_client_secret: Option<String>,
    pub youtube_api_key: Option<String>,
    pub gemini_api_key: Option<String>,
    pub admin_user_ids: Vec<String>,
    pub background_video_url: Option<String>,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
        let port = env::var("PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(8080);
        let environment = env::var("ENVIRONMENT").unwrap_or_else(|_| "development".into());

        let jwt_secret = env::var("JWT_SECRET")
            .ok()
            .filter(|s| s.len() >= 16)
            .unwrap_or_else(|| {
                format!(
                    "{}{}",
                    uuid::Uuid::new_v4().simple(),
                    uuid::Uuid::new_v4().simple()
                )
            });

        let google_client_id = env::var("GOOGLE_CLIENT_ID")
            .ok()
            .filter(|s| !s.trim().is_empty());

        let spotify_client_id = env::var("SPOTIFY_CLIENT_ID")
            .ok()
            .filter(|s| !s.trim().is_empty());

        let spotify_client_secret = env::var("SPOTIFY_CLIENT_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty());

        let youtube_api_key = env::var("YOUTUBE_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());

        let gemini_api_key = env::var("GEMINI_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());

        let admin_user_ids: Vec<String> = env::var("ADMIN_USER_IDS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let background_video_url = env::var("BACKGROUND_VIDEO_URL")
            .ok()
            .filter(|s| !s.trim().is_empty());

        Self {
            host,
            port,
            environment,
            jwt_secret,
            google_client_id,
            spotify_client_id,
            spotify_client_secret,
            youtube_api_key,
            gemini_api_key,
            admin_user_ids,
            background_video_url,
        }
    }
}
