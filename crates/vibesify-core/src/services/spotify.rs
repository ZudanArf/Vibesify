use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::Utc;
use futures::stream::{self, StreamExt};
use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;
use url::Url;

use crate::error::{AppError, Result};
use crate::models::{MusicSearchResult, Platform, Playlist, PlaylistOwner, Track};
use crate::services::cache::TtlCache;

#[derive(Clone)]
pub struct SpotifyService {
    client_id: Option<String>,
    client_secret: Option<String>,
    http: reqwest::Client,
    token_cache: std::sync::Arc<TtlCache<String>>,
}

#[derive(Deserialize)]
struct SpotifyTokenResponse {
    access_token: String,
    expires_in: Option<u64>,
}

#[derive(Deserialize)]
struct SpotifyOEmbed {
    thumbnail_url: Option<String>,
}

impl SpotifyService {
    pub fn new(
        client_id: Option<String>,
        client_secret: Option<String>,
        http: reqwest::Client,
    ) -> Self {
        Self {
            client_id: client_id.filter(|s| !s.trim().is_empty()),
            client_secret: client_secret.filter(|s| !s.trim().is_empty()),
            http,
            token_cache: std::sync::Arc::new(TtlCache::new(Duration::from_secs(3300))),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.client_id.is_some() && self.client_secret.is_some()
    }

    pub fn extract_playlist_id(raw_url: &str) -> Option<String> {
        let parsed = Url::parse(raw_url.trim()).ok()?;
        let host = parsed.host_str()?;
        if !host.contains("spotify.com") {
            return None;
        }
        let re = Regex::new(r"/playlist/([a-zA-Z0-9]+)").ok()?;
        re.captures(parsed.path())
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string())
    }

    pub async fn get_client_token(&self) -> Option<String> {
        if let Some(cached) = self.token_cache.get("spotify_client_token") {
            return Some(cached);
        }

        let (client_id, client_secret) = (self.client_id.as_ref()?, self.client_secret.as_ref()?);
        let auth = STANDARD.encode(format!("{client_id}:{client_secret}"));

        let res = self
            .http
            .post("https://accounts.spotify.com/api/token")
            .header("Authorization", format!("Basic {auth}"))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body("grant_type=client_credentials")
            .send()
            .await
            .ok()?;

        if !res.status().is_success() {
            return None;
        }

        let data: SpotifyTokenResponse = res.json().await.ok()?;
        let ttl = Duration::from_secs(data.expires_in.unwrap_or(3600).saturating_sub(120));
        self.token_cache
            .set_with_ttl("spotify_client_token", data.access_token.clone(), ttl);
        Some(data.access_token)
    }

    /// Fetch a Spotify playlist:
    /// 1) Try Spotify Web API first (high-res playlist cover + full track album art in 1 call)
    /// 2) Fall back seamlessly to public embed scraping + oEmbed per-track artwork (works with zero API keys!)
    pub async fn fetch_playlist(&self, raw_url: &str) -> Result<Playlist> {
        let playlist_id = Self::extract_playlist_id(raw_url)
            .ok_or_else(|| AppError::BadRequest("Could not extract Spotify playlist ID from URL.".into()))?;

        if let Some(pl) = self.fetch_via_web_api(&playlist_id).await {
            return Ok(pl);
        }

        self.fetch_via_embed(&playlist_id).await
    }

    async fn fetch_via_web_api(&self, playlist_id: &str) -> Option<Playlist> {
        let token = self.get_client_token().await?;
        let res = self
            .http
            .get(format!("https://api.spotify.com/v1/playlists/{playlist_id}"))
            .bearer_auth(&token)
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .ok()?;

        if !res.status().is_success() {
            return None;
        }

        let data: Value = res.json().await.ok()?;
        let cover_art = data
            .pointer("/images/0/url")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        let name = data
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Spotify Playlist")
            .to_string();

        let raw_desc = data
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");
        let cleaned_desc = Regex::new(r"<[^>]*>")
            .ok()
            .map(|re| re.replace_all(raw_desc, "").trim().to_string())
            .unwrap_or_else(|| raw_desc.trim().to_string());
        let description = if cleaned_desc.is_empty() {
            "Curated Spotify playlist".to_string()
        } else {
            cleaned_desc
        };

        let owner_name = data
            .pointer("/owner/display_name")
            .and_then(Value::as_str)
            .unwrap_or("Spotify")
            .to_string();
        let owner_id = data
            .pointer("/owner/id")
            .and_then(Value::as_str)
            .unwrap_or("spotify")
            .to_string();

        let items = data
            .pointer("/tracks/items")
            .and_then(Value::as_array)
            .map(|arr| &arr[..arr.len().min(50)])
            .unwrap_or(&[]);

        let mut tracks = Vec::with_capacity(items.len());
        for (idx, item) in items.iter().enumerate() {
            let Some(t) = item.get("track").filter(|v| !v.is_null()) else {
                continue;
            };
            let id = t
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("sp-{playlist_id}-{idx}"));
            let title = t
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Unknown")
                .to_string();
            let artist = t
                .get("artists")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a.get("name").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Unknown".to_string());
            let album = t
                .pointer("/album/name")
                .and_then(Value::as_str)
                .map(str::to_string);
            let album_art = t
                .pointer("/album/images/1/url")
                .or_else(|| t.pointer("/album/images/0/url"))
                .or_else(|| t.pointer("/album/images/2/url"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(&cover_art)
                .to_string();
            let external_url = t
                .pointer("/external_urls/spotify")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let uri = t
                .get("uri")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let duration_ms = t.get("duration_ms").and_then(Value::as_u64);

            tracks.push(Track {
                id,
                title,
                artist,
                album,
                thumbnail: album_art,
                platform: Platform::Spotify,
                external_url,
                uri,
                duration_ms,
                genre: None,
                added_at: None,
            });
        }

        let track_count = data
            .pointer("/tracks/total")
            .and_then(Value::as_u64)
            .unwrap_or(tracks.len() as u64) as u32;

        let now = Utc::now();
        Some(Playlist {
            id: format!("spotify-{playlist_id}"),
            name,
            description,
            thumbnail: cover_art,
            platform: Platform::Spotify,
            external_url: format!("https://open.spotify.com/playlist/{playlist_id}"),
            owner: PlaylistOwner {
                id: owner_id,
                display_name: owner_name,
                avatar: None,
                platform: Platform::Spotify,
            },
            tracks,
            track_count,
            created_at: now,
            updated_at: now,
        })
    }

    async fn fetch_via_embed(&self, playlist_id: &str) -> Result<Playlist> {
        let embed_url = format!("https://open.spotify.com/embed/playlist/{playlist_id}");
        let res = self
            .http
            .get(&embed_url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36",
            )
            .header("Accept", "text/html,application/xhtml+xml")
            .header("Accept-Language", "en-US,en;q=0.9")
            .timeout(Duration::from_secs(12))
            .send()
            .await
            .map_err(|e| AppError::ExternalService(format!("Failed to fetch Spotify embed: {e}")))?;

        if !res.status().is_success() {
            return Err(AppError::ExternalService(format!(
                "Spotify embed returned status {}",
                res.status()
            )));
        }

        let html = res
            .text()
            .await
            .map_err(|e| AppError::ExternalService(format!("Failed reading Spotify HTML: {e}")))?;

        let re = Regex::new(r#"(?s)<script id="__NEXT_DATA__" type="application/json">(.*?)</script>"#)
            .map_err(|e| AppError::Internal(e.into()))?;
        let json_str = re
            .captures(&html)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str())
            .ok_or_else(|| AppError::ExternalService("Could not parse Spotify embed data".into()))?;

        let embed_json: Value = serde_json::from_str(json_str)
            .map_err(|e| AppError::ExternalService(format!("Invalid Spotify embed JSON: {e}")))?;

        let entity = embed_json
            .pointer("/props/pageProps/state/data/entity")
            .ok_or_else(|| AppError::NotFound("Playlist not found or is private".into()))?;

        if entity.get("type").and_then(Value::as_str) != Some("playlist") {
            return Err(AppError::NotFound("Playlist not found or is private".into()));
        }

        let mut cover_art = entity
            .pointer("/coverArt/sources")
            .and_then(Value::as_array)
            .and_then(|arr| {
                arr.iter()
                    .max_by_key(|s| s.get("width").and_then(Value::as_u64).unwrap_or(0))
                    .and_then(|s| s.get("url").and_then(Value::as_str))
            })
            .or_else(|| entity.pointer("/visualIdentity/image/0/url").and_then(Value::as_str))
            .unwrap_or("")
            .to_string();

        // Fallback to playlist-level oEmbed for cover art if embed JSON omitted coverArt
        if cover_art.is_empty() {
            if let Some(oembed_cover) = self
                .fetch_single_oembed(&format!("https://open.spotify.com/playlist/{playlist_id}"))
                .await
            {
                cover_art = oembed_cover;
            }
        }

        let name = entity
            .get("name")
            .or_else(|| entity.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("Spotify Playlist")
            .to_string();

        let raw_tracks = entity
            .get("trackList")
            .and_then(Value::as_array)
            .map(|arr| &arr[..arr.len().min(50)])
            .unwrap_or(&[]);

        let mut base_tracks: Vec<(String, String, String, String, Option<u64>)> = Vec::with_capacity(raw_tracks.len());
        let mut track_ids: Vec<String> = Vec::new();

        for item in raw_tracks {
            let uri = item.get("uri").and_then(Value::as_str).unwrap_or("");
            let track_id = uri.split(':').nth(2).unwrap_or("").to_string();
            if !track_id.is_empty() {
                track_ids.push(track_id.clone());
            }
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Unknown")
                .to_string();
            let artist = item
                .get("subtitle")
                .and_then(Value::as_str)
                .unwrap_or("Unknown")
                .to_string();
            let duration_ms = item.get("duration").and_then(Value::as_u64);
            base_tracks.push((track_id, title, artist, uri.to_string(), duration_ms));
        }

        let thumb_map = self.fetch_track_thumbnails(&track_ids).await;
        let api_desc = self.fetch_playlist_description(playlist_id).await;

        let tracks: Vec<Track> = base_tracks
            .into_iter()
            .enumerate()
            .map(|(idx, (id, title, artist, uri, duration_ms))| {
                let thumb = thumb_map
                    .get(&id)
                    .cloned()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| cover_art.clone());
                let external_url = if id.is_empty() {
                    String::new()
                } else {
                    format!("https://open.spotify.com/track/{id}")
                };
                Track {
                    id: if id.is_empty() {
                        format!("sp-{playlist_id}-{idx}")
                    } else {
                        id
                    },
                    title,
                    artist,
                    album: None,
                    thumbnail: thumb,
                    platform: Platform::Spotify,
                    external_url,
                    uri,
                    duration_ms,
                    genre: None,
                    added_at: None,
                }
            })
            .collect();

        let track_count = tracks.len() as u32;
        let description = api_desc
            .or_else(|| {
                entity
                    .get("description")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string())
            })
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Curated Spotify playlist".to_string());

        let now = Utc::now();
        Ok(Playlist {
            id: format!("spotify-{playlist_id}"),
            name,
            description,
            thumbnail: cover_art,
            platform: Platform::Spotify,
            external_url: format!("https://open.spotify.com/playlist/{playlist_id}"),
            owner: PlaylistOwner {
                id: "spotify".into(),
                display_name: "Spotify".into(),
                avatar: None,
                platform: Platform::Spotify,
            },
            tracks,
            track_count,
            created_at: now,
            updated_at: now,
        })
    }

    async fn fetch_single_oembed(&self, target_url: &str) -> Option<String> {
        let resp = self
            .http
            .get("https://open.spotify.com/oembed")
            .query(&[("url", target_url)])
            .timeout(Duration::from_secs(6))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let oembed: SpotifyOEmbed = resp.json().await.ok()?;
        oembed.thumbnail_url.filter(|s| !s.is_empty())
    }

    async fn fetch_track_thumbnails(&self, track_ids: &[String]) -> HashMap<String, String> {
        let mut map = HashMap::new();
        let results = stream::iter(track_ids.iter().cloned())
            .map(|id| {
                let svc = self.clone();
                async move {
                    let url = format!("https://open.spotify.com/track/{id}");
                    svc.fetch_single_oembed(&url).await.map(|thumb| (id, thumb))
                }
            })
            .buffer_unordered(5)
            .collect::<Vec<_>>()
            .await;

        for item in results.into_iter().flatten() {
            map.insert(item.0, item.1);
        }
        map
    }

    async fn fetch_playlist_description(&self, playlist_id: &str) -> Option<String> {
        let token = self.get_client_token().await?;
        let res = self
            .http
            .get(format!("https://api.spotify.com/v1/playlists/{playlist_id}?fields=description"))
            .bearer_auth(token)
            .send()
            .await
            .ok()?;

        if !res.status().is_success() {
            return None;
        }
        let val: Value = res.json().await.ok()?;
        let desc = val.get("description").and_then(Value::as_str)?;
        let tag_re = Regex::new(r"<[^>]*>").ok()?;
        let cleaned = tag_re.replace_all(desc, "").trim().to_string();
        if cleaned.is_empty() {
            None
        } else {
            Some(cleaned)
        }
    }

    pub async fn search(
        &self,
        query: &str,
        limit: usize,
        search_type: &str,
    ) -> Vec<MusicSearchResult> {
        let Some(token) = self.get_client_token().await else {
            return vec![];
        };

        let type_param = if search_type == "playlist" {
            "playlist"
        } else {
            "track"
        };

        let Ok(res) = self
            .http
            .get("https://api.spotify.com/v1/search")
            .query(&[
                ("q", query),
                ("type", type_param),
                ("limit", &limit.to_string()),
            ])
            .bearer_auth(token)
            .send()
            .await
        else {
            return vec![];
        };

        if !res.status().is_success() {
            return vec![];
        }

        let Ok(data) = res.json::<Value>().await else {
            return vec![];
        };

        if type_param == "playlist" {
            return data
                .pointer("/playlists/items")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter(|p| !p.is_null())
                        .map(|p| MusicSearchResult {
                            title: p
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("Playlist")
                                .to_string(),
                            artist: p
                                .pointer("/owner/display_name")
                                .and_then(Value::as_str)
                                .unwrap_or("Spotify")
                                .to_string(),
                            thumbnail: p
                                .pointer("/images/0/url")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            external_url: p
                                .pointer("/external_urls/spotify")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            platform: Platform::Spotify,
                            uri: p
                                .get("uri")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
        }

        data.pointer("/tracks/items")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter(|t| !t.is_null())
                    .map(|t| {
                        let artist = t
                            .get("artists")
                            .and_then(Value::as_array)
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|a| a.get("name").and_then(Value::as_str))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            })
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "Unknown".to_string());

                        MusicSearchResult {
                            title: t
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("Unknown")
                                .to_string(),
                            artist,
                            thumbnail: t
                                .pointer("/album/images/0/url")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            external_url: t
                                .pointer("/external_urls/spotify")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            platform: Platform::Spotify,
                            uri: t
                                .get("uri")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}
