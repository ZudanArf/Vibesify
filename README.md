# Vibesify

A minimalist social music platform for discovering, sharing, and comparing **Spotify** and **YouTube** playlists — built as a single-binary full-stack application with **Rust**, **Axum**, **Askama**, and **HTMX**.

> **Project Status:** Vibesify is one of my unfinished personal projects. The core app works end-to-end today, and it remains an active playground that I plan to expand over time (such as adding persistent SQLite/PostgreSQL storage and deeper streaming integrations).

## Preview

![Vibesify live preview](docs/preview.webp)

> Watch or download the Full HD capture (`1920×1080`, 60 fps): [`docs/preview.mp4`](docs/preview.mp4)

## Features

- **Minimalist Feed & Live Explore (`/`, `/explore`)**  
  Browse community-curated playlists in a clean dark-first layout (with light theme support). Filter instantly across **All Platforms**, **Spotify**, or **YouTube**, switch between playlists and individual tracks, sort by **Latest**, **Trending**, or **Top Vibes**, search by title/artist/handle with local recent history chips, and inspect tracklists inline through smooth accordion drawers.
- **Fluid Multi-View Navigation**  
  Primary tabs (`Feed`, `Explore`, `Playlists`, `VibeBot`, `Vibe Clash`) stay pre-hydrated in a smooth horizontal pager with mouse click, trackpad two-finger swipe, touch drag, and `Alt + Arrow` keyboard navigation. Secondary views (`/share`, `/profile`) animate smoothly from the bottom as overlay sheets, backed by a toggleable ambient background video (`/media/active`).
- **Playlist Importer (`/share`)**  
  Paste any public Spotify or YouTube playlist URL to preview cover artwork, track metadata, and tracklists before publishing to the feed. Works both with official API credentials and automatic public playlist scraping when API keys are omitted.
- **Social Interactions & Profiles (`/profile/{username}`)**  
  Like playlists, open the vector reaction picker (**Fire**, **Love**, **Vibe**, **Peak**, **Replay**, **Heavy**), post and delete comments synced live across tabs, follow listeners, and customize public profiles with bio and external Spotify/YouTube links.
- **VibeBot AI Curator (`/vibebot`)**  
  Ask for mood playlists, similar artists, or late-night mixes in English (`EN`) or Indonesian (`ID`), using conversation history, quick starter chips, and structured music recommendation cards. Powered by Google Gemini when configured, with an automatic offline curator fallback.
- **Vibe Clash (`/vibe-clash`)**  
  Compare music taste compatibility between any two listeners, complete with an overall match score, shared vibe highlights, and curated crossover tracks.
- **Two-Step Streamlined Onboarding**  
  Enter a username to sign in and transition directly inside the same modal into profile completion (`Complete Your Profile`), generating a clean monochrome SVG avatar automatically if no photo URL is set.

## Architecture & Workspace

Vibesify compiles frontend styles, client scripts, and vendored HTMX directly into the Rust binary via `rust-embed`, while keeping persistence decoupled behind the async `Database` trait.

| Path | Responsibility |
| :--- | :--- |
| `crates/vibesify-core` | Domain models, `Database` trait (`traits/database.rs`), JWT auth helpers, Spotify / YouTube / Gemini service clients |
| `crates/vibesify-db` | `InMemoryDatabase` implementation (`empty()` at runtime, `seeded()` for isolated tests) |
| `crates/vibesify-server` | Axum router, REST JSON API (`/api/v1/*`), Askama SSR views, HTMX fragment endpoints (`/htmx/*`), embedded static assets |
| `frontend/` | Design system stylesheet (`styles/app.css`), client interactions & transitions (`js/app.js`), vendored `htmx.min.js` |
| `media/` | Ambient background media assets served on `/media/active` |
| `docs/` | Walkthrough preview assets (`preview.webp`, `preview.mp4`) |

By default, `vibesify-server` starts with a fresh, empty `InMemoryDatabase::empty()` (`0` seeded accounts or playlists). Swapping in SQLite or PostgreSQL only requires implementing the `Database` trait in `vibesify-core`.

## Quick Start

### Prerequisites

- **Rust toolchain** (1.85+ recommended)

### Run Locally

```bash
cargo run -p vibesify-server
```

Once compiled, open [http://127.0.0.1:8080](http://127.0.0.1:8080).

All external API integrations are optional during local development — you can sign in immediately with a username, import public playlists, chat with VibeBot, and test Vibe Clash out of the box.

## Configuration

Copy `.env.example` to `.env` (or `.env.local`) and fill in any optional keys you want to enable:

| Variable | Description | Default / Fallback |
| :--- | :--- | :--- |
| `HOST` | Bind address | `127.0.0.1` |
| `PORT` | HTTP listen port | `8080` |
| `RUST_LOG` | Tracing log filter | `vibesify_server=info,tower_http=info` |
| `ENVIRONMENT` | Runtime environment label | `development` |
| `JWT_SECRET` | Secret for signing session JWTs | Auto-generated ephemeral dev secret |
| `ADMIN_USER_IDS` | Comma-separated admin user IDs | Optional |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | Enable Google OAuth login | Built-in username sign-in |
| `SPOTIFY_CLIENT_ID`, `SPOTIFY_CLIENT_SECRET` | Official Spotify Web API lookups | Public Spotify embed/oEmbed scraping |
| `YOUTUBE_API_KEY` | YouTube Data API v3 metadata | Public YouTube HTML tracklist & oEmbed scraping |
| `GEMINI_API_KEY` | Live Gemini responses for VibeBot & Vibe Clash | Deterministic smart curator fallback |
| `BACKGROUND_VIDEO_URL` | External ambient loop URL (or drop a video at `media/bg.mp4`) | Included ambient asset on `/media/active` |

## Docker Deployment

The included multi-stage [`Dockerfile`](Dockerfile) builds the release binary in `rust:1.85-slim` and packages a compact `debian:bookworm-slim` runtime listening on port `8080`:

```bash
docker build -t vibesify .
docker run --rm -p 8080:8080 --env-file .env vibesify
```

## Testing

Run the workspace unit and HTTP integration test suite:

```bash
cargo test --workspace
```
