use async_trait::async_trait;
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use tokio::sync::RwLock;
use uuid::Uuid;

use vibesify_core::models::{
    Comment, EmojiReaction, FeedItem, FeedQuery, FeedSort, SearchScope, Track, User, UserUpdate,
};
use vibesify_core::traits::Database;
use vibesify_core::{AppError, Result};

use crate::seed::SeedDataset;

struct Store {
    users: HashMap<String, User>,
    feed: HashMap<String, FeedItem>,
    likes: HashSet<(String, String)>,                  // (user_id, feed_item_id)
    reactions: HashSet<(String, String, EmojiReaction)>, // (user_id, feed_item_id, emoji)
    comments: HashMap<String, Comment>,
}

/// Thread-safe in-memory database implementing the [`Database`] trait.
///
/// Pre-seeded with realistic users, playlists, likes, reactions, and comments so
/// the entire Vibesify experience runs out-of-the-box without requiring a DB setup.
pub struct InMemoryDatabase {
    store: RwLock<Store>,
}

impl InMemoryDatabase {
    /// Completely empty database (0 users, 0 playlists, 0 social records).
    pub fn empty() -> Self {
        Self {
            store: RwLock::new(Store {
                users: HashMap::new(),
                feed: HashMap::new(),
                likes: HashSet::new(),
                reactions: HashSet::new(),
                comments: HashMap::new(),
            }),
        }
    }

    pub fn seeded() -> Self {
        let seed = SeedDataset::default_demo();
        let mut users = HashMap::new();
        for u in seed.users {
            users.insert(u.id.clone(), u);
        }
        let mut feed = HashMap::new();
        for f in seed.feed_items {
            feed.insert(f.id.clone(), f);
        }
        let mut comments = HashMap::new();
        for c in seed.comments {
            comments.insert(c.id.clone(), c);
        }

        Self {
            store: RwLock::new(Store {
                users,
                feed,
                likes: seed.likes,
                reactions: seed.reactions,
                comments,
            }),
        }
    }
}

#[async_trait]
impl Database for InMemoryDatabase {
    async fn get_user(&self, id: &str) -> Result<Option<User>> {
        let store = self.store.read().await;
        Ok(store.users.get(id).cloned())
    }

    async fn get_user_by_username(&self, username: &str) -> Result<Option<User>> {
        let target = username.trim().to_lowercase();
        let store = self.store.read().await;
        Ok(store
            .users
            .values()
            .find(|u| u.display_name_lower == target || u.id == username)
            .cloned())
    }

    async fn get_user_by_email(&self, email: &str) -> Result<Option<User>> {
        let target = email.trim().to_lowercase();
        let store = self.store.read().await;
        Ok(store
            .users
            .values()
            .find(|u| u.email.to_lowercase() == target)
            .cloned())
    }

    async fn username_exists(&self, username: &str, exclude_user_id: Option<&str>) -> Result<bool> {
        let target = username.trim().to_lowercase();
        let store = self.store.read().await;
        Ok(store.users.values().any(|u| {
            u.display_name_lower == target && exclude_user_id.is_none_or(|ex| ex != u.id)
        }))
    }

    async fn create_user(&self, user: &User) -> Result<()> {
        let mut store = self.store.write().await;
        if store.users.contains_key(&user.id) {
            return Err(AppError::Conflict("User already exists".into()));
        }
        store.users.insert(user.id.clone(), user.clone());
        Ok(())
    }

    async fn update_user(&self, id: &str, update: UserUpdate) -> Result<User> {
        let mut store = self.store.write().await;
        if let Some(ref name) = update.display_name {
            let trimmed = name.trim();
            if trimmed.len() < 3 {
                return Err(AppError::BadRequest("Username must be at least 3 characters".into()));
            }
            let lower = trimmed.to_lowercase();
            let taken = store
                .users
                .values()
                .any(|u| u.display_name_lower == lower && u.id != id);
            if taken {
                return Err(AppError::Conflict("Username is already taken".into()));
            }
        }

        let updated_user = {
            let user = store
                .users
                .get_mut(id)
                .ok_or_else(|| AppError::NotFound("User not found".into()))?;

            if let Some(name) = update.display_name {
                let trimmed = name.trim().to_string();
                user.display_name_lower = trimmed.to_lowercase();
                user.display_name = trimmed;
            }
            if let Some(bio) = update.bio {
                user.bio = if bio.trim().is_empty() { None } else { Some(bio.trim().to_string()) };
            }
            if let Some(photo) = update.photo_url {
                user.photo_url = photo;
            }
            if let Some(sp) = update.spotify_url {
                user.spotify_url = if sp.trim().is_empty() { None } else { Some(sp.trim().to_string()) };
            }
            if let Some(yt) = update.youtube_url {
                user.youtube_url = if yt.trim().is_empty() { None } else { Some(yt.trim().to_string()) };
            }
            user.updated_at = Utc::now();
            user.clone()
        };

        // Propagate display_name & photo_url to denormalized feed & comment records
        for item in store.feed.values_mut() {
            if item.user_id == id {
                item.user.display_name = updated_user.display_name.clone();
                item.user.photo_url = updated_user.photo_url.clone();
                if let Some(ref mut pl) = item.playlist {
                    pl.owner.display_name = updated_user.display_name.clone();
                    pl.owner.avatar = Some(updated_user.photo_url.clone());
                }
            }
        }
        for comment in store.comments.values_mut() {
            if comment.user_id == id {
                comment.user_name = updated_user.display_name.clone();
                comment.user_avatar = updated_user.photo_url.clone();
            }
        }

        Ok(updated_user)
    }

    async fn complete_user_setup(&self, id: &str, username: &str, mut update: UserUpdate) -> Result<User> {
        update.display_name = Some(username.to_string());
        let mut user = self.update_user(id, update).await?;
        let mut store = self.store.write().await;
        if let Some(u) = store.users.get_mut(id) {
            u.is_setup_complete = true;
            user = u.clone();
        }
        Ok(user)
    }

    async fn search_users(&self, query: &str, limit: usize) -> Result<Vec<User>> {
        let q = query.trim().to_lowercase();
        let store = self.store.read().await;
        let mut matches: Vec<User> = store
            .users
            .values()
            .filter(|u| {
                q.is_empty()
                    || u.display_name_lower.contains(&q)
                    || u.bio
                        .as_ref()
                        .is_some_and(|b| b.to_lowercase().contains(&q))
            })
            .cloned()
            .collect();
        matches.sort_by(|a, b| b.follower_ids.len().cmp(&a.follower_ids.len()));
        matches.truncate(limit);
        Ok(matches)
    }

    async fn list_users(&self, limit: usize) -> Result<Vec<User>> {
        let store = self.store.read().await;
        let mut users: Vec<User> = store.users.values().cloned().collect();
        users.sort_by(|a, b| b.follower_ids.len().cmp(&a.follower_ids.len()));
        users.truncate(limit);
        Ok(users)
    }

    async fn follow_user(&self, follower_id: &str, target_id: &str) -> Result<()> {
        if follower_id == target_id {
            return Err(AppError::BadRequest("You cannot follow yourself".into()));
        }
        let mut store = self.store.write().await;
        if !store.users.contains_key(follower_id) || !store.users.contains_key(target_id) {
            return Err(AppError::NotFound("User not found".into()));
        }

        if let Some(follower) = store.users.get_mut(follower_id) {
            if !follower.following_ids.iter().any(|id| id == target_id) {
                follower.following_ids.push(target_id.to_string());
            }
        }
        if let Some(target) = store.users.get_mut(target_id) {
            if !target.follower_ids.iter().any(|id| id == follower_id) {
                target.follower_ids.push(follower_id.to_string());
            }
        }
        Ok(())
    }

    async fn unfollow_user(&self, follower_id: &str, target_id: &str) -> Result<()> {
        let mut store = self.store.write().await;
        if let Some(follower) = store.users.get_mut(follower_id) {
            follower.following_ids.retain(|id| id != target_id);
        }
        if let Some(target) = store.users.get_mut(target_id) {
            target.follower_ids.retain(|id| id != follower_id);
        }
        Ok(())
    }

    async fn get_followers(&self, user_id: &str) -> Result<Vec<User>> {
        let store = self.store.read().await;
        let Some(user) = store.users.get(user_id) else {
            return Ok(vec![]);
        };
        Ok(user
            .follower_ids
            .iter()
            .filter_map(|id| store.users.get(id).cloned())
            .collect())
    }

    async fn get_following(&self, user_id: &str) -> Result<Vec<User>> {
        let store = self.store.read().await;
        let Some(user) = store.users.get(user_id) else {
            return Ok(vec![]);
        };
        Ok(user
            .following_ids
            .iter()
            .filter_map(|id| store.users.get(id).cloned())
            .collect())
    }

    async fn create_feed_item(&self, item: &FeedItem) -> Result<String> {
        let mut store = self.store.write().await;
        let mut new_item = item.clone();
        if new_item.id.is_empty() {
            new_item.id = format!("feed_{}", Uuid::new_v4().simple());
        }
        let id = new_item.id.clone();
        store.feed.insert(id.clone(), new_item);
        Ok(id)
    }

    async fn get_feed_item(&self, id: &str) -> Result<Option<FeedItem>> {
        let store = self.store.read().await;
        Ok(store.feed.get(id).cloned())
    }

    async fn get_feed(&self, query: &FeedQuery) -> Result<Vec<FeedItem>> {
        let store = self.store.read().await;
        let q_lower = query
            .q
            .as_ref()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty());
        let scope = query.scope.unwrap_or(SearchScope::All);

        let mut items: Vec<FeedItem> = store
            .feed
            .values()
            .filter(|item| {
                if let Some(plat) = query.platform {
                    if item.playlist.as_ref().is_none_or(|p| p.platform != plat) {
                        return false;
                    }
                }
                if let Some(ref q) = q_lower {
                    let match_playlist = item.playlist.as_ref().is_some_and(|p| {
                        p.name.to_lowercase().contains(q)
                            || p.description.to_lowercase().contains(q)
                    });
                    let match_track = item.playlist.as_ref().is_some_and(|p| {
                        p.tracks.iter().any(|t| {
                            t.title.to_lowercase().contains(q)
                                || t.artist.to_lowercase().contains(q)
                        })
                    });
                    let match_user = item.user.display_name.to_lowercase().contains(q);

                    return match scope {
                        SearchScope::All => match_playlist || match_track || match_user,
                        SearchScope::Playlist => match_playlist,
                        SearchScope::Track => match_track,
                        SearchScope::User => match_user,
                    };
                }
                true
            })
            .cloned()
            .collect();

        match query.sort.unwrap_or(FeedSort::Latest) {
            FeedSort::Latest => items.sort_by(|a, b| b.created_at.cmp(&a.created_at)),
            FeedSort::Trending => items.sort_by(|a, b| {
                b.likes_count
                    .cmp(&a.likes_count)
                    .then_with(|| b.created_at.cmp(&a.created_at))
            }),
            FeedSort::Vibes => items.sort_by(|a, b| {
                b.comment_count
                    .cmp(&a.comment_count)
                    .then_with(|| b.created_at.cmp(&a.created_at))
            }),
        }

        let offset = query.offset.unwrap_or(0);
        let limit = query.limit.unwrap_or(50);
        Ok(items.into_iter().skip(offset).take(limit).collect())
    }

    async fn get_trending(&self, limit: usize) -> Result<Vec<FeedItem>> {
        self.get_feed(&FeedQuery {
            limit: Some(limit),
            sort: Some(FeedSort::Trending),
            ..Default::default()
        })
        .await
    }

    async fn get_user_feed_items(&self, user_id: &str) -> Result<Vec<FeedItem>> {
        let store = self.store.read().await;
        let mut items: Vec<FeedItem> = store
            .feed
            .values()
            .filter(|i| i.user_id == user_id)
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn get_liked_feed_items(&self, user_id: &str) -> Result<Vec<FeedItem>> {
        let store = self.store.read().await;
        let mut items: Vec<FeedItem> = store
            .likes
            .iter()
            .filter(|(uid, _)| uid == user_id)
            .filter_map(|(_, fid)| store.feed.get(fid).cloned())
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn delete_feed_item(&self, id: &str) -> Result<()> {
        let mut store = self.store.write().await;
        if store.feed.remove(id).is_none() {
            return Err(AppError::NotFound("Playlist not found".into()));
        }
        store.likes.retain(|(_, fid)| fid != id);
        store.reactions.retain(|(_, fid, _)| fid != id);
        store.comments.retain(|_, c| c.feed_item_id != id);
        Ok(())
    }

    async fn update_playlist_tracks(
        &self,
        feed_item_id: &str,
        tracks: Vec<Track>,
        track_count: u32,
    ) -> Result<()> {
        let mut store = self.store.write().await;
        let item = store
            .feed
            .get_mut(feed_item_id)
            .ok_or_else(|| AppError::NotFound("Feed item not found".into()))?;
        if let Some(ref mut pl) = item.playlist {
            pl.tracks = tracks;
            pl.track_count = track_count;
            pl.updated_at = Utc::now();
        }
        Ok(())
    }

    async fn toggle_like(&self, user_id: &str, feed_item_id: &str) -> Result<(bool, u32)> {
        let mut store = self.store.write().await;
        if !store.feed.contains_key(feed_item_id) {
            return Err(AppError::NotFound("Feed item not found".into()));
        }
        let key = (user_id.to_string(), feed_item_id.to_string());
        let is_liked = if store.likes.contains(&key) {
            store.likes.remove(&key);
            false
        } else {
            store.likes.insert(key);
            true
        };

        let item = store.feed.get_mut(feed_item_id).unwrap();
        if is_liked {
            item.likes_count = item.likes_count.saturating_add(1);
        } else {
            item.likes_count = item.likes_count.saturating_sub(1);
        }
        Ok((is_liked, item.likes_count))
    }

    async fn get_user_likes(&self, user_id: &str) -> Result<Vec<String>> {
        let store = self.store.read().await;
        Ok(store
            .likes
            .iter()
            .filter(|(uid, _)| uid == user_id)
            .map(|(_, fid)| fid.clone())
            .collect())
    }

    async fn toggle_reaction(
        &self,
        user_id: &str,
        feed_item_id: &str,
        emoji: EmojiReaction,
    ) -> Result<(bool, u32)> {
        let mut store = self.store.write().await;
        if !store.feed.contains_key(feed_item_id) {
            return Err(AppError::NotFound("Feed item not found".into()));
        }
        let key = (user_id.to_string(), feed_item_id.to_string(), emoji);
        let active = if store.reactions.contains(&key) {
            store.reactions.remove(&key);
            false
        } else {
            store.reactions.insert(key);
            true
        };

        let item = store.feed.get_mut(feed_item_id).unwrap();
        let entry = item.reactions.entry(emoji).or_insert(0);
        if active {
            *entry = entry.saturating_add(1);
        } else {
            *entry = entry.saturating_sub(1);
            if *entry == 0 {
                item.reactions.remove(&emoji);
            }
        }
        let count = item.reactions.get(&emoji).copied().unwrap_or(0);
        Ok((active, count))
    }

    async fn get_user_reactions(&self, user_id: &str) -> Result<Vec<(String, EmojiReaction)>> {
        let store = self.store.read().await;
        Ok(store
            .reactions
            .iter()
            .filter(|(uid, _, _)| uid == user_id)
            .map(|(_, fid, emoji)| (fid.clone(), *emoji))
            .collect())
    }

    async fn admin_remove_reaction(&self, feed_item_id: &str, emoji: EmojiReaction) -> Result<()> {
        let mut store = self.store.write().await;
        store
            .reactions
            .retain(|(_, fid, em)| !(fid == feed_item_id && *em == emoji));
        if let Some(item) = store.feed.get_mut(feed_item_id) {
            item.reactions.remove(&emoji);
        }
        Ok(())
    }

    async fn add_comment(&self, comment: &Comment) -> Result<String> {
        let mut store = self.store.write().await;
        if !store.feed.contains_key(&comment.feed_item_id) {
            return Err(AppError::NotFound("Feed item not found".into()));
        }
        let mut c = comment.clone();
        if c.id.is_empty() {
            c.id = format!("cmt_{}", Uuid::new_v4().simple());
        }
        let id = c.id.clone();
        let fid = c.feed_item_id.clone();
        store.comments.insert(id.clone(), c);
        if let Some(item) = store.feed.get_mut(&fid) {
            item.comment_count = item.comment_count.saturating_add(1);
        }
        Ok(id)
    }

    async fn get_comments(&self, feed_item_id: &str) -> Result<Vec<Comment>> {
        let store = self.store.read().await;
        let mut list: Vec<Comment> = store
            .comments
            .values()
            .filter(|c| c.feed_item_id == feed_item_id)
            .cloned()
            .collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(list)
    }

    async fn get_comment(&self, comment_id: &str) -> Result<Option<Comment>> {
        let store = self.store.read().await;
        Ok(store.comments.get(comment_id).cloned())
    }

    async fn update_comment(&self, comment_id: &str, content: &str) -> Result<Comment> {
        let mut store = self.store.write().await;
        let c = store
            .comments
            .get_mut(comment_id)
            .ok_or_else(|| AppError::NotFound("Comment not found".into()))?;
        c.content = content.trim().to_string();
        c.updated_at = Some(Utc::now());
        Ok(c.clone())
    }

    async fn delete_comment(&self, feed_item_id: &str, comment_id: &str) -> Result<()> {
        let mut store = self.store.write().await;
        if store.comments.remove(comment_id).is_none() {
            return Err(AppError::NotFound("Comment not found".into()));
        }
        if let Some(item) = store.feed.get_mut(feed_item_id) {
            item.comment_count = item.comment_count.saturating_sub(1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibesify_core::models::FeedSort;

    #[tokio::test]
    async fn seeded_db_supports_social_follow_and_search() {
        let db = InMemoryDatabase::seeded();

        // Trending sorted descending by likes
        let trending = db.get_trending(3).await.unwrap();
        assert_eq!(trending.len(), 3);
        assert!(trending[0].likes_count >= trending[1].likes_count);

        // Reaction toggle & admin clear
        let (active, count) = db
            .toggle_reaction("user_zudan", "feed_midnight_tokyo", EmojiReaction::Fire)
            .await
            .unwrap();
        assert!(active);
        assert!(count >= 1);
        db.admin_remove_reaction("feed_midnight_tokyo", EmojiReaction::Fire)
            .await
            .unwrap();
        let item = db.get_feed_item("feed_midnight_tokyo").await.unwrap().unwrap();
        assert!(!item.reactions.contains_key(&EmojiReaction::Fire));

        // Follow/Unfollow
        db.follow_user("user_nadia", "user_zudan").await.unwrap();
        let zudan = db.get_user("user_zudan").await.unwrap().unwrap();
        assert!(zudan.follower_ids.contains(&"user_nadia".to_string()));
        db.unfollow_user("user_nadia", "user_zudan").await.unwrap();
        let zudan_after = db.get_user("user_zudan").await.unwrap().unwrap();
        assert!(!zudan_after.follower_ids.contains(&"user_nadia".to_string()));

        // Username propagation to feed items
        let updated = db
            .update_user(
                "user_nadia",
                UserUpdate {
                    display_name: Some("nadia_reworked".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.display_name, "nadia_reworked");
        let nadia_feed = db.get_user_feed_items("user_nadia").await.unwrap();
        assert_eq!(nadia_feed[0].user.display_name, "nadia_reworked");

        // Feed search by platform + sort
        let yt = db
            .get_feed(&FeedQuery {
                platform: Some(vibesify_core::models::Platform::YouTube),
                sort: Some(FeedSort::Latest),
                ..Default::default()
            })
            .await
            .unwrap();
        assert!(!yt.is_empty());
        assert!(yt
            .iter()
            .all(|i| i.playlist.as_ref().unwrap().platform == vibesify_core::models::Platform::YouTube));
    }
}
