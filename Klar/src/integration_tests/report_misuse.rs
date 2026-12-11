//! Misuse of the reporting channels (report_misuse.rs, DSA Art. 23): only
//! reports dismissed as manifestly unfounded count, a warning comes first,
//! a suspension refuses reports except CSAM and terrorism, and both
//! accounts and people using the public forms by email are covered.

use axum::http::StatusCode;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use super::support::*;

async fn dismiss(app: &TestApp, admin: &User, report: Uuid, unfounded: bool) {
    let body = json!({ "only_this": true, "manifestly_unfounded": unfounded });
    app.post(admin, &format!("/admin/reports/{report}/dismiss"), body).await.ok();
}

fn entry<'a>(list: &'a Value, key: &str, value: &str) -> Option<&'a Value> {
    list.as_array().unwrap().iter().find(|e| e[key] == value)
}

#[sqlx::test(migrations = "./migrations")]
async fn an_account_is_warned_then_its_reports_are_suspended(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, mallory, admin) = (app.register("alice").await, app.trusted("mallory").await, app.admin().await);
    let mut posts = Vec::new();
    for i in 0..6 {
        posts.push(app.upload(&alice, &format!("post {i}")).await);
    }
    let measure = |measure: &str| json!({ "user_id": mallory.id, "measure": measure, "explanation": "Gemeldet wurden Urlaubsfotos." });

    // A plain dismissal (good faith, nothing found) never counts.
    let first = app.report(&mallory, "post", posts[0], "spam").await;
    dismiss(&app, &admin, first, false).await;
    for &post in &posts[1..3] {
        let report = app.report(&mallory, "post", post, "hate_speech").await;
        dismiss(&app, &admin, report, true).await;
    }

    // The queue and the list show the record; the list suggests a warning.
    let list = app.get(&admin, "/admin/report-misuse").await.ok().json();
    let record = &entry(&list, "username", "mallory").expect("listed")["record"];
    assert_eq!((record["unfounded"].as_i64(), record["total"].as_i64()), (Some(2), Some(3)));
    assert_eq!(record["suggestion"], "warning");

    // A suspension needs a warning first; the warning is a decision with a
    // statement for mallory.
    let refused = app.post(&admin, "/admin/report-misuse/measure", measure("suspension")).await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    app.post(&admin, "/admin/report-misuse/measure", measure("warning")).await.ok();
    assert_eq!(app.post(&admin, "/admin/report-misuse/measure", measure("warning")).await.status, StatusCode::CONFLICT);
    let warning = app
        .scalar(&format!("SELECT explanation FROM moderation_decisions WHERE affected_user_id = '{}' AND restriction = 'reports_warning'", mallory.id))
        .await
        .unwrap();
    assert!(warning.contains("Urlaubsfotos") && warning.contains("2 als offensichtlich unbegründet"), "{warning}");

    // ... and another unfounded report after it before a suspension.
    assert_eq!(app.post(&admin, "/admin/report-misuse/measure", measure("suspension")).await.status, StatusCode::CONFLICT);
    let after = app.report(&mallory, "post", posts[3], "harassment").await;
    dismiss(&app, &admin, after, true).await;
    let list = app.get(&admin, "/admin/report-misuse").await.ok().json();
    assert_eq!(entry(&list, "username", "mallory").unwrap()["record"]["suggestion"], "suspension");
    app.post(&admin, "/admin/report-misuse/measure", measure("suspension")).await.ok();

    // Suspended: reports are refused, except CSAM and terrorism, which
    // queue without hiding anything (mallory is otherwise trusted).
    let body = |post: Uuid, reason: &str| json!({ "target_type": "post", "target_id": post, "reason": reason });
    let spam = app.post(&mallory, "/reports", body(posts[4], "spam")).await;
    assert_eq!(spam.status, StatusCode::FORBIDDEN);
    assert!(spam.json()["error"].as_str().unwrap().contains("suspended until"));
    app.post(&mallory, "/reports", body(posts[4], "csam")).await.ok();
    let status = app.scalar(&format!("SELECT moderation_status::text FROM posts WHERE id = '{}'", posts[4])).await;
    assert_eq!(status.as_deref(), Some("visible"));
    // Everything else still works.
    app.post(&mallory, "/users/alice/follow", json!({})).await.ok();

    // An accepted objection ends the suspension.
    let decision = app
        .scalar(&format!("SELECT id::text FROM moderation_decisions WHERE affected_user_id = '{}' AND restriction = 'reports_suspended'", mallory.id))
        .await
        .unwrap();
    app.post(&mallory, &format!("/moderation/decisions/{decision}/objection"), json!({ "text": "Die Meldungen waren ernst gemeint." }))
        .await
        .ok();
    app.post(&admin, &format!("/admin/moderation/decisions/{decision}/objection"), json!({ "accept": true, "response": "Stimmt." }))
        .await
        .ok();
    app.post(&mallory, "/reports", body(posts[5], "spam")).await.ok();
}

#[sqlx::test(migrations = "./migrations")]
async fn the_public_forms_are_covered_by_email_address(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, admin) = (app.register("alice").await, app.admin().await);
    let notice = |post: Uuid, reason: &str| {
        json!({
            "reason": reason,
            "explanation": "Das ist rechtswidrig.",
            "content_url": format!("https://www.klarsocial.eu/posts/{post}"),
            "notifier_name": "Max Muster",
            "notifier_email": "Max@Example.test",
            "good_faith": true,
            "website": ""
        })
    };
    let notice_report = |post: Uuid| {
        let app = &app;
        async move { app.scalar(&format!("SELECT id::text FROM reports WHERE target_id = '{post}' AND source = 'public_notice'")).await.unwrap() }
    };
    let measure = |measure: &str| json!({ "email": "max@example.test", "measure": measure });

    let mut posts = Vec::new();
    for i in 0..5 {
        posts.push(app.upload(&alice, &format!("post {i}")).await);
    }
    for &post in &posts[0..2] {
        app.anon_post("/notices", notice(post, "hate_speech")).await.ok();
        dismiss(&app, &admin, notice_report(post).await.parse().unwrap(), true).await;
    }
    let list = app.get(&admin, "/admin/report-misuse").await.ok().json();
    assert_eq!(entry(&list, "email", "max@example.test").expect("listed")["record"]["suggestion"], "warning");
    app.post(&admin, "/admin/report-misuse/measure", measure("warning")).await.ok();

    app.anon_post("/notices", notice(posts[2], "violence")).await.ok();
    dismiss(&app, &admin, notice_report(posts[2]).await.parse().unwrap(), true).await;
    app.post(&admin, "/admin/report-misuse/measure", measure("suspension")).await.ok();
    assert_eq!(app.count("SELECT 1 FROM notifier_measures WHERE email = 'max@example.test'").await, 2);

    // Matched case-insensitively; CSAM still gets through.
    assert_eq!(app.anon_post("/notices", notice(posts[3], "hate_speech")).await.status, StatusCode::FORBIDDEN);
    app.anon_post("/notices", notice(posts[3], "csam")).await.ok();
    let claim = json!({
        "claim_type": "copyright", "claimant_name": "Max Muster", "claimant_email": "MAX@example.test",
        "content_url": format!("https://www.klarsocial.eu/posts/{}", posts[4]),
        "work_description": "Mein Foto", "ownership_basis": "Ich habe es aufgenommen.", "good_faith": true, "website": ""
    });
    assert_eq!(app.anon_post("/rights-claims", claim).await.status, StatusCode::FORBIDDEN);

    // Lifting needs a note, and the forms work again.
    let lift = |note: &str| json!({ "email": "max@example.test", "note": note });
    assert_eq!(app.post(&admin, "/admin/report-misuse/lift", lift(" ")).await.status, StatusCode::BAD_REQUEST);
    app.post(&admin, "/admin/report-misuse/lift", lift("Rückfrage geklärt")).await.ok();
    app.anon_post("/notices", notice(posts[4], "hate_speech")).await.ok();
}
