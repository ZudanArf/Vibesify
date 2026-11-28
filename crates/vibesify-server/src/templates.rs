use askama::Template;
use std::sync::OnceLock;
use vibesify_core::models::{
    Comment, FeedItemView, Platform, Playlist, User, UserPublic, VibeBotResponse, VibeClashResult,
};

static ASSET_VERSION: OnceLock<String> = OnceLock::new();

fn current_asset_version() -> &'static str {
    ASSET_VERSION
        .get_or_init(|| {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(1);
            format!("{secs}")
        })
        .as_str()
}

#[derive(Clone)]
pub struct NavContext {
    pub current_path: String,
    pub current_user: Option<User>,
    pub needs_setup: bool,
}

impl NavContext {
    pub fn from_user(path: impl Into<String>, user: Option<User>) -> Self {
        let needs_setup = user.as_ref().is_some_and(|u| !u.is_setup_complete);
        Self {
            current_path: path.into(),
            current_user: user,
            needs_setup,
        }
    }

    /// Returns whether `href` matches the current route on a path-segment boundary.
    pub fn is_active(&self, href: &str) -> bool {
        let href = href.trim();
        let current = self.current_path.trim();
        if href == "/" {
            current == "/"
        } else if href.is_empty() {
            false
        } else {
            current
                .strip_prefix(href)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        }
    }

    pub fn display_name(&self) -> &str {
        self.current_user
            .as_ref()
            .map(|u| u.display_name.as_str())
            .unwrap_or("Guest")
    }

    pub fn asset_v(&self) -> &'static str {
        current_asset_version()
    }

    pub fn tab_index(&self) -> isize {
        match self.current_path.as_str() {
            "/" => 0,
            "/explore" => 1,
            "/playlist" => 2,
            "/vibebot" => 3,
            "/vibe-clash" => 4,
            _ => -1,
        }
    }
}

#[derive(Template)]
#[template(path = "pages/home.html")]
pub struct HomeTemplate {
    pub nav: NavContext,
    pub trending: Vec<FeedItemView>,
}

#[derive(Template)]
#[template(path = "pages/explore.html")]
pub struct ExploreTemplate {
    pub nav: NavContext,
    pub feed: Vec<FeedItemView>,
    pub matching_users: Vec<UserPublic>,
    pub q: String,
    pub scope: String,
    pub platform: String,
    pub sort: String,
}

#[derive(Template)]
#[template(path = "partials/explore_results.html")]
pub struct ExploreResultsPartial {
    pub feed: Vec<FeedItemView>,
    pub matching_users: Vec<UserPublic>,
    pub q: String,
}

#[derive(Template)]
#[template(path = "partials/playlist_card.html")]
pub struct PlaylistCardPartial {
    pub card: FeedItemView,
}

#[derive(Template)]
#[template(path = "partials/track_list.html")]
pub struct TrackListPartial {
    pub platform: Platform,
    pub tracks: Vec<vibesify_core::models::Track>,
}

#[derive(Template)]
#[template(path = "partials/comments_modal.html")]
pub struct CommentsModalPartial {
    pub nav: NavContext,
    pub feed_item_id: String,
    pub comments: Vec<Comment>,
    pub comment_count: u32,
}

#[derive(Template)]
#[template(path = "partials/user_list_modal.html")]
pub struct UserListModalPartial {
    pub title: String,
    pub users: Vec<UserPublic>,
}

#[derive(Template)]
#[template(path = "pages/share.html")]
pub struct ShareTemplate {
    pub nav: NavContext,
}

#[derive(Template)]
#[template(path = "partials/share_preview.html")]
pub struct SharePreviewPartial {
    pub playlist: Option<Playlist>,
    pub error: Option<String>,
}

impl SharePreviewPartial {
    pub fn playlist_json(&self) -> String {
        self.playlist
            .as_ref()
            .and_then(|p| serde_json::to_string(p).ok())
            .unwrap_or_default()
    }
}

#[derive(Template)]
#[template(path = "partials/share_done.html")]
pub struct ShareDonePartial {
    pub playlist_name: String,
}

#[derive(Template)]
#[template(path = "pages/playlists.html")]
pub struct PlaylistsTemplate {
    pub nav: NavContext,
    pub tab: String,
    pub my_playlists: Vec<FeedItemView>,
    pub liked_playlists: Vec<FeedItemView>,
}

#[derive(Template)]
#[template(path = "pages/profile.html")]
pub struct ProfileTemplate {
    pub nav: NavContext,
    pub profile: Option<UserPublic>,
    pub is_own_profile: bool,
    pub is_following: bool,
    pub playlists: Vec<FeedItemView>,
}

#[derive(Template)]
#[template(path = "pages/profile_edit.html")]
pub struct ProfileEditTemplate {
    pub nav: NavContext,
    pub saved: bool,
    pub error: Option<String>,
}

#[derive(Template)]
#[template(path = "pages/vibebot.html")]
pub struct VibeBotTemplate {
    pub nav: NavContext,
}

#[derive(Template)]
#[template(path = "partials/vibebot_reply.html")]
pub struct VibeBotReplyPartial {
    pub response: VibeBotResponse,
}

#[derive(Template)]
#[template(path = "pages/vibe_clash.html")]
pub struct VibeClashTemplate {
    pub nav: NavContext,
    pub initial_target: String,
    pub suggested_users: Vec<UserPublic>,
}

#[derive(Template)]
#[template(path = "partials/vibe_clash_result.html")]
pub struct VibeClashResultPartial {
    pub result: Option<VibeClashResult>,
    pub error: Option<String>,
    pub user_a_name: String,
    pub user_b_name: String,
}

#[derive(Template)]
#[template(path = "partials/setup_modal_step.html")]
pub struct SetupModalStepPartial {
    pub username: String,
}

impl VibeClashResultPartial {
    pub fn ring_offset(&self) -> String {
        let pct = self
            .result
            .as_ref()
            .map(|r| r.match_percentage as f64)
            .unwrap_or(0.0);
        let offset = 326.7 - (326.7 * pct / 100.0);
        format!("{offset:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::NavContext;

    #[test]
    fn nav_is_active_respects_segment_boundaries_and_whitespace() {
        let home = NavContext::from_user("/", None);
        assert!(home.is_active("/"));
        assert!(home.is_active(" / "));
        assert!(!home.is_active("/explore"));

        let playlist = NavContext::from_user("/playlist", None);
        assert!(playlist.is_active("/playlist"));
        assert!(playlist.is_active(" /playlist"));
        assert!(!playlist.is_active("/"));

        let playlists_other = NavContext::from_user("/playlists", None);
        assert!(!playlists_other.is_active("/playlist"));

        let sub = NavContext::from_user("/profile/zudan", None);
        assert!(sub.is_active("/profile"));
        assert!(!sub.is_active(""));
    }
}
