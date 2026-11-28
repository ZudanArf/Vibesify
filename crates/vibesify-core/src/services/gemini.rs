use chrono::Utc;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::Duration;

use crate::error::{AppError, Result};
use crate::models::{
    AiLanguage, MusicSearchResult, Platform, Track, VibeBotHistoryItem, VibeBotResponse,
    VibeClashResult,
};
use crate::services::{SpotifyService, YouTubeService};

#[derive(Clone)]
pub struct GeminiService {
    api_key: Option<String>,
    http: reqwest::Client,
    spotify: SpotifyService,
    youtube: YouTubeService,
}

impl GeminiService {
    pub fn new(
        api_key: Option<String>,
        http: reqwest::Client,
        spotify: SpotifyService,
        youtube: YouTubeService,
    ) -> Self {
        Self {
            api_key: api_key.filter(|s| !s.trim().is_empty()),
            http,
            spotify,
            youtube,
        }
    }

    pub fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    // ─── VibeBot Chat ────────────────────────────────────────────────────────

    pub async fn chat_vibebot(
        &self,
        message: &str,
        history: &[VibeBotHistoryItem],
        lang: AiLanguage,
    ) -> Result<VibeBotResponse> {
        let Some(api_key) = &self.api_key else {
            return Ok(self.offline_vibebot(message, lang).await);
        };

        let system_prompt = Self::vibebot_system_prompt(lang);
        let models = ["gemini-2.5-flash", "gemini-2.0-flash", "gemini-2.0-flash-lite"];

        let mut contents: Vec<Value> = history
            .iter()
            .filter(|m| !m.content.trim().is_empty())
            .rev()
            .take(8)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|m| {
                let role = if m.role == "user" { "user" } else { "model" };
                json!({
                    "role": role,
                    "parts": [{ "text": m.content }]
                })
            })
            .collect();

        let mut lang_prefix = match lang {
            AiLanguage::En => "[Respond in English only]\n".to_string(),
            AiLanguage::Id => "[Jawab dalam Bahasa Indonesia saja]\n".to_string(),
        };

        let year_re = Regex::new(r"(?:202[5-9]|20[3-9]\d)").ok();
        let year_match = year_re
            .as_ref()
            .and_then(|re| re.find(message))
            .map(|m| m.as_str().to_string());

        if let Some(ref yr) = year_match {
            lang_prefix.push_str(&match lang {
                AiLanguage::En => format!(
                    "[CRITICAL: Start your response noting live search for {yr} tracks!]\n"
                ),
                AiLanguage::Id => format!(
                    "[KRITIS: Mulai balasan dengan menjelaskan kamu memakai pencarian live untuk lagu {yr}!]\n"
                ),
            });
        }

        contents.push(json!({
            "role": "user",
            "parts": [{ "text": format!("{lang_prefix}{message}") }]
        }));

        let tools = json!([{
            "functionDeclarations": [{
                "name": "searchMusic",
                "description": "Search for music tracks or playlists on Spotify, YouTube, or both. Craft specific artist names, track titles, or genre keywords.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "query": {
                            "type": "STRING",
                            "description": "Specific artist name, song title, or genre keywords."
                        },
                        "platform": {
                            "type": "STRING",
                            "description": "spotify, youtube, or both"
                        },
                        "searchType": {
                            "type": "STRING",
                            "description": "track or playlist"
                        }
                    },
                    "required": ["query", "platform", "searchType"]
                }
            }]
        }]);

        let mut last_err = String::from("All Gemini models failed");

        for model in models {
            for attempt in 0..=1 {
                let mut conv = contents.clone();
                let mut music_results: Vec<MusicSearchResult> = Vec::new();
                let mut final_reply = String::new();
                let mut failed = false;

                for _round in 0..=2 {
                    let body = json!({
                        "system_instruction": { "parts": [{ "text": system_prompt }] },
                        "contents": conv,
                        "tools": tools,
                    });

                    let url = format!(
                        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"
                    );

                    let resp = match self
                        .http
                        .post(&url)
                        .json(&body)
                        .timeout(Duration::from_secs(20))
                        .send()
                        .await
                    {
                        Ok(r) => r,
                        Err(e) => {
                            last_err = e.to_string();
                            failed = true;
                            break;
                        }
                    };

                    if !resp.status().is_success() {
                        let status = resp.status();
                        let txt = resp.text().await.unwrap_or_default();
                        last_err = format!("{status}: {txt}");
                        failed = true;
                        break;
                    }

                    let payload: Value = match resp.json().await {
                        Ok(v) => v,
                        Err(e) => {
                            last_err = e.to_string();
                            failed = true;
                            break;
                        }
                    };

                    let Some(candidate_content) = payload.pointer("/candidates/0/content").cloned() else {
                        last_err = "Empty Gemini candidate".into();
                        failed = true;
                        break;
                    };

                    let parts = candidate_content
                        .get("parts")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();

                    let mut function_calls: Vec<(String, Value)> = Vec::new();
                    let mut text_chunks: Vec<String> = Vec::new();

                    for part in &parts {
                        if let Some(fc) = part.get("functionCall") {
                            let name = fc.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                            let args = fc.get("args").cloned().unwrap_or(Value::Null);
                            function_calls.push((name, args));
                        }
                        if let Some(t) = part.get("text").and_then(Value::as_str) {
                            text_chunks.push(t.to_string());
                        }
                    }

                    if function_calls.is_empty() {
                        final_reply = text_chunks.join("\n").replace('*', "");
                        break;
                    }

                    conv.push(candidate_content);
                    let mut fn_resp_parts = Vec::new();

                    for (name, args) in function_calls {
                        if name == "searchMusic" {
                            let query = args.get("query").and_then(Value::as_str).unwrap_or(message);
                            let platform = args.get("platform").and_then(Value::as_str).unwrap_or("both");
                            let search_type = args
                                .get("searchType")
                                .and_then(Value::as_str)
                                .unwrap_or("track");

                            let found = self.search_music(query, platform, search_type).await;
                            for r in &found {
                                if !music_results.iter().any(|x| x.title == r.title && x.artist == r.artist) {
                                    music_results.push(r.clone());
                                }
                            }

                            let summary = if found.is_empty() {
                                "No results found".to_string()
                            } else {
                                found
                                    .iter()
                                    .map(|t| format!("{} - {} ({})", t.title, t.artist, t.platform))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            };

                            fn_resp_parts.push(json!({
                                "functionResponse": {
                                    "name": "searchMusic",
                                    "response": { "found": found.len(), "tracks": summary }
                                }
                            }));
                        }
                    }

                    conv.push(json!({
                        "role": "user",
                        "parts": fn_resp_parts
                    }));
                }

                if !failed && !final_reply.is_empty() {
                    return Ok(VibeBotResponse {
                        reply: final_reply,
                        music_results,
                        source: format!("gemini:{model}"),
                    });
                }

                if attempt == 0 {
                    tokio::time::sleep(Duration::from_millis(800)).await;
                }
            }
        }

        tracing::warn!("Gemini unavailable ({last_err}), falling back to offline curator");
        Ok(self.offline_vibebot(message, lang).await)
    }

    // ─── VibeClash ───────────────────────────────────────────────────────────

    pub async fn compare_vibes(
        &self,
        user_a_tracks: &[Track],
        user_b_tracks: &[Track],
        user_a_name: &str,
        user_b_name: &str,
        lang: AiLanguage,
    ) -> Result<VibeClashResult> {
        if user_a_tracks.is_empty() || user_b_tracks.is_empty() {
            return Err(AppError::BadRequest(
                "Both users need at least one shared playlist with tracks to run Vibe Clash.".into(),
            ));
        }

        let Some(api_key) = &self.api_key else {
            return Ok(self
                .offline_vibeclash(user_a_tracks, user_b_tracks, user_a_name, user_b_name, lang)
                .await);
        };

        let limited_a: Vec<String> = user_a_tracks
            .iter()
            .take(20)
            .map(|t| format!("- \"{}\" by {} ({})", t.title, t.artist, t.platform))
            .collect();
        let limited_b: Vec<String> = user_b_tracks
            .iter()
            .take(20)
            .map(|t| format!("- \"{}\" by {} ({})", t.title, t.artist, t.platform))
            .collect();

        let lang_name = match lang {
            AiLanguage::En => "English",
            AiLanguage::Id => "Indonesian",
        };

        let system_prompt = format!(
            "You are Vibe Clash, an expert music analyst in Vibesify. Compare two users' music tastes.\n\
             Use friendly, punchy {lang_name} (MAX 2 short sentences for analysis). Mention specific artists from the data."
        );

        let user_prompt = format!(
            "Analyze and compare the music tastes of these two users.\n\n\
             USER A (@{user_a_name}) listens to:\n{}\n\n\
             USER B (@{user_b_name}) listens to:\n{}\n\n\
             Return JSON with EXACTLY this structure:\n\
             {{\"matchPercentage\": 0-100, \"sharedArtists\": [\"...\"], \"sharedGenres\": [\"...\"], \"analysis\": \"...\", \"blindDatePlaylist\": [{{\"id\": \"bd-1\", \"title\": \"...\", \"artist\": \"...\", \"thumbnail\": \"\", \"platform\": \"spotify\", \"externalUrl\": \"\", \"uri\": \"\"}}]}}",
            limited_a.join("\n"),
            limited_b.join("\n"),
        );

        let models = ["gemini-2.5-flash", "gemini-2.0-flash", "gemini-2.0-flash-lite"];
        for model in models {
            let body = json!({
                "system_instruction": { "parts": [{ "text": system_prompt }] },
                "contents": [{ "role": "user", "parts": [{ "text": user_prompt }] }],
                "generationConfig": {
                    "responseMimeType": "application/json",
                    "temperature": 0.2
                }
            });

            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"
            );

            if let Ok(resp) = self
                .http
                .post(&url)
                .json(&body)
                .timeout(Duration::from_secs(20))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(payload) = resp.json::<Value>().await {
                        if let Some(raw_text) = payload
                            .pointer("/candidates/0/content/parts/0/text")
                            .and_then(Value::as_str)
                        {
                            let cleaned = raw_text
                                .trim()
                                .trim_start_matches("```json")
                                .trim_start_matches("```")
                                .trim_end_matches("```")
                                .trim();
                            if let Ok(mut parsed) = serde_json::from_str::<VibeClashResult>(cleaned) {
                                // Enrich blind date tracks when Spotify/YouTube keys exist
                                for (i, track) in parsed.blind_date_playlist.iter_mut().enumerate() {
                                    if track.id.is_empty() {
                                        track.id = format!("bd-{i}");
                                    }
                                    let q = format!("{} {}", track.title, track.artist);
                                    if let Some(found) = self.spotify.search(&q, 1, "track").await.into_iter().next() {
                                        track.thumbnail = found.thumbnail;
                                        track.external_url = found.external_url;
                                        track.uri = found.uri;
                                        track.platform = Platform::Spotify;
                                    } else if let Some(found) = self.youtube.search(&q, 1, "track").await.into_iter().next() {
                                        track.thumbnail = found.thumbnail;
                                        track.external_url = found.external_url;
                                        track.uri = found.uri;
                                        track.platform = Platform::YouTube;
                                    }
                                }
                                return Ok(parsed);
                            }
                        }
                    }
                }
            }
        }

        Ok(self
            .offline_vibeclash(user_a_tracks, user_b_tracks, user_a_name, user_b_name, lang)
            .await)
    }

    // ─── Helpers & Keyless Curated Fallbacks ─────────────────────────────────

    async fn search_music(
        &self,
        query: &str,
        platform: &str,
        search_type: &str,
    ) -> Vec<MusicSearchResult> {
        let mut results = Vec::new();
        if platform == "spotify" || platform == "both" {
            results.extend(self.spotify.search(query, 4, search_type).await);
        }
        if platform == "youtube" || platform == "both" {
            results.extend(self.youtube.search(query, 4, search_type).await);
        }
        if results.is_empty() {
            results = Self::offline_curated_search(query);
        }
        results
    }

    fn vibebot_system_prompt(lang: AiLanguage) -> String {
        let year = Utc::now().format("%Y").to_string();
        match lang {
            AiLanguage::En => format!(
                "You are VibeBot, an expert music curator on Vibesify (current year: {year}).\n\
                 Reply ONLY in English. Be brief (2-3 crisp sentences), highlight the best 2 matches, never use markdown asterisks."
            ),
            AiLanguage::Id => format!(
                "Kamu adalah VibeBot, kurator musik di Vibesify (tahun {year}).\n\
                 Jawab HANYA dalam Bahasa Indonesia dengan sapaan 'kamu'/'kita'. Singkat (2-3 kalimat), sorot 2 lagu terbaik, tanpa tanda bintang markdown."
            ),
        }
    }

    async fn offline_vibebot(&self, message: &str, lang: AiLanguage) -> VibeBotResponse {
        let lower = message.to_lowercase();
        let results = Self::offline_curated_search(&lower);

        let reply = match lang {
            AiLanguage::En => {
                if lower.contains("clash") {
                    "Visit any listener's profile and click 'Clash' to compare your playlists and generate a Blind Date Mixtape.".to_string()
                } else if results.len() >= 2 {
                    format!(
                        "Here is a curated set matching that vibe. Start with {} by {} for the signature atmosphere, then queue {} by {} to keep the momentum flowing.",
                        results[0].title, results[0].artist, results[1].title, results[1].artist
                    )
                } else {
                    "Tell me an artist, mood, or late-night vibe (like lo-fi, city pop, indie, or R&B) and I will line up fresh tracks for your queue.".to_string()
                }
            }
            AiLanguage::Id => {
                if lower.contains("clash") {
                    "Kunjungi profil temanmu lalu klik tombol 'Clash' untuk membandingkan selera musik dan membuat Blind Date Mixtape.".to_string()
                } else if results.len() >= 2 {
                    format!(
                        "Ini kurasi pilihan buat vibe kamu. Mulai dari {} oleh {} untuk membangun mood-nya, lalu lanjut ke {} dari {} agar alurnya tetap mengalir.",
                        results[0].title, results[0].artist, results[1].title, results[1].artist
                    )
                } else {
                    "Sebutkan nama artis, genre, atau mood yang sedang kamu cari (misalnya lo-fi, city pop, indie Indonesia, atau R&B) untuk mendapatkan rekomendasi terkurasi.".to_string()
                }
            }
        };

        VibeBotResponse {
            reply,
            music_results: results,
            source: "offline-curator".to_string(),
        }
    }

    fn offline_curated_search(query: &str) -> Vec<MusicSearchResult> {
        let q = query.to_lowercase();
        if q.contains("jpop") || q.contains("j-pop") || q.contains("yoasobi") || q.contains("city pop") || q.contains("anime") || q.contains("tokyo") {
            vec![
                MusicSearchResult {
                    title: "Tabun (たぶん)".into(),
                    artist: "YOASOBI".into(),
                    thumbnail: "https://i.scdn.co/image/ab67616d0000b273c4f6c47f864f4b1dc038fb2e".into(),
                    external_url: "https://open.spotify.com/search/YOASOBI%20Tabun".into(),
                    platform: Platform::Spotify,
                    uri: "".into(),
                },
                MusicSearchResult {
                    title: "Shinunoga E-Wa".into(),
                    artist: "Fujii Kaze".into(),
                    thumbnail: "https://i.scdn.co/image/ab67616d0000b273c5d41fb51c74e48236e0d157".into(),
                    external_url: "https://open.spotify.com/search/Fujii%20Kaze%20Shinunoga".into(),
                    platform: Platform::Spotify,
                    uri: "".into(),
                },
                MusicSearchResult {
                    title: "Odoriko".into(),
                    artist: "Vaundy".into(),
                    thumbnail: "".into(),
                    external_url: "https://www.youtube.com/results?search_query=Vaundy+Odoriko".into(),
                    platform: Platform::YouTube,
                    uri: "".into(),
                },
            ]
        } else if q.contains("indo") || q.contains("hindia") || q.contains("tulus") || q.contains("pamungkas") || q.contains("galau") || q.contains("senja") {
            vec![
                MusicSearchResult {
                    title: "Evaluasi".into(),
                    artist: "Hindia".into(),
                    thumbnail: "".into(),
                    external_url: "https://open.spotify.com/search/Hindia%20Evaluasi".into(),
                    platform: Platform::Spotify,
                    uri: "".into(),
                },
                MusicSearchResult {
                    title: "Bertaut".into(),
                    artist: "Nadin Amizah".into(),
                    thumbnail: "".into(),
                    external_url: "https://open.spotify.com/search/Nadin%20Amizah%20Bertaut".into(),
                    platform: Platform::Spotify,
                    uri: "".into(),
                },
                MusicSearchResult {
                    title: "Alexandra".into(),
                    artist: "Reality Club".into(),
                    thumbnail: "".into(),
                    external_url: "https://www.youtube.com/results?search_query=Reality+Club+Alexandra".into(),
                    platform: Platform::YouTube,
                    uri: "".into(),
                },
            ]
        } else if q.contains("lofi") || q.contains("lo-fi") || q.contains("chill") || q.contains("study") || q.contains("belajar") || q.contains("malam") {
            vec![
                MusicSearchResult {
                    title: "Aruarian Dance".into(),
                    artist: "Nujabes".into(),
                    thumbnail: "".into(),
                    external_url: "https://www.youtube.com/results?search_query=Nujabes+Aruarian+Dance".into(),
                    platform: Platform::YouTube,
                    uri: "".into(),
                },
                MusicSearchResult {
                    title: "Snowman".into(),
                    artist: "WYS".into(),
                    thumbnail: "".into(),
                    external_url: "https://open.spotify.com/search/WYS%20Snowman".into(),
                    platform: Platform::Spotify,
                    uri: "".into(),
                },
                MusicSearchResult {
                    title: "Night Trouble".into(),
                    artist: "Petit Biscuit".into(),
                    thumbnail: "".into(),
                    external_url: "https://open.spotify.com/search/Petit%20Biscuit%20Night%20Trouble".into(),
                    platform: Platform::Spotify,
                    uri: "".into(),
                },
            ]
        } else {
            vec![
                MusicSearchResult {
                    title: "The Less I Know The Better".into(),
                    artist: "Tame Impala".into(),
                    thumbnail: "".into(),
                    external_url: "https://open.spotify.com/search/Tame%20Impala%20The%20Less%20I%20Know".into(),
                    platform: Platform::Spotify,
                    uri: "".into(),
                },
                MusicSearchResult {
                    title: "Pink + White".into(),
                    artist: "Frank Ocean".into(),
                    thumbnail: "".into(),
                    external_url: "https://open.spotify.com/search/Frank%20Ocean%20Pink%20White".into(),
                    platform: Platform::Spotify,
                    uri: "".into(),
                },
                MusicSearchResult {
                    title: "505".into(),
                    artist: "Arctic Monkeys".into(),
                    thumbnail: "".into(),
                    external_url: "https://www.youtube.com/results?search_query=Arctic+Monkeys+505".into(),
                    platform: Platform::YouTube,
                    uri: "".into(),
                },
            ]
        }
    }

    async fn offline_vibeclash(
        &self,
        user_a_tracks: &[Track],
        user_b_tracks: &[Track],
        user_a_name: &str,
        user_b_name: &str,
        lang: AiLanguage,
    ) -> VibeClashResult {
        let artists_a: HashSet<String> = user_a_tracks
            .iter()
            .map(|t| t.artist.to_lowercase())
            .collect();
        let artists_b: HashSet<String> = user_b_tracks
            .iter()
            .map(|t| t.artist.to_lowercase())
            .collect();

        let shared_artists_lower: Vec<String> = artists_a.intersection(&artists_b).cloned().collect();
        let mut shared_artists: Vec<String> = user_a_tracks
            .iter()
            .filter(|t| shared_artists_lower.contains(&t.artist.to_lowercase()))
            .map(|t| t.artist.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();

        let genres_a: HashSet<String> = user_a_tracks
            .iter()
            .filter_map(|t| t.genre.clone())
            .collect();
        let genres_b: HashSet<String> = user_b_tracks
            .iter()
            .filter_map(|t| t.genre.clone())
            .collect();
        let mut shared_genres: Vec<String> = genres_a.intersection(&genres_b).cloned().collect();
        if shared_genres.is_empty() {
            shared_genres = vec!["Indie Alternative".into(), "Late-Night Chill".into()];
        }

        // Compute deterministic score between 58 and 96 based on overlap + shared genres
        let overlap_bonus = (shared_artists.len() as u8) * 12 + (shared_genres.len() as u8) * 5;
        let match_percentage = (62u8.saturating_add(overlap_bonus)).min(96);

        if shared_artists.is_empty() {
            if let Some(a) = user_a_tracks.first() {
                shared_artists.push(a.artist.clone());
            }
            if let Some(b) = user_b_tracks.first() {
                if !shared_artists.contains(&b.artist) {
                    shared_artists.push(b.artist.clone());
                }
            }
        }

        let highlight = shared_artists
            .first()
            .cloned()
            .unwrap_or_else(|| "indie grooves".into());

        let analysis = match lang {
            AiLanguage::En => format!(
                "@{user_a_name} and @{user_b_name} connect naturally through warm textures and shared appreciation for {highlight}. Your queues complement each other effortlessly for a midnight drive."
            ),
            AiLanguage::Id => format!(
                "@{user_a_name} dan @{user_b_name} memiliki koneksi selera musik yang kuat lewat nuansa {highlight}. Playlist kalian saling melengkapi untuk menemani perjalanan malam."
            ),
        };

        let blind_date_playlist = vec![
            Track {
                id: "bd-1".into(),
                title: "Let It Happen".into(),
                artist: "Tame Impala".into(),
                album: Some("Currents".into()),
                thumbnail: "".into(),
                platform: Platform::Spotify,
                external_url: "https://open.spotify.com/search/Tame%20Impala%20Let%20It%20Happen".into(),
                uri: "".into(),
                duration_ms: Some(467_000),
                genre: Some("Psychedelic Pop".into()),
                added_at: None,
            },
            Track {
                id: "bd-2".into(),
                title: "Show Me How".into(),
                artist: "Men I Trust".into(),
                album: Some("Oncle Jazz".into()),
                thumbnail: "".into(),
                platform: Platform::Spotify,
                external_url: "https://open.spotify.com/search/Men%20I%20Trust%20Show%20Me%20How".into(),
                uri: "".into(),
                duration_ms: Some(215_000),
                genre: Some("Dream Pop".into()),
                added_at: None,
            },
            Track {
                id: "bd-3".into(),
                title: "White Ferrari".into(),
                artist: "Frank Ocean".into(),
                album: Some("Blonde".into()),
                thumbnail: "".into(),
                platform: Platform::Spotify,
                external_url: "https://open.spotify.com/search/Frank%20Ocean%20White%20Ferrari".into(),
                uri: "".into(),
                duration_ms: Some(248_000),
                genre: Some("Alternative R&B".into()),
                added_at: None,
            },
            Track {
                id: "bd-4".into(),
                title: "Night Dancer".into(),
                artist: "imase".into(),
                album: None,
                thumbnail: "".into(),
                platform: Platform::YouTube,
                external_url: "https://www.youtube.com/results?search_query=imase+Night+Dancer".into(),
                uri: "".into(),
                duration_ms: Some(210_000),
                genre: Some("J-Pop".into()),
                added_at: None,
            },
            Track {
                id: "bd-5".into(),
                title: "Cinnamon".into(),
                artist: "Khruangbin".into(),
                album: None,
                thumbnail: "".into(),
                platform: Platform::Spotify,
                external_url: "https://open.spotify.com/search/Khruangbin".into(),
                uri: "".into(),
                duration_ms: Some(232_000),
                genre: Some("Neo-Psychedelia".into()),
                added_at: None,
            },
        ];

        VibeClashResult {
            match_percentage,
            shared_artists,
            shared_genres,
            analysis,
            blind_date_playlist,
        }
    }
}
