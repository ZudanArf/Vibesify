use chrono::Utc;
use serde_json::Value;
use url::Url;

use crate::error::{AppError, Result};
use crate::models::{MusicSearchResult, Platform, Playlist, PlaylistOwner, Track};

#[derive(Clone)]
pub struct YouTubeService {
    api_key: Option<String>,
    http: reqwest::Client,
}

impl YouTubeService {
    pub fn new(api_key: Option<String>, http: reqwest::Client) -> Self {
        Self {
            api_key: api_key.filter(|s| !s.trim().is_empty()),
            http,
        }
    }

    pub fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    pub fn extract_playlist_id(raw_url: &str) -> Option<String> {
        let parsed = Url::parse(raw_url.trim()).ok()?;
        let host = parsed.host_str()?;
        if !host.contains("youtube.com") && !host.contains("youtu.be") {
            return None;
        }
        parsed
            .query_pairs()
            .find(|(k, _)| k == "list")
            .map(|(_, v)| v.to_string())
            .filter(|s| !s.is_empty())
    }

    /// Fetch a YouTube or YouTube Music playlist.
    /// If `YOUTUBE_API_KEY` is configured, tries YouTube Data API v3 first and falls back to HTML scraping.
    /// When no API key is configured, scrapes public playlist metadata and tracklist from YouTube HTML + oEmbed.
    pub async fn fetch_playlist(&self, raw_url: &str) -> Result<Playlist> {
        let playlist_id = Self::extract_playlist_id(raw_url).ok_or_else(|| {
            AppError::BadRequest(
                "Could not extract YouTube playlist ID. Make sure the URL contains ?list=...".into(),
            )
        })?;

        if let Some(api_key) = &self.api_key {
            if let Ok(pl) = self.fetch_via_api(&playlist_id, api_key).await {
                return Ok(pl);
            }
        }

        self.fetch_via_html(&playlist_id, raw_url).await
    }

    async fn fetch_via_api(&self, playlist_id: &str, api_key: &str) -> Result<Playlist> {
        let meta_res = self
            .http
            .get("https://www.googleapis.com/youtube/v3/playlists")
            .query(&[
                ("part", "snippet,contentDetails"),
                ("id", playlist_id),
                ("key", api_key),
            ])
            .send()
            .await
            .map_err(|e| AppError::ExternalService(format!("YouTube API error: {e}")))?;

        let meta_json: Value = meta_res
            .json()
            .await
            .map_err(|e| AppError::ExternalService(format!("YouTube JSON error: {e}")))?;

        let items = meta_json.get("items").and_then(Value::as_array);
        let Some(first) = items.and_then(|arr| arr.first()) else {
            let msg = meta_json
                .pointer("/error/message")
                .and_then(Value::as_str)
                .unwrap_or("YouTube playlist not found or is private.");
            return Err(AppError::NotFound(msg.to_string()));
        };

        let snippet = first.get("snippet").cloned().unwrap_or(Value::Null);
        let name = snippet
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("YouTube Playlist")
            .to_string();
        let description = snippet
            .get("description")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Curated YouTube Music playlist")
            .to_string();

        let thumbnail = snippet
            .pointer("/thumbnails/maxres/url")
            .or_else(|| snippet.pointer("/thumbnails/standard/url"))
            .or_else(|| snippet.pointer("/thumbnails/high/url"))
            .or_else(|| snippet.pointer("/thumbnails/medium/url"))
            .or_else(|| snippet.pointer("/thumbnails/default/url"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        let items_res = self
            .http
            .get("https://www.googleapis.com/youtube/v3/playlistItems")
            .query(&[
                ("part", "snippet"),
                ("maxResults", "50"),
                ("playlistId", playlist_id),
                ("key", api_key),
            ])
            .send()
            .await
            .map_err(|e| AppError::ExternalService(format!("YouTube items error: {e}")))?;

        let items_json: Value = items_res
            .json()
            .await
            .map_err(|e| AppError::ExternalService(format!("YouTube items JSON error: {e}")))?;

        let tracks: Vec<Track> = items_json
            .get("items")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .enumerate()
                    .filter_map(|(idx, item)| {
                        let sn = item.get("snippet").unwrap_or(&Value::Null);
                        let title = sn
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or("Unknown");
                        if title == "Deleted video" || title == "Private video" {
                            return None;
                        }
                        let video_id = sn
                            .pointer("/resourceId/videoId")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let thumb = sn
                            .pointer("/thumbnails/high/url")
                            .or_else(|| sn.pointer("/thumbnails/medium/url"))
                            .or_else(|| sn.pointer("/thumbnails/default/url"))
                            .and_then(Value::as_str)
                            .unwrap_or(&thumbnail)
                            .to_string();
                        Some(Track {
                            id: if video_id.is_empty() {
                                format!("yt-{playlist_id}-{idx}")
                            } else {
                                video_id.to_string()
                            },
                            title: title.to_string(),
                            artist: sn
                                .get("videoOwnerChannelTitle")
                                .or_else(|| sn.get("channelTitle"))
                                .and_then(Value::as_str)
                                .unwrap_or("YouTube")
                                .to_string(),
                            album: None,
                            thumbnail: thumb,
                            platform: Platform::YouTube,
                            external_url: format!("https://youtube.com/watch?v={video_id}"),
                            uri: video_id.to_string(),
                            duration_ms: None,
                            genre: None,
                            added_at: None,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let track_count = first
            .pointer("/contentDetails/itemCount")
            .and_then(Value::as_u64)
            .unwrap_or(tracks.len() as u64) as u32;

        let now = Utc::now();
        Ok(Playlist {
            id: format!("youtube-{playlist_id}"),
            name,
            description,
            thumbnail,
            platform: Platform::YouTube,
            external_url: format!("https://youtube.com/playlist?list={playlist_id}"),
            owner: PlaylistOwner {
                id: "youtube".into(),
                display_name: snippet
                    .get("channelTitle")
                    .and_then(Value::as_str)
                    .unwrap_or("YouTube")
                    .to_string(),
                avatar: None,
                platform: Platform::YouTube,
            },
            tracks,
            track_count,
            created_at: now,
            updated_at: now,
        })
    }

    async fn fetch_via_html(&self, playlist_id: &str, raw_url: &str) -> Result<Playlist> {
        let is_yt_music = raw_url.to_lowercase().contains("music.youtube.com");
        let canonical_url = if is_yt_music {
            format!("https://music.youtube.com/playlist?list={playlist_id}")
        } else {
            format!("https://www.youtube.com/playlist?list={playlist_id}")
        };
        let scrape_url = format!("https://www.youtube.com/playlist?list={playlist_id}&hl=en");

        let mut title = format!("YouTube Playlist ({playlist_id})");
        let mut description = String::new();
        let mut author = "YouTube".to_string();
        let mut thumbnail = String::new();
        let mut tracks: Vec<Track> = Vec::new();
        let mut parsed_count: Option<u32> = None;

        // Primary keyless source: parse ytInitialData embedded in public playlist HTML
        if let Ok(res) = self
            .http
            .get(&scrape_url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36",
            )
            .header("Accept", "text/html,application/xhtml+xml")
            .header("Accept-Language", "en-US,en;q=0.9")
            .timeout(std::time::Duration::from_secs(12))
            .send()
            .await
        {
            if res.status().is_success() {
                if let Ok(html) = res.text().await {
                    if let Some(data) = Self::extract_yt_initial_data(&html) {
                        if let Some(t) = data
                            .pointer("/metadata/playlistMetadataRenderer/title")
                            .or_else(|| data.pointer("/microformat/microformatDataRenderer/title"))
                            .or_else(|| data.pointer("/header/playlistHeaderRenderer/title/simpleText"))
                            .or_else(|| data.pointer("/header/pageHeaderRenderer/pageTitle"))
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            title = t.to_string();
                        }

                        if let Some(d) = data
                            .pointer("/header/playlistHeaderRenderer/descriptionText/simpleText")
                            .or_else(|| data.pointer("/metadata/playlistMetadataRenderer/description"))
                            .or_else(|| data.pointer("/microformat/microformatDataRenderer/description"))
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            description = d.to_string();
                        }

                        if let Some(owner) = data
                            .pointer("/header/playlistHeaderRenderer/ownerText/runs/0/text")
                            .or_else(|| {
                                data.pointer("/header/pageHeaderRenderer/content/pageHeaderViewModel/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/text/content")
                            })
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            author = owner.to_string();
                        }

                        if let Some(thumb) = Self::pick_best_thumb(
                            data.pointer("/microformat/microformatDataRenderer/thumbnail/thumbnails"),
                        )
                        .or_else(|| {
                            Self::pick_best_thumb(
                                data.pointer("/header/pageHeaderRenderer/content/pageHeaderViewModel/heroImage/contentPreviewImageViewModel/image/sources"),
                            )
                        }) {
                            thumbnail = thumb;
                        }

                        if let Some(count_str) = data
                            .pointer("/header/playlistHeaderRenderer/numVideosText/runs/0/text")
                            .and_then(Value::as_str)
                        {
                            let digits: String = count_str.chars().filter(|c| c.is_ascii_digit()).collect();
                            if let Ok(n) = digits.parse::<u32>() {
                                parsed_count = Some(n);
                            }
                        }

                        if let Some(contents) = data.get("contents") {
                            Self::collect_tracks_from_value(
                                contents,
                                playlist_id,
                                &thumbnail,
                                &mut tracks,
                            );
                        }
                    }
                }
            }
        }

        // Secondary fallback / cover enrichment via YouTube oEmbed
        let oembed_target = format!("https://www.youtube.com/playlist?list={playlist_id}");
        if thumbnail.is_empty() || title.starts_with("YouTube Playlist (") {
            if let Ok(res) = self
                .http
                .get("https://www.youtube.com/oembed")
                .query(&[("url", oembed_target.as_str()), ("format", "json")])
                .send()
                .await
            {
                if res.status().is_success() {
                    if let Ok(data) = res.json::<Value>().await {
                        if title.starts_with("YouTube Playlist (") {
                            if let Some(t) = data.get("title").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                title = t.to_string();
                            }
                        }
                        if author == "YouTube" {
                            if let Some(a) = data.get("author_name").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                author = a.to_string();
                            }
                        }
                        if thumbnail.is_empty() {
                            if let Some(th) = data.get("thumbnail_url").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                thumbnail = th.to_string();
                            }
                        }
                    }
                }
            }
        }

        if thumbnail.is_empty() {
            if let Some(first_thumb) = tracks.first().map(|t| t.thumbnail.clone()).filter(|s| !s.is_empty()) {
                thumbnail = first_thumb;
            }
        }

        if description.is_empty() {
            description = if is_yt_music {
                "Curated YouTube Music playlist".to_string()
            } else {
                "Curated YouTube playlist".to_string()
            };
        }

        let track_count = parsed_count.unwrap_or(tracks.len() as u32).max(tracks.len() as u32);
        let now = Utc::now();
        Ok(Playlist {
            id: format!("youtube-{playlist_id}"),
            name: title,
            description,
            thumbnail,
            platform: Platform::YouTube,
            external_url: canonical_url,
            owner: PlaylistOwner {
                id: "youtube".into(),
                display_name: author,
                avatar: None,
                platform: Platform::YouTube,
            },
            tracks,
            track_count,
            created_at: now,
            updated_at: now,
        })
    }

    /// Extracts balanced JSON object for `var ytInitialData = {...};` from playlist HTML.
    fn extract_yt_initial_data(html: &str) -> Option<Value> {
        let marker = html
            .find("var ytInitialData = ")
            .or_else(|| html.find("ytInitialData = "))?;
        let after = &html[marker..];
        let start_rel = after.find('{')?;
        let slice = &after[start_rel..];

        let mut depth = 0usize;
        let mut in_string = false;
        let mut escaped = false;
        for (idx, ch) in slice.char_indices() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        let json_str = &slice[..=idx];
                        return serde_json::from_str::<Value>(json_str).ok();
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn pick_best_thumb(val: Option<&Value>) -> Option<String> {
        let arr = val?.as_array()?;
        arr.iter()
            .filter_map(|s| {
                let url = s.get("url").and_then(Value::as_str)?.trim();
                if url.is_empty() {
                    return None;
                }
                let width = s.get("width").and_then(Value::as_u64).unwrap_or(0);
                Some((width, url.to_string()))
            })
            .max_by_key(|(w, _)| *w)
            .map(|(_, url)| url)
    }

    fn parse_duration_ms(raw: &str) -> Option<u64> {
        let parts: Vec<u64> = raw
            .trim()
            .split(':')
            .filter_map(|p| p.trim().parse::<u64>().ok())
            .collect();
        match parts.as_slice() {
            [m, s] => Some((m * 60 + s) * 1000),
            [h, m, s] => Some((h * 3600 + m * 60 + s) * 1000),
            _ => None,
        }
    }

    fn collect_tracks_from_value(
        node: &Value,
        playlist_id: &str,
        fallback_thumb: &str,
        out: &mut Vec<Track>,
    ) {
        if out.len() >= 50 {
            return;
        }
        match node {
            Value::Object(map) => {
                if let Some(lv) = map.get("lockupViewModel") {
                    if let Some(track) = Self::track_from_lockup(lv, playlist_id, fallback_thumb) {
                        if !out.iter().any(|t| t.id == track.id) {
                            out.push(track);
                        }
                    }
                    return;
                }
                if let Some(pvr) = map.get("playlistVideoRenderer") {
                    if let Some(track) = Self::track_from_video_renderer(pvr, playlist_id, fallback_thumb) {
                        if !out.iter().any(|t| t.id == track.id) {
                            out.push(track);
                        }
                    }
                    return;
                }
                for val in map.values() {
                    if out.len() >= 50 {
                        break;
                    }
                    Self::collect_tracks_from_value(val, playlist_id, fallback_thumb, out);
                }
            }
            Value::Array(arr) => {
                for val in arr {
                    if out.len() >= 50 {
                        break;
                    }
                    Self::collect_tracks_from_value(val, playlist_id, fallback_thumb, out);
                }
            }
            _ => {}
        }
    }

    fn track_from_lockup(lv: &Value, _playlist_id: &str, fallback_thumb: &str) -> Option<Track> {
        let vid = lv.get("contentId").and_then(Value::as_str)?.trim();
        if vid.is_empty() {
            return None;
        }
        let title = lv
            .pointer("/metadata/lockupMetadataViewModel/title/content")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())?
            .to_string();
        if title == "Deleted video" || title == "Private video" || title == "[Deleted video]" || title == "[Private video]" {
            return None;
        }
        let artist = lv
            .pointer("/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/text/content")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("YouTube")
            .to_string();
        let thumbnail = Self::pick_best_thumb(lv.pointer("/contentImage/thumbnailViewModel/image/sources"))
            .unwrap_or_else(|| {
                if !vid.is_empty() {
                    format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg")
                } else {
                    fallback_thumb.to_string()
                }
            });
        let duration_ms = lv
            .pointer("/contentImage/thumbnailViewModel/overlays/0/thumbnailBottomOverlayViewModel/badges/0/thumbnailBadgeViewModel/text")
            .and_then(Value::as_str)
            .and_then(Self::parse_duration_ms);

        Some(Track {
            id: vid.to_string(),
            title,
            artist,
            album: None,
            thumbnail,
            platform: Platform::YouTube,
            external_url: format!("https://youtube.com/watch?v={vid}"),
            uri: vid.to_string(),
            duration_ms,
            genre: None,
            added_at: None,
        })
    }

    fn track_from_video_renderer(
        pvr: &Value,
        _playlist_id: &str,
        fallback_thumb: &str,
    ) -> Option<Track> {
        let vid = pvr.get("videoId").and_then(Value::as_str)?.trim();
        if vid.is_empty() {
            return None;
        }
        let title = pvr
            .pointer("/title/runs/0/text")
            .or_else(|| pvr.pointer("/title/simpleText"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())?
            .to_string();
        if title == "Deleted video" || title == "Private video" || title == "[Deleted video]" || title == "[Private video]" {
            return None;
        }
        let artist = pvr
            .pointer("/shortBylineText/runs/0/text")
            .or_else(|| pvr.pointer("/longBylineText/runs/0/text"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("YouTube")
            .to_string();
        let thumbnail = Self::pick_best_thumb(pvr.pointer("/thumbnail/thumbnails"))
            .unwrap_or_else(|| {
                if !vid.is_empty() {
                    format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg")
                } else {
                    fallback_thumb.to_string()
                }
            });
        let duration_ms = pvr
            .get("lengthSeconds")
            .and_then(Value::as_str)
            .and_then(|s| s.parse::<u64>().ok())
            .map(|s| s * 1000)
            .or_else(|| {
                pvr.pointer("/lengthText/simpleText")
                    .and_then(Value::as_str)
                    .and_then(Self::parse_duration_ms)
            });

        Some(Track {
            id: vid.to_string(),
            title,
            artist,
            album: None,
            thumbnail,
            platform: Platform::YouTube,
            external_url: format!("https://youtube.com/watch?v={vid}"),
            uri: vid.to_string(),
            duration_ms,
            genre: None,
            added_at: None,
        })
    }

    pub async fn search(
        &self,
        query: &str,
        limit: usize,
        search_type: &str,
    ) -> Vec<MusicSearchResult> {
        let Some(api_key) = &self.api_key else {
            return vec![];
        };

        let type_param = if search_type == "playlist" {
            "playlist"
        } else {
            "video"
        };
        let suffix = if search_type == "playlist" {
            " playlist"
        } else {
            " music"
        };
        let full_query = format!("{query}{suffix}");

        let Ok(res) = self
            .http
            .get("https://www.googleapis.com/youtube/v3/search")
            .query(&[
                ("part", "snippet"),
                ("q", full_query.as_str()),
                ("type", type_param),
                ("videoCategoryId", "10"),
                ("maxResults", &limit.to_string()),
                ("key", api_key),
            ])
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

        data.get("items")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter(|item| !item.is_null())
                    .map(|item| {
                        let snippet = item.get("snippet").unwrap_or(&Value::Null);
                        let id_obj = item.get("id").unwrap_or(&Value::Null);
                        let (uri, external_url) = if type_param == "playlist" {
                            let pid = id_obj.get("playlistId").and_then(Value::as_str).unwrap_or("");
                            (pid.to_string(), format!("https://youtube.com/playlist?list={pid}"))
                        } else {
                            let vid = id_obj.get("videoId").and_then(Value::as_str).unwrap_or("");
                            (vid.to_string(), format!("https://youtube.com/watch?v={vid}"))
                        };

                        MusicSearchResult {
                            title: snippet
                                .get("title")
                                .and_then(Value::as_str)
                                .unwrap_or("Unknown")
                                .to_string(),
                            artist: snippet
                                .get("channelTitle")
                                .and_then(Value::as_str)
                                .unwrap_or("Unknown")
                                .to_string(),
                            thumbnail: snippet
                                .pointer("/thumbnails/high/url")
                                .or_else(|| snippet.pointer("/thumbnails/medium/url"))
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            external_url,
                            platform: Platform::YouTube,
                            uri,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::YouTubeService;
    use serde_json::json;

    #[test]
    fn parses_lockup_tracks_and_balanced_yt_initial_data() {
        let payload = json!({
            "metadata": { "playlistMetadataRenderer": { "title": "Night Chill" } },
            "header": {
                "playlistHeaderRenderer": {
                    "descriptionText": { "simpleText": "Late night mix };</script> test" },
                    "ownerText": { "runs": [{ "text": "CreatorX" }] }
                }
            },
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "itemSectionRenderer": {
                                            "contents": [{
                                                "lockupViewModel": {
                                                    "contentId": "abc123XYZ",
                                                    "metadata": {
                                                        "lockupMetadataViewModel": {
                                                            "title": { "content": "Midnight Track" },
                                                            "metadata": {
                                                                "contentMetadataViewModel": {
                                                                    "metadataRows": [{
                                                                        "metadataParts": [{ "text": { "content": "Artist A" } }]
                                                                    }]
                                                                }
                                                            }
                                                        }
                                                    },
                                                    "contentImage": {
                                                        "thumbnailViewModel": {
                                                            "image": {
                                                                "sources": [{ "url": "https://i.ytimg.com/vi/abc123XYZ/hqdefault.jpg", "width": 336 }]
                                                            },
                                                            "overlays": [{
                                                                "thumbnailBottomOverlayViewModel": {
                                                                    "badges": [{ "thumbnailBadgeViewModel": { "text": "3:45" } }]
                                                                }
                                                            }]
                                                        }
                                                    }
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let html = format!("<html><script>var ytInitialData = {payload};</script></html>");
        let parsed = YouTubeService::extract_yt_initial_data(&html).expect("ytInitialData");
        let mut tracks = Vec::new();
        YouTubeService::collect_tracks_from_value(&parsed["contents"], "PL123", "", &mut tracks);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "abc123XYZ");
        assert_eq!(tracks[0].title, "Midnight Track");
        assert_eq!(tracks[0].artist, "Artist A");
        assert_eq!(tracks[0].duration_ms, Some(225_000));
    }
}
