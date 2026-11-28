use std::net::SocketAddr;
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use vibesify_db::InMemoryDatabase;
use vibesify_server::config::AppConfig;
use vibesify_server::routes::build_router;
use vibesify_server::state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::from_filename(".env.local");
    let _ = dotenvy::dotenv();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "vibesify_server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = AppConfig::from_env();
    let db = Arc::new(InMemoryDatabase::empty());
    let state = AppState::new(config.clone(), db);

    let app = build_router(state.clone());
    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;

    tracing::info!("Vibesify v2.0 (Rust + Axum + Askama) listening on http://{addr}");
    tracing::info!(
        "Integrations -> Google OAuth: {}, Spotify API: {}, YouTube API: {}, Gemini AI: {}",
        state.auth.google_oauth_enabled(),
        state.spotify.is_configured(),
        state.youtube.is_configured(),
        state.gemini.is_configured()
    );

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Shutting down Vibesify server cleanly...");
}
