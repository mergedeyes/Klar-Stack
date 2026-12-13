# Data and retention

What Klar stores, how long it keeps it, and what people get when they download their data.
Klar is run under the GDPR, so every kind of personal data has a purpose and an end. The
binding description for users is the privacy policy (*Datenschutzerklärung*) on the site.

## What Klar stores

| Data | Notes |
| --- | --- |
| Account | Email address, username, display name, bio, profile picture, the password as an Argon2 hash, when the terms were accepted, language and settings. |
| Posts | The photo in three sizes, with location and camera data (EXIF) removed, and the caption. |
| Interactions | Comments, likes, follows, follow requests and blocks. |
| Direct messages | Stored on the server. They are *not yet* end-to-end encrypted. |
| Notifications | Likes, comments, follows and requests addressed to you. |
| Sessions | Refresh tokens, stored as hashes, never in plain text. |
| Discovery interactions | Only with consent to personalised Discovery: which posts you liked, unliked or commented on. Withdrawing consent deletes them. |
| Moderation | Reports, notices, rights claims, decisions with their statements of reasons, strikes, and evidence records. |
| Feedback | What testers send through the feedback form, with optional screenshots and technical details they saw before sending. |

## How long it is kept

| Data | Deleted |
| --- | --- |
| An account with its posts, comments, likes and messages | At once when its owner deletes it, including their messages in other people's chats. Evidence records and moderation decisions keep their own periods below. |
| Accounts that never verified their address | 30 days after sign-up, a week after a reminder with a fresh link. |
| Permanently suspended accounts | 183 days after the decision, when the objection window has passed. |
| Read notifications | After 90 days. Unread ones after a year. |
| Expired refresh tokens | Regularly, once expired. A refresh token is valid for 30 days. |
| Discovery interactions | Whole months at a time, once all their entries are 12 months old, so an entry stays 12 to 13 months. |
| Content removed by moderation | When the objection window has passed, so an accepted objection can restore it. CSAM is deleted as soon as its evidence copy is complete. |
| Reports and notices | Six months after their decision, unless a strike, an evidence record or a pending objection still rests on them. |
| Moderation decisions | Three years after the decision, its lifting or the answer to an objection, unless an active strike or suspension rests on them. |
| Rights claims | Three years after their decision. |
| Strikes | When they expire: after 90 days to a year, depending on severity. The most severe never expire. |
| Evidence records | When the report is dismissed, or 183 days after a removal decision, unless a legal hold is set. |
| Account reviews | After a year. |
| Measures against people who misuse the public forms | A year after they end. |
| The log of audit exports | After three years. |
| Feedback | A year after it was sent. Screenshots 30 days after the feedback is done, at the latest 90 days after sending. |
| Database backups | After 14 days. |

The hourly clean-up jobs are in `Klar/src/retention.rs`, `Klar/src/evidence.rs` and
`Klar/src/standing.rs`. The periods are still under legal review.

## The data download

Under **Settings**, everyone can download their data (GDPR Art. 15 and 20). The download is a
ZIP file:

| File | Contents |
| --- | --- |
| `data.json` | Your data, readable as text. |
| `avatar.<ext>` | Your profile picture. |
| `media/<post id>/<n>.<ext>` | Your photos, in full size. |

`data.json` has these sections:

| Section | Contents |
| --- | --- |
| `export_info` | When the download was made, and any files that couldn't be included. |
| `profile` | Your account: email, username, display name, bio, when you signed up, accepted the terms, consented to personalised Discovery, and your settings. |
| `posts` | Your posts with caption, counts and files. |
| `comments` | Your comments. |
| `likes_given` | The posts and comments you liked. |
| `discovery_interactions` | What was stored for personalised Discovery. |
| `following`, `followers` | Who you follow and who follows you, since when. |
| `blocked_users` | Whom you blocked. |
| `follow_requests` | Requests you sent and received. |
| `legal_updates` | The notices about the terms and privacy policy you saw or accepted. |
| `feedback_sent` | Your feedback, with its screenshots. |
| `notifications_received` | Your notifications. |
| `conversations` | Your direct messages. |
| `moderation` | Decisions about your content, your strikes, and the reports, notices and rights claims you filed. |

Passwords and tokens are left out; they are security data, not something to take elsewhere.

## In your browser

Klar uses no analytics or advertising cookies. The browser keeps:

| Name | Kind | What for |
| --- | --- | --- |
| `klar_access_token`, `klar_refresh_token` | local storage | Keeping you signed in. |
| `klar_access_token`, `klar_refresh_token` | cookies set by the API | The same, where the browser accepts cookies from `api.klarsocial.eu`. |
| `klar_locale` | cookie | The language you picked. |
| `klar_app_icon` | cookie | The app icon you picked for this device. |
| `klar_gate` | cookie | Before launch: that you entered the passcode. |
| `klar_profile_draft` | session storage | Unsaved changes to your profile, until you save them or close the tab. |

## Sub-processors

Companies that process personal data for Klar, each under a data processing agreement
(GDPR Art. 28):

| Company | What for | Where |
| --- | --- | --- |
| Bunny.net | Hosting, CDN, database, photo storage | Photos in Germany. The app runs in EU data centres, Frankfurt always and others when needed, and in the UK, which an EU adequacy decision covers. |
| Scaleway | Sending emails | France, Paris region |

[Healthchecks.io](https://healthchecks.io) (Latvia) gets a content-free "still running" signal
from the servers and after every backup. It receives no user data.
