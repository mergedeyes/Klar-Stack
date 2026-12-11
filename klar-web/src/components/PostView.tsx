"use client";

import { useEffect, useRef, useState, useCallback, useMemo } from "react";
import Image from "next/image";
import Link from "next/link";
import { useTranslations } from "next-intl";
import { Heart, Send, Trash2, Flag, ShieldAlert } from "lucide-react";
import ShareButton from "@/components/ShareButton";
import { useAuth } from "@/lib/auth-context";
import {
  posts as postsApi,
  comments as commentsApi,
  type Post,
  type MediaAsset,
  type Comment,
} from "@/lib/api";
import { Button } from "@/components/ui/button";
import EditedBadge from "@/components/EditedBadge";
import ReportModal from "@/components/ReportModal";
import { getMediaUrl } from "@/lib/utils/media";
import { useTimeAgo } from "@/lib/utils/time";


// ── @mention renderer ─────────────────────────────────────────────────────────

function CommentText({ body }: { body: string }) {
  const parts = body.split(/(@\w+)/g);
  return (
    <>
      {parts.map((part, i) =>
        /^@\w+$/.test(part) ? (
          <Link
            key={i}
            href={`/users/${part.slice(1)}`}
            className="font-semibold text-foreground hover:underline"
            onClick={(e) => e.stopPropagation()}
          >
            {part}
          </Link>
        ) : (
          <span key={i}>{part}</span>
        )
      )}
    </>
  );
}

// ── Avatar ────────────────────────────────────────────────────────────────────

function Avatar({ username, avatarUrl, size = 8 }: { username: string; avatarUrl: string | null; size?: number }) {
  const cls = `relative flex shrink-0 items-center justify-center overflow-hidden rounded-full bg-muted font-semibold uppercase`;
  const dim = `h-${size} w-${size}`;
  const textSize = size <= 8 ? "text-xs" : "text-sm";
  return (
    <div className={`${cls} ${dim} ${textSize}`}>
      {avatarUrl ? (
        <Image src={getMediaUrl(avatarUrl)} alt={username} fill className="object-cover" unoptimized />
      ) : (
        username[0]
      )}
    </div>
  );
}

// ── Comment row ───────────────────────────────────────────────────────────────

function CommentRow({
  comment,
  currentUsername,
  isAdmin,
  postUsername,
  postId,
  depth,
  onDelete,
  onEdited,
  onReply,
  onReport,
}: {
  comment: Comment;
  currentUsername: string | undefined;
  isAdmin: boolean;
  postUsername: string;
  postId: string;
  depth: number;
  onDelete: (id: string) => void;
  onEdited: (updated: Comment) => void;
  onReply: (username: string, commentId: string) => void;
  onReport: (commentId: string, username: string) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [editBody, setEditBody] = useState(comment.body);
  const [saving, setSaving] = useState(false);
  const [liked, setLiked] = useState(comment.liked);
  const [likeCount, setLikeCount] = useState(comment.like_count);
  const [liking, setLiking] = useState(false);
  const editInputRef = useRef<HTMLTextAreaElement>(null);
  const t = useTranslations("post");
  const tc = useTranslations("common");
  const timeAgo = useTimeAgo();

  const isAuthor = currentUsername === comment.username;
  const canDelete = isAuthor || currentUsername === postUsername;

  // "hidden" comments only ever reach the client for their own author
  // (server-side filtered otherwise) -- if it got here, showing a
  // pending-review note rather than the raw body is the whole point.
  // "flagged" comments reach everyone, but non-authors get a lightweight
  // click-through instead of the raw text by default.
  const isHidden = comment.moderation_status === "hidden";
  const isFlagged = comment.moderation_status === "flagged";
  const [revealFlagged, setRevealFlagged] = useState(false);
  const showPlaceholder = (isFlagged && !isAuthor && !revealFlagged);
  const [copied, setCopied] = useState(false);

  // The comment's own link, e.g. for a notice about illegal content.
  const copyLink = async () => {
    try {
      await navigator.clipboard.writeText(`${window.location.origin}/posts/${postId}#comment-${comment.id}`);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {}
  };

  useEffect(() => {
    if (editing) editInputRef.current?.focus();
  }, [editing]);

  const handleLike = async () => {
    if (!currentUsername || liking) return;
    setLiking(true);
    const wasLiked = liked;
    setLiked(!wasLiked);
    setLikeCount((c) => (wasLiked ? c - 1 : c + 1));
    try {
      const res = await commentsApi.toggleLike(postId, comment.id);
      setLiked(res.liked);
      setLikeCount(res.like_count);
    } catch {
      setLiked(wasLiked);
      setLikeCount((c) => (wasLiked ? c + 1 : c - 1));
    } finally {
      setLiking(false);
    }
  };

  const handleSave = async () => {
    if (!editBody.trim() || saving) return;
    setSaving(true);
    try {
      const updated = await commentsApi.edit(postId, comment.id, editBody.trim());
      onEdited(updated);
      setEditing(false);
    } catch {
      // silently ignore
    } finally {
      setSaving(false);
    }
  };

  // Removed by the moderation team: others replied to it, so it keeps
  // its place in the thread, without its text.
  if (comment.moderation_status === "removed") {
    return (
      <div id={`comment-${comment.id}`} className={`scroll-mt-20 ${depth > 0 ? "ml-8 mt-2" : "mt-3"}`}>
        <p className="rounded-md bg-muted/60 px-2 py-1 text-xs italic text-muted-foreground">
          {t("removedByModeration")}
        </p>
      </div>
    );
  }

  return (
    <div id={`comment-${comment.id}`} className={`scroll-mt-20 ${depth > 0 ? "ml-8 mt-2" : "mt-3"}`}>
      <div className="flex gap-2.5">
        <Avatar username={comment.username} avatarUrl={comment.avatar_url} size={8} />
        <div className="flex-1 min-w-0">
          {isAuthor && (isFlagged || isHidden) && (
            <p className="mb-1 text-xs text-muted-foreground">
              {isHidden ? t("hiddenPending") : t("flaggedPending")}
            </p>
          )}

          {showPlaceholder ? (
            <button
              onClick={() => setRevealFlagged(true)}
              className="flex items-center gap-1.5 rounded-md bg-muted/60 px-2 py-1 text-xs text-muted-foreground hover:bg-muted"
            >
              <ShieldAlert size={12} />
              {t("commentWarning")}
            </button>
          ) : editing ? (
            <div className="space-y-1.5">
              <textarea
                ref={editInputRef}
                value={editBody}
                onChange={(e) => setEditBody(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); handleSave(); }
                  if (e.key === "Escape") { setEditBody(comment.body); setEditing(false); }
                }}
                rows={2}
                maxLength={2000}
                className="w-full resize-none rounded border border-border bg-transparent px-2 py-1 text-sm outline-none focus:border-foreground"
                disabled={saving}
              />
              <div className="flex gap-3">
                <button onClick={handleSave} disabled={!editBody.trim() || saving} className="text-xs font-semibold hover:underline disabled:opacity-50">{tc("save")}</button>
                <button onClick={() => { setEditBody(comment.body); setEditing(false); }} className="text-xs text-muted-foreground hover:underline">{tc("cancel")}</button>
              </div>
            </div>
          ) : (
            <>
              <p className="break-words text-sm leading-snug">
                <Link href={`/users/${comment.username}`} className="mr-1.5 font-semibold hover:underline" onClick={(e) => e.stopPropagation()}>
                  {comment.username}
                </Link>
                <CommentText body={comment.body} />
              </p>
              {/* Up to eight items in a narrow pane (an admin on someone
                  else's liked comment): they wrap as whole items onto a
                  second line rather than run past the edge. */}
              <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 whitespace-nowrap">
                <span className="text-xs text-muted-foreground">{timeAgo(comment.created_at)}</span>
                {comment.edited_at && <EditedBadge editedAt={comment.edited_at} />}
                {likeCount > 0 && (
                  <span className="text-xs text-muted-foreground">{t("likeCount", { count: likeCount })}</span>
                )}
                {currentUsername && (
                  <button
                    onClick={() => onReply(comment.username, comment.id)}
                    className="text-xs text-muted-foreground hover:text-foreground"
                  >
                    {t("reply")}
                  </button>
                )}
                {isAuthor && (
                  <button onClick={() => setEditing(true)} className="text-xs text-muted-foreground hover:text-foreground">{tc("edit")}</button>
                )}
                {canDelete && (
                  <button onClick={() => onDelete(comment.id)} className="text-xs text-muted-foreground hover:text-destructive">{tc("delete")}</button>
                )}
                {currentUsername && !isAuthor && (
                  <button onClick={() => onReport(comment.id, comment.username)} className="text-xs text-muted-foreground hover:text-foreground" aria-label={t("reportComment")}>
                    {t("report")}
                  </button>
                )}
                <button onClick={copyLink} className="text-xs text-muted-foreground hover:text-foreground">
                  {copied ? t("copied") : t("link")}
                </button>
                {isAdmin && !isAuthor && (
                  <Link href={`/admin/cases/new?type=comment&id=${comment.id}`} className="text-xs text-muted-foreground hover:text-foreground">
                    {t("moderate")}
                  </Link>
                )}
              </div>
            </>
          )}
        </div>

        {/* Like button */}
        {!editing && !showPlaceholder && (
          <button
            onClick={handleLike}
            disabled={!currentUsername || liking}
            className="mt-0.5 shrink-0 self-start disabled:cursor-not-allowed"
            aria-label={liked ? t("unlikeComment") : t("likeComment")}
          >
            <Heart
              size={14}
              className={liked ? "fill-red-500 stroke-red-500" : "text-muted-foreground hover:text-foreground"}
            />
          </button>
        )}
      </div>
    </div>
  );
}

// ── Post view ─────────────────────────────────────────────────────────────────

export interface PostViewProps {
  post: Post;
  /** "modal": the overlay opened from a feed or profile. "page": the
   * full-screen /posts/:id page a shared link or a reload lands on. */
  layout: "modal" | "page";
  /** "Go back" on the content warning. */
  onBack: () => void;
  /** After the owner deleted the post. */
  afterDelete: () => void;
  onLikeChange?: (postId: string, liked: boolean, count: number) => void;
}

/**
 * A post with its image, caption, likes and threaded comments, shared by
 * PostModal and the /posts/:id page. Only the arrangement differs: the
 * modal is a compact two-pane card, the page uses the whole screen (a big
 * image beside the details on wide screens, a single scrolling column with
 * the comment field pinned at the bottom on phones).
 */
export default function PostView({ post, layout, onBack, afterDelete, onLikeChange }: PostViewProps) {
  const { user } = useAuth();
  const t = useTranslations("post");
  const timeAgo = useTimeAgo();
  const [deleting, setDeleting] = useState(false);
  const [showReportModal, setShowReportModal] = useState(false);
  const [reportingComment, setReportingComment] = useState<{ id: string; username: string } | null>(null);
  // Reported (violence/self-harm/sexual-content severity) posts are
  // gated behind this until the viewer explicitly clicks through --
  // never auto-set true for the post's own owner, who should always be
  // able to see their own content (just with a heads-up banner instead).
  const [viewAnyway, setViewAnyway] = useState(false);

  const [liked, setLiked] = useState(false);
  const [likeCount, setLikeCount] = useState(0);
  const [liking, setLiking] = useState(false);
  const [media, setMedia] = useState<MediaAsset[]>([]);
  const [allComments, setAllComments] = useState<Comment[]>([]);
  const [commentBody, setCommentBody] = useState("");
  // Why the last comment couldn't be posted (e.g. a suspended account).
  const [commentError, setCommentError] = useState<string | null>(null);
  const [replyTo, setReplyTo] = useState<{ username: string; commentId: string } | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [loadingComments, setLoadingComments] = useState(true);
  const commentsEndRef = useRef<HTMLDivElement>(null);
  const commentInputRef = useRef<HTMLInputElement>(null);

  const isOwner = user?.username === post.username;
  const isFlagged = post.moderation_status === "flagged";
  const showInterstitial = isFlagged && !isOwner && !viewAnyway;

  useEffect(() => {
    // Skip fetching likes/media/comments while the interstitial is up --
    // no reason to load content the viewer hasn't agreed to see yet.
    if (showInterstitial) return;
    postsApi.getLikes(post.id).then((res) => { setLiked(res.liked); setLikeCount(res.like_count); }).catch(() => {});
    postsApi.media(post.id).then((res) => { setMedia(res.filter((a) => a.medium_url)); }).catch(() => {});
    commentsApi.list(post.id).then(setAllComments).catch(() => {}).finally(() => setLoadingComments(false));
  }, [post.id, showInterstitial]);

  // A comment's own link (…#comment-<id>) scrolls to it once loaded.
  useEffect(() => {
    if (loadingComments) return;
    const hash = window.location.hash;
    if (hash.startsWith("#comment-")) document.getElementById(hash.slice(1))?.scrollIntoView({ block: "center" });
  }, [loadingComments]);

  // When replying, pre-fill @username and focus input
  const handleSetReply = useCallback((username: string, commentId: string) => {
    setReplyTo({ username, commentId });
    setCommentBody(`@${username} `);
    setTimeout(() => commentInputRef.current?.focus(), 50);
  }, []);

  const clearReply = useCallback(() => {
    setReplyTo(null);
    setCommentBody("");
  }, []);

  // Build threaded comment tree
  const { topLevel, repliesMap } = useMemo(() => {
    const top = allComments.filter((c) => !c.parent_comment_id);
    const map: Record<string, Comment[]> = {};
    allComments.forEach((c) => {
      if (c.parent_comment_id) {
        if (!map[c.parent_comment_id]) map[c.parent_comment_id] = [];
        map[c.parent_comment_id].push(c);
      }
    });
    return { topLevel: top, repliesMap: map };
  }, [allComments]);

  const handleLike = useCallback(async () => {
    if (!user || liking) return;
    setLiking(true);
    const newLiked = !liked;
    setLiked(newLiked);
    setLikeCount((c) => newLiked ? c + 1 : c - 1);
    try {
      const res = await postsApi.toggleLike(post.id);
      setLiked(res.liked);
      setLikeCount(res.like_count);
      onLikeChange?.(post.id, res.liked, res.like_count);
    } catch {
      setLiked(liked);
      setLikeCount((c) => newLiked ? c - 1 : c + 1);
    } finally {
      setLiking(false);
    }
  }, [user, liking, liked, post.id, onLikeChange]);

  const handleSubmitComment = async () => {
    if (!commentBody.trim() || submitting || !user) return;
    setSubmitting(true);
    setCommentError(null);
    try {
      const newComment = await commentsApi.create(post.id, commentBody.trim(), replyTo?.commentId);
      setAllComments((prev) => [...prev, newComment]);
      setCommentBody("");
      setReplyTo(null);
      setTimeout(() => commentsEndRef.current?.scrollIntoView({ behavior: "smooth" }), 50);
    } catch (err) {
      // The text stays in the field, so nothing typed is lost.
      setCommentError(err instanceof Error ? err.message : t("commentFailed"));
    } finally {
      setSubmitting(false);
    }
  };

  const handleDelete = async (commentId: string) => {
    try {
      await commentsApi.delete(post.id, commentId);
      // Also remove all replies to deleted comment
      setAllComments((prev) => prev.filter((c) => c.id !== commentId && c.parent_comment_id !== commentId));
    } catch {}
  };

  const handleDeletePost = async () => {
    // 1. Guard clauses to prevent double-clicks or unauthorized attempts
    if (!user || deleting) return;

    // 2. Add a safety check so users don't accidentally delete their memories
    if (!window.confirm(t("confirmDelete"))) {
      return;
    }

    setDeleting(true);
    
    try {
      // 3. Make the call to the Rust backend
      await postsApi.delete(post.id);

      // 4. The frame decides what happens next (close the modal and drop
      // the post from the grid, or leave the post page).
      afterDelete();

    } catch (error) {
      console.error("Failed to delete post:", error);
      alert(t("deleteFailed"));
      setDeleting(false); // Only reset if it fails, since success unmounts the view anyway
    }
  };

  const handleEdited = (updated: Comment) => {
    setAllComments((prev) => prev.map((c) => c.id === updated.id ? updated : c));
  };

  const renderComments = (comments: Comment[], depth = 0) =>
    comments.map((comment) => (
      <div key={comment.id}>
        <CommentRow
          comment={comment}
          currentUsername={user?.username}
          isAdmin={!!user?.is_admin}
          postUsername={post.username}
          postId={post.id}
          depth={depth}
          onDelete={handleDelete}
          onEdited={handleEdited}
          onReply={handleSetReply}
          onReport={(id, username) => setReportingComment({ id, username })}
        />
        {repliesMap[comment.id] && renderComments(repliesMap[comment.id], depth + 1)}
      </div>
    ));

  const firstImage = media[0];
  const isPage = layout === "page";

  const ownerActions = !showInterstitial && (
    <div className="ml-auto flex items-center gap-1">
      {isOwner && (
        <button
          onClick={handleDeletePost}
          disabled={deleting}
          className="rounded-full p-1.5 text-muted-foreground hover:text-destructive disabled:opacity-50"
          aria-label={t("deletePost")}
        >
          <Trash2 size={18} />
        </button>
      )}
      {user && !isOwner && (
        <button
          onClick={() => setShowReportModal(true)}
          className="rounded-full p-1.5 text-muted-foreground hover:text-foreground"
          aria-label={t("reportPost")}
        >
          <Flag size={18} />
        </button>
      )}
      {/* The team's own case, or an authority's order, without a report. */}
      {user?.is_admin && !isOwner && (
        <Link
          href={`/admin/cases/new?type=post&id=${post.id}`}
          className="rounded-full p-1.5 text-muted-foreground hover:text-foreground"
          aria-label={t("moderatePost")}
        >
          <ShieldAlert size={18} />
        </Link>
      )}
    </div>
  );

  // The modal's close button sits in the top-right corner, so the header
  // leaves room for it there.
  const authorHeader = (
    <div className={`flex items-center gap-3 border-b border-border px-4 py-3 ${isPage ? "" : "pr-12"}`}>
      <Link href={`/users/${post.username}`}>
        <Avatar username={post.username} avatarUrl={post.avatar_url ?? null} size={9} />
      </Link>
      <div className="min-w-0">
        <Link href={`/users/${post.username}`} className="text-sm font-semibold hover:underline">
          {post.username}
        </Link>
        <p className="flex items-center gap-1.5 text-xs text-muted-foreground">
          {timeAgo(post.created_at)}
          {post.edited_at && <><span>·</span><EditedBadge editedAt={post.edited_at} /></>}
        </p>
      </div>
      {ownerActions}
    </div>
  );

  // The owner sees their own restricted post as before, so they're told
  // what others see, and where the statement of reasons is.
  const pendingNote = isOwner && (isFlagged || post.moderation_status === "hidden") && (
    <div className="border-b border-border bg-muted/50 px-4 py-2 text-xs text-muted-foreground">
      {isFlagged ? t("flaggedPending") : t("hiddenOwner")}{" "}
      <Link href="/moderation" className="underline">{t("seeModeration")}</Link>
    </div>
  );

  const image = firstImage?.medium_url && (
    <Image
      src={getMediaUrl(firstImage.medium_url)}
      alt={post.caption ?? t("image")}
      width={firstImage.width ?? 1080}
      height={firstImage.height ?? 1080}
      className={
        isPage
          ? "h-auto max-h-[75dvh] w-full object-contain md:h-full md:max-h-none"
          : "h-auto w-full object-contain max-h-[50vh] md:max-h-[90vh]"
      }
      priority={isPage}
      unoptimized
    />
  );

  const captionAndComments = (
    <>
      {post.caption && (
        <div className="mb-3 flex gap-2.5">
          <Avatar username={post.username} avatarUrl={post.avatar_url ?? null} size={8} />
          <p className="min-w-0 break-words text-sm leading-snug">
            <Link href={`/users/${post.username}`} className="mr-1.5 font-semibold hover:underline">
              {post.username}
            </Link>
            <CommentText body={post.caption} />
          </p>
        </div>
      )}

      {loadingComments && (
        <div className="flex justify-center py-4">
          <div className="h-4 w-4 animate-spin rounded-full border-2 border-muted border-t-foreground" />
        </div>
      )}
      {!loadingComments && allComments.length === 0 && (
        <p className="py-4 text-center text-xs text-muted-foreground">{t("noComments")}</p>
      )}
      {renderComments(topLevel)}
      <div ref={commentsEndRef} />
    </>
  );

  const likeBar = (
    <div className="flex items-center justify-between gap-2 border-t border-border px-4 py-3">
      <button onClick={handleLike} disabled={!user || liking} className="flex items-center gap-2 text-sm disabled:cursor-not-allowed">
        <Heart size={20} className={liked ? "fill-red-500 stroke-red-500" : "text-muted-foreground"} />
        <span className={liked ? "font-semibold" : "text-muted-foreground"}>
          {likeCount > 0 ? t("likeCount", { count: likeCount }) : t("beFirstToLike")}
        </span>
      </button>
      <ShareButton postId={post.id} username={post.username} size={20} />
    </div>
  );

  const commentInput = user && (
    <div className="border-t border-border bg-background px-4 py-3">
      {replyTo && (
        <div className="mb-2 flex items-center justify-between rounded bg-muted px-2 py-1">
          <span className="text-xs text-muted-foreground">
            {t.rich("replyingTo", {
              username: replyTo.username,
              name: (chunks) => <span className="font-semibold text-foreground">{chunks}</span>,
            })}
          </span>
          <button onClick={clearReply} className="text-xs text-muted-foreground hover:text-foreground">✕</button>
        </div>
      )}
      <div className="flex items-center gap-2">
        <input
          ref={commentInputRef}
          value={commentBody}
          onChange={(e) => setCommentBody(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); handleSubmitComment(); }
          }}
          placeholder={replyTo ? t("replyPlaceholder", { username: replyTo.username }) : t("commentPlaceholder")}
          maxLength={2000}
          aria-label={t("addComment")}
          className="flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
          disabled={submitting}
        />
        <Button size="sm" variant="ghost" onClick={handleSubmitComment} disabled={!commentBody.trim() || submitting} aria-label={t("postComment")}>
          <Send size={16} />
        </Button>
      </div>
      {commentError && (
        <p className="mt-1 text-xs text-destructive" role="alert">
          {commentError}
        </p>
      )}
    </div>
  );

  const interstitial = (
    <div className="flex w-full flex-col items-center justify-center gap-4 px-8 py-16 text-center">
      <ShieldAlert size={40} className="text-muted-foreground" />
      <div>
        <p className="font-semibold">{t("warningTitle")}</p>
        <p className="mt-1 text-sm text-muted-foreground">{t("warningText")}</p>
      </div>
      <div className="flex gap-2">
        <Button variant="outline" onClick={onBack}>{t("goBack")}</Button>
        <Button variant="secondary" onClick={() => setViewAnyway(true)}>{t("viewAnyway")}</Button>
      </div>
    </div>
  );

  const reportModals = (
    <>
      {showReportModal && (
        <ReportModal
          targetType="post"
          targetId={post.id}
          authorUsername={post.username}
          onClose={() => setShowReportModal(false)}
        />
      )}
      {reportingComment && (
        <ReportModal
          targetType="comment"
          targetId={reportingComment.id}
          authorUsername={reportingComment.username}
          onClose={() => setReportingComment(null)}
        />
      )}
    </>
  );

  if (!isPage) {
    return (
      <>
        {showInterstitial ? interstitial : (
          <>
            {firstImage?.medium_url && (
              <div className="flex w-full shrink-0 items-center justify-center bg-black md:w-[58%]">{image}</div>
            )}
            {/* min-w-0: without it the pane grows to its widest content
                instead of taking the space beside the image, and the
                modal's overflow-hidden cuts off its right edge. */}
            <div className={`flex min-h-0 min-w-0 flex-1 flex-col ${firstImage?.medium_url ? "" : "w-full"}`}>
              {authorHeader}
              {pendingNote}
              <div className="flex-1 overflow-y-auto px-4 py-3">{captionAndComments}</div>
              {likeBar}
              {commentInput}
            </div>
          </>
        )}
        {reportModals}
      </>
    );
  }

  // Page: one card on wide screens (image left, details right, the details
  // scrolling inside a fixed height); a plain column on phones, where the
  // page itself scrolls and the comment field stays above the footer.
  return (
    <article className="mx-auto w-full max-w-5xl md:flex md:min-h-0 md:flex-1 md:max-h-[56rem] md:overflow-hidden md:rounded-xl md:border md:border-border">
      {showInterstitial ? interstitial : (
        <>
          <div className="md:hidden">{authorHeader}</div>
          {firstImage?.medium_url && (
            <div className="flex items-center justify-center bg-black md:min-w-0 md:flex-1">{image}</div>
          )}
          <div className={`flex flex-col md:min-h-0 md:shrink-0 md:border-l md:border-border ${firstImage?.medium_url ? "md:w-[26rem]" : "md:flex-1"}`}>
            <div className="hidden md:block">{authorHeader}</div>
            {/* Phones: likes and share right under the image; wide screens:
                at the bottom of the details, as in the modal. */}
            <div className="md:hidden">{likeBar}</div>
            {pendingNote}
            <div className="px-4 py-3 md:min-h-0 md:flex-1 md:overflow-y-auto">{captionAndComments}</div>
            <div className="hidden md:block">{likeBar}</div>
            {commentInput && <div className="sticky bottom-10 z-10 md:static">{commentInput}</div>}
          </div>
        </>
      )}
      {reportModals}
    </article>
  );
}
