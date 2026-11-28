use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

use vibesify_core::traits::Database;
use vibesify_db::InMemoryDatabase;
use vibesify_server::config::AppConfig;
use vibesify_server::routes::build_router;
use vibesify_server::state::AppState;

fn make_app(db: Arc<dyn Database>) -> axum::Router {
    let config = AppConfig {
        host: "127.0.0.1".into(),
        port: 0,
        environment: "test".into(),
        jwt_secret: "test-secret-with-plenty-of-length-123456".into(),
        google_client_id: None,
        spotify_client_secret: None,
        spotify_client_id: None,
        youtube_api_key: None,
        gemini_api_key: None,
        admin_user_ids: vec!["user_zudan".into()],
        background_video_url: None,
    };
    let state = AppState::new(config, db);
    build_router(state)
}

#[tokio::test]
async fn empty_db_starts_at_zero_and_renders_clean_ui() {
    let db = Arc::new(InMemoryDatabase::empty());
    assert!(db.list_users(10).await.unwrap().is_empty());

    let app = make_app(db.clone());

    // Verify 0 feed items initially
    let feed_resp = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/feed").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(feed_resp.status(), StatusCode::OK);
    let feed_json: Value = serde_json::from_slice(
        &to_bytes(feed_resp.into_body(), 1024 * 64).await.unwrap(),
    )
    .unwrap();
    assert_eq!(feed_json["total"], json!(0));

    // Create user from empty DB and verify base64 SVG profile photo
    let login_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/demo")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"username":"fresh_user"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_resp.status(), StatusCode::OK);
    let login_json: Value = serde_json::from_slice(
        &to_bytes(login_resp.into_body(), 1024 * 64).await.unwrap(),
    )
    .unwrap();
    let token = login_json["token"].as_str().unwrap().to_string();
    let photo = login_json["user"]["photo_url"].as_str().unwrap();
    assert!(photo.starts_with("data:image/svg+xml;base64,"));

    // Create a playlist with cover + track artwork
    let create_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/feed")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "name": "Clean Slate Mix",
                        "description": "Album art test",
                        "thumbnail": "https://i.scdn.co/image/cover_test",
                        "platform": "spotify",
                        "external_url": "https://open.spotify.com/playlist/test123",
                        "tracks": [{
                            "id": "tr1",
                            "title": "Test Track",
                            "artist": "Test Artist",
                            "thumbnail": "https://i.scdn.co/image/track_test",
                            "platform": "spotify",
                            "external_url": "https://open.spotify.com/track/tr1",
                            "uri": "spotify:track:tr1"
                        }]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_resp.status(), StatusCode::CREATED);

    // Verify rendered Home page contains cover art, track album art, profile photo, clean scrim, and iOS pager viewport
    let home_resp = app
        .clone()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(home_resp.status(), StatusCode::OK);
    let home_html = String::from_utf8(
        to_bytes(home_resp.into_body(), 1024 * 256).await.unwrap().to_vec(),
    )
    .unwrap();
    assert!(home_html.contains("https://i.scdn.co/image/cover_test"));
    assert!(home_html.contains("https://i.scdn.co/image/track_test"));
    assert!(!home_html.contains("vibe-squares-canvas"));
    assert!(!home_html.contains("square-matrix-bg"));
    assert!(!home_html.contains("brand-mark"));
    assert!(!home_html.contains("rank-pill"));
    assert!(!home_html.contains("e.g. zudan"));
    assert!(home_html.contains("auth-modal-viewport"));
    assert!(home_html.contains("ambient-scrim"));
    assert!(home_html.contains("ios-pager-viewport"));
    assert!(home_html.contains("ios-pager-track"));
    assert!(home_html.contains("mcard-wrap"));
    assert!(home_html.contains("nav-sliding-pill"));

    // Verify HTMX Sign In for new user smoothly returns Step 2 Complete Profile partial
    let htmx_login_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/htmx/auth/demo-login")
                .header("hx-request", "true")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("username=smooth_user&redirect_to=/"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(htmx_login_resp.status(), StatusCode::OK);
    let htmx_login_html = String::from_utf8(
        to_bytes(htmx_login_resp.into_body(), 1024 * 64).await.unwrap().to_vec(),
    )
    .unwrap();
    assert!(htmx_login_html.contains("Complete Your Profile"));
    assert!(htmx_login_html.contains("Step 2 of 2"));
    assert!(htmx_login_html.contains(r#"value="smooth_user""#));

    // Verify subpage routes render #ios-subpage-sheet without inline transform lock
    let share_resp = app
        .clone()
        .oneshot(Request::builder().uri("/share").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(share_resp.status(), StatusCode::OK);
    let share_html = String::from_utf8(
        to_bytes(share_resp.into_body(), 1024 * 256).await.unwrap().to_vec(),
    )
    .unwrap();
    assert!(share_html.contains(r#"id="ios-subpage-sheet" class="ios-subpage-sheet is-open""#));
    assert!(!share_html.contains(r#"id="ios-subpage-sheet" class="ios-subpage-sheet is-open" style="#));
    assert!(home_html.contains("/assets/styles/app.css?v="));
    assert!(home_html.contains("referrerpolicy=\"no-referrer\""));

    // Verify CSS returns no-cache, must-revalidate so stale cache bugs never recur
    let css_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/assets/styles/app.css")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(css_resp.status(), StatusCode::OK);
    assert_eq!(
        css_resp.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-cache, must-revalidate"
    );
}

#[tokio::test]
async fn health_and_ssr_pages_return_200() {
    let app = make_app(Arc::new(InMemoryDatabase::seeded()));

    for path in [
        "/",
        "/explore",
        "/explore?q=tokyo&platform=spotify&sort=trending",
        "/share",
        "/playlist",
        "/vibebot",
        "/vibe-clash",
        "/vibe-clash?target=luna_vibes",
        "/profile/zudan",
        "/profile/edit",
        "/u/luna_vibes",
        "/assets/styles/app.css",
        "/assets/js/app.js",
        "/assets/vendor/htmx.min.js",
        "/media/active",
        "/api/v1/health",
    ] {
        let resp = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "expected 200 for {path}");
    }

    // Verify HTTP 206 Range streaming for background video
    let range_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/media/active")
                .header(header::RANGE, "bytes=0-1023")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(range_resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        range_resp.headers().get(header::CONTENT_TYPE).unwrap(),
        "video/webm"
    );

    let explore_resp = app
        .clone()
        .oneshot(Request::builder().uri("/explore").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(explore_resp.status(), StatusCode::OK);
    let explore_html = String::from_utf8(
        to_bytes(explore_resp.into_body(), 1024 * 256).await.unwrap().to_vec(),
    )
    .unwrap();
    assert!(explore_html.contains(
        r#"<a href="/explore" data-nav-tab="/explore" class="nav-link nav-link--active">Explore</a>"#
    ));
    assert!(explore_html.contains(
        r#"<a href="/" data-nav-tab="/" class="nav-link ">Feed</a>"#
    ));
}

#[tokio::test]
async fn demo_auth_like_comment_vibebot_and_vibeclash_flow() {
    let app = make_app(Arc::new(InMemoryDatabase::seeded()));

    let login_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/demo")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"user_id":"user_zudan"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_resp.status(), StatusCode::OK);
    let body_bytes = to_bytes(login_resp.into_body(), 1024 * 64).await.unwrap();
    let login_json: Value = serde_json::from_slice(&body_bytes).unwrap();
    let token = login_json["token"].as_str().unwrap().to_string();

    let like_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/feed/feed_midnight_tokyo/like")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(like_resp.status(), StatusCode::OK);
    let like_json: Value = serde_json::from_slice(
        &to_bytes(like_resp.into_body(), 1024 * 64).await.unwrap(),
    )
    .unwrap();
    assert_eq!(like_json["liked"], json!(true));

    let cmt_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/feed/feed_midnight_tokyo/comments")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"content":"Testing Rust comment!"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cmt_resp.status(), StatusCode::CREATED);

    let bot_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/ai/vibebot")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"message":"songs like YOASOBI","aiLang":"EN"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bot_resp.status(), StatusCode::OK);
    let bot_json: Value = serde_json::from_slice(
        &to_bytes(bot_resp.into_body(), 1024 * 64).await.unwrap(),
    )
    .unwrap();
    assert!(!bot_json["musicResults"].as_array().unwrap().is_empty());

    let clash_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/ai/vibeclash")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"targetUsername":"luna_vibes","aiLang":"ID"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(clash_resp.status(), StatusCode::OK);
    let clash_json: Value = serde_json::from_slice(
        &to_bytes(clash_resp.into_body(), 1024 * 64).await.unwrap(),
    )
    .unwrap();
    assert!(clash_json["matchPercentage"].as_u64().unwrap() >= 50);
    assert!(!clash_json["blindDatePlaylist"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn htmx_fragments_render_cleanly() {
    let app = make_app(Arc::new(InMemoryDatabase::seeded()));

    let login_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/demo")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"user_id":"user_zudan"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    let body_bytes = to_bytes(login_resp.into_body(), 1024 * 64).await.unwrap();
    let token = serde_json::from_slice::<Value>(&body_bytes).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();

    let exp_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/htmx/explore?q=luna&scope=all&platform=all&sort=latest")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(exp_resp.status(), StatusCode::OK);
    let exp_html = String::from_utf8(
        to_bytes(exp_resp.into_body(), 1024 * 128).await.unwrap().to_vec(),
    )
    .unwrap();
    assert!(exp_html.contains("luna_vibes"));

    let react_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/htmx/feed/feed_midnight_tokyo/react")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("emoji=fire"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(react_resp.status(), StatusCode::OK);

    let clash_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/htmx/vibe-clash/run")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("target_username=luna_vibes&lang=EN"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(clash_resp.status(), StatusCode::OK);
    let clash_html = String::from_utf8(
        to_bytes(clash_resp.into_body(), 1024 * 128).await.unwrap().to_vec(),
    )
    .unwrap();
    assert!(clash_html.contains("Blind Date Mixtape"));

    let bot_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/htmx/vibebot/send")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("message=chill+lofi&lang=ID"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bot_resp.status(), StatusCode::OK);
    let bot_html = String::from_utf8(
        to_bytes(bot_resp.into_body(), 1024 * 128).await.unwrap().to_vec(),
    )
    .unwrap();
    assert!(bot_html.contains("VibeBot"));

    // Verify sequential multi-playlist publishing via /htmx/share/publish preserves every playlist
    for (idx, (pid, pname)) in [
        ("pl_multi_1", "First Playlist"),
        ("pl_multi_2", "Second Playlist"),
        ("pl_multi_3", "Third Playlist"),
    ]
    .into_iter()
    .enumerate()
    {
        let payload_json = serde_json::json!({
            "id": pid,
            "name": pname,
            "description": "Curated YouTube playlist",
            "thumbnail": "",
            "platform": "youtube",
            "external_url": format!("https://www.youtube.com/playlist?list={pid}"),
            "owner": { "id": "yt", "display_name": "YouTube", "avatar": null, "platform": "youtube" },
            "tracks": [{
                "id": format!("vid_{idx}"),
                "title": format!("Track {idx}"),
                "artist": "Artist",
                "album": null,
                "thumbnail": "",
                "platform": "youtube",
                "external_url": format!("https://youtube.com/watch?v=vid_{idx}"),
                "uri": format!("vid_{idx}"),
                "duration_ms": 185000,
                "genre": null,
                "added_at": null
            }],
            "track_count": 1,
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z"
        })
        .to_string();
        let form_body: String = format!(
            "playlist_json={}",
            payload_json
                .bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                        (b as char).to_string()
                    }
                    b' ' => "+".to_string(),
                    _ => format!("%{b:02X}"),
                })
                .collect::<String>()
        );
        let pub_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/htmx/share/publish")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from(form_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pub_resp.status(), StatusCode::OK);
    }

    let explore_after = app
        .clone()
        .oneshot(Request::builder().uri("/explore").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let explore_html = String::from_utf8(
        to_bytes(explore_after.into_body(), 1024 * 256).await.unwrap().to_vec(),
    )
    .unwrap();
    assert!(explore_html.contains("First Playlist"));
    assert!(explore_html.contains("Second Playlist"));
    assert!(explore_html.contains("Third Playlist"));
}
