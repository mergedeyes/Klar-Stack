use axum::{extract::{State, Path}, http::StatusCode, Json};
use uuid::Uuid;
use chrono::Utc;
use crate::{AppState, errors::AppError, auth::AuthUser, models::chat::*};
use crate::evidence;
use crate::handlers::notifications::{build_event, publish_notification};
use crate::utils::{DbResultExt, ResolveMedia};
use crate::validation::{required_text, MESSAGE_MAX};

const UNAVAILABLE: &str = "This account is currently unavailable.";

/// Whether an account is suspended right now. A suspended account is
/// read-only (standing.rs) and looks like it doesn't exist to others, so a
/// conversation with it stays readable but takes no new messages or
/// reactions, like one with a deleted account.
async fn is_suspended(state: &AppState, user_id: Uuid) -> Result<bool, AppError> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND suspended_until > NOW())"
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .db_err("Database error")
}

pub async fn get_conversations(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<ConversationResponse>>, AppError> {
    // Converted from the query_as! macro to a plain sqlx::query_as call
    // (runtime-checked, not compile-time) so schema changes here don't
    // require a cargo sqlx prepare run against a live DB to refresh the
    // offline query cache before this builds in CI.
    //
    // The LATERAL subquery picks whichever is more recent: the last
    // message in the conversation, or the last reaction on *any* message
    // in it (joined back to that message for its body/sender) -- a
    // reaction can be the most recent activity even though it doesn't
    // create a new message row.
    let convos = sqlx::query_as::<_, ConversationResponse>(
        r#"
        SELECT 
            c.id,
            -- NULL (and so no user row) when the other participant
            -- deleted their account; the frontend shows "Deleted User".
            CASE WHEN c.user1_id = $1 THEN c.user2_id ELSE c.user1_id END as other_user_id,
            -- A suspended account looks like it doesn't exist everywhere
            -- else (profile, search, posts), so its name and picture are
            -- left out here too; the frontend shows a neutral placeholder.
            CASE WHEN u.suspended_until > NOW() THEN NULL ELSE u.username END as other_username,
            CASE WHEN u.suspended_until > NOW() THEN NULL ELSE u.avatar_url END as other_avatar_url,
            COALESCE(u.suspended_until > NOW(), false) as other_unavailable,
            la.kind as last_activity_kind,
            la.actor_id as last_activity_actor_id,
            la.message_sender_id as last_activity_message_sender_id,
            la.text as last_activity_text,
            la.emoji as last_activity_emoji,
            c.updated_at
        FROM conversations c
        LEFT JOIN users u ON u.id = CASE WHEN c.user1_id = $1 THEN c.user2_id ELSE c.user1_id END
        LEFT JOIN LATERAL (
            (
                SELECT
                    CASE WHEN m.reply_to_message_id IS NOT NULL THEN 'reply' ELSE 'message' END as kind,
                    m.sender_id as actor_id,
                    m.sender_id as message_sender_id,
                    m.body as text,
                    NULL::text as emoji,
                    m.created_at as at
                FROM messages m
                WHERE m.conversation_id = c.id
                ORDER BY m.created_at DESC
                LIMIT 1
            )
            UNION ALL
            (
                SELECT
                    'reaction' as kind,
                    mr.user_id as actor_id,
                    m2.sender_id as message_sender_id,
                    m2.body as text,
                    mr.emoji as emoji,
                    mr.created_at as at
                FROM message_reactions mr
                JOIN messages m2 ON m2.id = mr.message_id
                WHERE m2.conversation_id = c.id
                ORDER BY mr.created_at DESC
                LIMIT 1
            )
            ORDER BY at DESC
            LIMIT 1
        ) la ON true
        WHERE c.user1_id = $1 OR c.user2_id = $1
        ORDER BY c.updated_at DESC
        "#
    )
    .bind(auth.user_id)
    .fetch_all(&state.db)
    .await
    .db_err("Database error")?;

    Ok(Json(convos.resolve_media(&state.storage)))
}

pub async fn get_messages(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(conversation_id): Path<Uuid>,
) -> Result<Json<Vec<MessageResponse>>, AppError> {
    let has_access = sqlx::query!(
        "SELECT 1 as access FROM conversations WHERE id = $1 AND (user1_id = $2 OR user2_id = $2)",
        conversation_id, auth.user_id
    )
    .fetch_optional(&state.db)
    .await
    .db_err("Database error")?;

    if has_access.is_none() {
        return Err(AppError::forbidden("Access denied to this conversation"));
    }

    let messages = sqlx::query_as::<_, MessageResponse>(
        r#"
        SELECT 
            m.id, m.conversation_id, m.sender_id, m.body, m.created_at, m.edited_at, m.is_read, m.reply_to_message_id,
            COALESCE(
                (
                    SELECT json_agg(json_build_object(
                        'emoji', mr.emoji, 'user_id', mr.user_id,
                        -- Hidden for a suspended account, like its name in
                        -- the conversation list.
                        'username', CASE WHEN u.suspended_until > NOW() THEN NULL ELSE u.username END
                    ))
                    FROM message_reactions mr
                    JOIN users u ON u.id = mr.user_id
                    WHERE mr.message_id = m.id
                ), 
                '[]'::json
            ) as reactions
        FROM messages m
        WHERE m.conversation_id = $1
        ORDER BY m.created_at ASC
        "#
    )
    .bind(conversation_id)
    .fetch_all(&state.db)
    .await
    .db_err("Database error")?;

    Ok(Json(messages))
}

pub async fn send_message(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(payload): Json<SendMessageRequest>,
) -> Result<Json<MessageResponse>, AppError> {
    if auth.user_id == payload.receiver_id {
        return Err(AppError::bad_request("You cannot message yourself"));
    }
    let body = required_text(&payload.body, "Message", MESSAGE_MAX)?;

    if is_suspended(&state, payload.receiver_id).await? {
        return Err(AppError::forbidden(UNAVAILABLE));
    }

    let mutual_follow_count = sqlx::query!(
        r#"
        SELECT COUNT(*) as count 
        FROM follows 
        WHERE (follower_id = $1 AND following_id = $2)
           OR (follower_id = $2 AND following_id = $1)
        "#,
        auth.user_id, payload.receiver_id
    )
    .fetch_one(&state.db)
    .await
    .db_err("Database error")?
    .count;

    if mutual_follow_count != Some(2) {
        return Err(AppError::forbidden("You can only message users who follow you back."));
    }

    // A reply may only quote a message from this same conversation --
    // otherwise any message id (including from someone else's chat) could
    // be attached as the reply target.
    if let Some(reply_to) = payload.reply_to_message_id {
        let in_this_conversation = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM messages m
                JOIN conversations c ON c.id = m.conversation_id
                WHERE m.id = $1
                  AND least(c.user1_id, c.user2_id) = least($2::uuid, $3::uuid)
                  AND greatest(c.user1_id, c.user2_id) = greatest($2::uuid, $3::uuid)
            )
            "#
        )
        .bind(reply_to)
        .bind(auth.user_id)
        .bind(payload.receiver_id)
        .fetch_one(&state.db)
        .await
        .db_err("Database error")?;

        if !in_this_conversation {
            return Err(AppError::bad_request("Reply target not found in this conversation"));
        }
    }

    let conv_record = sqlx::query!(
        r#"
        INSERT INTO conversations (user1_id, user2_id)
        VALUES (least($1::uuid, $2::uuid), greatest($1::uuid, $2::uuid))
        ON CONFLICT (least(user1_id, user2_id), greatest(user1_id, user2_id))
            WHERE user1_id IS NOT NULL AND user2_id IS NOT NULL
        DO UPDATE SET updated_at = NOW()
        RETURNING id
        "#,
        auth.user_id, payload.receiver_id
    )
    .fetch_one(&state.db)
    .await
    .db_err("Failed to create conversation")?;

    let message_id = sqlx::query!(
        r#"
        INSERT INTO messages (conversation_id, sender_id, body, reply_to_message_id)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
        conv_record.id, auth.user_id, body, payload.reply_to_message_id
    )
    .fetch_one(&state.db)
    .await
    .db_err("Failed to send message")?
    .id;

    let message = sqlx::query_as::<_, MessageResponse>(
        r#"
        SELECT id, conversation_id, sender_id, body, created_at, edited_at, is_read, reply_to_message_id, '[]'::json as reactions
        FROM messages WHERE id = $1
        "#
    )
    .bind(message_id)
    .fetch_one(&state.db)
    .await
    .db_err("Database error")?;

    // Piggyback on the same Redis-backed SSE pipeline used for
    // notifications, rather than standing up a second channel/stream just
    // for this. type_name "message" is never written to the `notifications`
    // table (chat messages aren't persisted there) -- this is purely a
    // live signal for the chat icon's unread badge; the frontend's SSE
    // listener special-cases this type_name instead of adding it to the
    // notification dropdown list. `id` here is the message's own id, not
    // a notifications-table row id, since none exists.
    // Best-effort like the push itself: the message is already stored, so
    // a failure here must not turn into an error response.
    if let Ok(mut conn) = state.db.acquire().await {
        if let Some(event) = build_event(&mut conn, payload.receiver_id, auth.user_id, message_id, "message", None).await {
            // Resolves actor.avatar_url internally (see publish_notification
            // in notifications.rs), same as every other notification path.
            publish_notification(&state, &event).await;
        }
    }

    Ok(Json(message))
}

/// The other participant of the conversation a message belongs to, for the
/// live event after an edit or a deletion; None once they deleted their
/// account.
async fn other_participant(conn: &mut sqlx::PgConnection, message_id: Uuid, user_id: Uuid) -> Result<Option<Uuid>, AppError> {
    sqlx::query_scalar::<_, Option<Uuid>>(
        r#"
        SELECT CASE WHEN c.user1_id = $2 THEN c.user2_id ELSE c.user1_id END
        FROM messages m JOIN conversations c ON c.id = m.conversation_id WHERE m.id = $1
        "#,
    )
    .bind(message_id)
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await
    .db_err("Database error")
    .map(Option::flatten)
}

/// Tells the other participant's open chat that a message changed, so an
/// edit or a deletion shows without reloading. A type of its own, not
/// "message": that one also lights up the unread badge.
async fn publish_change(state: &AppState, target: Option<Uuid>, actor: Uuid, message_id: Uuid) {
    if let (Some(target), Ok(mut conn)) = (target, state.db.acquire().await) {
        if let Some(event) = build_event(&mut conn, target, actor, message_id, "message_changed", None).await {
            publish_notification(state, &event).await;
        }
    }
}

pub async fn edit_message(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(message_id): Path<Uuid>,
    Json(payload): Json<EditMessageRequest>,
) -> Result<StatusCode, AppError> {
    let body = required_text(&payload.body, "Message", MESSAGE_MAX)?;

    let mut tx = state.db.begin().await.db_err_ctx("Failed to start transaction", "Database error")?;
    let sender = sqlx::query_scalar::<_, Option<Uuid>>("SELECT sender_id FROM messages WHERE id = $1 FOR UPDATE")
        .bind(message_id)
        .fetch_optional(&mut *tx)
        .await
        .db_err("Database error")?
        .ok_or_else(|| AppError::not_found("Message not found"))?;

    if sender != Some(auth.user_id) {
        return Err(AppError::forbidden("You can only edit your own messages"));
    }

    sqlx::query("UPDATE messages SET body = $1, edited_at = $2 WHERE id = $3")
        .bind(body)
        .bind(Utc::now())
        .bind(message_id)
        .execute(&mut *tx)
        .await
        .db_err("Failed to edit message")?;

    // A reported message keeps a version per edit, so editing can't
    // rewrite what was reported (evidence.rs).
    let preserved = evidence::capture(&mut tx, &state.evidence, "message", message_id, evidence::Cause::Edited, Some(auth.user_id)).await?;
    let other = other_participant(&mut tx, message_id, auth.user_id).await?;
    tx.commit().await.db_err_ctx("Failed to commit transaction", "Database error")?;
    evidence::finish(&state, preserved, Vec::new()).await;
    publish_change(&state, other, auth.user_id, message_id).await;

    Ok(StatusCode::OK)
}

pub async fn delete_message(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(message_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let mut tx = state.db.begin().await.db_err_ctx("Failed to start transaction", "Database error")?;
    let sender = sqlx::query_scalar::<_, Option<Uuid>>("SELECT sender_id FROM messages WHERE id = $1 FOR UPDATE")
        .bind(message_id)
        .fetch_optional(&mut *tx)
        .await
        .db_err("Database error")?
        .ok_or_else(|| AppError::not_found("Message not found"))?;

    if sender != Some(auth.user_id) {
        return Err(AppError::forbidden("You can only delete your own messages"));
    }

    // A reported message is preserved before it goes: deleting it for both
    // sides mustn't erase what the other person reported (evidence.rs).
    let scope = evidence::Scope { messages: vec![message_id], ..Default::default() };
    let preserved = evidence::preserve(&mut tx, &state.evidence, &scope, evidence::Trigger::UserDeletion, Some(auth.user_id)).await?;
    let other = other_participant(&mut tx, message_id, auth.user_id).await?;

    sqlx::query("DELETE FROM messages WHERE id = $1")
        .bind(message_id)
        .execute(&mut *tx)
        .await
        .db_err("Failed to delete message")?;
    tx.commit().await.db_err_ctx("Failed to commit transaction", "Database error")?;
    evidence::finish(&state, preserved, Vec::new()).await;
    publish_change(&state, other, auth.user_id, message_id).await;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn toggle_reaction(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(message_id): Path<Uuid>,
    Json(payload): Json<ToggleReactionRequest>,
) -> Result<StatusCode, AppError> {
    let emoji_len = payload.emoji.chars().count();
    if emoji_len == 0 || emoji_len > 16 {
        return Err(AppError::bad_request("Invalid reaction"));
    }

    // Only the two participants of a conversation may react to its
    // messages. Same 404 whether the message doesn't exist or belongs to
    // someone else's conversation, so message ids can't be probed.
    let (conversation_id, user1_id, user2_id) = sqlx::query_as::<_, (Uuid, Option<Uuid>, Option<Uuid>)>(
        r#"
        SELECT c.id, c.user1_id, c.user2_id
        FROM conversations c
        JOIN messages m ON m.conversation_id = c.id
        WHERE m.id = $1 AND (c.user1_id = $2 OR c.user2_id = $2)
        "#
    )
    .bind(message_id)
    .bind(auth.user_id)
    .fetch_optional(&state.db)
    .await
    .db_err("Database error")?
    .ok_or_else(|| AppError::not_found("Message not found"))?;

    // None when the other participant deleted their account.
    let target_user_id = if user1_id == Some(auth.user_id) { user2_id } else { user1_id };
    if let Some(other) = target_user_id {
        if is_suspended(&state, other).await? {
            return Err(AppError::forbidden(UNAVAILABLE));
        }
    }

    let existing = sqlx::query!(
        "SELECT 1 as has_reacted FROM message_reactions WHERE message_id = $1 AND user_id = $2 AND emoji = $3",
        message_id, auth.user_id, payload.emoji
    )
    .fetch_optional(&state.db)
    .await
    .db_err("Database error")?;

    if existing.is_some() {
        sqlx::query!(
            "DELETE FROM message_reactions WHERE message_id = $1 AND user_id = $2 AND emoji = $3",
            message_id, auth.user_id, payload.emoji
        )
        .execute(&state.db)
        .await
        .db_err("Failed to remove reaction")?;
    } else {
        sqlx::query!(
            "INSERT INTO message_reactions (message_id, user_id, emoji) VALUES ($1, $2, $3)",
            message_id, auth.user_id, payload.emoji
        )
        .execute(&state.db)
        .await
        .db_err("Failed to add reaction")?;
    }

    // Bump conversations.updated_at so a reaction moves the conversation
    // to the top of the list, same as a new message would (otherwise the
    // richer "X reacted to..." preview in get_conversations would be
    // correct but the conversation could sit buried below others that are
    // actually less recently active).
    sqlx::query("UPDATE conversations SET updated_at = NOW() WHERE id = $1")
        .bind(conversation_id)
        .execute(&state.db)
        .await
        .ok();

    // Reusing the same "message" SSE event type as send_message, rather
    // than adding a separate "reaction" type, since the effect wanted is
    // identical: bump the Chat icon's badge, and make an open ChatWindow
    // on the other end live-refetch to show the new/removed reaction.
    // None when the other participant deleted their account -- nobody to notify.
    if let (Some(target_user_id), Ok(mut conn)) = (target_user_id, state.db.acquire().await) {
        if let Some(event) = build_event(&mut conn, target_user_id, auth.user_id, message_id, "message", None).await {
            publish_notification(&state, &event).await;
        }
    }

    Ok(StatusCode::OK)
}

/// PATCH /chats/:conversation_id/read — mark every message in this
/// conversation that isn't the caller's own as read. Called by the
/// frontend when a conversation is opened, so the unread badge clears.
pub async fn mark_conversation_read(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(conversation_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let has_access = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM conversations WHERE id = $1 AND (user1_id = $2 OR user2_id = $2))"
    )
    .bind(conversation_id)
    .bind(auth.user_id)
    .fetch_one(&state.db)
    .await
    .db_err("Database error")?;

    if !has_access {
        return Err(AppError::forbidden("Access denied to this conversation"));
    }

    sqlx::query(
        "UPDATE messages SET is_read = TRUE WHERE conversation_id = $1 AND sender_id IS DISTINCT FROM $2 AND is_read = FALSE"
    )
    .bind(conversation_id)
    .bind(auth.user_id)
    .execute(&state.db)
    .await
    .db_err("Failed to mark conversation read")?;

    Ok(StatusCode::NO_CONTENT)
}

/// GET /chats/unread-count — total unread messages across all of the
/// caller's conversations, for the Chat icon's red-dot badge.
pub async fn get_unread_count(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<UnreadCountResponse>, AppError> {
    let count = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*)
        FROM messages m
        JOIN conversations c ON c.id = m.conversation_id
        WHERE (c.user1_id = $1 OR c.user2_id = $1)
          -- IS DISTINCT FROM, not !=: sender_id is a nullable column (see
          -- migration 20260930000000), and NULL != $1 is never true.
          AND m.sender_id IS DISTINCT FROM $1
          AND m.is_read = FALSE
        "#
    )
    .bind(auth.user_id)
    .fetch_one(&state.db)
    .await
    .db_err("Database error")?;

    Ok(Json(UnreadCountResponse { count }))
}
