//! Admin side of misuse of the reporting channels (report_misuse.rs has the
//! rules): the list of reporters with manifestly unfounded reports, and the
//! measures against them.

use axum::{extract::State, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::errors::AppError;
use crate::handlers::auth::AppState;
use crate::handlers::reports::require_admin;
use crate::report_misuse::{self, Measure, Record, Reporter};
use crate::utils::DbResultExt;

const EXPLANATION_MAX: usize = 2000;
const NOTE_MAX: usize = 1000;

#[derive(Serialize)]
pub struct MisuseEntry {
    /// Exactly one of the account (with its username) or the email address
    /// of someone who used the public forms.
    pub user_id: Option<Uuid>,
    pub username: Option<String>,
    pub email: Option<String>,
    pub record: Record,
}

/// GET /admin/report-misuse (admin only) -- everyone with at least
/// WARN_AT manifestly unfounded reports in the window, or a running
/// suspension, with the suggested measure. Most unfounded first.
pub async fn list(State(state): State<AppState>, auth: AuthUser) -> Result<Json<Vec<MisuseEntry>>, AppError> {
    require_admin(&state.db, &auth).await?;
    let mut conn = state.db.acquire().await.db_err("Database error")?;

    let accounts = sqlx::query_as::<_, (Uuid, String)>(
        r#"
        SELECT u.id, u.username FROM users u
        WHERE u.reports_suspended_until > NOW()
           OR u.id IN (SELECT COALESCE(r.reporter_id, n.notifier_user_id)
                       FROM reports r LEFT JOIN content_notices n ON n.id = r.notice_id
                       WHERE r.manifestly_unfounded AND r.reviewed_at > NOW() - make_interval(days => $1))
        "#,
    )
    .bind(report_misuse::WINDOW_DAYS)
    .fetch_all(&mut *conn)
    .await
    .db_err("Database error")?;

    let emails = sqlx::query_scalar::<_, String>(
        r#"
        SELECT LOWER(n.notifier_email) FROM reports r JOIN content_notices n ON n.id = r.notice_id
        WHERE r.manifestly_unfounded AND n.notifier_email IS NOT NULL
          AND r.reviewed_at > NOW() - make_interval(days => $1)
        UNION
        SELECT LOWER(claimant_email) FROM rights_claims
        WHERE manifestly_unfounded AND decided_at > NOW() - make_interval(days => $1)
        UNION
        SELECT LOWER(email) FROM notifier_measures WHERE lifted_at IS NULL AND suspended_until > NOW()
        "#,
    )
    .bind(report_misuse::WINDOW_DAYS)
    .fetch_all(&mut *conn)
    .await
    .db_err("Database error")?;

    let mut entries = Vec::new();
    for (user_id, username) in accounts {
        let record = report_misuse::record(&mut conn, Reporter::Account(user_id)).await?;
        if record.notable() {
            entries.push(MisuseEntry { user_id: Some(user_id), username: Some(username), email: None, record });
        }
    }
    for email in emails {
        let record = report_misuse::record(&mut conn, Reporter::Email(&email)).await?;
        if record.notable() {
            entries.push(MisuseEntry { user_id: None, username: None, email: Some(email), record });
        }
    }
    entries.sort_by_key(|e| std::cmp::Reverse(e.record.unfounded));
    Ok(Json(entries))
}

#[derive(Deserialize)]
pub struct MeasureRequest {
    pub user_id: Option<Uuid>,
    pub email: Option<String>,
    /// "warning" or "suspension".
    pub measure: String,
    /// Added to the statement, for the person to read.
    pub explanation: Option<String>,
}

fn reporter_of(user_id: Option<Uuid>, email: &Option<String>) -> Result<Reporter<'_>, AppError> {
    match (user_id, email.as_deref().map(str::trim).filter(|e| !e.is_empty())) {
        (Some(user_id), None) => Ok(Reporter::Account(user_id)),
        (None, Some(email)) => Ok(Reporter::Email(email)),
        _ => Err(AppError::bad_request("Give either an account or an email address")),
    }
}

/// POST /admin/report-misuse/measure (admin only) -- warns a reporter, or
/// suspends their reports for SUSPENSION_DAYS. The admin decides (Art.
/// 23(3) DSA); the guard rails only keep a measure from going without its
/// basis: a warning needs a manifestly unfounded report, a suspension a
/// warning in force and another one since.
pub async fn apply_measure(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<MeasureRequest>,
) -> Result<StatusCode, AppError> {
    require_admin(&state.db, &auth).await?;
    let measure = Measure::parse(&input.measure).ok_or_else(|| AppError::bad_request("Invalid measure"))?;
    let explanation = input.explanation.as_deref().map(str::trim).filter(|e| !e.is_empty());
    if explanation.is_some_and(|e| e.chars().count() > EXPLANATION_MAX) {
        return Err(AppError::bad_request(format!("The explanation must be under {} characters", EXPLANATION_MAX)));
    }
    let reporter = reporter_of(input.user_id, &input.email)?;

    let mut tx = state.db.begin().await.db_err("Database error")?;
    // Locks the account (or, for an address, its measures), so two admins
    // deciding at once serialize.
    match reporter {
        Reporter::Account(user_id) => {
            if user_id == auth.user_id {
                return Err(AppError::bad_request("You can't take a measure against your own account"));
            }
            sqlx::query_scalar::<_, i32>("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
                .bind(user_id)
                .fetch_optional(&mut *tx)
                .await
                .db_err("Database error")?
                .ok_or_else(|| AppError::not_found("Account not found"))?;
        }
        Reporter::Email(email) => {
            sqlx::query("SELECT pg_advisory_xact_lock(hashtext(LOWER($1)))")
                .bind(email)
                .execute(&mut *tx)
                .await
                .db_err("Database error")?;
        }
    }

    let rec = report_misuse::record(&mut tx, reporter).await?;
    if rec.suspended_until.is_some() {
        return Err(AppError::conflict("Their reports are already suspended"));
    }
    match measure {
        Measure::Warning if rec.unfounded == 0 => {
            return Err(AppError::conflict("A warning needs at least one manifestly unfounded report in the last 30 days"))
        }
        Measure::Warning if rec.warned_at.is_some() => return Err(AppError::conflict("They already have a warning in force")),
        Measure::Suspension if rec.warned_at.is_none() => {
            return Err(AppError::conflict("A suspension needs a prior warning (Art. 23(2) DSA)"))
        }
        Measure::Suspension if rec.unfounded_since_warning == 0 => {
            return Err(AppError::conflict("No manifestly unfounded report since the warning"))
        }
        _ => {}
    }

    match reporter {
        Reporter::Account(user_id) => {
            let notices = report_misuse::measure_account(&mut tx, user_id, measure, &rec, explanation, auth.user_id).await?;
            tx.commit().await.db_err("Database error")?;
            notices.send(&state).await;
        }
        Reporter::Email(email) => {
            let statement = report_misuse::measure_email(&mut tx, email, measure, &rec, explanation, auth.user_id).await?;
            tx.commit().await.db_err("Database error")?;
            // In the background like the other emails to people who use the
            // public forms; a failure is logged for following up by hand.
            let (state, email) = (state.clone(), email.to_string());
            tokio::spawn(async move {
                if let Err(e) = state.email.send_report_misuse_notice(&email, measure, &statement).await {
                    tracing::error!("Report misuse statement email failed: {}", e.0);
                }
            });
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct LiftRequest {
    pub user_id: Option<Uuid>,
    pub email: Option<String>,
    /// Why it ends early. Internal.
    pub note: String,
}

/// POST /admin/report-misuse/lift (admin only) -- ends a suspension early.
pub async fn lift(State(state): State<AppState>, auth: AuthUser, Json(input): Json<LiftRequest>) -> Result<StatusCode, AppError> {
    require_admin(&state.db, &auth).await?;
    let note = input.note.trim();
    if note.is_empty() || note.chars().count() > NOTE_MAX {
        return Err(AppError::bad_request(format!("A note (under {} characters) is required", NOTE_MAX)));
    }
    let mut tx = state.db.begin().await.db_err("Database error")?;
    match reporter_of(input.user_id, &input.email)? {
        Reporter::Account(user_id) => {
            let decision_id = report_misuse::lift_account_suspension(&mut tx, user_id, auth.user_id)
                .await?
                .ok_or_else(|| AppError::conflict("Their reports aren't suspended"))?;
            // The statement page shows the suspension as lifted.
            let notices = crate::moderation::notify_decision_changed(&mut tx, decision_id, user_id).await?;
            tx.commit().await.db_err("Database error")?;
            notices.send(&state).await;
            tracing::info!("Report suspension {} of user {} lifted by admin {}: {}", decision_id, user_id, auth.user_id, note);
        }
        Reporter::Email(email) => {
            if report_misuse::lift_email(&mut tx, email, auth.user_id, note).await? == 0 {
                return Err(AppError::conflict("Their reports aren't suspended"));
            }
            tx.commit().await.db_err("Database error")?;
            tracing::info!("Report suspension of a notifier email lifted by admin {}", auth.user_id);
        }
    }
    Ok(StatusCode::NO_CONTENT)
}
