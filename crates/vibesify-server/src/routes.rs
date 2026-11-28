use axum::http::header;
use axum::routing::{delete, get, patch, post};
use axum::Router;
use tower_cookies::CookieManagerLayer;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

use crate::assets;
use crate::handlers::{api, pages};
use crate::state::AppState;

pub fn build_router(state: AppState) -> Router {
    let api_v1 = Router::new()
        .route("/health", get(api::health))
        // Auth
        .route("/auth/demo", post(api::demo_login))
        .route("/auth/google", post(api::google_login))
        .route("/auth/logout", post(api::logout))
        .route("/auth/me", get(api::me))
        // Users
        .route("/users/search", get(api::search_users))
        .route("/users/check-username/{username}", get(api::check_username))
        .route("/users/me", patch(api::update_me))
        .route("/users/me/setup", post(api::setup_me))
        .route("/users/username/{username}", get(api::get_user_by_username))
        .route("/users/{id}", get(api::get_user_by_id))
        .route(
            "/users/{id}/follow",
            post(api::follow_user).delete(api::unfollow_user),
        )
        .route("/users/{id}/followers", get(api::list_followers))
        .route("/users/{id}/following", get(api::list_following))
        // Feed & Social
        .route("/feed", get(api::get_feed).post(api::create_feed_item))
        .route("/feed/trending", get(api::get_trending))
        .route("/feed/{id}", delete(api::delete_feed_item))
        .route("/feed/{id}/like", post(api::toggle_like))
        .route("/feed/{id}/react", post(api::toggle_reaction))
        .route(
            "/feed/{id}/reactions/{emoji}",
            delete(api::admin_remove_reaction),
        )
        .route(
            "/feed/{id}/comments",
            get(api::get_comments).post(api::add_comment),
        )
        .route(
            "/feed/{id}/comments/{comment_id}",
            patch(api::update_comment).delete(api::delete_comment),
        )
        // Playlists
        .route("/playlist/fetch", post(api::fetch_playlist_from_url))
        .route("/playlist/my", get(api::my_playlists))
        // AI
        .route("/ai/vibebot", post(api::ai_vibebot))
        .route("/ai/vibeclash", post(api::ai_vibeclash));

    let htmx_routes = Router::new()
        .route("/explore", get(pages::htmx_explore_results))
        .route("/share/fetch", post(pages::htmx_share_fetch))
        .route("/share/publish", post(pages::htmx_share_publish))
        .route("/vibebot/send", post(pages::htmx_vibebot_send))
        .route("/vibe-clash/run", post(pages::htmx_vibe_clash_run))
        .route("/feed/{id}", delete(pages::htmx_delete_card))
        .route("/feed/{id}/like", post(pages::htmx_like))
        .route("/feed/{id}/react", post(pages::htmx_react))
        .route(
            "/feed/{id}/reactions/{emoji}",
            delete(pages::htmx_admin_remove_reaction),
        )
        .route("/feed/{id}/tracks", post(pages::htmx_load_tracks))
        .route(
            "/feed/{id}/comments",
            get(pages::htmx_comments_modal).post(pages::htmx_add_comment),
        )
        .route(
            "/feed/{id}/comments/{comment_id}",
            delete(pages::htmx_delete_comment),
        )
        .route("/users/{id}/follow", post(pages::htmx_toggle_follow))
        .route("/users/{id}/relations/{kind}", get(pages::htmx_user_relations))
        .route("/auth/demo-login", post(pages::htmx_demo_login))
        .route("/auth/setup", post(pages::htmx_complete_setup))
        .route("/auth/logout", post(pages::htmx_logout));

    Router::new()
        // Pages
        .route("/", get(pages::home))
        .route("/explore", get(pages::explore))
        .route("/share", get(pages::share))
        .route("/playlist", get(pages::my_playlists_page))
        .route("/vibebot", get(pages::vibebot_page))
        .route("/vibe-clash", get(pages::vibe_clash_page))
        .route("/profile", get(pages::profile_redirect))
        .route(
            "/profile/edit",
            get(pages::profile_edit_page).post(pages::profile_edit_submit),
        )
        .route("/profile/{username}", get(pages::profile_view))
        .route("/u/{username}", get(pages::profile_view))
        // HTMX & API
        .nest("/htmx", htmx_routes)
        .nest("/api/v1", api_v1)
        // Embedded static assets + customizable media background
        .route("/assets/{*path}", get(assets::serve_asset))
        .route("/media/active", get(assets::serve_active_bg_video))
        .route("/media/{*path}", get(assets::serve_disk_media))
        .with_state(state)
        .layer(CookieManagerLayer::new())
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            header::HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            header::HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            header::HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
}
