//! Block handlers — block, unblock, and list blocked users.
//!
//! Blocking is directional (A blocks B), but the *effect* is bidirectional:
//! neither party can follow, like, or comment on the other's content,
//! and blocked users are hidden from the feed.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::errors::AppError;
use crate::handlers::auth::AppState;
use crate::models::UserPublicResponse;
use crate::utils::{find_user_id_by_username, DbResultExt, ResolveMedia};

#[derive(Serialize)]
pub struct BlockResponse {
    pub message: String,
}

/// Check if a block exists in either direction between two users.
/// Returns true if user_a blocked user_b OR user_b blocked user_a.
pub async fn check_block(pool: &PgPool, user_a: Uuid, user_b: Uuid) -> Result<bool, AppError> {
    sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM blocks
            WHERE (blocker_id = $1 AND blocked_id = $2)
               OR (blocker_id = $2 AND blocked_id = $1)
        )
        "#,
    )
    .bind(user_a)
    .bind(user_b)
    .fetch_one(pool)
    .await
    .db_err_ctx("Database error checking block", "Database error")
}

/// Tears down one direction of a follow relationship: decrements both
/// users' counters and cleans up the follower's feed_items for the
/// followee's posts. Shared by block_user for whichever direction(s)
/// actually existed.
async fn teardown_follow(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    follower_id: Uuid,
    following_id: Uuid,
) -> Result<(), AppError> {
    sqlx::query("UPDATE users SET following_count = GREATEST(following_count - 1, 0) WHERE id = $1")
        .bind(follower_id)
        .execute(&mut **tx)
        .await
        .db_err_ctx("Failed to update following_count", "Database error")?;

    sqlx::query("UPDATE users SET follower_count = GREATEST(follower_count - 1, 0) WHERE id = $1")
        .bind(following_id)
        .execute(&mut **tx)
        .await
        .db_err_ctx("Failed to update follower_count", "Database error")?;

    sqlx::query(
        "DELETE FROM feed_items WHERE user_id = $1 AND post_id IN (SELECT id FROM posts WHERE user_id = $2)"
    )
    .bind(follower_id)
    .bind(following_id)
    .execute(&mut **tx)
    .await
    .db_err_ctx("Failed to clean up feed_items on block", "Database error")?;

    Ok(())
}

/// POST /users/:username/block — block a user (auth required)
/// Also removes follows in both directions (with matching counter/feed_items cleanup).
pub async fn block_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(username): Path<String>,
) -> Result<(StatusCode, Json<BlockResponse>), AppError> {
    let target = find_user_id_by_username(&state.db, &username).await?;

    if target == auth.user_id {
        return Err(AppError::bad_request("You can't block yourself"));
    }

    let mut tx = state.db.begin().await.db_err_ctx("Failed to start transaction", "Database error")?;

    // Insert block (idempotent)
    sqlx::query(
        "INSERT INTO blocks (blocker_id, blocked_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(auth.user_id)
    .bind(target)
    .execute(&mut *tx)
    .await
    .db_err("Failed to block user")?;

    // Remove follows in both directions, tracking which direction(s)
    // actually existed so counters/feed_items only change for those.
    let auth_followed_target = sqlx::query_scalar::<_, Uuid>(
        "DELETE FROM follows WHERE follower_id = $1 AND following_id = $2 RETURNING follower_id"
    )
    .bind(auth.user_id)
    .bind(target)
    .fetch_optional(&mut *tx)
    .await
    .db_err("Failed to remove follows")?
    .is_some();

    let target_followed_auth = sqlx::query_scalar::<_, Uuid>(
        "DELETE FROM follows WHERE follower_id = $1 AND following_id = $2 RETURNING follower_id"
    )
    .bind(target)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await
    .db_err("Failed to remove follows")?
    .is_some();

    if auth_followed_target {
        teardown_follow(&mut tx, auth.user_id, target).await?;
    }
    if target_followed_auth {
        teardown_follow(&mut tx, target, auth.user_id).await?;
    }

    // Pending follow requests go too, both ways: accepting one later would
    // show the blocked person every private post.
    sqlx::query(
        "DELETE FROM follow_requests WHERE (requester_id = $1 AND target_id = $2) OR (requester_id = $2 AND target_id = $1)",
    )
    .bind(auth.user_id)
    .bind(target)
    .execute(&mut *tx)
    .await
    .db_err("Failed to remove follow requests")?;

    tx.commit().await.db_err_ctx("Failed to commit transaction", "Database error")?;

    tracing::debug!("User {} blocked {}", auth.user_id, username);
    Ok((
        StatusCode::CREATED,
        Json(BlockResponse {
            message: format!("Blocked {}", username),
        }),
    ))
}

/// DELETE /users/:username/block — unblock a user (auth required)
pub async fn unblock_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(username): Path<String>,
) -> Result<Json<BlockResponse>, AppError> {
    let target = find_user_id_by_username(&state.db, &username).await?;

    sqlx::query("DELETE FROM blocks WHERE blocker_id = $1 AND blocked_id = $2")
        .bind(auth.user_id)
        .bind(target)
        .execute(&state.db)
        .await
        .db_err("Failed to unblock user")?;

    Ok(Json(BlockResponse {
        message: format!("Unblocked {}", username),
    }))
}

/// GET /users/me/blocked — list all users you've blocked (auth required)
pub async fn get_blocked_users(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<UserPublicResponse>>, AppError> {
    let users = sqlx::query_as::<_, crate::models::UserRow>(
        r#"
        SELECT u.*
        FROM users u
        JOIN blocks b ON u.id = b.blocked_id
        WHERE b.blocker_id = $1
        ORDER BY b.created_at DESC
        "#,
    )
    .bind(auth.user_id)
    .fetch_all(&state.db)
    .await
    .db_err("Database error")?;

    let responses: Vec<UserPublicResponse> = users.into_iter().map(UserPublicResponse::from).collect();
    Ok(Json(responses.resolve_media(&state.storage)))
}
