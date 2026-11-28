use async_trait::async_trait;

use crate::error::Result;
use crate::models::{
    Comment, EmojiReaction, FeedItem, FeedQuery, Track, User, UserUpdate,
};

/// Database-agnostic storage trait.
///
/// Implement this trait for In-Memory, SQLite, PostgreSQL, SurrealDB, or Firestore
/// without modifying any HTTP handlers or business logic.
#[async_trait]
pub trait Database: Send + Sync {
    // ─── Users ───────────────────────────────────────────────────────────────
    async fn get_user(&self, id: &str) -> Result<Option<User>>;
    async fn get_user_by_username(&self, username: &str) -> Result<Option<User>>;
    async fn get_user_by_email(&self, email: &str) -> Result<Option<User>>;
    async fn username_exists(&self, username: &str, exclude_user_id: Option<&str>) -> Result<bool>;
    async fn create_user(&self, user: &User) -> Result<()>;
    async fn update_user(&self, id: &str, update: UserUpdate) -> Result<User>;
    async fn complete_user_setup(&self, id: &str, username: &str, update: UserUpdate) -> Result<User>;
    async fn search_users(&self, query: &str, limit: usize) -> Result<Vec<User>>;
    async fn list_users(&self, limit: usize) -> Result<Vec<User>>;

    // ─── Follow Graph ────────────────────────────────────────────────────────
    async fn follow_user(&self, follower_id: &str, target_id: &str) -> Result<()>;
    async fn unfollow_user(&self, follower_id: &str, target_id: &str) -> Result<()>;
    async fn get_followers(&self, user_id: &str) -> Result<Vec<User>>;
    async fn get_following(&self, user_id: &str) -> Result<Vec<User>>;

    // ─── Feed & Playlists ────────────────────────────────────────────────────
    async fn create_feed_item(&self, item: &FeedItem) -> Result<String>;
    async fn get_feed_item(&self, id: &str) -> Result<Option<FeedItem>>;
    async fn get_feed(&self, query: &FeedQuery) -> Result<Vec<FeedItem>>;
    async fn get_trending(&self, limit: usize) -> Result<Vec<FeedItem>>;
    async fn get_user_feed_items(&self, user_id: &str) -> Result<Vec<FeedItem>>;
    async fn get_liked_feed_items(&self, user_id: &str) -> Result<Vec<FeedItem>>;
    async fn delete_feed_item(&self, id: &str) -> Result<()>;
    async fn update_playlist_tracks(&self, feed_item_id: &str, tracks: Vec<Track>, track_count: u32) -> Result<()>;

    // ─── Social Interactions ─────────────────────────────────────────────────
    async fn toggle_like(&self, user_id: &str, feed_item_id: &str) -> Result<(bool, u32)>;
    async fn get_user_likes(&self, user_id: &str) -> Result<Vec<String>>;

    async fn toggle_reaction(
        &self,
        user_id: &str,
        feed_item_id: &str,
        emoji: EmojiReaction,
    ) -> Result<(bool, u32)>;
    async fn get_user_reactions(&self, user_id: &str) -> Result<Vec<(String, EmojiReaction)>>;
    async fn admin_remove_reaction(&self, feed_item_id: &str, emoji: EmojiReaction) -> Result<()>;

    async fn add_comment(&self, comment: &Comment) -> Result<String>;
    async fn get_comments(&self, feed_item_id: &str) -> Result<Vec<Comment>>;
    async fn get_comment(&self, comment_id: &str) -> Result<Option<Comment>>;
    async fn update_comment(&self, comment_id: &str, content: &str) -> Result<Comment>;
    async fn delete_comment(&self, feed_item_id: &str, comment_id: &str) -> Result<()>;
}
