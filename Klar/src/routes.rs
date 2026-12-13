use axum::{
    http::{HeaderValue, Method},
    middleware,
    routing::{get, patch, post},
    Router,
};
use tower_http::cors::{AllowHeaders, CorsLayer};
use tower_http::services::ServeDir;
use tower_http::classify::{ServerErrorsAsFailures, SharedClassifier};
use tower_http::trace::{DefaultOnFailure, DefaultOnResponse, MakeSpan, TraceLayer};
use tracing::Level;

use crate::handlers;
use crate::handlers::auth::AppState;
use crate::rate_limit::{self, RateLimitState};
use axum::extract::DefaultBodyLimit;

/// Build the CORS layer from the CORS_ORIGINS env var.
fn build_cors() -> CorsLayer {
    let origins: Vec<HeaderValue> = std::env::var("CORS_ORIGINS")
        .unwrap_or_else(|_| "http://localhost:5173".to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter_map(|origin| origin.parse::<HeaderValue>().ok())
        .collect();

    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(AllowHeaders::mirror_request())
        .allow_credentials(true)
        // The data export's dated file name; cross-origin scripts only see
        // the headers listed here.
        .expose_headers([axum::http::header::CONTENT_DISPOSITION])
}

/// Span for each request: like tower_http's DefaultMakeSpan, but records
/// only the URI *path*, never the query string. Query strings carry
/// secrets here -- the SSE stream ticket (?ticket=, see notifications.rs)
/// and the email-verification token (/auth/verify?token=) -- and
/// DefaultMakeSpan would write them into the logs on every request.
#[derive(Clone, Copy)]
struct PathOnlyMakeSpan;

impl<B> MakeSpan<B> for PathOnlyMakeSpan {
    fn make_span(&mut self, req: &axum::http::Request<B>) -> tracing::Span {
        tracing::info_span!(
            "request",
            method = %req.method(),
            path = %req.uri().path(),
            version = ?req.version(),
        )
    }
}

/// Build the request/response tracing layer. Every request (method, path,
/// status code and latency) is logged at DEBUG, so it only shows with
/// RUST_LOG=debug (see main.rs log_filter); a 5xx is logged at ERROR, so
/// server failures are always visible even for handlers that don't call
/// tracing:: themselves.
fn build_trace_layer() -> TraceLayer<SharedClassifier<ServerErrorsAsFailures>, PathOnlyMakeSpan> {
    TraceLayer::new_for_http()
        .make_span_with(PathOnlyMakeSpan)
        .on_response(DefaultOnResponse::new().level(Level::DEBUG).latency_unit(tower_http::LatencyUnit::Millis))
        .on_failure(DefaultOnFailure::new().level(Level::ERROR))
}

pub fn create_router(state: AppState) -> Router {
    // ── Rate limiters ───────────────────────────────────────────
    // Auth limit is configurable via AUTH_RATE_LIMIT_PER_MIN (defaults to the
    // production value of 15) so local/test runs that register many users
    // in quick succession don't need to weaken the real production limit.
    let auth_rate_limit: u32 = std::env::var("AUTH_RATE_LIMIT_PER_MIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    let auth_limiter = RateLimitState::new(auth_rate_limit, 60);
    // Likewise GENERAL_RATE_LIMIT_PER_MIN (default 500): in the browser
    // tests every page's API calls come from 127.0.0.1, so parallel tests
    // share one budget.
    let general_rate_limit: u32 = std::env::var("GENERAL_RATE_LIMIT_PER_MIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(500);
    let general_limiter = RateLimitState::new(general_rate_limit, 60);

    // ── Auth routes (strict rate limit) ─────────────────────────
    let auth_routes = Router::new()
        .route("/auth/register", post(handlers::auth::register))
        .route("/auth/login", post(handlers::auth::login))
        .route("/auth/refresh", post(handlers::auth::refresh))
        .route("/auth/logout", post(handlers::auth::logout))
        .route("/auth/verify", get(handlers::auth::verify_email))
        .route("/auth/forgot-password", post(handlers::auth::forgot_password))
        .route("/auth/reset-password", post(handlers::auth::reset_password))
        .route("/auth/resend-verification", post(handlers::auth::resend_verification))
        .route("/auth/locked/resend-link", post(handlers::account_lock::resend_link))
        // Public rights-claim form and its status page: no account needed,
        // so the same strict per-IP limit as the auth routes.
        .route("/rights-claims", post(handlers::rights::create_claim))
        .route("/rights-claims/{claim_id}/status", post(handlers::rights::claim_status))
        .route("/rights-claims/{claim_id}/respond", post(handlers::rights::respond_to_claim))
        // Public notices about illegal content (DSA Art. 16), with or
        // without an account: the same strict limit.
        .route("/notices", post(handlers::notices::create_notice))
        .route("/notices/{notice_id}/status", post(handlers::notices::notice_status))
        // Notices from klar-web/legal-updates, sent by the frontend deploy
        // with LEGAL_UPDATES_TOKEN; the strict limit guards the token.
        .route("/internal/legal-updates", post(handlers::legal_updates::publish_from_deploy))
        .route_layer(middleware::from_fn_with_state(
            auth_limiter,
            rate_limit::rate_limit_middleware,
        ));

    // ── API routes (general rate limit) ─────────────────────────
    let api_routes = Router::new()
        // Public
        .route("/", get(handlers::health::index))
        .route("/health", get(handlers::health::health_check))
        .route("/debug/client-ip", get(handlers::health::debug_client_ip))

        // User search (must be before /users/{username})
        .route("/users/search", get(handlers::users::search_users))

        // Users (public)
        .route("/users/{username}", get(handlers::users::get_user))
        .route("/users/{username}/posts", get(handlers::posts::get_user_posts))
        .route("/users/{username}/stats", get(handlers::follows::get_user_stats))
        .route("/users/{username}/followers", get(handlers::follows::get_followers))
        .route("/users/{username}/following", get(handlers::follows::get_following))

        // Users (auth required)
        .route("/users/me", get(handlers::users::get_me)
            .patch(handlers::users::update_profile)
            .delete(handlers::users::delete_account))
        .route("/users/me/password", patch(handlers::users::change_password))
        .route("/users/me/avatar", post(handlers::users::upload_avatar).delete(handlers::users::delete_avatar))
        .route("/users/me/blocked", get(handlers::blocks::get_blocked_users))
        .route("/users/me/activity/likes", get(handlers::activity::my_likes))
        .route("/users/me/activity/comments", get(handlers::activity::my_comments))
        .route("/users/me/export", get(handlers::users::export_my_data))
        .route("/users/me/personalization", patch(handlers::events::set_personalization))
        .route("/users/me/guide-seen", post(handlers::users::mark_guide_seen))
        .route("/users/me/locale", patch(handlers::users::set_locale))
        .route("/users/me/whats-new-seen", post(handlers::users::mark_whats_new_seen))
        .route("/users/me/standing", get(handlers::standing::my_standing))
        .route("/legal-updates/pending", get(handlers::legal_updates::pending))
        .route("/legal-updates/{update_id}/acknowledge", post(handlers::legal_updates::acknowledge))
        .route("/users/me/keep-account", get(handlers::test_phase::get_keep_account)
            .patch(handlers::test_phase::set_keep_account))
        .route("/users/me/follow-requests", get(handlers::follows::get_follow_requests))
        .route("/users/me/follow-requests/{requester_username}/accept", post(handlers::follows::accept_follow_request))
        .route("/users/me/follow-requests/{requester_username}/reject", post(handlers::follows::reject_follow_request))
        .route("/users/{username}/follow", post(handlers::follows::follow_user)
            .delete(handlers::follows::unfollow_user))
        .route("/users/{username}/block", post(handlers::blocks::block_user)
            .delete(handlers::blocks::unblock_user))

        // Posts
        .route("/posts", post(handlers::posts::create_post))
        .route("/posts/upload", post(handlers::uploads::upload_post)
            .layer(DefaultBodyLimit::max(20 * 1024 * 1024)) // <-- Das hier hinzufügen
        )
        .route("/posts/{post_id}/preview-image", get(handlers::posts::preview_image))
        .route("/posts/{post_id}", get(handlers::posts::get_post)
            .patch(handlers::posts::edit_post)
            .delete(handlers::posts::delete_post))
        .route("/posts/{post_id}/media", get(handlers::uploads::get_post_media))

        // Likes
        .route("/posts/{post_id}/like", post(handlers::likes::toggle_like))
        .route("/posts/{post_id}/likes", get(handlers::likes::get_likes))

        // Comments
        .route("/posts/{post_id}/comments", post(handlers::comments::create_comment)
            .get(handlers::comments::get_comments))
        .route("/posts/{post_id}/comments/{comment_id}",
            patch(handlers::comments::edit_comment)
            .delete(handlers::comments::delete_comment))
        .route("/posts/{post_id}/comments/{comment_id}/like",
            post(handlers::comment_likes::toggle_comment_like))

        // ── Chats ──────────────────────────────────────────────
        .route("/chats", get(handlers::chats::get_conversations))
        .route("/chats/send", post(handlers::chats::send_message))
        .route("/chats/unread-count", get(handlers::chats::get_unread_count))
        .route("/chats/{conversation_id}/messages", get(handlers::chats::get_messages))
        .route("/chats/{conversation_id}/read", patch(handlers::chats::mark_conversation_read))
        .route("/chats/messages/{message_id}", 
            patch(handlers::chats::edit_message)
            .delete(handlers::chats::delete_message))
        .route("/chats/messages/{message_id}/reactions", post(handlers::chats::toggle_reaction))
        // ────────────────────────────────────────────────────────────

        // Feed (auth required)
        .route("/feed", get(handlers::posts::get_feed))
        .route("/feed/discovery", get(handlers::feed::get_global_feed))

        // Notifications
        .route("/notifications", get(handlers::notifications::get_notifications))
        .route("/notifications/stream", get(handlers::notifications::notification_stream))
        .route("/notifications/stream-ticket", post(handlers::notifications::create_stream_ticket))
        .route("/notifications/read", patch(handlers::notifications::mark_read))

        // In-app feedback (bug reports, ideas)
        .route("/feedback", post(handlers::feedback::create_feedback)
            // Up to three screenshots of 10 MB each, plus the text fields.
            .layer(DefaultBodyLimit::max(
                handlers::feedback::MAX_SCREENSHOTS * handlers::feedback::MAX_SCREENSHOT_BYTES + 1024 * 1024,
            )))
        .route("/admin/feedback", get(handlers::feedback::list_feedback))
        .route("/admin/feedback/screenshots/{screenshot_id}", get(handlers::feedback::get_screenshot))
        .route("/admin/feedback/{feedback_id}", patch(handlers::feedback::update_feedback))

        // ── Reporting & moderation ───────────────────────────────
        .route("/reports", post(handlers::reports::create_report))
        .route("/admin/reports", get(handlers::reports::get_reports))
        .route("/admin/reports/closed", get(handlers::reports::closed_reports))
        .route("/admin/reports/{report_id}/dismiss", post(handlers::reports::dismiss_report))
        .route("/admin/reports/{report_id}/remove", post(handlers::reports::remove_reported_content))
        .route("/moderation/decisions", get(handlers::moderation::my_decisions))
        .route("/moderation/decisions/{decision_id}", get(handlers::moderation::get_decision))
        .route("/moderation/decisions/{decision_id}/objection", post(handlers::moderation::object_to_decision))
        .route("/moderation/reports", get(handlers::moderation::my_reports))
        .route("/moderation/reports/{report_id}/recheck", post(handlers::moderation::request_recheck))
        .route("/admin/cases", post(handlers::reports::create_case))
        .route("/admin/attention", get(handlers::moderation::admin_attention))
        .route("/admin/audit-exports", get(handlers::audit_export::list_audit_exports)
            .post(handlers::audit_export::create_audit_export))
        .route("/admin/decisions", get(handlers::moderation::decision_log))
        .route("/admin/users/{username}/profile-removal", post(handlers::profile_moderation::remove_from_profile))
        .route("/admin/moderation", get(handlers::moderation::admin_queue))
        .route("/admin/moderation/decisions/{decision_id}/release", post(handlers::moderation::release_decision))
        .route("/admin/moderation/decisions/{decision_id}/objection", post(handlers::moderation::resolve_objection))
        .route("/admin/rights-claims", get(handlers::rights::list_claims))
        .route("/admin/rights-claims/{claim_id}/triage", post(handlers::rights::triage_claim))
        .route("/admin/rights-claims/{claim_id}/request-evidence", post(handlers::rights::request_evidence))
        .route("/admin/rights-claims/{claim_id}/accept", post(handlers::rights::accept_claim))
        .route("/admin/rights-claims/{claim_id}/decline", post(handlers::rights::decline_claim))
        .route("/admin/legal-updates", get(handlers::legal_updates::list).post(handlers::legal_updates::publish))
        .route("/admin/official-accounts", get(handlers::official_accounts::list))
        .route("/admin/official-accounts/{user_id}/username", post(handlers::official_accounts::rename))
        .route("/admin/review-candidates", get(handlers::account_review::list_candidates))
        .route("/admin/users/{username}/review", post(handlers::account_review::open_review))
        .route("/admin/reviews/{review_id}/decide", post(handlers::account_review::decide_review))
        .route("/admin/locks", get(handlers::account_lock::list_locks))
        .route("/admin/locks/{lock_id}", patch(handlers::account_lock::assess_lock))
        .route("/admin/locks/{lock_id}/unlock", post(handlers::account_lock::unlock_account))
        .route("/admin/users/{username}/lock", post(handlers::account_lock::lock_account))
        .route("/admin/standing", get(handlers::standing::list_standing))
        .route("/admin/report-misuse", get(handlers::report_misuse::list))
        .route("/admin/report-misuse/measure", post(handlers::report_misuse::apply_measure))
        .route("/admin/report-misuse/lift", post(handlers::report_misuse::lift))
        .route("/admin/violations", get(handlers::standing::list_violations))
        .route("/admin/strikes/{strike_id}/open", post(handlers::standing::open_strike))
        .route("/admin/users/{username}/standing", get(handlers::standing::get_user_standing))
        .route("/admin/users/{username}/measures", post(handlers::standing::apply_measure))
        .route("/admin/users/{username}/lift-suspension", post(handlers::standing::lift_suspension))
        .route("/admin/evidence", get(handlers::evidence::list_evidence))
        .route("/admin/evidence/{evidence_id}/open", post(handlers::evidence::open_evidence))
        .route("/admin/evidence/{evidence_id}/files/{file_id}", post(handlers::evidence::get_evidence_file))
        .route("/admin/evidence/{evidence_id}/hold", post(handlers::evidence::set_legal_hold))
        .route("/admin/evidence/{evidence_id}/supplement", post(handlers::evidence::add_supplement))
        .route("/admin/evidence/{evidence_id}/authority-report", post(handlers::evidence::record_authority_report))
        // ────────────────────────────────────────────────────────────

        // Publishing, messaging and reporting need a verified email
        // address (handlers/auth.rs). Runs last, after the suspension check.
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            handlers::auth::enforce_verified_email,
        ))
        // Suspended accounts are read-only (standing.rs). A route_layer, so
        // it sees the matched route template.
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            crate::standing::enforce_suspension,
        ))
        // A session ends at once when its account is locked, deleted or
        // gets a new password (handlers/account_lock.rs). Added after the
        // suspension layer, so it runs before it: a hijacked session ends
        // even while suspended. Both run after the rate limit.
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            handlers::account_lock::enforce_session,
        ))
        .route_layer(middleware::from_fn_with_state(
            general_limiter,
            rate_limit::rate_limit_middleware,
        ));

    // ── Local media serving (dev only) ──────────────────────────
    // Only relevant when STORAGE_PROVIDER=local (see storage.rs's
    // LocalStorage). Production and the S3/Bunny providers serve files
    // straight from the CDN, never through this backend at all, so this
    // route has no effect and isn't mounted otherwise.
    let storage_provider = std::env::var("STORAGE_PROVIDER")
        .unwrap_or_else(|_| "bunny".to_string())
        .to_lowercase();
    let local_media_service = if storage_provider == "local" {
        let dir = std::env::var("LOCAL_STORAGE_DIR").unwrap_or_else(|_| "./uploads".to_string());
        Some(ServeDir::new(dir))
    } else {
        None
    };

    // ── Combine ─────────────────────────────────────────────────
    let mut router = Router::new()
        .merge(auth_routes)
        .merge(api_routes);

    if let Some(service) = local_media_service {
        router = router.nest_service("/media", service);
    }

    router
        // Outermost but for CORS and tracing, so every response, the rate
        // limit's included, is in the request's language (i18n.rs).
        .layer(middleware::from_fn(crate::i18n::negotiate))
        .layer(build_cors())
        .layer(build_trace_layer())
        .with_state(state)
}
