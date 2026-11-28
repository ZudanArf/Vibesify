use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::{EmojiReaction, Platform, Playlist};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FeedItemType {
    Playlist,
    VibeClash,
    Follow,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedUser {
    pub uid: String,
    pub display_name: String,
    pub photo_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedItem {
    pub id: String,
    pub item_type: FeedItemType,
    pub user_id: String,
    pub user: FeedUser,
    pub playlist: Option<Playlist>,
    pub likes_count: u32,
    pub reactions: HashMap<EmojiReaction, u32>,
    pub comment_count: u32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum FeedSort {
    #[default]
    Latest,
    Trending,
    Vibes,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SearchScope {
    #[default]
    All,
    Playlist,
    Track,
    User,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct FeedQuery {
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    pub platform: Option<Platform>,
    pub sort: Option<FeedSort>,
    pub q: Option<String>,
    pub scope: Option<SearchScope>,
}

/// View model returned to API & UI templates with viewer-specific flags resolved.
#[derive(Debug, Clone, Serialize)]
pub struct FeedItemView {
    pub item: FeedItem,
    pub is_liked: bool,
    pub user_reactions: Vec<EmojiReaction>,
    pub can_delete: bool,
}

impl FeedItemView {
    pub fn sorted_reactions(&self) -> Vec<(EmojiReaction, u32, bool)> {
        let mut list: Vec<(EmojiReaction, u32, bool)> = EmojiReaction::all()
            .iter()
            .filter_map(|&emoji| {
                let count = self.item.reactions.get(&emoji).copied().unwrap_or(0);
                if count > 0 {
                    let active = self.user_reactions.contains(&emoji);
                    Some((emoji, count, active))
                } else {
                    None
                }
            })
            .collect();
        list.sort_by(|a, b| b.1.cmp(&a.1));
        list
    }
}
