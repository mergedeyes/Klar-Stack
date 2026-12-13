# HTTP API

The backend answers the routes below, at `https://api.klarsocial.eu` in production and
`http://localhost:3000` on your machine. The frontend uses only this API; the routes are listed
in `Klar/src/routes.rs`.

## Rules for all routes

- **Signing in.** `POST /auth/login` returns an `access_token` (valid 15 minutes) and a
  `refresh_token` (valid 30 days). Send the access token as `Authorization: Bearer <token>`. Get
  a new pair from `POST /auth/refresh` with `{ "refresh_token": "…" }`; each refresh token works
  once.
- **Access** in the tables: *public* needs no account; *optional* works without one but shows
  more when signed in; *signed in* needs a token; *admin* needs a token of an account in
  `ADMIN_EMAILS`.
- **Verified address.** Posting, commenting, sending messages and reporting need a verified
  email address.
- **Suspended accounts** can read, delete and object, but not post or change anything else.
- **Bodies** are JSON, except photo uploads and feedback, which are `multipart/form-data`.
- **Errors** come as JSON: `{ "error": "<message>" }`, in the language of the
  `Accept-Language` header (German or English).
- **Rate limits.** The sign-in routes, the public forms and `/internal/legal-updates` allow 15
  requests per minute and address; all other routes 500. Over the limit, the answer is `429`
  with a `retry-after` header. See [Configuration](configuration.md#rate-limits-and-proxies).
- **Paging.** Long lists return a page and take the last item's time and id as a cursor for the
  next one, so items with the same time are never skipped.

## Health

| Method and path | Access | What it does |
| --- | --- | --- |
| `GET /` | public | Answers `Hallo von Klar!`. |
| `GET /health` | public | `{"status":"ok","database":"connected"}`, or `503` when the database can't be reached. |
| `GET /debug/client-ip` | public | What the server sees of the caller's address. Only with `DEBUG_CLIENT_IP=true`, otherwise `404`. |

## Signing up and in

| Method and path | Access | What it does |
| --- | --- | --- |
| `POST /auth/register` | public | Creates an account and sends the confirmation email. |
| `POST /auth/login` | public | Signs in with email and password. A locked account answers `423`. |
| `POST /auth/refresh` | public | Swaps a refresh token for a new token pair. |
| `POST /auth/logout` | public | Ends the session of the given refresh token. |
| `GET /auth/verify?token=…` | public | Confirms an email address. |
| `POST /auth/forgot-password` | public | Sends a reset link. Answers the same for every address, so it doesn't reveal which ones have accounts. |
| `POST /auth/reset-password` | public | Sets a new password with a reset token, ends all sessions and unlocks a locked account. |
| `POST /auth/resend-verification` | public | Sends a new confirmation link. |
| `POST /auth/locked/resend-link` | public | Sends a locked account's reset link again: at most every 15 minutes, 10 times per lock. |

## Public forms

The status routes use `POST`, so the private token travels in the body and not in a URL that
ends up in logs.

| Method and path | Access | What it does |
| --- | --- | --- |
| `POST /notices` | optional | Reports illegal content by its link (DSA Art. 16). Returns a private status link. |
| `POST /notices/{notice_id}/status` | public | The notice's status, with its token. |
| `POST /rights-claims` | optional | Claims copyright or a similar right on a post. |
| `POST /rights-claims/{claim_id}/status` | public | The claim's status, with its token. |
| `POST /rights-claims/{claim_id}/respond` | public | The claimant answers the team's request for evidence. |

## Your account

| Method and path | Access | What it does |
| --- | --- | --- |
| `GET /users/me` | signed in | Your account, with your email address. |
| `PATCH /users/me` | signed in | Changes username, display name, bio or private setting. |
| `DELETE /users/me` | signed in | Deletes the account with its posts, comments, likes and messages. Asks for the password. |
| `PATCH /users/me/password` | signed in | Changes the password and ends every other session. |
| `POST /users/me/avatar` | signed in | Uploads a profile picture. |
| `DELETE /users/me/avatar` | signed in | Removes the profile picture. |
| `GET /users/me/export` | signed in | The data download: a ZIP with `data.json` and your photos. See [Data and retention](data.md#the-data-download). |
| `GET /users/me/blocked` | signed in | The accounts you blocked. |
| `GET /users/me/activity/likes` | signed in | Posts you liked, most recent first. |
| `GET /users/me/activity/comments` | signed in | Your comments, newest first. |
| `PATCH /users/me/personalization` | signed in | Gives or withdraws consent to personalised Discovery. Withdrawing deletes the stored interactions. |
| `PATCH /users/me/locale` | signed in | The language for the app and emails. |
| `POST /users/me/guide-seen` | signed in | The welcome guide was finished or closed. |
| `POST /users/me/whats-new-seen` | signed in | A "What's new" entry was closed. |
| `GET`, `PATCH /users/me/keep-account` | signed in | During the test phase: whether to keep the account when test data is deleted before launch. |
| `GET /users/me/standing` | signed in | Your strikes, score and any suspension. |
| `GET /legal-updates/pending` | signed in | Notices about the terms or privacy policy you haven't seen or accepted yet. |
| `POST /legal-updates/{update_id}/acknowledge` | signed in | Acknowledges a privacy notice or accepts a change to the terms. |

## People

| Method and path | Access | What it does |
| --- | --- | --- |
| `GET /users/search?q=…` | optional | Finds people by username or display name. |
| `GET /users/{username}` | optional | A profile, with your relationship to it when signed in. |
| `GET /users/{username}/posts` | optional | A profile's posts, newest first. Private accounts only for their followers. |
| `GET /users/{username}/stats` | optional | Follower, following and post counts. |
| `GET /users/{username}/followers` | optional | Who follows the account. |
| `GET /users/{username}/following` | optional | Whom the account follows. |
| `POST /users/{username}/follow` | signed in | Follows, or sends a follow request to a private account. |
| `DELETE /users/{username}/follow` | signed in | Unfollows, or withdraws a request. |
| `GET /users/me/follow-requests` | signed in | Requests to follow you. |
| `POST /users/me/follow-requests/{requester_username}/accept` | signed in | Accepts a request. |
| `POST /users/me/follow-requests/{requester_username}/reject` | signed in | Declines a request, without telling the requester. |
| `POST /users/{username}/block` | signed in | Blocks an account and removes follows in both directions. |
| `DELETE /users/{username}/block` | signed in | Unblocks an account. |

## Posts

| Method and path | Access | What it does |
| --- | --- | --- |
| `POST /posts/upload` | signed in | Creates a post from `multipart/form-data` with `image` (up to 20 MB) and an optional `caption`. |
| `POST /posts` | signed in | Creates a post from JSON. |
| `GET /posts/{post_id}` | optional | One post. Private and moderated posts only for those allowed to see them. |
| `PATCH /posts/{post_id}` | signed in | Edits your post's caption. |
| `DELETE /posts/{post_id}` | signed in | Deletes your post. |
| `GET /posts/{post_id}/media` | optional | The post's image in its sizes. |
| `GET /posts/{post_id}/preview-image` | public | A permanent address for link previews, which checks the post and redirects to a fresh signed image link. |
| `POST /posts/{post_id}/like` | signed in | Likes or unlikes a post. |
| `GET /posts/{post_id}/likes` | optional | The like count, and whether you liked it. |
| `GET /posts/{post_id}/comments` | optional | The comments. |
| `POST /posts/{post_id}/comments` | signed in | Adds a comment or a reply. |
| `PATCH /posts/{post_id}/comments/{comment_id}` | signed in | Edits your comment. |
| `DELETE /posts/{post_id}/comments/{comment_id}` | signed in | Deletes your comment. |
| `POST /posts/{post_id}/comments/{comment_id}/like` | signed in | Likes or unlikes a comment. |

## Feeds

| Method and path | Access | What it does |
| --- | --- | --- |
| `GET /feed` | signed in | The home feed: posts from the people you follow, newest first. |
| `GET /feed/discovery` | optional | Posts from across Klar, newest first. Private accounts only for their followers; blocked accounts left out both ways. |

## Direct messages

| Method and path | Access | What it does |
| --- | --- | --- |
| `GET /chats` | signed in | Your conversations. |
| `POST /chats/send` | signed in | Sends a message to someone who follows you and whom you follow. |
| `GET /chats/unread-count` | signed in | Unread messages across all conversations. |
| `GET /chats/{conversation_id}/messages` | signed in | A conversation's messages. |
| `PATCH /chats/{conversation_id}/read` | signed in | Marks the conversation as read. |
| `PATCH /chats/messages/{message_id}` | signed in | Edits your message. |
| `DELETE /chats/messages/{message_id}` | signed in | Deletes your message. |
| `POST /chats/messages/{message_id}/reactions` | signed in | Adds or removes an emoji reaction. |

## Notifications

| Method and path | Access | What it does |
| --- | --- | --- |
| `GET /notifications` | signed in | Your notifications. |
| `PATCH /notifications/read` | signed in | Marks all as read. |
| `POST /notifications/stream-ticket` | signed in | A single-use ticket, valid 30 seconds, for opening the stream. |
| `GET /notifications/stream?ticket=…` | ticket | The live stream (Server-Sent Events) of notifications and messages. |

## Reports and moderation

| Method and path | Access | What it does |
| --- | --- | --- |
| `POST /reports` | signed in | Reports a post, comment, profile or message. See [Moderation](moderation.md) for the reasons. |
| `GET /moderation/reports` | signed in | The reports you filed and their outcome. |
| `POST /moderation/reports/{report_id}/recheck` | signed in | Asks once, within six months, for a dismissed report to be checked again. |
| `GET /moderation/decisions` | signed in | Statements of reasons about your content. |
| `GET /moderation/decisions/{decision_id}` | signed in | One statement. |
| `POST /moderation/decisions/{decision_id}/objection` | signed in | Objects to a decision, once, within six months. |
| `POST /feedback` | signed in | Sends feedback with up to three screenshots (`multipart/form-data`). |

## Admin

All routes in this section need an admin account. Routes that show content or evidence take a
written reason, which is logged.

### Reports, cases and decisions

| Method and path | What it does |
| --- | --- |
| `GET /admin/attention` | What is waiting for an admin, for the badges in Settings. |
| `GET /admin/reports` | The review queue: pending reports grouped by item, overdue first, then by severity. |
| `GET /admin/reports/closed` | Closed reports, most recently closed first. |
| `POST /admin/reports/{report_id}/dismiss` | Closes the report and the other pending reports on the same item, and lifts automatic restrictions. Can mark it manifestly unfounded. |
| `POST /admin/reports/{report_id}/remove` | Confirms a violation: removes the content, records the strike and sends the statement of reasons. |
| `POST /admin/cases` | Opens a case without a report: something the team found itself, or an authority's order (DSA Art. 9). |
| `GET /admin/moderation` | Held-back statements and objections waiting for an answer. |
| `POST /admin/moderation/decisions/{decision_id}/release` | Sends a held-back statement to its author. |
| `POST /admin/moderation/decisions/{decision_id}/objection` | Answers an objection. |
| `GET /admin/decisions` | Every decision, newest first, with filters. |
| `POST /admin/users/{username}/profile-removal` | Removes a profile picture, bio, display name or username. |
| `GET`, `POST /admin/audit-exports` | Lists past audit exports, or creates one: a ZIP of a period's moderation records for an authority. |

### Strikes, measures and report misuse

| Method and path | What it does |
| --- | --- |
| `GET /admin/violations` | The list of violation types and their points. |
| `GET /admin/standing` | Accounts that reached the warning threshold or are suspended. |
| `GET /admin/users/{username}/standing` | One account's strikes, score and suggested measure. |
| `POST /admin/users/{username}/measures` | Decides a warning or a suspension. |
| `POST /admin/users/{username}/lift-suspension` | Ends a suspension early. |
| `POST /admin/strikes/{strike_id}/open` | Opens a strike's copy of the removed content. |
| `GET /admin/report-misuse` | Reporters with manifestly unfounded reports, and the suggested measure. |
| `POST /admin/report-misuse/measure` | Warns a reporter or suspends their reports for 30 days. |
| `POST /admin/report-misuse/lift` | Ends a report suspension early. |

### Evidence

| Method and path | What it does |
| --- | --- |
| `GET /admin/evidence` | Evidence records, newest first, without content. |
| `POST /admin/evidence/{evidence_id}/open` | Opens a record with its content and audit trail. |
| `POST /admin/evidence/{evidence_id}/files/{file_id}` | One preserved file. |
| `POST /admin/evidence/{evidence_id}/supplement` | Adds the author's email address and registration date, or for a message the ten before it, to one record. |
| `POST /admin/evidence/{evidence_id}/hold` | Sets or lifts a legal hold, which keeps the record past its retention. |
| `POST /admin/evidence/{evidence_id}/authority-report` | Records that, when and to whom the content was reported, such as CSAM to the BKA. |

### Rights claims

| Method and path | What it does |
| --- | --- |
| `GET /admin/rights-claims` | Open claims, oldest first. |
| `POST /admin/rights-claims/{claim_id}/triage` | Marks a claim as being worked on. |
| `POST /admin/rights-claims/{claim_id}/request-evidence` | Asks the claimant for more, such as proof of authorship. |
| `POST /admin/rights-claims/{claim_id}/accept` | Hides the post and sends its author a statement of reasons. |
| `POST /admin/rights-claims/{claim_id}/decline` | Declines the claim, with a reason the claimant sees. |

### Accounts

| Method and path | What it does |
| --- | --- |
| `POST /admin/users/{username}/lock` | Locks an account that looks taken over. |
| `GET /admin/locks` | The incident log of locks. |
| `PATCH /admin/locks/{lock_id}` | Records the assessment: what an intruder could see, the risk, and whether it was reported to the data protection authority. |
| `POST /admin/locks/{lock_id}/unlock` | Unlocks an account. |
| `GET /admin/review-candidates` | Accounts with signs of a takeover, a bot or spam. |
| `POST /admin/users/{username}/review` | Opens a review with the account's recent activity. |
| `POST /admin/reviews/{review_id}/decide` | Closes a review and carries out its outcome. |
| `GET /admin/official-accounts` | The official accounts and their renames. |
| `POST /admin/official-accounts/{user_id}/username` | Renames an official account; staff names are allowed. |

### Feedback and legal updates

| Method and path | What it does |
| --- | --- |
| `GET /admin/feedback` | Feedback, newest first. |
| `GET /admin/feedback/screenshots/{screenshot_id}` | A feedback screenshot. |
| `PATCH /admin/feedback/{feedback_id}` | Sets a feedback's status and internal note. |
| `GET /admin/legal-updates` | Legal-update notices and how far they have been delivered. |
| `POST /admin/legal-updates` | Publishes a notice by hand. |

## Internal

| Method and path | Access | What it does |
| --- | --- | --- |
| `POST /internal/legal-updates` | `LEGAL_UPDATES_TOKEN` | The frontend deploy publishes the notice files. Each file is published once. |
| `GET /media/…` | public | Only with `STORAGE_PROVIDER=local`: serves the stored files. |
