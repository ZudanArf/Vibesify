use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use rust_embed::RustEmbed;
use std::path::PathBuf;

use crate::state::AppState;

#[derive(RustEmbed)]
#[folder = "../../frontend/"]
struct EmbeddedAssets;

fn parse_range(range_header: &str, total: usize) -> Option<(usize, usize)> {
    if total == 0 {
        return None;
    }
    let spec = range_header.strip_prefix("bytes=")?;
    let (start_s, end_s) = spec.split_once('-')?;
    if start_s.is_empty() {
        let suffix: usize = end_s.parse().ok()?;
        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }
    let start: usize = start_s.parse().ok()?;
    if start >= total {
        return None;
    }
    let end: usize = if end_s.is_empty() {
        total - 1
    } else {
        end_s.parse::<usize>().ok()?.min(total - 1)
    };
    if start > end {
        return None;
    }
    Some((start, end))
}

fn serve_bytes_with_range(bytes: Vec<u8>, mime: &str, headers: &HeaderMap, max_age: &str) -> Response {
    let total = bytes.len();
    if let Some(range_val) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        if let Some((start, end)) = parse_range(range_val, total) {
            let slice = bytes[start..=end].to_vec();
            return (
                StatusCode::PARTIAL_CONTENT,
                [
                    (header::CONTENT_TYPE, mime.to_string()),
                    (header::ACCEPT_RANGES, "bytes".to_string()),
                    (header::CONTENT_RANGE, format!("bytes {start}-{end}/{total}")),
                    (header::CONTENT_LENGTH, slice.len().to_string()),
                    (header::CACHE_CONTROL, max_age.to_string()),
                ],
                slice,
            )
                .into_response();
        }
    }

    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, mime.to_string()),
            (header::ACCEPT_RANGES, "bytes".to_string()),
            (header::CONTENT_LENGTH, total.to_string()),
            (header::CACHE_CONTROL, max_age.to_string()),
        ],
        bytes,
    )
        .into_response()
}

pub async fn serve_asset(Path(path): Path<String>, headers: HeaderMap) -> Response {
    let clean = path.trim_start_matches('/');
    match EmbeddedAssets::get(clean) {
        Some(content) => {
            let mime = mime_guess::from_path(clean).first_or_octet_stream();
            serve_bytes_with_range(
                content.data.into_owned(),
                mime.as_ref(),
                &headers,
                "no-cache, must-revalidate",
            )
        }
        None => (StatusCode::NOT_FOUND, "Asset not found").into_response(),
    }
}

/// Serve custom drop-in files from ./media/ if present (e.g. media/bg.mp4)
pub async fn serve_disk_media(Path(path): Path<String>, headers: HeaderMap) -> Response {
    let clean = path.trim_start_matches('/');
    if clean.contains("..") || clean.contains('\\') {
        return (StatusCode::BAD_REQUEST, "Invalid media path").into_response();
    }
    let disk_path = PathBuf::from("media").join(clean);
    match tokio::fs::read(&disk_path).await {
        Ok(bytes) => {
            let mime = mime_guess::from_path(clean).first_or_octet_stream();
            serve_bytes_with_range(bytes, mime.as_ref(), &headers, "public, max-age=600")
        }
        Err(_) => (StatusCode::NOT_FOUND, "Media file not found").into_response(),
    }
}

/// Resolves the active background video:
/// 1) BACKGROUND_VIDEO_URL env var if set
/// 2) ./media/bg.mp4 or ./media/bg.webm on disk if user placed a custom video
/// 3) Embedded lightweight VP9 loop (frontend/media/ambient-loop.webm)
pub async fn serve_active_bg_video(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(ref custom_url) = state.config.background_video_url {
        return Redirect::temporary(custom_url).into_response();
    }

    for candidate in ["media/bg.mp4", "media/bg.webm"] {
        if let Ok(bytes) = tokio::fs::read(candidate).await {
            let mime = if candidate.ends_with(".mp4") {
                "video/mp4"
            } else {
                "video/webm"
            };
            return serve_bytes_with_range(bytes, mime, &headers, "public, max-age=300");
        }
    }

    if let Some(embedded) = EmbeddedAssets::get("media/ambient-loop.webm") {
        return serve_bytes_with_range(
            embedded.data.into_owned(),
            "video/webm",
            &headers,
            "public, max-age=86400",
        );
    }

    (StatusCode::NOT_FOUND, "Background video unavailable").into_response()
}
