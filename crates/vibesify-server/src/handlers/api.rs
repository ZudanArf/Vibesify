use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tower_cookies::{Cookie, Cookies};
use uuid::Uuid;

use vibesify_core::models::{
    Comment, CreateCommentRequest, EmojiReaction, FeedItem, FeedItemType, FeedItemView, FeedQuery,
    FeedUser, FetchPlaylistRequest, Platform, Playlist, PlaylistOwner, SetupProfileRequest,
    ToggleReactionRequest, Track, UpdateCommentRequest, User, UserPublic, UserUpdate,
    VibeBotRequest, VibeClashRequest,
};
use vibesify_core::services::{SpotifyService, YouTubeService};
use vibesify_core::{AppError, Result};

use crate::error::ServerError;
use crate::extractors::{OptionalUser, RequiredUser, SESSION_COOKIE};
use crate::state::AppState;

type ApiResult<T> = std::result::Result<Json<T>, ServerError>;

// ─── Helper: Resolve FeedItemView ────────────────────────────────────────────

pub async fn enrich_feed_views(
    state: &AppState,
    items: Vec<FeedItem>,
    viewer: Option<&User>,
) -> Result<Vec<FeedItemView>> {
    let (liked_set, react_set) = match viewer {
        Some(u) => {
            let likes: HashSet<String> = state.db.get_user_likes(&u.id).await?.into_iter().collect();
            let reacts = state.db.get_user_reactions(&u.id).await?;
            let mut react_map: HashMap<String, Vec<EmojiReaction>> = HashMap::new();
            for (fid, emoji) in reacts {
                react_map.entry(fid).or_default().push(emoji);
            }
            (likes, react_map)
        }
        None => (HashSet::new(), HashMap::new()),
    };

    Ok(items
        .into_iter()
        .map(|item| {
            let is_liked = liked_set.contains(&item.id);
            let user_reactions = react_set.get(&item.id).cloned().unwrap_or_default();
            let can_delete = viewer.is_some_and(|v| v.is_admin || v.id == item.user_id);
            FeedItemView {
                item,
                is_liked,
                user_reactions,
                can_delete,
            }
        })
        .collect())
}

// ─── Health & Status ─────────────────────────────────────────────────────────

pub async fn health(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "vibesify-rust",
        "version": env!("CARGO_PKG_VERSION"),
        "environment": state.config.environment,
        "integrations": {
            "google_oauth": state.auth.google_oauth_enabled(),
            "spotify_api": state.spotify.is_configured(),
            "youtube_api": state.youtube.is_configured(),
            "gemini_ai": state.gemini.is_configured(),
        }
    }))
}

// ─── Auth Endpoints ──────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct DemoLoginRequest {
    pub username: Option<String>,
    pub user_id: Option<String>,
    pub photo_url: Option<String>,
}

pub fn generate_avatar_data_uri(name: &str) -> String {
    let initials: String = name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let label = if initials.is_empty() { "VB" } else { &initials };
    let palette = [
        ("#27272a", "#18181b"),
        ("#3f3f46", "#27272a"),
        ("#334155", "#1e293b"),
        ("#374151", "#1f2937"),
        ("#2e2e38", "#16161d"),
    ];
    let hash: usize = name.bytes().fold(0usize, |acc, b| acc.wrapping_add(b as usize));
    let (c1, c2) = palette[hash % palette.len()];

    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 120 120\">\
         <defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\">\
         <stop offset=\"0%\" stop-color=\"{c1}\"/><stop offset=\"100%\" stop-color=\"{c2}\"/>\
         </linearGradient></defs>\
         <rect width=\"120\" height=\"120\" rx=\"60\" fill=\"url(#g)\"/>\
         <text x=\"60\" y=\"71\" text-anchor=\"middle\" fill=\"#ffffff\" font-family=\"Inter,system-ui,sans-serif\" font-size=\"42\" font-weight=\"700\">{label}</text>\
         </svg>"
    );
    format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg))
}

fn set_auth_cookie(cookies: &Cookies, token: String) {
    let mut cookie = Cookie::new(SESSION_COOKIE, token);
    cookie.set_path("/");
    cookie.set_http_only(true);
    cookie.set_same_site(tower_cookies::cookie::SameSite::Lax);
    cookies.add(cookie);
}

pub async fn demo_login(
    State(state): State<AppState>,
    cookies: Cookies,
    Json(payload): Json<DemoLoginRequest>,
) -> ApiResult<Value> {
    let user = if let Some(ref uid) = payload.user_id {
        state
            .db
            .get_user(uid)
            .await?
            .ok_or_else(|| AppError::NotFound("User not found".into()))?
    } else {
        let raw_name = payload.username.as_deref().unwrap_or("listener").trim();
        let trimmed = if raw_name.is_empty() { "listener" } else { raw_name };
        if trimmed.len() < 3 {
            return Err(AppError::BadRequest("Username must be at least 3 characters".into()).into());
        }
        if let Some(existing) = state.db.get_user_by_username(trimmed).await? {
            existing
        } else {
            let now = Utc::now();
            let id = format!("user_{}", Uuid::new_v4().simple());
            let avatar = payload
                .photo_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| generate_avatar_data_uri(trimmed));
            let new_user = User {
                id: id.clone(),
                email: format!("{}@vibesify.local", trimmed.to_lowercase()),
                display_name: trimmed.to_string(),
                display_name_lower: trimmed.to_lowercase(),
                photo_url: avatar,
                bio: None,
                spotify_url: None,
                youtube_url: None,
                connected_platforms: vec![],
                follower_ids: vec![],
                following_ids: vec![],
                is_admin: state.auth.is_admin_id(&id),
                is_setup_complete: false,
                created_at: now,
                updated_at: now,
            };
            state.db.create_user(&new_user).await?;
            new_user
        }
    };

    let token = state.auth.sign_access_token(&user)?;
    set_auth_cookie(&cookies, token.clone());

    Ok(Json(json!({
        "token": token,
        "user": UserPublic::from(&user),
        "needs_setup": !user.is_setup_complete
    })))
}

#[derive(Deserialize)]
pub struct GoogleAuthRequest {
    pub id_token: String,
}

pub async fn google_login(
    State(state): State<AppState>,
    cookies: Cookies,
    Json(payload): Json<GoogleAuthRequest>,
) -> ApiResult<Value> {
    let (sub, email, name, photo) = state.auth.verify_google_id_token(&payload.id_token).await?;

    let (user, is_new) = if let Some(existing) = state.db.get_user_by_email(&email).await? {
        (existing, false)
    } else {
        let now = Utc::now();
        let id = format!("google_{sub}");
        let new_user = User {
            id: id.clone(),
            email,
            display_name: name.clone(),
            display_name_lower: name.to_lowercase(),
            photo_url: photo,
            bio: None,
            spotify_url: None,
            youtube_url: None,
            connected_platforms: vec![],
            follower_ids: vec![],
            following_ids: vec![],
            is_admin: state.auth.is_admin_id(&id),
            is_setup_complete: false,
            created_at: now,
            updated_at: now,
        };
        state.db.create_user(&new_user).await?;
        (new_user, true)
    };

    let token = state.auth.sign_access_token(&user)?;
    set_auth_cookie(&cookies, token.clone());

    Ok(Json(json!({
        "token": token,
        "user": UserPublic::from(&user),
        "is_new_user": is_new
    })))
}

pub async fn logout(cookies: Cookies) -> Json<Value> {
    let mut cookie = Cookie::new(SESSION_COOKIE, "");
    cookie.set_path("/");
    cookies.remove(cookie);
    Json(json!({ "ok": true }))
}

pub async fn me(RequiredUser(current): RequiredUser) -> Json<UserPublic> {
    Json(UserPublic::from(&current.user))
}

// ─── Users / Profile Endpoints ───────────────────────────────────────────────

#[derive(Deserialize)]
pub struct SearchUsersQuery {
    pub q: Option<String>,
    pub limit: Option<usize>,
}

pub async fn search_users(
    State(state): State<AppState>,
    Query(query): Query<SearchUsersQuery>,
) -> ApiResult<Vec<UserPublic>> {
    let users = state
        .db
        .search_users(query.q.as_deref().unwrap_or(""), query.limit.unwrap_or(20))
        .await?;
    Ok(Json(users.iter().map(UserPublic::from).collect()))
}

pub async fn check_username(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Path(username): Path<String>,
) -> ApiResult<Value> {
    let exclude = viewer.as_ref().map(|v| v.user.id.as_str());
    let exists = state.db.username_exists(&username, exclude).await?;
    Ok(Json(json!({
        "username": username,
        "available": !exists
    })))
}

pub async fn get_user_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<UserPublic> {
    let user = state
        .db
        .get_user(&id)
        .await?
        .ok_or_else(|| AppError::NotFound("User not found".into()))?;
    Ok(Json(UserPublic::from(&user)))
}

pub async fn get_user_by_username(
    State(state): State<AppState>,
    Path(username): Path<String>,
) -> ApiResult<UserPublic> {
    let user = state
        .db
        .get_user_by_username(&username)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("User @{username} not found")))?;
    Ok(Json(UserPublic::from(&user)))
}

pub async fn update_me(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Json(update): Json<UserUpdate>,
) -> ApiResult<UserPublic> {
    validate_social_urls(update.spotify_url.as_deref(), update.youtube_url.as_deref())?;
    let updated = state.db.update_user(&current.user.id, update).await?;
    Ok(Json(UserPublic::from(&updated)))
}

pub async fn setup_me(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Json(payload): Json<SetupProfileRequest>,
) -> ApiResult<UserPublic> {
    let username = payload.username.trim();
    if username.len() < 3 || username.len() > 24 || !username.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(AppError::BadRequest(
            "Username must be 3-24 characters (letters, numbers, underscores only)".into(),
        )
        .into());
    }
    validate_social_urls(payload.spotify_url.as_deref(), payload.youtube_url.as_deref())?;
    let updated = state
        .db
        .complete_user_setup(
            &current.user.id,
            username,
            UserUpdate {
                bio: payload.bio,
                photo_url: payload.photo_url.filter(|s| !s.trim().is_empty()),
                spotify_url: payload.spotify_url,
                youtube_url: payload.youtube_url,
                ..Default::default()
            },
        )
        .await?;
    Ok(Json(UserPublic::from(&updated)))
}

fn validate_social_urls(spotify: Option<&str>, youtube: Option<&str>) -> Result<()> {
    if let Some(sp) = spotify.map(str::trim).filter(|s| !s.is_empty()) {
        if !sp.contains("spotify") && !sp.contains("spoti.fi") {
            return Err(AppError::BadRequest("Invalid Spotify profile URL".into()));
        }
    }
    if let Some(yt) = youtube.map(str::trim).filter(|s| !s.is_empty()) {
        if !yt.contains("youtube") && !yt.contains("youtu.be") {
            return Err(AppError::BadRequest("Invalid YouTube channel URL".into()));
        }
    }
    Ok(())
}

pub async fn follow_user(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(target_id): Path<String>,
) -> ApiResult<Value> {
    state.db.follow_user(&current.user.id, &target_id).await?;
    Ok(Json(json!({ "following": true })))
}

pub async fn unfollow_user(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(target_id): Path<String>,
) -> ApiResult<Value> {
    state.db.unfollow_user(&current.user.id, &target_id).await?;
    Ok(Json(json!({ "following": false })))
}

pub async fn list_followers(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Vec<UserPublic>> {
    let users = state.db.get_followers(&id).await?;
    Ok(Json(users.iter().map(UserPublic::from).collect()))
}

pub async fn list_following(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Vec<UserPublic>> {
    let users = state.db.get_following(&id).await?;
    Ok(Json(users.iter().map(UserPublic::from).collect()))
}

// ─── Feed & Playlist Endpoints ───────────────────────────────────────────────

pub async fn get_feed(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Query(query): Query<FeedQuery>,
) -> ApiResult<Value> {
    let items = state.db.get_feed(&query).await?;
    let total = items.len();
    let views = enrich_feed_views(&state, items, viewer.as_ref().map(|v| &v.user)).await?;
    Ok(Json(json!({
        "items": views,
        "total": total
    })))
}

pub async fn get_trending(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
) -> ApiResult<Vec<FeedItemView>> {
    let items = state.db.get_trending(5).await?;
    let views = enrich_feed_views(&state, items, viewer.as_ref().map(|v| &v.user)).await?;
    Ok(Json(views))
}

#[derive(Deserialize)]
pub struct CreateFeedPlaylistRequest {
    pub name: String,
    pub description: Option<String>,
    pub thumbnail: Option<String>,
    pub platform: Platform,
    pub external_url: String,
    #[serde(default)]
    pub tracks: Vec<Track>,
    pub track_count: Option<u32>,
}

pub async fn create_feed_item(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Json(payload): Json<CreateFeedPlaylistRequest>,
) -> std::result::Result<(StatusCode, Json<FeedItem>), ServerError> {
    let now = Utc::now();
    let track_count = payload.track_count.unwrap_or(payload.tracks.len() as u32);
    let item = FeedItem {
        id: format!("feed_{}", Uuid::new_v4().simple()),
        item_type: FeedItemType::Playlist,
        user_id: current.user.id.clone(),
        user: FeedUser {
            uid: current.user.id.clone(),
            display_name: current.user.display_name.clone(),
            photo_url: current.user.photo_url.clone(),
        },
        playlist: Some(Playlist {
            id: format!("pl_{}", Uuid::new_v4().simple()),
            name: payload.name,
            description: payload
                .description
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Shared via Vibesify".into()),
            thumbnail: payload.thumbnail.unwrap_or_default(),
            platform: payload.platform,
            external_url: payload.external_url,
            owner: PlaylistOwner {
                id: current.user.id.clone(),
                display_name: current.user.display_name.clone(),
                avatar: Some(current.user.photo_url.clone()),
                platform: payload.platform,
            },
            tracks: payload.tracks,
            track_count,
            created_at: now,
            updated_at: now,
        }),
        likes_count: 0,
        reactions: HashMap::new(),
        comment_count: 0,
        created_at: now,
    };

    state.db.create_feed_item(&item).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

pub async fn delete_feed_item(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let item = state
        .db
        .get_feed_item(&id)
        .await?
        .ok_or_else(|| AppError::NotFound("Playlist not found".into()))?;
    if item.user_id != current.user.id && !current.user.is_admin {
        return Err(AppError::Forbidden("Not allowed to delete this playlist".into()).into());
    }
    state.db.delete_feed_item(&id).await?;
    Ok(Json(json!({ "deleted": true })))
}

pub async fn fetch_playlist_from_url(
    State(state): State<AppState>,
    Json(payload): Json<FetchPlaylistRequest>,
) -> ApiResult<Playlist> {
    let playlist = resolve_playlist_url(&state, &payload.url, payload.platform).await?;
    Ok(Json(playlist))
}

pub async fn resolve_playlist_url(
    state: &AppState,
    raw_url: &str,
    explicit_platform: Option<Platform>,
) -> Result<Playlist> {
    let url = raw_url.trim();
    let platform = explicit_platform.or_else(|| detect_platform(url)).ok_or_else(|| {
        AppError::BadRequest("Please provide a valid Spotify or YouTube playlist URL".into())
    })?;

    let cache_key = format!("{}:{}", platform.as_str(), url);
    if let Some(cached) = state.playlist_cache.get(&cache_key) {
        return Ok(cached);
    }

    let playlist = match platform {
        Platform::Spotify => state.spotify.fetch_playlist(url).await?,
        Platform::YouTube => state.youtube.fetch_playlist(url).await?,
    };
    state.playlist_cache.set(cache_key, playlist.clone());
    Ok(playlist)
}

pub fn detect_platform(url: &str) -> Option<Platform> {
    let lower = url.to_lowercase();
    if SpotifyService::extract_playlist_id(url).is_some() || lower.contains("spotify.com") {
        Some(Platform::Spotify)
    } else if YouTubeService::extract_playlist_id(url).is_some()
        || lower.contains("youtube.com")
        || lower.contains("youtu.be")
    {
        Some(Platform::YouTube)
    } else {
        None
    }
}

pub async fn my_playlists(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
) -> ApiResult<Value> {
    let my = state.db.get_user_feed_items(&current.user.id).await?;
    let liked = state.db.get_liked_feed_items(&current.user.id).await?;
    let my_views = enrich_feed_views(&state, my, Some(&current.user)).await?;
    let liked_views = enrich_feed_views(&state, liked, Some(&current.user)).await?;
    Ok(Json(json!({
        "my": my_views,
        "liked": liked_views
    })))
}

// ─── Social Interactions ─────────────────────────────────────────────────────

pub async fn toggle_like(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (liked, likes_count) = state.db.toggle_like(&current.user.id, &id).await?;
    Ok(Json(json!({ "liked": liked, "likes_count": likes_count })))
}

pub async fn toggle_reaction(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(id): Path<String>,
    Json(payload): Json<ToggleReactionRequest>,
) -> ApiResult<Value> {
    let emoji = EmojiReaction::from_str_emoji(&payload.emoji)
        .ok_or_else(|| AppError::BadRequest("Unsupported emoji reaction".into()))?;
    let (active, count) = state.db.toggle_reaction(&current.user.id, &id, emoji).await?;
    Ok(Json(json!({
        "emoji": emoji,
        "active": active,
        "count": count
    })))
}

pub async fn admin_remove_reaction(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path((id, emoji_raw)): Path<(String, String)>,
) -> ApiResult<Value> {
    if !current.user.is_admin {
        return Err(AppError::Forbidden("Admin privileges required".into()).into());
    }
    let emoji = EmojiReaction::from_str_emoji(&emoji_raw)
        .ok_or_else(|| AppError::BadRequest("Unsupported emoji reaction".into()))?;
    state.db.admin_remove_reaction(&id, emoji).await?;
    Ok(Json(json!({ "removed": true })))
}

pub async fn get_comments(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Vec<Comment>> {
    let comments = state.db.get_comments(&id).await?;
    Ok(Json(comments))
}

pub async fn add_comment(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(id): Path<String>,
    Json(payload): Json<CreateCommentRequest>,
) -> std::result::Result<(StatusCode, Json<Comment>), ServerError> {
    let trimmed = payload.content.trim();
    if trimmed.is_empty() || trimmed.len() > 1000 {
        return Err(AppError::BadRequest("Comment must be 1-1000 characters".into()).into());
    }
    let mut comment = Comment {
        id: String::new(),
        feed_item_id: id,
        user_id: current.user.id.clone(),
        user_name: current.user.display_name.clone(),
        user_avatar: current.user.photo_url.clone(),
        content: trimmed.to_string(),
        created_at: Utc::now(),
        updated_at: None,
    };
    let cid = state.db.add_comment(&comment).await?;
    comment.id = cid;
    Ok((StatusCode::CREATED, Json(comment)))
}

pub async fn update_comment(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path((_feed_id, comment_id)): Path<(String, String)>,
    Json(payload): Json<UpdateCommentRequest>,
) -> ApiResult<Comment> {
    let existing = state
        .db
        .get_comment(&comment_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Comment not found".into()))?;
    if existing.user_id != current.user.id {
        return Err(AppError::Forbidden("You can only edit your own comments".into()).into());
    }
    let updated = state.db.update_comment(&comment_id, &payload.content).await?;
    Ok(Json(updated))
}

pub async fn delete_comment(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path((feed_id, comment_id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let existing = state
        .db
        .get_comment(&comment_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Comment not found".into()))?;
    if existing.user_id != current.user.id && !current.user.is_admin {
        return Err(AppError::Forbidden("Not allowed to delete this comment".into()).into());
    }
    state.db.delete_comment(&feed_id, &comment_id).await?;
    Ok(Json(json!({ "deleted": true })))
}

// ─── AI Endpoints ────────────────────────────────────────────────────────────

pub async fn ai_vibebot(
    State(state): State<AppState>,
    Json(payload): Json<VibeBotRequest>,
) -> ApiResult<vibesify_core::models::VibeBotResponse> {
    if payload.message.trim().is_empty() {
        return Err(AppError::BadRequest("Message is required".into()).into());
    }
    let resp = state
        .gemini
        .chat_vibebot(&payload.message, &payload.history, payload.ai_lang)
        .await?;
    Ok(Json(resp))
}

pub async fn ai_vibeclash(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Json(payload): Json<VibeClashRequest>,
) -> ApiResult<vibesify_core::models::VibeClashResult> {
    let (tracks_a, name_a, tracks_b, name_b) = if let Some(ref target_name) = payload.target_username {
        let user_a = viewer
            .as_ref()
            .map(|v| v.user.clone())
            .ok_or_else(|| AppError::Unauthorized("Sign in required to run Vibe Clash".into()))?;
        let user_b = state
            .db
            .get_user_by_username(target_name)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("User @{target_name} not found")))?;
        let feed_a = state.db.get_user_feed_items(&user_a.id).await?;
        let feed_b = state.db.get_user_feed_items(&user_b.id).await?;
        (
            collect_unique_tracks(&feed_a),
            user_a.display_name,
            collect_unique_tracks(&feed_b),
            user_b.display_name,
        )
    } else {
        (
            payload.user_a_tracks,
            payload.user_a_name.unwrap_or_else(|| "User A".into()),
            payload.user_b_tracks,
            payload.user_b_name.unwrap_or_else(|| "User B".into()),
        )
    };

    let result = state
        .gemini
        .compare_vibes(&tracks_a, &tracks_b, &name_a, &name_b, payload.ai_lang)
        .await?;
    Ok(Json(result))
}

pub fn collect_unique_tracks(items: &[FeedItem]) -> Vec<Track> {
    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    for item in items {
        if let Some(ref pl) = item.playlist {
            for t in &pl.tracks {
                let key = format!("{}::{}", t.title.to_lowercase(), t.artist.to_lowercase());
                if seen.insert(key) {
                    tracks.push(t.clone());
                }
            }
        }
    }
    tracks
}
