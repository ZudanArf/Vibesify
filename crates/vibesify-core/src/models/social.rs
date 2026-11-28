use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum EmojiReaction {
    #[serde(rename = "🔥")]
    Fire,
    #[serde(rename = "💜")]
    PurpleHeart,
    #[serde(rename = "🎵")]
    MusicNote,
    #[serde(rename = "✨")]
    Sparkles,
    #[serde(rename = "🎧")]
    Headphones,
    #[serde(rename = "💀")]
    Skull,
}

impl EmojiReaction {
    pub fn all() -> &'static [EmojiReaction] {
        &[
            Self::Fire,
            Self::PurpleHeart,
            Self::MusicNote,
            Self::Sparkles,
            Self::Headphones,
            Self::Skull,
        ]
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fire => "🔥",
            Self::PurpleHeart => "💜",
            Self::MusicNote => "🎵",
            Self::Sparkles => "✨",
            Self::Headphones => "🎧",
            Self::Skull => "💀",
        }
    }

    pub fn key(&self) -> &'static str {
        match self {
            Self::Fire => "fire",
            Self::PurpleHeart => "heart",
            Self::MusicNote => "music",
            Self::Sparkles => "sparkles",
            Self::Headphones => "headphones",
            Self::Skull => "bolt",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Fire => "Fire",
            Self::PurpleHeart => "Love",
            Self::MusicNote => "Vibe",
            Self::Sparkles => "Peak",
            Self::Headphones => "Replay",
            Self::Skull => "Heavy",
        }
    }

    pub fn color(&self) -> &'static str {
        match self {
            Self::Fire => "#f97316",
            Self::PurpleHeart => "#a855f7",
            Self::MusicNote => "#1db954",
            Self::Sparkles => "#eab308",
            Self::Headphones => "#3b82f6",
            Self::Skull => "#ec4899",
        }
    }

    pub fn from_str_emoji(s: &str) -> Option<Self> {
        match s.trim() {
            "🔥" | "fire" => Some(Self::Fire),
            "💜" | "heart" | "purple_heart" => Some(Self::PurpleHeart),
            "🎵" | "music" | "note" | "music_note" => Some(Self::MusicNote),
            "✨" | "sparkles" => Some(Self::Sparkles),
            "🎧" | "headphones" => Some(Self::Headphones),
            "💀" | "skull" | "bolt" => Some(Self::Skull),
            _ => None,
        }
    }
}

impl fmt::Display for EmojiReaction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    pub feed_item_id: String,
    pub user_id: String,
    pub user_name: String,
    pub user_avatar: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
}

impl Comment {
    pub fn relative_time(&self) -> String {
        let diff = Utc::now().signed_duration_since(self.created_at);
        let secs = diff.num_seconds().max(0);
        if secs < 60 {
            "just now".to_string()
        } else if secs < 3600 {
            format!("{}m ago", secs / 60)
        } else if secs < 86_400 {
            format!("{}h ago", secs / 3600)
        } else {
            format!("{}d ago", secs / 86_400)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Like {
    pub user_id: String,
    pub feed_item_id: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reaction {
    pub user_id: String,
    pub feed_item_id: String,
    pub emoji: EmojiReaction,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateCommentRequest {
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateCommentRequest {
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ToggleReactionRequest {
    pub emoji: String,
}
