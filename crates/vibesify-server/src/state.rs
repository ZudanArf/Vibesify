use std::sync::Arc;
use std::time::Duration;

use vibesify_core::models::Playlist;
use vibesify_core::services::{
    AuthService, GeminiService, SpotifyService, TtlCache, YouTubeService,
};
use vibesify_core::traits::Database;

use crate::config::AppConfig;

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: Arc<dyn Database>,
    pub auth: AuthService,
    pub spotify: SpotifyService,
    pub youtube: YouTubeService,
    pub gemini: GeminiService,
    pub playlist_cache: Arc<TtlCache<Playlist>>,
}

impl AppState {
    pub fn new(config: AppConfig, db: Arc<dyn Database>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("Failed to initialize HTTP client");

        let auth = AuthService::new(
            config.jwt_secret.clone(),
            config.google_client_id.clone(),
            config.admin_user_ids.clone(),
            http.clone(),
        );
        let spotify = SpotifyService::new(
            config.spotify_client_id.clone(),
            config.spotify_client_secret.clone(),
            http.clone(),
        );
        let youtube = YouTubeService::new(config.youtube_api_key.clone(), http.clone());
        let gemini = GeminiService::new(
            config.gemini_api_key.clone(),
            http,
            spotify.clone(),
            youtube.clone(),
        );

        Self {
            config,
            db,
            auth,
            spotify,
            youtube,
            gemini,
            playlist_cache: Arc::new(TtlCache::new(Duration::from_secs(300))),
        }
    }
}
