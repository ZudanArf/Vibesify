use chrono::{Duration, Utc};
use std::collections::{HashMap, HashSet};

use vibesify_core::models::{
    Comment, EmojiReaction, FeedItem, FeedItemType, FeedUser, Platform, Playlist, PlaylistOwner,
    Track, User,
};

pub struct SeedDataset {
    pub users: Vec<User>,
    pub feed_items: Vec<FeedItem>,
    pub likes: HashSet<(String, String)>,
    pub reactions: HashSet<(String, String, EmojiReaction)>,
    pub comments: Vec<Comment>,
}

fn cover_svg_data_uri(title: &str, accent_a: &str, accent_b: &str) -> String {
    let encoded_title = title.replace('&', "&amp;").replace('<', "&lt;");
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 300 300'>\
         <defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='1'>\
         <stop offset='0%' stop-color='{accent_a}'/><stop offset='100%' stop-color='{accent_b}'/>\
         </linearGradient></defs>\
         <rect width='300' height='300' fill='#09090b'/>\
         <circle cx='210' cy='90' r='110' fill='url(#g)' opacity='0.55'/>\
         <circle cx='90' cy='220' r='90' fill='url(#g)' opacity='0.28'/>\
         <rect x='24' y='24' width='252' height='252' rx='20' fill='none' stroke='rgba(255,255,255,0.12)'/>\
         <text x='28' y='248' fill='#f4f4f5' font-family='system-ui,sans-serif' font-size='18' font-weight='700'>{encoded_title}</text>\
         </svg>"
    );
    format!("data:image/svg+xml;utf8,{}", url_encode_svg(&svg))
}

fn avatar_svg_data_uri(initials: &str, bg_a: &str, bg_b: &str) -> String {
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 120 120'>\
         <defs><linearGradient id='a' x1='0' y1='0' x2='1' y2='1'>\
         <stop offset='0%' stop-color='{bg_a}'/><stop offset='100%' stop-color='{bg_b}'/>\
         </linearGradient></defs>\
         <rect width='120' height='120' rx='60' fill='url(#a)'/>\
         <text x='60' y='71' text-anchor='middle' fill='#ffffff' font-family='system-ui,sans-serif' font-size='42' font-weight='700'>{initials}</text>\
         </svg>"
    );
    format!("data:image/svg+xml;utf8,{}", url_encode_svg(&svg))
}

fn url_encode_svg(s: &str) -> String {
    s.replace('#', "%23")
        .replace('<', "%3C")
        .replace('>', "%3E")
        .replace('"', "%27")
}

impl SeedDataset {
    pub fn default_demo() -> Self {
        let now = Utc::now();

        let users = vec![
            User {
                id: "user_zudan".into(),
                email: "zudan@vibesify.dev".into(),
                display_name: "zudan".into(),
                display_name_lower: "zudan".into(),
                photo_url: avatar_svg_data_uri("ZU", "#8b5cf6", "#ec4899"),
                bio: Some("Curating late-night city pop, indie rock, and atmospheric lo-fi.".into()),
                spotify_url: Some("https://open.spotify.com/user/vibesify_zudan".into()),
                youtube_url: Some("https://youtube.com/@vibesify".into()),
                connected_platforms: vec![],
                follower_ids: vec!["user_luna".into(), "user_sora".into(), "user_kairo".into()],
                following_ids: vec!["user_luna".into(), "user_sora".into()],
                is_admin: true,
                is_setup_complete: true,
                created_at: now - Duration::days(30),
                updated_at: now - Duration::hours(2),
            },
            User {
                id: "user_luna".into(),
                email: "luna@vibesify.dev".into(),
                display_name: "luna_vibes".into(),
                display_name_lower: "luna_vibes".into(),
                photo_url: avatar_svg_data_uri("LV", "#10b981", "#06b6d4"),
                bio: Some("Dream pop, shoegaze, and rainy midnight drives.".into()),
                spotify_url: Some("https://open.spotify.com/user/luna_vibes".into()),
                youtube_url: None,
                connected_platforms: vec![],
                follower_ids: vec!["user_zudan".into(), "user_nadia".into()],
                following_ids: vec!["user_zudan".into()],
                is_admin: false,
                is_setup_complete: true,
                created_at: now - Duration::days(24),
                updated_at: now - Duration::hours(6),
            },
            User {
                id: "user_sora".into(),
                email: "sora@vibesify.dev".into(),
                display_name: "sora_beats".into(),
                display_name_lower: "sora_beats".into(),
                photo_url: avatar_svg_data_uri("SB", "#f43f5e", "#f97316"),
                bio: Some("Tokyo synthwave, anime OSTs, and YouTube live sessions.".into()),
                spotify_url: None,
                youtube_url: Some("https://youtube.com/@sora_beats".into()),
                connected_platforms: vec![],
                follower_ids: vec!["user_zudan".into()],
                following_ids: vec!["user_zudan".into(), "user_kairo".into()],
                is_admin: false,
                is_setup_complete: true,
                created_at: now - Duration::days(18),
                updated_at: now - Duration::days(1),
            },
            User {
                id: "user_kairo".into(),
                email: "kairo@vibesify.dev".into(),
                display_name: "kairo_wave".into(),
                display_name_lower: "kairo_wave".into(),
                photo_url: avatar_svg_data_uri("KW", "#3b82f6", "#6366f1"),
                bio: Some("Indie Indonesia, alt R&B, and vinyl rips.".into()),
                spotify_url: Some("https://open.spotify.com/user/kairo_wave".into()),
                youtube_url: Some("https://youtube.com/@kairo_wave".into()),
                connected_platforms: vec![],
                follower_ids: vec!["user_sora".into()],
                following_ids: vec!["user_zudan".into()],
                is_admin: false,
                is_setup_complete: true,
                created_at: now - Duration::days(12),
                updated_at: now - Duration::days(2),
            },
            User {
                id: "user_nadia".into(),
                email: "nadia@vibesify.dev".into(),
                display_name: "nadia_indie".into(),
                display_name_lower: "nadia_indie".into(),
                photo_url: avatar_svg_data_uri("NI", "#a855f7", "#6366f1"),
                bio: Some("Acoustic coffeehouse mornings & bedroom pop.".into()),
                spotify_url: Some("https://open.spotify.com/user/nadia_indie".into()),
                youtube_url: None,
                connected_platforms: vec![],
                follower_ids: vec![],
                following_ids: vec!["user_luna".into()],
                is_admin: false,
                is_setup_complete: true,
                created_at: now - Duration::days(7),
                updated_at: now - Duration::hours(12),
            },
        ];

        let mut react_1 = HashMap::new();
        react_1.insert(EmojiReaction::Fire, 14);
        react_1.insert(EmojiReaction::Headphones, 9);
        react_1.insert(EmojiReaction::Sparkles, 6);

        let mut react_2 = HashMap::new();
        react_2.insert(EmojiReaction::PurpleHeart, 11);
        react_2.insert(EmojiReaction::MusicNote, 5);

        let mut react_3 = HashMap::new();
        react_3.insert(EmojiReaction::Fire, 8);
        react_3.insert(EmojiReaction::MusicNote, 7);
        react_3.insert(EmojiReaction::Sparkles, 4);

        let mut react_4 = HashMap::new();
        react_4.insert(EmojiReaction::Headphones, 6);
        react_4.insert(EmojiReaction::PurpleHeart, 4);

        let feed_items = vec![
            FeedItem {
                id: "feed_midnight_tokyo".into(),
                item_type: FeedItemType::Playlist,
                user_id: "user_zudan".into(),
                user: FeedUser {
                    uid: "user_zudan".into(),
                    display_name: "zudan".into(),
                    photo_url: users[0].photo_url.clone(),
                },
                playlist: Some(Playlist {
                    id: "sp_midnight_tokyo".into(),
                    name: "Midnight Neon Drive".into(),
                    description: "Crisp Japanese city pop, synth grooves, and sleek nocturnal R&B for late coding sessions.".into(),
                    thumbnail: cover_svg_data_uri("NEON DRIVE", "#1DB954", "#8b5cf6"),
                    platform: Platform::Spotify,
                    external_url: "https://open.spotify.com/playlist/37i9dQZF1DXd9rSDyQguIk".into(),
                    owner: PlaylistOwner {
                        id: "user_zudan".into(),
                        display_name: "zudan".into(),
                        avatar: Some(users[0].photo_url.clone()),
                        platform: Platform::Spotify,
                    },
                    tracks: vec![
                        Track {
                            id: "t1".into(),
                            title: "Shinunoga E-Wa".into(),
                            artist: "Fujii Kaze".into(),
                            album: Some("HELP EVER HURT NEVER".into()),
                            thumbnail: cover_svg_data_uri("FK", "#1DB954", "#0ea5e9"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Fujii%20Kaze%20Shinunoga%20E-Wa".into(),
                            uri: "spotify:track:1".into(),
                            duration_ms: Some(185_000),
                            genre: Some("J-Pop".into()),
                            added_at: None,
                        },
                        Track {
                            id: "t2".into(),
                            title: "Stay With Me".into(),
                            artist: "Miki Matsubara".into(),
                            album: Some("Pocket Park".into()),
                            thumbnail: cover_svg_data_uri("MM", "#ec4899", "#8b5cf6"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Miki%20Matsubara%20Stay%20With%20Me".into(),
                            uri: "spotify:track:2".into(),
                            duration_ms: Some(312_000),
                            genre: Some("City Pop".into()),
                            added_at: None,
                        },
                        Track {
                            id: "t3".into(),
                            title: "Odoriko".into(),
                            artist: "Vaundy".into(),
                            album: Some("replica".into()),
                            thumbnail: cover_svg_data_uri("VD", "#f59e0b", "#ef4444"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Vaundy%20Odoriko".into(),
                            uri: "spotify:track:3".into(),
                            duration_ms: Some(230_000),
                            genre: Some("J-Pop".into()),
                            added_at: None,
                        },
                        Track {
                            id: "t4".into(),
                            title: "The Less I Know The Better".into(),
                            artist: "Tame Impala".into(),
                            album: Some("Currents".into()),
                            thumbnail: cover_svg_data_uri("TI", "#a855f7", "#3b82f6"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Tame%20Impala%20The%20Less%20I%20Know".into(),
                            uri: "spotify:track:4".into(),
                            duration_ms: Some(216_000),
                            genre: Some("Psychedelic Pop".into()),
                            added_at: None,
                        },
                    ],
                    track_count: 4,
                    created_at: now - Duration::hours(3),
                    updated_at: now - Duration::hours(3),
                }),
                likes_count: 42,
                reactions: react_1,
                comment_count: 2,
                created_at: now - Duration::hours(3),
            },
            FeedItem {
                id: "feed_shoegaze_rain".into(),
                item_type: FeedItemType::Playlist,
                user_id: "user_luna".into(),
                user: FeedUser {
                    uid: "user_luna".into(),
                    display_name: "luna_vibes".into(),
                    photo_url: users[1].photo_url.clone(),
                },
                playlist: Some(Playlist {
                    id: "sp_shoegaze_rain".into(),
                    name: "Velvet & Static".into(),
                    description: "Dreamy guitars, reverb-washed vocals, and warm late-night indie.".into(),
                    thumbnail: cover_svg_data_uri("VELVET", "#a855f7", "#06b6d4"),
                    platform: Platform::Spotify,
                    external_url: "https://open.spotify.com/playlist/37i9dQZF1DX6uhsAfHgXSd".into(),
                    owner: PlaylistOwner {
                        id: "user_luna".into(),
                        display_name: "luna_vibes".into(),
                        avatar: Some(users[1].photo_url.clone()),
                        platform: Platform::Spotify,
                    },
                    tracks: vec![
                        Track {
                            id: "l1".into(),
                            title: "Show Me How".into(),
                            artist: "Men I Trust".into(),
                            album: Some("Oncle Jazz".into()),
                            thumbnail: cover_svg_data_uri("MIT", "#06b6d4", "#8b5cf6"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Men%20I%20Trust%20Show%20Me%20How".into(),
                            uri: "spotify:track:l1".into(),
                            duration_ms: Some(215_000),
                            genre: Some("Dream Pop".into()),
                            added_at: None,
                        },
                        Track {
                            id: "l2".into(),
                            title: "Let It Happen".into(),
                            artist: "Tame Impala".into(),
                            album: Some("Currents".into()),
                            thumbnail: cover_svg_data_uri("TI", "#a855f7", "#ec4899"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Tame%20Impala%20Let%20It%20Happen".into(),
                            uri: "spotify:track:l2".into(),
                            duration_ms: Some(467_000),
                            genre: Some("Psychedelic Pop".into()),
                            added_at: None,
                        },
                        Track {
                            id: "l3".into(),
                            title: "Space Song".into(),
                            artist: "Beach House".into(),
                            album: Some("Depression Cherry".into()),
                            thumbnail: cover_svg_data_uri("BH", "#ec4899", "#ef4444"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Beach%20House%20Space%20Song".into(),
                            uri: "spotify:track:l3".into(),
                            duration_ms: Some(320_000),
                            genre: Some("Dream Pop".into()),
                            added_at: None,
                        },
                    ],
                    track_count: 3,
                    created_at: now - Duration::hours(8),
                    updated_at: now - Duration::hours(8),
                }),
                likes_count: 37,
                reactions: react_2,
                comment_count: 1,
                created_at: now - Duration::hours(8),
            },
            FeedItem {
                id: "feed_yt_lofi_sessions".into(),
                item_type: FeedItemType::Playlist,
                user_id: "user_sora".into(),
                user: FeedUser {
                    uid: "user_sora".into(),
                    display_name: "sora_beats".into(),
                    photo_url: users[2].photo_url.clone(),
                },
                playlist: Some(Playlist {
                    id: "yt_lofi_sessions".into(),
                    name: "Analog Tape & Focus".into(),
                    description: "Rare YouTube live sessions, Nujabes tributes, and instrumental hip-hop beats.".into(),
                    thumbnail: cover_svg_data_uri("ANALOG TAPE", "#FF3B30", "#f97316"),
                    platform: Platform::YouTube,
                    external_url: "https://www.youtube.com/playlist?list=PL6NdkXsPL07KN01gH2vucrHCEyyNmVEx4".into(),
                    owner: PlaylistOwner {
                        id: "user_sora".into(),
                        display_name: "sora_beats".into(),
                        avatar: Some(users[2].photo_url.clone()),
                        platform: Platform::YouTube,
                    },
                    tracks: vec![
                        Track {
                            id: "y1".into(),
                            title: "Aruarian Dance".into(),
                            artist: "Nujabes".into(),
                            album: None,
                            thumbnail: cover_svg_data_uri("NJ", "#f43f5e", "#f59e0b"),
                            platform: Platform::YouTube,
                            external_url: "https://www.youtube.com/results?search_query=Nujabes+Aruarian+Dance".into(),
                            uri: "y1".into(),
                            duration_ms: Some(250_000),
                            genre: Some("Lo-fi".into()),
                            added_at: None,
                        },
                        Track {
                            id: "y2".into(),
                            title: "Tiny Desk Concert (Full Set)".into(),
                            artist: "Khruangbin".into(),
                            album: None,
                            thumbnail: cover_svg_data_uri("KH", "#ef4444", "#8b5cf6"),
                            platform: Platform::YouTube,
                            external_url: "https://www.youtube.com/results?search_query=Khruangbin+Tiny+Desk".into(),
                            uri: "y2".into(),
                            duration_ms: Some(980_000),
                            genre: Some("Neo-Psychedelia".into()),
                            added_at: None,
                        },
                        Track {
                            id: "y3".into(),
                            title: "Midnight Pretenders (Vinyl Mix)".into(),
                            artist: "Tomoko Aran".into(),
                            album: None,
                            thumbnail: cover_svg_data_uri("TA", "#f97316", "#ec4899"),
                            platform: Platform::YouTube,
                            external_url: "https://www.youtube.com/results?search_query=Tomoko+Aran+Midnight+Pretenders".into(),
                            uri: "y3".into(),
                            duration_ms: Some(340_000),
                            genre: Some("City Pop".into()),
                            added_at: None,
                        },
                    ],
                    track_count: 3,
                    created_at: now - Duration::days(1),
                    updated_at: now - Duration::days(1),
                }),
                likes_count: 29,
                reactions: react_3,
                comment_count: 1,
                created_at: now - Duration::days(1),
            },
            FeedItem {
                id: "feed_jakarta_dusk".into(),
                item_type: FeedItemType::Playlist,
                user_id: "user_kairo".into(),
                user: FeedUser {
                    uid: "user_kairo".into(),
                    display_name: "kairo_wave".into(),
                    photo_url: users[3].photo_url.clone(),
                },
                playlist: Some(Playlist {
                    id: "sp_jakarta_dusk".into(),
                    name: "Jakarta Dusk & Indie Cuts".into(),
                    description: "Golden-hour Indonesian indie essentials mixed with smooth alt-R&B.".into(),
                    thumbnail: cover_svg_data_uri("JKT DUSK", "#3b82f6", "#1DB954"),
                    platform: Platform::Spotify,
                    external_url: "https://open.spotify.com/playlist/37i9dQZF1DX0XUsuxWHRQd".into(),
                    owner: PlaylistOwner {
                        id: "user_kairo".into(),
                        display_name: "kairo_wave".into(),
                        avatar: Some(users[3].photo_url.clone()),
                        platform: Platform::Spotify,
                    },
                    tracks: vec![
                        Track {
                            id: "k1".into(),
                            title: "Evaluasi".into(),
                            artist: "Hindia".into(),
                            album: Some("Menari Dengan Bayangan".into()),
                            thumbnail: cover_svg_data_uri("HN", "#3b82f6", "#10b981"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Hindia%20Evaluasi".into(),
                            uri: "spotify:track:k1".into(),
                            duration_ms: Some(196_000),
                            genre: Some("Indie".into()),
                            added_at: None,
                        },
                        Track {
                            id: "k2".into(),
                            title: "Alexandra".into(),
                            artist: "Reality Club".into(),
                            album: Some("What Do You Really Know?".into()),
                            thumbnail: cover_svg_data_uri("RC", "#6366f1", "#ec4899"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Reality%20Club%20Alexandra".into(),
                            uri: "spotify:track:k2".into(),
                            duration_ms: Some(254_000),
                            genre: Some("Indie Rock".into()),
                            added_at: None,
                        },
                        Track {
                            id: "k3".into(),
                            title: "Pink + White".into(),
                            artist: "Frank Ocean".into(),
                            album: Some("Blonde".into()),
                            thumbnail: cover_svg_data_uri("FO", "#10b981", "#3b82f6"),
                            platform: Platform::Spotify,
                            external_url: "https://open.spotify.com/search/Frank%20Ocean%20Pink%20White".into(),
                            uri: "spotify:track:k3".into(),
                            duration_ms: Some(184_000),
                            genre: Some("Alternative R&B".into()),
                            added_at: None,
                        },
                    ],
                    track_count: 3,
                    created_at: now - Duration::days(2),
                    updated_at: now - Duration::days(2),
                }),
                likes_count: 24,
                reactions: react_4,
                comment_count: 0,
                created_at: now - Duration::days(2),
            },
            FeedItem {
                id: "feed_yt_acoustic".into(),
                item_type: FeedItemType::Playlist,
                user_id: "user_nadia".into(),
                user: FeedUser {
                    uid: "user_nadia".into(),
                    display_name: "nadia_indie".into(),
                    photo_url: users[4].photo_url.clone(),
                },
                playlist: Some(Playlist {
                    id: "yt_acoustic".into(),
                    name: "Sunday Morning Acoustics".into(),
                    description: "Stripped-back live studio performances and warm acoustic ballads.".into(),
                    thumbnail: cover_svg_data_uri("ACOUSTIC", "#FF3B30", "#a855f7"),
                    platform: Platform::YouTube,
                    external_url: "https://www.youtube.com/playlist?list=PL4fGSI1pDJn6puJdseH2Rt9sMvt9E2M4i".into(),
                    owner: PlaylistOwner {
                        id: "user_nadia".into(),
                        display_name: "nadia_indie".into(),
                        avatar: Some(users[4].photo_url.clone()),
                        platform: Platform::YouTube,
                    },
                    tracks: vec![
                        Track {
                            id: "n1".into(),
                            title: "Bertaut (Live Studio)".into(),
                            artist: "Nadin Amizah".into(),
                            album: None,
                            thumbnail: cover_svg_data_uri("NA", "#a855f7", "#ec4899"),
                            platform: Platform::YouTube,
                            external_url: "https://www.youtube.com/results?search_query=Nadin+Amizah+Bertaut".into(),
                            uri: "n1".into(),
                            duration_ms: Some(315_000),
                            genre: Some("Folk Pop".into()),
                            added_at: None,
                        },
                        Track {
                            id: "n2".into(),
                            title: "Best Part (Acoustic)".into(),
                            artist: "Daniel Caesar".into(),
                            album: None,
                            thumbnail: cover_svg_data_uri("DC", "#ef4444", "#f59e0b"),
                            platform: Platform::YouTube,
                            external_url: "https://www.youtube.com/results?search_query=Daniel+Caesar+Best+Part".into(),
                            uri: "n2".into(),
                            duration_ms: Some(210_000),
                            genre: Some("R&B".into()),
                            added_at: None,
                        },
                    ],
                    track_count: 2,
                    created_at: now - Duration::days(3),
                    updated_at: now - Duration::days(3),
                }),
                likes_count: 19,
                reactions: HashMap::new(),
                comment_count: 0,
                created_at: now - Duration::days(3),
            },
        ];

        let mut likes = HashSet::new();
        likes.insert(("user_zudan".into(), "feed_shoegaze_rain".into()));
        likes.insert(("user_luna".into(), "feed_midnight_tokyo".into()));

        let mut reactions = HashSet::new();
        reactions.insert(("user_zudan".into(), "feed_shoegaze_rain".into(), EmojiReaction::PurpleHeart));
        reactions.insert(("user_luna".into(), "feed_midnight_tokyo".into(), EmojiReaction::Fire));

        let comments = vec![
            Comment {
                id: "cmt_1".into(),
                feed_item_id: "feed_midnight_tokyo".into(),
                user_id: "user_luna".into(),
                user_name: "luna_vibes".into(),
                user_avatar: users[1].photo_url.clone(),
                content: "Stay With Me -> Odoriko transition hits every single time 🔥".into(),
                created_at: now - Duration::minutes(42),
                updated_at: None,
            },
            Comment {
                id: "cmt_2".into(),
                feed_item_id: "feed_midnight_tokyo".into(),
                user_id: "user_sora".into(),
                user_name: "sora_beats".into(),
                user_avatar: users[2].photo_url.clone(),
                content: "Instant bookmark for midnight coding!".into(),
                created_at: now - Duration::hours(1),
                updated_at: None,
            },
            Comment {
                id: "cmt_3".into(),
                feed_item_id: "feed_shoegaze_rain".into(),
                user_id: "user_zudan".into(),
                user_name: "zudan".into(),
                user_avatar: users[0].photo_url.clone(),
                content: "Men I Trust and Beach House on one playlist = perfection.".into(),
                created_at: now - Duration::hours(4),
                updated_at: None,
            },
            Comment {
                id: "cmt_4".into(),
                feed_item_id: "feed_yt_lofi_sessions".into(),
                user_id: "user_kairo".into(),
                user_name: "kairo_wave".into(),
                user_avatar: users[3].photo_url.clone(),
                content: "That Khruangbin Tiny Desk set is timeless.".into(),
                created_at: now - Duration::hours(10),
                updated_at: None,
            },
        ];

        Self {
            users,
            feed_items,
            likes,
            reactions,
            comments,
        }
    }
}
