//! Misuse of the reporting channels (DSA Art. 23(2)-(4)).
//!
//! An admin who dismisses a report (or declines a rights claim) can mark it
//! as manifestly unfounded: no violation, and none it could recognisably
//! have shown. Only those count here; a report filed in good faith that
//! simply found nothing never does.
//!
//! The counts lead to a suggestion, never to an automatic measure: Art.
//! 23(3) asks for a case-by-case assessment (how many, what share, how
//! grave, with what intent), so an admin sees the numbers and decides. Two
//! manifestly unfounded reports in 30 days suggest a warning; a third,
//! after a warning, suggests suspending the person's reports for 30 days.
//! A suspension needs a prior warning (Art. 23(2)).
//!
//! While suspended, reports are refused, except those about child sexual
//! abuse material and terrorism: they still reach the queue, without any
//! automatic restriction, because missing a real one weighs more than the
//! extra review. Everything else on Klar stays usable.
//!
//! Accounts get the measure as a moderation decision (statement of reasons
//! in the app and by email, objection on the statement page). People who
//! only use the public forms are identified by their email address and get
//! the statement by email; their objection comes back by email
//! (notifier_measures).
//!
//! ⚖️ Thresholds, the 30-day suspension, the exemption for CSAM and
//! terrorism, and the email-based objection pending legal review.

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::errors::AppError;
use crate::moderation::PendingNotices;
use crate::utils::DbResultExt;

/// The window the counts look back over.
pub const WINDOW_DAYS: i32 = 30;
/// Manifestly unfounded reports in the window that suggest a warning.
pub const WARN_AT: i64 = 2;
/// ... and, after a warning, a suspension.
pub const SUSPEND_AT: i64 = 3;
pub const SUSPENSION_DAYS: i64 = 30;
/// A warning older than this no longer counts as the prior warning a
/// suspension needs; the person starts over with a warning.
pub const WARNING_VALID_DAYS: i32 = 180;

/// The ground every statement cites.
pub const GROUND: &str = "Nutzungsbedingungen Abschnitt 5 (Missbrauch der Meldewege); Art. 23 Digital Services Act";

/// Who filed the reports: an account (in-app reports, and public notices
/// sent while signed in) or an email address (public notices and rights
/// claims).
#[derive(Clone, Copy, Debug)]
pub enum Reporter<'a> {
    Account(Uuid),
    Email(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    Warning,
    Suspension,
}

impl Measure {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "warning" => Some(Self::Warning),
            "suspension" => Some(Self::Suspension),
            _ => None,
        }
    }
}

/// What the admin weighs (Art. 23(3)): the counts in the window, the
/// current warning and suspension, and the suggestion that follows.
#[derive(Clone, Debug, Serialize)]
pub struct Record {
    pub unfounded: i64,
    pub total: i64,
    /// Manifestly unfounded reports decided after the current warning.
    pub unfounded_since_warning: i64,
    pub warned_at: Option<DateTime<Utc>>,
    pub suspended_until: Option<DateTime<Utc>>,
    pub suggestion: Option<Measure>,
}

impl Record {
    /// Whether this record is worth the admin's attention in the list.
    pub fn notable(&self) -> bool {
        self.unfounded >= WARN_AT || self.suspended_until.is_some()
    }
}

fn suggest(unfounded: i64, since_warning: i64, warned: bool, suspended: bool) -> Option<Measure> {
    if suspended {
        None
    } else if warned && unfounded >= SUSPEND_AT && since_warning >= 1 {
        Some(Measure::Suspension)
    } else if !warned && unfounded >= WARN_AT {
        Some(Measure::Warning)
    } else {
        None
    }
}

/// The reporter's record right now.
pub async fn record(conn: &mut PgConnection, reporter: Reporter<'_>) -> Result<Record, AppError> {
    let (warned_at, suspended_until) = current_measures(conn, reporter).await?;
    let (unfounded, total, since_warning) = match reporter {
        Reporter::Account(user_id) => sqlx::query_as::<_, (i64, i64, i64)>(
            r#"
            SELECT
                COUNT(*) FILTER (WHERE r.manifestly_unfounded AND r.reviewed_at > NOW() - make_interval(days => $2)),
                COUNT(*) FILTER (WHERE r.created_at > NOW() - make_interval(days => $2)),
                COUNT(*) FILTER (WHERE r.manifestly_unfounded AND $3::timestamptz IS NOT NULL AND r.reviewed_at > $3)
            FROM reports r
            LEFT JOIN content_notices n ON n.id = r.notice_id
            WHERE r.reporter_id = $1 OR n.notifier_user_id = $1
            "#,
        )
        .bind(user_id)
        .bind(WINDOW_DAYS)
        .bind(warned_at)
        .fetch_one(&mut *conn)
        .await
        .db_err("Database error")?,
        Reporter::Email(email) => sqlx::query_as::<_, (i64, i64, i64)>(
            r#"
            WITH filed AS (
                SELECT r.manifestly_unfounded AS unfounded, r.reviewed_at AS decided_at, r.created_at
                FROM reports r JOIN content_notices n ON n.id = r.notice_id
                WHERE LOWER(n.notifier_email) = LOWER($1)
                UNION ALL
                SELECT manifestly_unfounded, decided_at, created_at
                FROM rights_claims WHERE LOWER(claimant_email) = LOWER($1)
            )
            SELECT
                COUNT(*) FILTER (WHERE unfounded AND decided_at > NOW() - make_interval(days => $2)),
                COUNT(*) FILTER (WHERE created_at > NOW() - make_interval(days => $2)),
                COUNT(*) FILTER (WHERE unfounded AND $3::timestamptz IS NOT NULL AND decided_at > $3)
            FROM filed
            "#,
        )
        .bind(email)
        .bind(WINDOW_DAYS)
        .bind(warned_at)
        .fetch_one(&mut *conn)
        .await
        .db_err("Database error")?,
    };
    Ok(Record {
        unfounded,
        total,
        unfounded_since_warning: since_warning,
        warned_at,
        suspended_until,
        suggestion: suggest(unfounded, since_warning, warned_at.is_some(), suspended_until.is_some()),
    })
}

/// The warning still in force (not lifted by an objection, not older than
/// WARNING_VALID_DAYS) and the end of a running suspension.
async fn current_measures(
    conn: &mut PgConnection,
    reporter: Reporter<'_>,
) -> Result<(Option<DateTime<Utc>>, Option<DateTime<Utc>>), AppError> {
    match reporter {
        Reporter::Account(user_id) => sqlx::query_as::<_, (Option<DateTime<Utc>>, Option<DateTime<Utc>>)>(
            r#"
            SELECT
                (SELECT MAX(d.created_at) FROM moderation_decisions d
                 WHERE d.target_type = 'user' AND d.target_id = $1 AND d.restriction = 'reports_warning'
                   AND d.lifted_at IS NULL AND d.created_at > NOW() - make_interval(days => $2)),
                (SELECT u.reports_suspended_until FROM users u
                 WHERE u.id = $1 AND u.reports_suspended_until > NOW())
            "#,
        )
        .bind(user_id)
        .bind(WARNING_VALID_DAYS)
        .fetch_one(&mut *conn)
        .await
        .db_err("Database error"),
        Reporter::Email(email) => sqlx::query_as::<_, (Option<DateTime<Utc>>, Option<DateTime<Utc>>)>(
            r#"
            SELECT
                MAX(created_at) FILTER (WHERE measure = 'warning' AND created_at > NOW() - make_interval(days => $2)),
                MAX(suspended_until) FILTER (WHERE measure = 'suspension' AND suspended_until > NOW())
            FROM notifier_measures
            WHERE LOWER(email) = LOWER($1) AND lifted_at IS NULL
            "#,
        )
        .bind(email)
        .bind(WARNING_VALID_DAYS)
        .fetch_one(&mut *conn)
        .await
        .db_err("Database error"),
    }
}

/// Reports about these still reach the queue during a suspension.
pub fn exempt(reason: &str) -> bool {
    matches!(reason, "csam" | "terrorism")
}

/// Until when the reporter's reports are suspended, if they are.
pub async fn suspended_until(conn: &mut PgConnection, reporter: Reporter<'_>) -> Result<Option<DateTime<Utc>>, AppError> {
    Ok(current_measures(conn, reporter).await?.1)
}

/// The refusal while suspended.
pub fn suspended_error(until: DateTime<Utc>) -> AppError {
    AppError::forbidden(format!(
        "Your reports are suspended until {} because several of them were manifestly unfounded. Reports of child \
         sexual abuse material or terrorism still reach us.",
        until.format("%Y-%m-%d %H:%M UTC")
    ))
}

/// Refuses a report while the reporter is suspended, unless its reason is
/// exempt. Returns whether the reporter is suspended (then an exempt report
/// goes ahead, but without automatic restrictions).
pub async fn check(conn: &mut PgConnection, reporter: Reporter<'_>, reason: &str) -> Result<bool, AppError> {
    match suspended_until(conn, reporter).await? {
        Some(until) if !exempt(reason) => Err(suspended_error(until)),
        Some(_) => Ok(true),
        None => Ok(false),
    }
}

fn date_de(at: DateTime<Utc>) -> String {
    at.format("%d.%m.%Y").to_string()
}

/// The statement, in German like every other one.
pub fn statement(measure: Measure, rec: &Record, explanation: Option<&str>, until: Option<DateTime<Utc>>) -> String {
    let mut parts = Vec::new();
    match measure {
        Measure::Warning => parts.push(format!(
            "Von deinen Meldungen der letzten {} Tage hat unser Team {} als offensichtlich unbegründet eingestuft: Sie \
             betrafen nichts, was gegen das Gesetz oder unsere Nutzungsbedingungen verstößt, und das war auch ohne \
             nähere Prüfung erkennbar. Insgesamt hast du in dieser Zeit {} Meldungen abgegeben.",
            WINDOW_DAYS, rec.unfounded, rec.total
        )),
        Measure::Suspension => parts.push(format!(
            "Trotz unserer Verwarnung{} hat unser Team weitere Meldungen von dir als offensichtlich unbegründet \
             eingestuft, in den letzten {} Tagen {} von insgesamt {}.",
            rec.warned_at.map(|at| format!(" vom {}", date_de(at))).unwrap_or_default(),
            WINDOW_DAYS,
            rec.unfounded,
            rec.total
        )),
    }
    if let Some(explanation) = explanation.map(str::trim).filter(|e| !e.is_empty()) {
        parts.push(explanation.to_string());
    }
    parts.push(match (measure, until) {
        (Measure::Suspension, Some(until)) => format!(
            "Deshalb bearbeiten wir deine Meldungen bis zum {} nicht. Meldungen wegen Darstellungen sexuellen \
             Missbrauchs von Minderjährigen oder wegen Terrorismus erreichen uns weiterhin. Alles andere kannst du wie \
             bisher nutzen.",
            date_de(until)
        ),
        _ => format!(
            "Wir verwarnen dich deshalb. Sind weitere Meldungen offensichtlich unbegründet, können wir deine Meldungen \
             für {} Tage nicht mehr bearbeiten. Meldungen, mit denen du in gutem Glauben auf einen möglichen Verstoß \
             hinweist, sind davon nicht betroffen, auch wenn wir am Ende keinen feststellen.",
            SUSPENSION_DAYS
        ),
    });
    parts.join("\n\n")
}

/// Records a measure against an account as a moderation decision and
/// applies a suspension. Returns the notices to send after commit.
pub async fn measure_account(
    tx: &mut PgConnection,
    user_id: Uuid,
    measure: Measure,
    rec: &Record,
    explanation: Option<&str>,
    admin_id: Uuid,
) -> Result<PendingNotices, AppError> {
    let until = (measure == Measure::Suspension).then(|| Utc::now() + Duration::days(SUSPENSION_DAYS));
    let decision_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO moderation_decisions
            (target_type, target_id, affected_user_id, restriction, automated, reason, ground_type, ground,
             explanation, decided_by, delivered_at, suspension_days, source)
        VALUES ('user', $1, $1, $2, FALSE, 'report_misuse', 'terms', $3, $4, $5, NOW(), $6, 'own_initiative')
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(match measure {
        Measure::Warning => "reports_warning",
        Measure::Suspension => "reports_suspended",
    })
    .bind(GROUND)
    .bind(statement(measure, rec, explanation, until))
    .bind(admin_id)
    .bind((measure == Measure::Suspension).then_some(SUSPENSION_DAYS as i32))
    .fetch_one(&mut *tx)
    .await
    .db_err_ctx("Failed to record the measure", "Database error")?;

    if let Some(until) = until {
        sqlx::query("UPDATE users SET reports_suspended_until = $2, reports_suspension_decision_id = $3 WHERE id = $1")
            .bind(user_id)
            .bind(until)
            .bind(decision_id)
            .execute(&mut *tx)
            .await
            .db_err("Database error")?;
    }
    tracing::info!("Report misuse: {:?} {} for user {} by admin {}", measure, decision_id, user_id, admin_id);
    crate::moderation::deliver_notice(tx, decision_id, user_id).await
}

/// Records a measure against an email address. Returns the statement to
/// email after commit.
pub async fn measure_email(
    tx: &mut PgConnection,
    email: &str,
    measure: Measure,
    rec: &Record,
    explanation: Option<&str>,
    admin_id: Uuid,
) -> Result<String, AppError> {
    let until = (measure == Measure::Suspension).then(|| Utc::now() + Duration::days(SUSPENSION_DAYS));
    let statement = statement(measure, rec, explanation, until);
    sqlx::query(
        r#"
        INSERT INTO notifier_measures (email, measure, suspended_until, statement, unfounded_count, decided_by)
        VALUES (LOWER($1), $2, $3, $4, $5, $6)
        "#,
    )
    .bind(email)
    .bind(match measure {
        Measure::Warning => "warning",
        Measure::Suspension => "suspension",
    })
    .bind(until)
    .bind(&statement)
    .bind(rec.unfounded as i32)
    .bind(admin_id)
    .execute(&mut *tx)
    .await
    .db_err_ctx("Failed to record the measure", "Database error")?;
    tracing::info!("Report misuse: {:?} for a notifier email by admin {}", measure, admin_id);
    Ok(statement)
}

/// Ends an account's report suspension early (admin) or after an accepted
/// objection; `decision_id` limits it to the suspension that decision
/// imposed. Returns whether one ended.
pub async fn end_account_suspension(tx: &mut PgConnection, user_id: Uuid, decision_id: Option<Uuid>) -> Result<bool, AppError> {
    Ok(end_account_suspension_by(tx, user_id, decision_id, None).await?.is_some())
}

/// Ends an account's report suspension early on an admin's decision; the
/// decision record keeps who lifted it. Returns the decision, if one ended.
pub async fn lift_account_suspension(tx: &mut PgConnection, user_id: Uuid, admin_id: Uuid) -> Result<Option<Uuid>, AppError> {
    end_account_suspension_by(tx, user_id, None, Some(admin_id)).await
}

async fn end_account_suspension_by(
    tx: &mut PgConnection,
    user_id: Uuid,
    decision_id: Option<Uuid>,
    admin_id: Option<Uuid>,
) -> Result<Option<Uuid>, AppError> {
    let current = sqlx::query_scalar::<_, Option<Uuid>>(
        r#"
        SELECT reports_suspension_decision_id FROM users
        WHERE id = $1 AND reports_suspended_until > NOW()
          AND ($2::uuid IS NULL OR reports_suspension_decision_id = $2)
        FOR UPDATE
        "#,
    )
    .bind(user_id)
    .bind(decision_id)
    .fetch_optional(&mut *tx)
    .await
    .db_err("Database error")?;
    let Some(current) = current else { return Ok(None) };

    sqlx::query("UPDATE users SET reports_suspended_until = NULL, reports_suspension_decision_id = NULL WHERE id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .db_err("Database error")?;
    // Lifted early by an admin: the decision record says so, and by whom.
    // (An accepted objection sets lifted_at itself.)
    if let (Some(admin_id), Some(current)) = (admin_id, current) {
        sqlx::query("UPDATE moderation_decisions SET lifted_at = COALESCE(lifted_at, NOW()), lifted_by = $2 WHERE id = $1")
            .bind(current)
            .bind(admin_id)
            .execute(&mut *tx)
            .await
            .db_err("Database error")?;
    }
    Ok(current)
}

/// Ends an email address's running suspension early, with the admin's
/// note. Returns how many were lifted.
pub async fn lift_email(tx: &mut PgConnection, email: &str, admin_id: Uuid, note: &str) -> Result<u64, AppError> {
    sqlx::query(
        r#"
        UPDATE notifier_measures SET lifted_at = NOW(), lifted_by = $2, lift_note = $3
        WHERE LOWER(email) = LOWER($1) AND lifted_at IS NULL AND suspended_until > NOW()
        "#,
    )
    .bind(email)
    .bind(admin_id)
    .bind(note)
    .execute(&mut *tx)
    .await
    .db_err("Database error")
    .map(|r| r.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_first_then_suspends_only_after_more_since_the_warning() {
        assert_eq!(suggest(1, 0, false, false), None);
        assert_eq!(suggest(2, 0, false, false), Some(Measure::Warning));
        assert_eq!(suggest(5, 0, false, false), Some(Measure::Warning));
        assert_eq!(suggest(3, 0, true, false), None);
        assert_eq!(suggest(3, 1, true, false), Some(Measure::Suspension));
        assert_eq!(suggest(2, 1, true, false), None);
        assert_eq!(suggest(9, 9, true, true), None);
    }

    #[test]
    fn only_csam_and_terrorism_get_through_a_suspension() {
        assert!(exempt("csam") && exempt("terrorism"));
        assert!(!exempt("spam") && !exempt("ncii") && !exempt("hate_speech"));
    }
}
