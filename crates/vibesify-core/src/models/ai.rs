use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{Platform, Track};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum AiLanguage {
    #[default]
    #[serde(rename = "EN", alias = "en")]
    En,
    #[serde(rename = "ID", alias = "id")]
    Id,
}

impl AiLanguage {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Id => "ID",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VibeClashResult {
    #[serde(rename = "matchPercentage", alias = "match_percentage")]
    pub match_percentage: u8,
    #[serde(rename = "sharedArtists", alias = "shared_artists")]
    pub shared_artists: Vec<String>,
    #[serde(rename = "sharedGenres", alias = "shared_genres")]
    pub shared_genres: Vec<String>,
    pub analysis: String,
    #[serde(rename = "blindDatePlaylist", alias = "blind_date_playlist")]
    pub blind_date_playlist: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusicSearchResult {
    pub title: String,
    pub artist: String,
    pub thumbnail: String,
    #[serde(rename = "externalUrl", alias = "external_url")]
    pub external_url: String,
    pub platform: Platform,
    #[serde(default)]
    pub uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: ChatRole,
    pub content: String,
    pub timestamp: DateTime<Utc>,
    pub metadata: Option<ChatMetadata>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChatRole {
    User,
    Bot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMetadata {
    pub tracks: Option<Vec<Track>>,
    pub music_results: Option<Vec<MusicSearchResult>>,
    pub match_result: Option<VibeClashResult>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VibeBotHistoryItem {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VibeBotRequest {
    pub message: String,
    #[serde(default)]
    pub history: Vec<VibeBotHistoryItem>,
    #[serde(default, rename = "aiLang", alias = "language")]
    pub ai_lang: AiLanguage,
}

#[derive(Debug, Clone, Serialize)]
pub struct VibeBotResponse {
    pub reply: String,
    #[serde(rename = "musicResults")]
    pub music_results: Vec<MusicSearchResult>,
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VibeClashRequest {
    #[serde(rename = "targetUsername", alias = "target_username")]
    pub target_username: Option<String>,
    #[serde(default, rename = "userATracks", alias = "user_a_tracks")]
    pub user_a_tracks: Vec<Track>,
    #[serde(default, rename = "userBTracks", alias = "user_b_tracks")]
    pub user_b_tracks: Vec<Track>,
    #[serde(rename = "userAName", alias = "user_a_name")]
    pub user_a_name: Option<String>,
    #[serde(rename = "userBName", alias = "user_b_name")]
    pub user_b_name: Option<String>,
    #[serde(default, rename = "aiLang", alias = "language")]
    pub ai_lang: AiLanguage,
}
