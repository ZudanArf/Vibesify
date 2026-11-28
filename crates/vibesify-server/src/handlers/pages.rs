use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use serde::Deserialize;
use tower_cookies::{Cookie, Cookies};

use vibesify_core::models::{
    AiLanguage, Comment, EmojiReaction, FeedItem, FeedItemType, FeedQuery, FeedSort, FeedUser,
    Platform, Playlist, PlaylistOwner, SearchScope, User, UserPublic, UserUpdate,
    VibeBotHistoryItem,
};
use vibesify_core::AppError;

use crate::error::{HtmlTemplate, ServerError};
use crate::extractors::{OptionalUser, RequiredUser, SESSION_COOKIE};
use crate::handlers::api::{
    collect_unique_tracks, detect_platform, enrich_feed_views, resolve_playlist_url,
};
use crate::state::AppState;
use crate::templates::*;

fn hx_redirect_or(headers: &HeaderMap, to: &str) -> Response {
    if headers.contains_key("hx-request") {
        ([("HX-Redirect", to.to_string())], "").into_response()
    } else {
        Redirect::to(to).into_response()
    }
}

fn hx_toast_header(msg: &str) -> (&'static str, String) {
    (
        "HX-Trigger",
        serde_json::json!({ "vibesify:toast": { "message": msg } }).to_string(),
    )
}

// ─── Full Pages ──────────────────────────────────────────────────────────────

pub async fn home(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
) -> Result<HtmlTemplate<HomeTemplate>, ServerError> {
    let user = viewer.map(|v| v.user);
    let trending_items = state.db.get_trending(5).await?;
    let trending = enrich_feed_views(&state, trending_items, user.as_ref()).await?;

    Ok(HtmlTemplate(HomeTemplate {
        nav: NavContext::from_user("/", user),
        trending,
    }))
}

#[derive(Deserialize, Default)]
pub struct ExploreQuery {
    pub q: Option<String>,
    pub scope: Option<String>,
    pub platform: Option<String>,
    pub sort: Option<String>,
}

fn build_feed_query(params: &ExploreQuery) -> (FeedQuery, String, String, String) {
    let scope_str = params.scope.as_deref().unwrap_or("all").to_string();
    let platform_str = params.platform.as_deref().unwrap_or("all").to_string();
    let sort_str = params.sort.as_deref().unwrap_or("latest").to_string();

    let scope = match scope_str.as_str() {
        "playlist" => SearchScope::Playlist,
        "track" => SearchScope::Track,
        "user" => SearchScope::User,
        _ => SearchScope::All,
    };
    let platform = match platform_str.as_str() {
        "spotify" => Some(Platform::Spotify),
        "youtube" => Some(Platform::YouTube),
        _ => None,
    };
    let sort = match sort_str.as_str() {
        "trending" => FeedSort::Trending,
        "vibes" => FeedSort::Vibes,
        _ => FeedSort::Latest,
    };

    let fq = FeedQuery {
        limit: Some(60),
        offset: Some(0),
        platform,
        sort: Some(sort),
        q: params.q.clone(),
        scope: Some(scope),
    };
    (fq, scope_str, platform_str, sort_str)
}

pub async fn explore(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Query(params): Query<ExploreQuery>,
) -> Result<HtmlTemplate<ExploreTemplate>, ServerError> {
    let user = viewer.map(|v| v.user);
    let q = params.q.clone().unwrap_or_default();
    let (fq, scope, platform, sort) = build_feed_query(&params);

    let items = state.db.get_feed(&fq).await?;
    let feed = enrich_feed_views(&state, items, user.as_ref()).await?;

    let matching_users = if !q.trim().is_empty() {
        state
            .db
            .search_users(q.trim(), 9)
            .await?
            .iter()
            .map(UserPublic::from)
            .collect()
    } else {
        vec![]
    };

    Ok(HtmlTemplate(ExploreTemplate {
        nav: NavContext::from_user("/explore", user),
        feed,
        matching_users,
        q,
        scope,
        platform,
        sort,
    }))
}

pub async fn htmx_explore_results(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Query(params): Query<ExploreQuery>,
) -> Result<HtmlTemplate<ExploreResultsPartial>, ServerError> {
    let user = viewer.map(|v| v.user);
    let q = params.q.clone().unwrap_or_default();
    let (fq, _, _, _) = build_feed_query(&params);

    let items = state.db.get_feed(&fq).await?;
    let feed = enrich_feed_views(&state, items, user.as_ref()).await?;

    let matching_users = if !q.trim().is_empty() {
        state
            .db
            .search_users(q.trim(), 9)
            .await?
            .iter()
            .map(UserPublic::from)
            .collect()
    } else {
        vec![]
    };

    Ok(HtmlTemplate(ExploreResultsPartial {
        feed,
        matching_users,
        q,
    }))
}

pub async fn share(OptionalUser(viewer): OptionalUser) -> HtmlTemplate<ShareTemplate> {
    let user = viewer.map(|v| v.user);
    HtmlTemplate(ShareTemplate {
        nav: NavContext::from_user("/share", user),
    })
}

#[derive(Deserialize)]
pub struct ShareFetchForm {
    pub url: String,
}

pub async fn htmx_share_fetch(
    State(state): State<AppState>,
    Form(form): Form<ShareFetchForm>,
) -> HtmlTemplate<SharePreviewPartial> {
    let raw_url = form.url.trim().to_string();
    let platform = detect_platform(&raw_url);
    match resolve_playlist_url(&state, &raw_url, platform).await {
        Ok(pl) => HtmlTemplate(SharePreviewPartial {
            playlist: Some(pl),
            error: None,
        }),
        Err(err) => HtmlTemplate(SharePreviewPartial {
            playlist: None,
            error: Some(err.to_string()),
        }),
    }
}

#[derive(Deserialize)]
pub struct SharePublishForm {
    pub playlist_json: String,
}

pub async fn htmx_share_publish(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Form(form): Form<SharePublishForm>,
) -> Result<Response, ServerError> {
    let mut playlist: Playlist = serde_json::from_str(&form.playlist_json)
        .map_err(|_| AppError::BadRequest("Invalid playlist preview payload".into()))?;

    playlist.owner = PlaylistOwner {
        id: current.user.id.clone(),
        display_name: current.user.display_name.clone(),
        avatar: Some(current.user.photo_url.clone()),
        platform: playlist.platform,
    };

    let now = chrono::Utc::now();
    let item = FeedItem {
        id: format!("feed_{}", uuid::Uuid::new_v4().simple()),
        item_type: FeedItemType::Playlist,
        user_id: current.user.id.clone(),
        user: FeedUser {
            uid: current.user.id.clone(),
            display_name: current.user.display_name.clone(),
            photo_url: current.user.photo_url.clone(),
        },
        playlist: Some(playlist.clone()),
        likes_count: 0,
        reactions: std::collections::HashMap::new(),
        comment_count: 0,
        created_at: now,
    };
    state.db.create_feed_item(&item).await?;

    Ok((
        [hx_toast_header("Playlist published to Vibesify!")],
        HtmlTemplate(ShareDonePartial {
            playlist_name: playlist.name,
        }),
    )
        .into_response())
}

#[derive(Deserialize, Default)]
pub struct PlaylistsQuery {
    pub tab: Option<String>,
}

pub async fn my_playlists_page(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Query(query): Query<PlaylistsQuery>,
) -> Result<HtmlTemplate<PlaylistsTemplate>, ServerError> {
    let user = viewer.map(|v| v.user);
    let tab = query.tab.unwrap_or_else(|| "my".into());

    let (my_playlists, liked_playlists) = if let Some(ref u) = user {
        let my = state.db.get_user_feed_items(&u.id).await?;
        let liked = state.db.get_liked_feed_items(&u.id).await?;
        (
            enrich_feed_views(&state, my, Some(u)).await?,
            enrich_feed_views(&state, liked, Some(u)).await?,
        )
    } else {
        (vec![], vec![])
    };

    Ok(HtmlTemplate(PlaylistsTemplate {
        nav: NavContext::from_user("/playlist", user),
        tab,
        my_playlists,
        liked_playlists,
    }))
}

pub async fn profile_redirect(OptionalUser(viewer): OptionalUser) -> Response {
    if let Some(current) = viewer {
        Redirect::to(&format!("/profile/{}", current.user.display_name)).into_response()
    } else {
        Redirect::to("/explore").into_response()
    }
}

pub async fn profile_view(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Path(username): Path<String>,
) -> Result<HtmlTemplate<ProfileTemplate>, ServerError> {
    let user = viewer.map(|v| v.user);
    let target = state.db.get_user_by_username(&username).await?;

    let (profile, is_own_profile, is_following, playlists) = if let Some(ref target_user) = target {
        let is_own = user.as_ref().is_some_and(|v| v.id == target_user.id);
        let is_fol = user
            .as_ref()
            .is_some_and(|v| target_user.follower_ids.contains(&v.id));
        let feed_items = state.db.get_user_feed_items(&target_user.id).await?;
        let views = enrich_feed_views(&state, feed_items, user.as_ref()).await?;
        (Some(UserPublic::from(target_user)), is_own, is_fol, views)
    } else {
        (None, false, false, vec![])
    };

    Ok(HtmlTemplate(ProfileTemplate {
        nav: NavContext::from_user("/profile", user),
        profile,
        is_own_profile,
        is_following,
        playlists,
    }))
}

pub async fn profile_edit_page(OptionalUser(viewer): OptionalUser) -> HtmlTemplate<ProfileEditTemplate> {
    let user = viewer.map(|v| v.user);
    HtmlTemplate(ProfileEditTemplate {
        nav: NavContext::from_user("/profile/edit", user),
        saved: false,
        error: None,
    })
}

#[derive(Deserialize)]
pub struct ProfileEditForm {
    pub display_name: String,
    pub bio: String,
    pub photo_url: Option<String>,
    pub spotify_url: String,
    pub youtube_url: String,
}

pub async fn profile_edit_submit(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Form(form): Form<ProfileEditForm>,
) -> HtmlTemplate<ProfileEditTemplate> {
    let sp = form.spotify_url.trim();
    let yt = form.youtube_url.trim();
    if !sp.is_empty() && !sp.contains("spotify") && !sp.contains("spoti.fi") {
        return HtmlTemplate(ProfileEditTemplate {
            nav: NavContext::from_user("/profile/edit", Some(current.user)),
            saved: false,
            error: Some("Invalid Spotify profile URL".into()),
        });
    }
    if !yt.is_empty() && !yt.contains("youtube") && !yt.contains("youtu.be") {
        return HtmlTemplate(ProfileEditTemplate {
            nav: NavContext::from_user("/profile/edit", Some(current.user)),
            saved: false,
            error: Some("Invalid YouTube channel URL".into()),
        });
    }

    let photo_update = form
        .photo_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    match state
        .db
        .update_user(
            &current.user.id,
            UserUpdate {
                display_name: Some(form.display_name),
                bio: Some(form.bio),
                photo_url: photo_update,
                spotify_url: Some(form.spotify_url),
                youtube_url: Some(form.youtube_url),
            },
        )
        .await
    {
        Ok(updated) => HtmlTemplate(ProfileEditTemplate {
            nav: NavContext::from_user("/profile/edit", Some(updated)),
            saved: true,
            error: None,
        }),
        Err(err) => HtmlTemplate(ProfileEditTemplate {
            nav: NavContext::from_user("/profile/edit", Some(current.user)),
            saved: false,
            error: Some(err.to_string()),
        }),
    }
}

pub async fn vibebot_page(OptionalUser(viewer): OptionalUser) -> HtmlTemplate<VibeBotTemplate> {
    let user = viewer.map(|v| v.user);
    HtmlTemplate(VibeBotTemplate {
        nav: NavContext::from_user("/vibebot", user),
    })
}

#[derive(Deserialize)]
pub struct VibeBotForm {
    pub message: String,
    pub lang: Option<String>,
    pub history_json: Option<String>,
}

pub async fn htmx_vibebot_send(
    State(state): State<AppState>,
    Form(form): Form<VibeBotForm>,
) -> Result<HtmlTemplate<VibeBotReplyPartial>, ServerError> {
    let lang = match form.lang.as_deref() {
        Some("ID") | Some("id") => AiLanguage::Id,
        _ => AiLanguage::En,
    };
    let history: Vec<VibeBotHistoryItem> = form
        .history_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    let response = state
        .gemini
        .chat_vibebot(form.message.trim(), &history, lang)
        .await?;

    Ok(HtmlTemplate(VibeBotReplyPartial { response }))
}

#[derive(Deserialize, Default)]
pub struct VibeClashQuery {
    pub target: Option<String>,
}

pub async fn vibe_clash_page(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Query(query): Query<VibeClashQuery>,
) -> Result<HtmlTemplate<VibeClashTemplate>, ServerError> {
    let user = viewer.map(|v| v.user);
    let users = state.db.list_users(8).await?;
    let current_id = user.as_ref().map(|u| u.id.as_str()).unwrap_or("");
    let suggested_users: Vec<UserPublic> = users
        .iter()
        .filter(|u| u.id != current_id)
        .map(UserPublic::from)
        .collect();

    Ok(HtmlTemplate(VibeClashTemplate {
        nav: NavContext::from_user("/vibe-clash", user),
        initial_target: query.target.unwrap_or_default(),
        suggested_users,
    }))
}

#[derive(Deserialize)]
pub struct VibeClashForm {
    pub target_username: String,
    pub lang: Option<String>,
}

pub async fn htmx_vibe_clash_run(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Form(form): Form<VibeClashForm>,
) -> HtmlTemplate<VibeClashResultPartial> {
    let lang = match form.lang.as_deref() {
        Some("ID") | Some("id") => AiLanguage::Id,
        _ => AiLanguage::En,
    };

    let target_name = form.target_username.trim().trim_start_matches('@').to_string();
    let user_a = match viewer {
        Some(v) => v.user,
        None => {
            return HtmlTemplate(VibeClashResultPartial {
                result: None,
                error: Some("Please sign in first (you can use 1-click Demo Sign In in the navbar).".into()),
                user_a_name: "You".into(),
                user_b_name: target_name,
            });
        }
    };

    if target_name.eq_ignore_ascii_case(&user_a.display_name) {
        return HtmlTemplate(VibeClashResultPartial {
            result: None,
            error: Some("You can't clash with yourself — pick another listener!".into()),
            user_a_name: user_a.display_name,
            user_b_name: target_name,
        });
    }

    let user_b = match state.db.get_user_by_username(&target_name).await {
        Ok(Some(u)) => u,
        _ => {
            return HtmlTemplate(VibeClashResultPartial {
                result: None,
                error: Some(format!("User @{target_name} was not found.")),
                user_a_name: user_a.display_name,
                user_b_name: target_name,
            });
        }
    };

    let feed_a = state.db.get_user_feed_items(&user_a.id).await.unwrap_or_default();
    let feed_b = state.db.get_user_feed_items(&user_b.id).await.unwrap_or_default();
    let tracks_a = collect_unique_tracks(&feed_a);
    let tracks_b = collect_unique_tracks(&feed_b);

    match state
        .gemini
        .compare_vibes(
            &tracks_a,
            &tracks_b,
            &user_a.display_name,
            &user_b.display_name,
            lang,
        )
        .await
    {
        Ok(result) => HtmlTemplate(VibeClashResultPartial {
            result: Some(result),
            error: None,
            user_a_name: user_a.display_name,
            user_b_name: user_b.display_name,
        }),
        Err(err) => HtmlTemplate(VibeClashResultPartial {
            result: None,
            error: Some(err.to_string()),
            user_a_name: user_a.display_name,
            user_b_name: user_b.display_name,
        }),
    }
}

// ─── HTMX Card, Social, Comments & Auth Fragments ────────────────────────────

async fn render_card_by_id(
    state: &AppState,
    id: &str,
    viewer: Option<&User>,
) -> Result<HtmlTemplate<PlaylistCardPartial>, ServerError> {
    let item = state
        .db
        .get_feed_item(id)
        .await?
        .ok_or_else(|| AppError::NotFound("Playlist not found".into()))?;
    let mut views = enrich_feed_views(state, vec![item], viewer).await?;
    let card = views.pop().unwrap();
    Ok(HtmlTemplate(PlaylistCardPartial { card }))
}

pub async fn htmx_like(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(id): Path<String>,
) -> Result<HtmlTemplate<PlaylistCardPartial>, ServerError> {
    state.db.toggle_like(&current.user.id, &id).await?;
    render_card_by_id(&state, &id, Some(&current.user)).await
}

#[derive(Deserialize)]
pub struct ReactForm {
    pub emoji: String,
}

pub async fn htmx_react(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(id): Path<String>,
    Form(form): Form<ReactForm>,
) -> Result<HtmlTemplate<PlaylistCardPartial>, ServerError> {
    let emoji = EmojiReaction::from_str_emoji(&form.emoji)
        .ok_or_else(|| AppError::BadRequest("Invalid emoji".into()))?;
    state.db.toggle_reaction(&current.user.id, &id, emoji).await?;
    render_card_by_id(&state, &id, Some(&current.user)).await
}

pub async fn htmx_admin_remove_reaction(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path((id, emoji_raw)): Path<(String, String)>,
) -> Result<HtmlTemplate<PlaylistCardPartial>, ServerError> {
    if !current.user.is_admin {
        return Err(AppError::Forbidden("Admin only".into()).into());
    }
    let emoji = EmojiReaction::from_str_emoji(&emoji_raw)
        .ok_or_else(|| AppError::BadRequest("Invalid emoji".into()))?;
    state.db.admin_remove_reaction(&id, emoji).await?;
    render_card_by_id(&state, &id, Some(&current.user)).await
}

pub async fn htmx_delete_card(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(id): Path<String>,
) -> Result<Response, ServerError> {
    let item = state
        .db
        .get_feed_item(&id)
        .await?
        .ok_or_else(|| AppError::NotFound("Playlist not found".into()))?;
    if item.user_id != current.user.id && !current.user.is_admin {
        return Err(AppError::Forbidden("Not authorized".into()).into());
    }
    state.db.delete_feed_item(&id).await?;
    Ok(([hx_toast_header("Playlist removed")], "").into_response())
}

pub async fn htmx_load_tracks(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<HtmlTemplate<TrackListPartial>, ServerError> {
    let item = state
        .db
        .get_feed_item(&id)
        .await?
        .ok_or_else(|| AppError::NotFound("Playlist not found".into()))?;
    let pl = item
        .playlist
        .ok_or_else(|| AppError::NotFound("No playlist data".into()))?;

    let tracks = if !pl.tracks.is_empty() {
        pl.tracks
    } else if !pl.external_url.is_empty() {
        match resolve_playlist_url(&state, &pl.external_url, Some(pl.platform)).await {
            Ok(fetched) if !fetched.tracks.is_empty() => {
                let _ = state
                    .db
                    .update_playlist_tracks(&id, fetched.tracks.clone(), fetched.track_count)
                    .await;
                fetched.tracks
            }
            _ => vec![],
        }
    } else {
        vec![]
    };

    Ok(HtmlTemplate(TrackListPartial {
        platform: pl.platform,
        tracks,
    }))
}

pub async fn htmx_comments_modal(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Path(id): Path<String>,
) -> Result<HtmlTemplate<CommentsModalPartial>, ServerError> {
    let item = state
        .db
        .get_feed_item(&id)
        .await?
        .ok_or_else(|| AppError::NotFound("Playlist not found".into()))?;
    let comments = state.db.get_comments(&id).await?;
    Ok(HtmlTemplate(CommentsModalPartial {
        nav: NavContext::from_user("/", viewer.map(|v| v.user)),
        feed_item_id: id,
        comments,
        comment_count: item.comment_count,
    }))
}

#[derive(Deserialize)]
pub struct CommentForm {
    pub content: String,
}

pub async fn htmx_add_comment(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(id): Path<String>,
    Form(form): Form<CommentForm>,
) -> Result<HtmlTemplate<CommentsModalPartial>, ServerError> {
    let trimmed = form.content.trim();
    if trimmed.is_empty() {
        return Err(AppError::BadRequest("Comment cannot be empty".into()).into());
    }
    let comment = Comment {
        id: String::new(),
        feed_item_id: id.clone(),
        user_id: current.user.id.clone(),
        user_name: current.user.display_name.clone(),
        user_avatar: current.user.photo_url.clone(),
        content: trimmed.to_string(),
        created_at: chrono::Utc::now(),
        updated_at: None,
    };
    state.db.add_comment(&comment).await?;
    let item = state.db.get_feed_item(&id).await?;
    let comments = state.db.get_comments(&id).await?;
    Ok(HtmlTemplate(CommentsModalPartial {
        nav: NavContext::from_user("/", Some(current.user)),
        feed_item_id: id,
        comments,
        comment_count: item.map(|i| i.comment_count).unwrap_or(0),
    }))
}

pub async fn htmx_delete_comment(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path((feed_id, comment_id)): Path<(String, String)>,
) -> Result<HtmlTemplate<CommentsModalPartial>, ServerError> {
    let existing = state
        .db
        .get_comment(&comment_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Comment not found".into()))?;
    if existing.user_id != current.user.id && !current.user.is_admin {
        return Err(AppError::Forbidden("Not authorized".into()).into());
    }
    state.db.delete_comment(&feed_id, &comment_id).await?;
    let item = state.db.get_feed_item(&feed_id).await?;
    let comments = state.db.get_comments(&feed_id).await?;
    Ok(HtmlTemplate(CommentsModalPartial {
        nav: NavContext::from_user("/", Some(current.user)),
        feed_item_id: feed_id,
        comments,
        comment_count: item.map(|i| i.comment_count).unwrap_or(0),
    }))
}

pub async fn htmx_toggle_follow(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    Path(target_id): Path<String>,
) -> Result<Response, ServerError> {
    let target = state
        .db
        .get_user(&target_id)
        .await?
        .ok_or_else(|| AppError::NotFound("User not found".into()))?;
    let currently_following = target.follower_ids.contains(&current.user.id);
    if currently_following {
        state.db.unfollow_user(&current.user.id, &target_id).await?;
    } else {
        state.db.follow_user(&current.user.id, &target_id).await?;
    }
    let updated_target = state.db.get_user(&target_id).await?.unwrap();
    let now_following = !currently_following;
    let btn_class = if now_following {
        "btn btn-secondary btn-sm is-following"
    } else {
        "btn btn-primary btn-sm"
    };
    let label = if now_following { "Following" } else { "Follow" };
    let follower_count = updated_target.follower_ids.len();

    let html = format!(
        r#"<button class="{btn_class}" hx-post="/htmx/users/{target_id}/follow" hx-swap="outerHTML">{label}</button>
           <span id="profile-follower-count" hx-swap-oob="innerHTML">{follower_count}</span>"#
    );
    Ok(axum::response::Html(html).into_response())
}

pub async fn htmx_user_relations(
    State(state): State<AppState>,
    Path((id, kind)): Path<(String, String)>,
) -> Result<HtmlTemplate<UserListModalPartial>, ServerError> {
    let (title, users) = if kind == "following" {
        ("Following".to_string(), state.db.get_following(&id).await?)
    } else {
        ("Followers".to_string(), state.db.get_followers(&id).await?)
    };
    Ok(HtmlTemplate(UserListModalPartial {
        title,
        users: users.iter().map(UserPublic::from).collect(),
    }))
}

#[derive(Deserialize)]
pub struct DemoLoginForm {
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub photo_url: Option<String>,
    pub redirect_to: Option<String>,
}

pub async fn htmx_demo_login(
    State(state): State<AppState>,
    cookies: Cookies,
    headers: HeaderMap,
    Form(form): Form<DemoLoginForm>,
) -> Result<Response, ServerError> {
    let payload = crate::handlers::api::DemoLoginRequest {
        username: form.username,
        user_id: form.user_id,
        photo_url: form.photo_url,
    };
    let res = crate::handlers::api::demo_login(State(state), cookies, axum::Json(payload)).await?;
    let needs_setup = res.0.get("needs_setup").and_then(|v| v.as_bool()).unwrap_or(false);
    let display_name = res
        .0
        .get("user")
        .and_then(|u| u.get("display_name"))
        .and_then(|s| s.as_str())
        .unwrap_or("Listener")
        .to_string();

    if headers.contains_key("hx-request") && needs_setup {
        return Ok(HtmlTemplate(SetupModalStepPartial {
            username: display_name,
        })
        .into_response());
    }

    let target = form
        .redirect_to
        .filter(|s| s.starts_with('/'))
        .unwrap_or_else(|| "/".into());

    if headers.contains_key("hx-request") {
        let trigger = serde_json::json!({
            "vibesify:authComplete": { "redirectTo": target }
        })
        .to_string();
        return Ok(([("HX-Trigger", trigger)], "").into_response());
    }

    Ok(hx_redirect_or(&headers, &target))
}

#[derive(Deserialize)]
pub struct SetupForm {
    pub username: String,
    pub bio: Option<String>,
    pub photo_url: Option<String>,
    pub spotify_url: Option<String>,
    pub youtube_url: Option<String>,
}

pub async fn htmx_complete_setup(
    State(state): State<AppState>,
    RequiredUser(current): RequiredUser,
    headers: HeaderMap,
    Form(form): Form<SetupForm>,
) -> Result<Response, ServerError> {
    let username = form.username.trim();
    if username.len() < 3 || !username.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(AppError::BadRequest(
            "Username must be at least 3 chars (letters, numbers, underscores)".into(),
        )
        .into());
    }
    let photo_update = form
        .photo_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    state
        .db
        .complete_user_setup(
            &current.user.id,
            username,
            UserUpdate {
                bio: form.bio,
                photo_url: photo_update,
                spotify_url: form.spotify_url,
                youtube_url: form.youtube_url,
                ..Default::default()
            },
        )
        .await?;

    let target = format!("/profile/{username}");
    if headers.contains_key("hx-request") {
        let trigger = serde_json::json!({
            "vibesify:authComplete": { "redirectTo": target }
        })
        .to_string();
        return Ok(([("HX-Trigger", trigger)], "").into_response());
    }

    Ok(hx_redirect_or(&headers, &target))
}

pub async fn htmx_logout(cookies: Cookies, headers: HeaderMap) -> Response {
    let mut cookie = Cookie::new(SESSION_COOKIE, "");
    cookie.set_path("/");
    cookies.remove(cookie);
    hx_redirect_or(&headers, "/")
}
