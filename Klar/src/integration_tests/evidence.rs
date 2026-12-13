//! Evidence preservation (evidence.rs, handlers/evidence.rs): capture on a
//! likely-illegal report, a version per edit, survival of every kind of
//! deletion, the decision rules, the sweeper, access control and the audit
//! trail.

use axum::http::StatusCode;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use super::support::*;
use crate::evidence;

async fn record_for(app: &TestApp, target_id: Uuid) -> Option<String> {
    app.scalar(&format!(
        "SELECT id FROM evidence_records WHERE target_id = '{target_id}' ORDER BY created_at DESC LIMIT 1"
    ))
    .await
}

async fn versions(app: &TestApp, evidence_id: &str) -> String {
    app.scalar(&format!(
        "SELECT string_agg(cause, ',' ORDER BY captured_at, id) FROM evidence_versions WHERE evidence_id = '{evidence_id}'"
    ))
    .await
    .unwrap_or_default()
}

async fn copied_files(app: &TestApp, evidence_id: &str) -> i64 {
    app.count(&format!(
        "SELECT 1 FROM evidence_files WHERE evidence_id = '{evidence_id}' AND copied_at IS NOT NULL"
    ))
    .await
}

async fn wait_copied(app: &TestApp, evidence_id: &str, n: i64) {
    eventually("evidence copy", || async { copied_files(app, evidence_id).await == n }).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn report_captures_state_and_edits_add_versions(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, bob, admin) = (app.register("alice").await, app.register("bob").await, app.admin().await);

    let post = app.upload(&alice, "As reported").await;
    let live_key = app.scalar(&format!("SELECT full_key FROM media_assets WHERE post_id = '{post}'")).await.unwrap();
    let r1 = app.report(&bob, "post", post, "violence").await;
    let ev = record_for(&app, post).await.expect("record opened on report");
    wait_copied(&app, &ev, 1).await;
    assert_eq!(versions(&app, &ev).await, "reported");
    let snapshot = &app.evidence_contents(&ev).await[0];
    assert_eq!(snapshot["post"]["caption"], "As reported");
    // Only the item itself: no comments, likes or reports in the snapshot.
    assert!(["comments", "likes", "reports"].iter().all(|key| snapshot.get(key).is_none()));

    // The text at rest is encrypted too; only the author's id stays
    // readable, for the queue and decisions on deleted content.
    assert_eq!(
        app.scalar(&format!(
            "SELECT content IS NULL AND substring(sealed FROM 1 FOR 4) = 'KLE1'::bytea \
               AND position(convert_to('As reported', 'UTF8') IN sealed) = 0 AND author_id = '{}' \
             FROM evidence_versions WHERE evidence_id = '{ev}'",
            alice.id
        )).await.as_deref(),
        Some("true")
    );

    // Files at rest are encrypted, not images.
    let key = app.scalar(&format!("SELECT storage_key FROM evidence_files WHERE evidence_id = '{ev}'")).await.unwrap();
    let stored = std::fs::read(app.evidence_file(&key)).unwrap();
    assert_eq!(&stored[..4], b"KLE1");

    app.patch(&alice, &format!("/posts/{post}"), json!({ "caption": "Edited" })).await.ok();
    assert_eq!(versions(&app, &ev).await, "reported,edited");
    assert_eq!(app.count(&format!("SELECT 1 FROM evidence_files WHERE evidence_id = '{ev}'")).await, 1, "image not copied again");

    let r2 = app.report(&admin, "post", post, "sexual_content").await;
    assert_eq!(record_for(&app, post).await.as_deref(), Some(ev.as_str()), "second report shares the record");
    assert_eq!(
        app.scalar(&format!("SELECT array_to_string(reasons, ',') FROM evidence_records WHERE id = '{ev}'")).await.as_deref(),
        Some("sexual_content,violence")
    );

    // Decided only once the last likely-illegal report is resolved. (A
    // dismissal closes every report on the item unless told otherwise.)
    app.post(&admin, &format!("/admin/reports/{r1}/dismiss"), json!({ "only_this": true })).await.ok();
    assert_eq!(app.scalar(&format!("SELECT decided_at IS NULL FROM evidence_records WHERE id = '{ev}'")).await.as_deref(), Some("true"));
    app.post(&admin, &format!("/admin/reports/{r2}/dismiss"), json!({})).await.ok();
    assert_eq!(app.scalar(&format!("SELECT decision FROM evidence_records WHERE id = '{ev}'")).await.as_deref(), Some("dismissed"));

    // The sweeper purges it, but leaves the live post's own image alone.
    evidence::sweep(&app.state).await;
    assert_eq!(app.scalar(&format!("SELECT purged_at IS NOT NULL FROM evidence_records WHERE id = '{ev}'")).await.as_deref(), Some("true"));
    assert_eq!(app.count(&format!("SELECT 1 FROM evidence_versions WHERE evidence_id = '{ev}'")).await, 0);
    assert!(!app.evidence_file(&key).exists());
    assert!(app.media_file(&live_key).exists(), "live image must survive the purge");
}

#[sqlx::test(migrations = "./migrations")]
async fn csam_is_copied_before_rotation_and_survives_removal(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, bob, admin) = (app.register("alice").await, app.trusted("bob").await, app.admin().await);

    let post = app.upload(&alice, "csam").await;
    let original_key = app.scalar(&format!("SELECT full_key FROM media_assets WHERE post_id = '{post}'")).await.unwrap();
    let original = std::fs::read(app.media_file(&original_key)).unwrap();

    let report = app.report(&bob, "post", post, "csam").await;
    let ev = record_for(&app, post).await.unwrap();
    wait_copied(&app, &ev, 1).await;
    let sha = app.scalar(&format!("SELECT sha256 FROM evidence_files WHERE evidence_id = '{ev}'")).await.unwrap();
    assert_eq!(sha, hex::encode(Sha256::digest(&original)), "copy is the original image");
    eventually("key rotation", || async { !app.media_file(&original_key).exists() }).await;

    app.post(&admin, &format!("/admin/reports/{report}/remove"), json!({ "note": "confirmed" })).await.ok();
    assert_eq!(app.scalar(&format!("SELECT moderation_status FROM posts WHERE id = '{post}'")).await.as_deref(), Some("removed"));
    // Removed content is kept for a possible objection, but CSAM is deleted
    // for good as soon as its evidence copy is complete.
    crate::retention::sweep(&app.state).await;
    assert_eq!(app.count(&format!("SELECT 1 FROM posts WHERE id = '{post}'")).await, 0);
    assert_eq!(app.scalar(&format!("SELECT deletion_trigger FROM evidence_records WHERE id = '{ev}'")).await.as_deref(), Some("moderation_removal"));
    assert_eq!(versions(&app, &ev).await, "reported", "removal adds no version");
    assert_eq!(
        app.scalar(&format!(
            "SELECT decision || ',' || (retain_until > NOW() + INTERVAL '182 days') FROM evidence_records WHERE id = '{ev}'"
        )).await.as_deref(),
        Some("removed,true")
    );

    // Admin access: non-admins refused, a reason required, everything logged.
    assert_eq!(app.post(&bob, &format!("/admin/evidence/{ev}/open"), json!({ "reason": "x" })).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.post(&admin, &format!("/admin/evidence/{ev}/open"), json!({ "reason": "  " })).await.status, StatusCode::BAD_REQUEST);
    let detail = app.post(&admin, &format!("/admin/evidence/{ev}/open"), json!({ "reason": "review" })).await.ok().json();
    let file_id = detail["versions"][0]["files"][0]["id"].as_str().unwrap().to_string();
    let file = app.post(&admin, &format!("/admin/evidence/{ev}/files/{file_id}"), json!({ "reason": "confirm" })).await.ok();
    assert_eq!(file.body.as_ref(), original.as_slice(), "decrypts to the original");
    assert_eq!(file.headers["cache-control"], "no-store");

    // A legal hold stops the purge even after the retention period.
    app.post(&admin, &format!("/admin/evidence/{ev}/hold"), json!({ "hold": true, "reason": "BKA request" })).await.ok();
    assert_eq!(app.post(&admin, &format!("/admin/evidence/{ev}/hold"), json!({ "hold": true, "reason": "again" })).await.status, StatusCode::CONFLICT);
    app.post(&admin, &format!("/admin/evidence/{ev}/authority-report"), json!({ "authority": "BKA", "reported_on": "2026-09-30", "reference": "AZ-1" })).await.ok();
    assert_eq!(
        app.post(&admin, &format!("/admin/evidence/{ev}/authority-report"), json!({ "authority": "BKA", "reported_on": "2099-01-01" })).await.status,
        StatusCode::BAD_REQUEST
    );
    app.exec(&format!("UPDATE evidence_records SET retain_until = NOW() - INTERVAL '1 day' WHERE id = '{ev}'")).await;
    evidence::sweep(&app.state).await;
    assert_eq!(app.scalar(&format!("SELECT purged_at IS NULL FROM evidence_records WHERE id = '{ev}'")).await.as_deref(), Some("true"));

    app.post(&admin, &format!("/admin/evidence/{ev}/hold"), json!({ "hold": false, "reason": "closed" })).await.ok();
    evidence::sweep(&app.state).await;
    assert_eq!(app.scalar(&format!("SELECT purged_at IS NOT NULL FROM evidence_records WHERE id = '{ev}'")).await.as_deref(), Some("true"));

    let trail = app.scalar(&format!(
        "SELECT string_agg(action, ',' ORDER BY created_at, id) FROM evidence_events WHERE evidence_id = '{ev}'"
    )).await.unwrap();
    assert_eq!(trail, "created,version_added,authority_report_advised,decided,content_deleted,viewed,file_viewed,hold_set,authority_report,hold_lifted,purged");
}

#[sqlx::test(migrations = "./migrations")]
async fn spam_reports_and_unreported_edits_copy_nothing(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, bob) = (app.register("alice").await, app.register("bob").await);

    let spam = app.upload(&alice, "Buy now").await;
    app.report(&bob, "post", spam, "spam").await;
    app.delete(&alice, &format!("/posts/{spam}")).await.ok();
    assert_eq!(record_for(&app, spam).await, None);

    let clean = app.upload(&alice, "Clean").await;
    app.patch(&alice, &format!("/posts/{clean}"), json!({ "caption": "Still clean" })).await.ok();
    assert_eq!(record_for(&app, clean).await, None);
}

#[sqlx::test(migrations = "./migrations")]
async fn reported_comment_keeps_context_and_survives_cascade(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, bob) = (app.register("alice").await, app.register("bob").await);

    let post = app.upload(&bob, "Bob's post").await;
    let comment = app.comment(&alice, post, "Hateful").await;
    app.report(&bob, "comment", comment, "hate_speech").await;
    let ev = record_for(&app, comment).await.unwrap();
    let snapshot = &app.evidence_contents(&ev).await[0];
    assert_eq!(snapshot["comment"]["body"], "Hateful");
    assert_eq!(snapshot["context"]["post"]["caption"], "Bob's post");

    app.patch(&alice, &format!("/posts/{post}/comments/{comment}"), json!({ "body": "Toned down" })).await.ok();
    assert_eq!(versions(&app, &ev).await, "reported,edited");

    app.delete(&bob, &format!("/posts/{post}")).await.ok();
    assert_eq!(app.scalar(&format!("SELECT deletion_trigger FROM evidence_records WHERE id = '{ev}'")).await.as_deref(), Some("user_deletion"));
    assert_eq!(record_for(&app, post).await, None, "the unreported post itself isn't captured");
}

#[sqlx::test(migrations = "./migrations")]
async fn profile_timeline_through_account_deletion(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (carol, bob, admin) = (app.register("carol").await, app.register("bob").await, app.admin().await);

    app.upload_avatar(&carol, [120, 40, 160]).await;
    let old_avatar = app.scalar(&format!("SELECT avatar_url FROM users WHERE id = '{}'", carol.id)).await.unwrap();
    let report = app.report(&bob, "user", carol.id, "harassment").await;
    let ev = record_for(&app, carol.id).await.unwrap();
    wait_copied(&app, &ev, 1).await;

    app.patch(&carol, "/users/me", json!({ "bio": "New bio" })).await.ok();
    assert_eq!(versions(&app, &ev).await, "reported,edited");
    app.upload_avatar(&carol, [240, 150, 200]).await;
    wait_copied(&app, &ev, 2).await;
    assert_eq!(versions(&app, &ev).await, "reported,edited,edited");
    assert!(!app.media_file(&old_avatar).exists(), "old avatar deleted once copied");

    app.delete_account(&carol).await.ok();
    assert_eq!(app.scalar(&format!("SELECT deletion_trigger FROM evidence_records WHERE id = '{ev}'")).await.as_deref(), Some("account_deletion"));

    // Confirming the violation on the deleted account keeps the evidence.
    app.post(&admin, &format!("/admin/reports/{report}/remove"), json!({})).await.ok();
    assert_eq!(app.scalar(&format!("SELECT decision FROM evidence_records WHERE id = '{ev}'")).await.as_deref(), Some("removed"));
}

#[sqlx::test(migrations = "./migrations")]
async fn copy_waits_for_evidence_storage_and_the_sweeper_finishes_it(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let without = app.with_evidence(false).await;
    let (alice, bob, admin) = (without.register("alice").await, without.trusted("bob").await, without.admin().await);

    let post = without.upload(&alice, "Storage down").await;
    let before = without.scalar(&format!("SELECT full_key FROM media_assets WHERE post_id = '{post}'")).await.unwrap();
    let report = without.report(&bob, "post", post, "csam").await;
    let ev = record_for(&without, post).await.unwrap();
    // The CSAM key rotation moves the file in the background and the
    // pending copy follows it. Both keys start out the same, so comparing
    // them doesn't show the rotation ran; deleting the old file is its last
    // step.
    eventually("rotation", || async { !without.media_file(&before).exists() }).await;
    assert_eq!(
        without.scalar(&format!("SELECT source_key FROM evidence_files WHERE evidence_id = '{ev}'")).await,
        without.scalar(&format!("SELECT full_key FROM media_assets WHERE post_id = '{post}'")).await
    );
    assert_eq!(copied_files(&without, &ev).await, 0);

    without.post(&admin, &format!("/admin/reports/{report}/remove"), json!({})).await.ok();
    let source = without.scalar(&format!("SELECT source_key FROM evidence_files WHERE evidence_id = '{ev}'")).await.unwrap();
    assert!(without.media_file(&source).exists(), "original kept while the copy is pending");

    // Storage back: the sweeper copies (once the capture is 5 min old).
    // The removed post still has the file; deleting the post for good,
    // which waits for the copy, deletes it.
    let with = app.with_evidence(true).await;
    with.exec(&format!("UPDATE evidence_versions SET captured_at = captured_at - INTERVAL '10 minutes' WHERE evidence_id = '{ev}'")).await;
    evidence::sweep(&with.state).await;
    assert_eq!(copied_files(&with, &ev).await, 1);
    assert!(with.media_file(&source).exists());
    crate::retention::sweep(&with.state).await;
    assert!(!with.media_file(&source).exists());
}

#[sqlx::test(migrations = "./migrations")]
async fn default_copy_is_minimal_and_admins_add_more_with_a_reason(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, bob, admin) = (app.register("alice").await, app.register("bob").await, app.admin().await);
    app.post(&alice, "/users/bob/follow", json!({})).await.ok();
    app.post(&bob, "/users/alice/follow", json!({})).await.ok();
    let mut sent = Vec::new();
    for body in ["one", "two", "three", "You'll regret this"] {
        let message = app.post(&alice, "/chats/send", json!({ "receiver_id": bob.id, "body": body })).await.ok().json();
        sent.push(message["id"].as_str().unwrap().parse::<Uuid>().unwrap());
    }
    let threat = *sent.last().unwrap();
    let report = app.report(&bob, "message", threat, "harassment").await;
    let ev = record_for(&app, threat).await.unwrap();

    // By default: who wrote it, but no email or registration date, and only
    // the message before it.
    let snapshot = &app.evidence_contents(&ev).await[0];
    assert_eq!(snapshot["author"]["username"], "alice");
    assert!(snapshot["author"].get("email").is_none() && snapshot["author"].get("created_at").is_none());
    let context = snapshot["context"].as_array().unwrap();
    assert_eq!(context.len(), 1);
    assert_eq!(context[0]["body"], "three");

    // Adding more takes an admin and a reason, once per kind.
    let add = |kind: &str, reason: &str| json!({ "kind": kind, "reason": reason });
    let path = format!("/admin/evidence/{ev}/supplement");
    assert_eq!(app.post(&bob, &path, add("account", "x")).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.post(&admin, &path, add("account", " ")).await.status, StatusCode::BAD_REQUEST);
    let account = app.post(&admin, &path, add("account", "BKA request, Az. 1")).await.ok().json();
    assert_eq!(account["content"]["account"]["email"], "alice@example.test");
    assert_eq!(account["reason"], "BKA request, Az. 1");
    assert_eq!(app.post(&admin, &path, add("account", "again")).await.status, StatusCode::CONFLICT);
    let earlier = app.post(&admin, &path, add("context", "threat needs the conversation")).await.ok().json();
    assert_eq!(earlier["content"]["context"].as_array().map(Vec::len), Some(3));

    // Encrypted at rest, shown when the record is opened, logged with what
    // was added.
    assert_eq!(
        app.scalar(&format!(
            "SELECT bool_and(substring(sealed FROM 1 FOR 4) = 'KLE1'::bytea \
               AND position(convert_to('alice@example.test', 'UTF8') IN sealed) = 0) \
             FROM evidence_supplements WHERE evidence_id = '{ev}'"
        )).await.as_deref(),
        Some("true")
    );
    let detail = app.post(&admin, &format!("/admin/evidence/{ev}/open"), json!({ "reason": "review" })).await.ok().json();
    assert_eq!(detail["supplements"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        app.scalar(&format!(
            "SELECT string_agg(reason || ':' || (details->>'kind') || COALESCE(':' || (details->>'messages'), ''), ',' ORDER BY created_at, id) \
             FROM evidence_events WHERE evidence_id = '{ev}' AND action = 'supplemented'"
        )).await.as_deref(),
        Some("BKA request, Az. 1:account,threat needs the conversation:context:3")
    );

    // Earlier messages only exist for messages; nothing once the data is gone.
    let post = app.upload(&alice, "A post").await;
    app.report(&bob, "post", post, "violence").await;
    let post_ev = record_for(&app, post).await.unwrap();
    let post_path = format!("/admin/evidence/{post_ev}/supplement");
    assert_eq!(app.post(&admin, &post_path, add("context", "x")).await.status, StatusCode::BAD_REQUEST);
    app.delete_account(&alice).await.ok();
    assert_eq!(app.post(&admin, &post_path, add("account", "too late")).await.status, StatusCode::CONFLICT);

    // Purging the record deletes what was added with it.
    app.post(&admin, &format!("/admin/reports/{report}/dismiss"), json!({})).await.ok();
    evidence::sweep(&app.state).await;
    assert_eq!(app.count(&format!("SELECT 1 FROM evidence_supplements WHERE evidence_id = '{ev}'")).await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn text_without_a_key_is_sealed_by_the_sweeper(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let without = app.with_evidence(false).await;
    let (alice, bob, admin) = (without.register("alice").await, without.register("bob").await, without.admin().await);

    let post = without.upload(&bob, "Bob's post").await;
    let comment = without.comment(&alice, post, "Written without a key").await;
    let report = without.report(&bob, "comment", comment, "hate_speech").await;
    let ev = record_for(&without, comment).await.unwrap();
    // No key: kept readable rather than lost, until one is configured.
    assert_eq!(
        without.scalar(&format!("SELECT sealed IS NULL AND content IS NOT NULL FROM evidence_versions WHERE evidence_id = '{ev}'")).await.as_deref(),
        Some("true")
    );

    // With a key, the next sweep seals it and the admin view still reads it.
    let with = app.with_evidence(true).await;
    evidence::sweep(&with.state).await;
    assert_eq!(
        with.scalar(&format!(
            "SELECT content IS NULL AND sealed IS NOT NULL AND author_id = '{}' FROM evidence_versions WHERE evidence_id = '{ev}'",
            alice.id
        )).await.as_deref(),
        Some("true")
    );
    let detail = with.post(&admin, &format!("/admin/evidence/{ev}/open"), json!({ "reason": "review" })).await.ok().json();
    assert_eq!(detail["versions"][0]["content"]["comment"]["body"], "Written without a key");

    // A decision on the comment after its author deleted it reads the
    // sealed copy for the decision's excerpt.
    with.delete(&alice, &format!("/posts/{post}/comments/{comment}")).await.ok();
    with.post(&admin, &format!("/admin/reports/{report}/remove"), json!({})).await.ok();
    assert_eq!(
        with.scalar(&format!(
            "SELECT content_excerpt FROM moderation_decisions WHERE target_id = '{comment}' ORDER BY created_at DESC LIMIT 1"
        )).await.as_deref(),
        Some("Written without a key")
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn reports_from_before_capture_are_preserved_at_deletion(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (alice, bob) = (app.register("alice").await, app.register("bob").await);

    let post = app.upload(&alice, "Legacy").await;
    app.exec(&format!(
        "INSERT INTO reports (reporter_id, target_type, target_id, reason) VALUES ('{}', 'post', '{post}', 'violence')",
        bob.id
    )).await;
    app.delete(&alice, &format!("/posts/{post}")).await.ok();
    let ev = record_for(&app, post).await.expect("captured at deletion");
    assert_eq!(versions(&app, &ev).await, "deleted");
    wait_copied(&app, &ev, 1).await;
}
