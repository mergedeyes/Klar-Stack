# Klar

Klar is a photo-sharing social network with a **strictly chronological home feed**: no algorithm decides what you see from the people you follow, no ads, no tracking. It is built and run from Germany under EU law, and treats privacy and legal compliance as part of the product rather than an afterthought.

Klar is **pre-launch**. The live site ([klarsocial.eu](https://www.klarsocial.eu)) sits behind a passcode while a small group of friends and family test it. Everything from the test is deleted before launch, except the accounts whose owners asked to keep them.

**Contents:** [Principles](#principles) · [Features](#features) · [Safety and moderation](#safety-and-moderation) · [Privacy and your data](#privacy-and-your-data) · [Architecture](#architecture) · [Development](#development) · [Deployment](#deployment) · [Not built yet](#not-built-yet) · [License](#license)
[![Klar-Stack](https://readme.cards/c/oAJKhl8xR2Hn.svg)](https://readme.cards)
## Principles

- **Chronological, always.** The home feed shows posts from people you follow, newest first. Nothing is boosted, hidden or reordered. Discovery is the only page that may ever be ranked, and it is personalised only for people who opt in.
- **No ads, no tracking.** Your browser only keeps what Klar needs to work, such as your sign-in and your language. There are no analytics or advertising cookies.
- **Your data stays yours.** You can download your data in one ZIP and delete your account at any time, with no waiting period.
- **EU hosting.** Klar runs on Bunny.net in EU data centres and the UK, which an EU adequacy decision covers; photos are stored in Germany. Email goes through an EU provider.

## Features

### Posts and profiles
- Post a photo with a caption; location and camera data (EXIF) are stripped on upload.
- Edit captions, delete posts.
- Profiles with avatar, display name, bio and a post grid that loads more as you scroll.
- Every post has its own page (`/posts/<id>`). Opened from the app, it appears over the feed; opened from a shared link, it gets a full-screen layout.
- Every post has a share button: the system share sheet on phones, "copy link" on desktop. Shared links show a preview (author, caption, image) in messengers, but only for public accounts.
- **Your activity:** the posts you liked and the comments you wrote, newest first, so you can find and undo them.

### Feeds and discovery
- **Home feed:** posts from people you follow, newest first. New posts wait behind a "new posts" button instead of pushing the feed around. On phones you can pull to refresh.
- **Discovery:** posts from across Klar, newest first.
- **Personalised Discovery** is opt-in: if you switch it on, Klar stores which posts you like, unlike or comment on, for a ranking that isn't built yet. Switching it off deletes them.
- **Search** for people by username or display name.

### People
- Follow and unfollow; followers and following lists.
- **Private accounts:** posts are visible only to approved followers. Follow requests can be accepted from the notification, the requester's profile or a dedicated page.
- Block users: they can no longer follow you, like or comment.

### Conversation
- Likes on posts and comments; threaded comments with replies and @mentions; edit and delete your own comments.
- Real-time notifications for likes, comments, follows and follow requests.
- **Direct messages** between people who follow each other: replies, emoji reactions, read receipts, editing and deleting, all in real time.

### Accounts and the app
- Sign-up with email verification, password reset, password change (signs out other sessions).
- Usernames of 3–30 characters (letters, digits, underscores), unique regardless of case, changeable every 14 days. Staff names like "klar" or "support" are kept for the team's official accounts.
- **German and English**, for the app and its emails. Klar follows the browser's language until you pick one.
- Follows the device's light or dark setting; several app icons to choose from; can be added to the home screen.
- A welcome guide for new accounts, "What's new" notes after updates, and in-app feedback with optional screenshots.

## Safety and moderation

Klar follows the EU Digital Services Act (DSA) for handling reports. Apart from the automatic first response below, a person makes every decision, and each one is logged with who, when and why.

- **Reporting:** posts, comments, profiles and direct messages can be reported. The reasons are spam, harassment, hate speech, violence, self-harm, sexual content, child sexual abuse material (CSAM), intimate images shared without consent, terrorism, extremism, illegal goods, fraud, impersonation and "other".
- **Notices without an account (DSA Art. 16):** anyone can report illegal content by its link through a public form. They follow the notice through a private link and hear the outcome by email.
- **Automatic first response:** a CSAM or intimate-image report hides the content at once. Violence, self-harm, sexual-content and terrorism reports put the content behind a warning until a moderator has looked. Only reports from verified accounts at least a day old, without a record of unfounded reports, do this. All other reports go to the top of the queue for a person.
- **Statements of reasons (DSA Art. 17):** every removal, hide or warning tells the author what happened, on which ground and whether it was automated, in the app and by email. The author can object once within six months, and a person reviews the objection.
- **Report outcomes (DSA Art. 16):** people who report learn whether it led to action.
- **Strikes and account measures:** a moderator who removes content picks the matching type from a fixed list of violations. Each type has a written description and a fixed number of points. Points expire, and their total suggests a warning, a suspension or a permanent suspension. A person decides every measure, and the user gets a statement of reasons they can object to. Suspended accounts are read-only and hidden from everyone else. A permanent suspension deletes the account once the objection window has passed. Everyone can see their own standing on an account status page.
- **Profile moderation:** a profile picture, bio, display name or username can be removed on its own, instead of acting against the whole account.
- **Misuse of reporting (DSA Art. 23):** a moderator can mark a dismissed report as manifestly unfounded. Repeated ones can lead to a warning, then to a 30-day suspension of the person's reports; a moderator decides each step.
- **Evidence preservation:** content reported for a likely-illegal reason is copied at once, including every later edit, so deleting it doesn't destroy the evidence. Copies are encrypted, kept apart from everything else, opened only with a logged reason, and deleted when the report is dismissed or six months after the decision.
- **Rights claims:** rightsholders can report copyright or other infringements through a public form, with or without an account, and follow their claim through a private link. An accepted claim hides the post and can be reversed by the uploader's objection.
- **Taken-over accounts:** a moderator can lock an account that looks compromised. The account is signed out everywhere, and its owner gets an email with a link to set a new password. An account review page shows an account's recent activity. It flags signs of bots or spam using only data Klar already stores, and nothing is locked or banned automatically.
- **Admin tools:**
  - a review queue for reports, rights claims, objections and preserved evidence, which flags cases open for more than 30 days;
  - cases the team opens itself or on an authority's order (DSA Art. 9);
  - a log of every decision;
  - an audit export of a period's moderation records for authorities, pseudonymised and without any content.

## Privacy and your data

- **Data export (GDPR Art. 15/20):** a ZIP with your photos and a JSON file of your data: profile, posts, comments, likes, follows, messages, notifications, feedback, and moderation decisions about you.
- **Account deletion:** immediate. Your posts, comments, likes and messages go with it, including your messages in other people's chats.
- **Retention:** an hourly job deletes what Klar no longer needs to keep:
  - read notifications after 90 days, unread ones after a year;
  - reports six months after their decision, and moderation decisions after three years, unless a strike or an open case still depends on them;
  - accounts that never verified their email address after 30 days.
- **Legal pages:** Impressum, privacy policy (Datenschutzerklärung), terms of use, and a plain-language Transparency page. Their "Stand" date is set automatically from the last change.
- **Consent:** you must accept the terms at sign-up, and Klar records it. When the terms or the privacy policy change, existing users get a short summary in the app and by email. A change to the terms has to be accepted again.
- **Sub-processors:**
  - Bunny.net (hosting, CDN, storage, database; EU and UK);
  - Scaleway (email; France);
  - Healthchecks.io (uptime and backup monitoring, no user data; Latvia).

## Architecture

| Part | Technology |
| --- | --- |
| Backend API | Rust, [axum](https://github.com/tokio-rs/axum) 0.8, [sqlx](https://github.com/launchbadger/sqlx) (`Klar/`) |
| Frontend | Next.js 16, React 19, Tailwind CSS, next-intl (`klar-web/`) |
| Database | PostgreSQL 18, self-hosted; migrations run on backend startup |
| Media | S3-compatible storage behind a CDN, with signed, expiring URLs |
| Real-time | Server-Sent Events, fanned out across backend instances through Valkey (Redis-compatible) pub/sub |
| Email | Scaleway Transactional Email (MailHog locally) |
| Hosting | Bunny.net Magic Containers |

```
Klar/                  Rust backend: handlers in src/handlers/, routes in src/routes.rs, migrations/
klar-web/              Next.js frontend: pages in src/app/, API client in src/lib/api.ts, texts in messages/
klar-web/legal-updates Notices about changes to the terms and the privacy policy
deploy/                Postgres, backup-sidecar and Valkey images
tools/                 prod-snapshot: an anonymised copy of production data for local work
docs/                  manual-checks.md (what to test by hand), admin-runbook.md (how the team moderates)
```

<details>
<summary><strong>Technical details</strong></summary>

**Auth.** Short-lived JWT access tokens (15 minutes) sent as a Bearer header, since the sites (klarsocial.eu/.de) and the API are on different domains. Refresh tokens are stored hashed and rotated on every use. Passwords use Argon2. Tokens never travel in URLs; the notification stream uses a single-use, 30-second ticket. Locking an account deletes its refresh tokens and rejects its access tokens that haven't expired yet.

**Feeds.** Fan-out on write into `feed_items`, backfilled on follow and cleaned up on unfollow or block. Paging uses a `(created_at, id)` keyset cursor, so posts with the same timestamp are never skipped.

**Media.** Every upload yields three sizes (thumbnail, medium, full). Client-facing URLs are signed and valid for 6–12 hours, so a copied link stops working after an unfollow or a switch to private; every deletion also purges the CDN. Link previews use a permanent `/posts/<id>/preview-image` address that re-checks the post and redirects to a freshly signed URL.

**Data model.** UUIDv7 keys; denormalised counters updated in the same transaction as the change; hash-partitioned likes and notifications. Interactions for a future Discovery ranking go into a monthly-partitioned log (`post_events`), only with consent, and are kept for 12 to 13 months. The home feed never reads it.

**Evidence.** Files are kept in a separate storage zone without a public URL, and text is sealed in the database. Both are encrypted with AES-256-GCM, with the key only in the backend's environment. Every access and change is recorded in an append-only audit log. An hourly sweeper retries copies, seals text stored while no key was set, and purges expired records.

**Operations.**
- Daily database backups go to a private storage zone; missed slots are caught up, and a dead-man's switch alerts when backups stop.
- Per-route rate limits, stricter on sign-in and public forms.
- The backend and the frontend each check themselves every 5 minutes (the backend its database and Valkey, the frontend the rendered `/welcome` page), then ping their own healthchecks.io check (`UPTIME_HEALTHCHECK_URL`). A failed check alerts at once; silence alerts after 10 minutes.

</details>

## Development

**You need:**
- Rust (1.97, as in CI) and Node.js 20;
- PostgreSQL, Valkey or Redis, and [MailHog](https://github.com/mailhog/MailHog), running locally;
- a `Klar/.env`. The variables are listed in `Klar/Dockerfile`; set `STORAGE_PROVIDER=local` to store files on disk.

**Run everything:**

```sh
cd klar-web
npm install
npm run dev     # MailHog, the backend on :3000 (runs migrations first) and the frontend on :3001
```

**Realistic data:** `tools/prod-snapshot/` builds an anonymised copy of the production database, with the structure and volumes of production and nothing personal. See its [README](tools/prod-snapshot/README.md).

**Checks** (CI runs these on every pull request):

```sh
(cd Klar && SQLX_OFFLINE=true cargo clippy --locked --all-targets --features integration-tests -- -D warnings)
(cd klar-web && npx tsc --noEmit && npx eslint src e2e playwright.config.ts --max-warnings 0)
```

**Integration tests** run the API against a real Postgres (a fresh database per test) and Valkey or Redis. They cover accounts, chats, moderation, standing, evidence, notices, rights claims, account locks and reviews, retention, the audit export and more. CI runs them on every pull request; locally, with both running:

```sh
cd Klar
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres REDIS_URL=redis://127.0.0.1:6379 \
SQLX_OFFLINE=true cargo test --features integration-tests integration_tests
```

**Browser tests** (Playwright) cover what only a real page shows:
- the layout, posts, sharing and link previews;
- sign-up, settings, chats and live notifications;
- the moderation and admin flows.

CI runs them against a full stack on every pull request. See [klar-web/e2e](klar-web/e2e/README.md) to run them locally.

After changing a `query!` macro, regenerate the offline cache with `cargo sqlx prepare`. For changes to how the app behaves, go through the matching sections of [docs/manual-checks.md](docs/manual-checks.md); the pull-request template asks for them.

## Deployment

Pushing to `main` builds Docker images for the backend and the frontend and deploys them to Bunny.net. A newer deploy cancels one still running.

The backend's settings are environment variables declared in `Klar/Dockerfile` and filled in on Bunny. Besides the usual database, email, Valkey (`REDIS_URL`) and storage settings, the evidence store needs its own storage zone and an encryption key (`EVIDENCE_S3_STORAGE_*`, `EVIDENCE_ENCRYPTION_KEY`).

Once the new legal pages are live, the frontend deploy publishes their change notices from `klar-web/legal-updates/`. CI refuses a change to the terms or the privacy policy that comes without a notice.

## Not built yet

- A ranking for Discovery, built only from the interactions of people who opted in.
- Rights claims for comments and profiles (posts only for now); UrhDaG-specific obligations.
- Age verification at sign-up.
- End-to-end encryption for direct messages.
- English versions of the legal pages (they are in German only).
- A written guide for testers in the repo.

## License

[GNU Affero General Public License v3.0](LICENSE).
