use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Spotify,
    YouTube,
}

impl Platform {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::YouTube => "youtube",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::YouTube => "YouTube",
        }
    }

    pub fn color(&self) -> &'static str {
        match self {
            Self::Spotify => "#1DB954",
            Self::YouTube => "#FF3B30",
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub thumbnail: String,
    pub platform: Platform,
    pub external_url: String,
    pub uri: String,
    pub duration_ms: Option<u64>,
    pub genre: Option<String>,
    pub added_at: Option<DateTime<Utc>>,
}

impl Track {
    pub fn formatted_duration(&self) -> String {
        match self.duration_ms {
            Some(ms) if ms > 0 => {
                let total_secs = ms / 1000;
                let mins = total_secs / 60;
                let secs = total_secs % 60;
                format!("{mins}:{secs:02}")
            }
            _ => String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistOwner {
    pub id: String,
    pub display_name: String,
    pub avatar: Option<String>,
    pub platform: Platform,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: String,
    pub thumbnail: String,
    pub platform: Platform,
    pub external_url: String,
    pub owner: PlaylistOwner,
    pub tracks: Vec<Track>,
    pub track_count: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FetchPlaylistRequest {
    pub url: String,
    pub platform: Option<Platform>,
}
