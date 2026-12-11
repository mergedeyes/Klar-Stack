// Klar
// Copyright (C) 2026  Jan Motulla (mergedeyes)
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published
// by the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

mod alerts;
mod auth;
mod config;
mod db;
mod email;
mod errors;
mod evidence;
mod evidence_crypto;
mod handlers;
mod i18n;
mod media;
mod moderation;
mod models;
mod rate_limit;
mod redis_retry;
mod report_misuse;
mod retention;
mod routes;
mod standing;
mod storage;
mod uptime;
mod utils;
mod validation;

// API-level tests against a real Postgres and Redis; see src/integration_tests/mod.rs.
#[cfg(all(test, feature = "integration-tests"))]
mod integration_tests;

use email::{EmailProvider, EmailService};
use futures::StreamExt;
use handlers::auth::AppState;
use crate::storage::{CdnPurger, EvidenceStorage, Storage};
use tokio::sync::broadcast;

/// What gets logged: startup, background jobs, moderation and other audit
/// events at INFO, plus every warning and error. Single requests and
/// routine user activity are DEBUG, so the logs stay readable; set RUST_LOG
/// (e.g. `RUST_LOG=debug`, or `info,tower_http=debug` for just the
/// requests) to see them while debugging. Postgres notices such as
/// "relation already exists, skipping" from idempotent DDL are only shown
/// when they're warnings.
fn log_filter() -> tracing_subscriber::EnvFilter {
    const DEFAULT: &str = "info,sqlx::postgres::notice=warn";
    let directives = std::env::var("RUST_LOG").ok().filter(|v| !v.trim().is_empty());
    tracing_subscriber::EnvFilter::try_new(directives.as_deref().unwrap_or(DEFAULT)).unwrap_or_else(|e| {
        eprintln!("Invalid RUST_LOG ({e}), using \"{DEFAULT}\"");
        tracing_subscriber::EnvFilter::new(DEFAULT)
    })
}

#[tokio::main]
async fn main() {
    eprintln!("=== KLAR BACKEND: main() started ===");
    // Colors only on a real terminal: in the Bunny log viewer the ANSI
    // escape codes show up as literal "[2m…[0m" noise around every field.
    // Bunny runs the container with a TTY attached, so the terminal check
    // alone isn't enough; NO_COLOR (https://no-color.org, set in the
    // Dockerfile) turns colors off regardless.
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    tracing_subscriber::fmt()
        .with_ansi(!no_color && std::io::IsTerminal::is_terminal(&std::io::stdout()))
        .with_env_filter(log_filter())
        .init();
    dotenvy::dotenv().ok();

    let config = config::Config::from_env();

    let pool = db::create_pool(&config.database_url).await;
    tracing::info!("Connected to database");

    db::run_migrations(&pool).await;
    tracing::info!("Migrations complete");

    // Initialize Storage
    let storage = Storage::new().await;
    // Storage::new() itself already logs which backend it picked (local
    // disk vs S3/Bunny) and any provider-specific detail — this line used
    // to hardcode "Cloud storage client connected" regardless of that,
    // which was flatly wrong for STORAGE_PROVIDER=local (no network call
    // happens there at all).
    tracing::info!("Storage backend initialized");
    let evidence_storage = EvidenceStorage::new().await;

    // Email service
    let provider: EmailProvider = std::env::var("EMAIL_PROVIDER")
        .expect("EMAIL_PROVIDER missing")
        .parse()
        .expect("Invalid EMAIL_PROVIDER");

    let email = EmailService::new(
        provider,
        &config.smtp_host,
        config.smtp_port,
        &config.smtp_from,
        config.smtp_pass.as_deref(),
        &config.base_url,
    )
    // Replies to noreply@ reach the contact inbox (empty: no Reply-To).
    .with_reply_to(&std::env::var("EMAIL_REPLY_TO").unwrap_or_else(|_| "kontakt@klarsocial.eu".to_string()));
    tracing::info!("Email service ready (SMTP: {}:{})", config.smtp_host, config.smtp_port);

    let addr = config.addr();

    // Redis client — backs the cross-replica notification pub/sub. The
    // `redis::Client` itself is cheap and just holds connection info; the
    // ConnectionManager below is the thing that actually maintains (and
    // auto-reconnects) a connection, and is what gets cloned into AppState
    // for PUBLISHing.
    let redis_client = redis::Client::open(config.redis_url.clone())
        .expect("Invalid REDIS_URL");
    // Valkey runs as a container next to this one and may not accept
    // connections yet when both start together, so give it half a minute
    // before giving up (and letting Bunny restart us).
    let mut attempt = 1;
    let redis_conn_manager = loop {
        match redis_client.get_connection_manager().await {
            Ok(manager) => break manager,
            Err(e) if attempt < 30 => {
                if attempt == 1 {
                    tracing::warn!("Redis not reachable yet ({}), retrying for 30 s", e);
                }
                attempt += 1;
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
            Err(e) => panic!("Failed to connect to Redis (check REDIS_URL): {e}"),
        }
    };
    tracing::info!("Connected to Redis");

    // Local, in-process broadcast channel — every replica has its own.
    // SSE handlers subscribe to this directly. Nothing publishes into it
    // except the Redis subscriber task spawned below, so every replica
    // (including the one that originally handled the triggering request)
    // delivers via the exact same path.
    let (notification_tx, _) = broadcast::channel(100);

    // Background task: SUBSCRIBE to the shared Redis channel forever, and
    // re-broadcast every message received into this replica's local
    // channel. Reconnects with a short backoff if the Redis connection
    // drops, rather than silently going deaf.
    {
        let redis_client = redis_client.clone();
        let notification_tx = notification_tx.clone();
        tokio::spawn(async move {
            loop {
                match redis_client.get_async_pubsub().await {
                    Ok(mut pubsub) => {
                        if let Err(e) = pubsub
                            .subscribe(handlers::notifications::NOTIFICATION_CHANNEL)
                            .await
                        {
                            tracing::error!("Failed to subscribe to Redis notifications channel: {}", e);
                            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                            continue;
                        }
                        tracing::info!("Subscribed to Redis channel '{}'", handlers::notifications::NOTIFICATION_CHANNEL);

                        let mut stream = pubsub.on_message();
                        while let Some(msg) = stream.next().await {
                            let payload: String = match msg.get_payload() {
                                Ok(p) => p,
                                Err(e) => {
                                    tracing::error!("Bad Redis pub/sub payload: {}", e);
                                    continue;
                                }
                            };
                            match serde_json::from_str::<handlers::notifications::NotificationEvent>(&payload) {
                                Ok(event) => {
                                    // No subscribers on this replica right now is
                                    // fine and common — send() erroring just means
                                    // that, not a real failure.
                                    let _ = notification_tx.send(event);
                                }
                                Err(e) => tracing::error!("Failed to deserialize notification event: {}", e),
                            }
                        }

                        tracing::warn!("Redis pub/sub stream ended unexpectedly, reconnecting...");
                    }
                    Err(e) => {
                        tracing::error!("Failed to open Redis pub/sub connection: {}", e);
                    }
                }
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
        });
    }

    let state = AppState {
        db: pool,
        jwt_secret: config.jwt_secret,
        storage,
        cdn: CdnPurger::new(),
        evidence: evidence_storage,
        email,
        notification_tx,
        redis: redis_conn_manager,
    };

    handlers::rights::spawn_cleanup(state.db.clone());
    evidence::spawn_sweeper(state.clone());
    standing::spawn_sweeper(state.clone());
    handlers::legal_updates::spawn_sweeper(state.clone());
    handlers::feedback::spawn_cleanup(state.clone());
    retention::spawn(state.clone());
    alerts::spawn(state.clone());
    uptime::spawn(state.clone());

    let app = routes::create_router(state);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind to address");
    // Logged once the port is actually bound, so it means what it says.
    tracing::info!("Server running on http://{}", addr);

    // into_make_service_with_connect_info gives middleware access to the
    // client's socket address (used by rate_limit for per-IP tracking)
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .expect("Server failed");
}
