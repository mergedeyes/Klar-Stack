# Introduction

Klar is a social network for sharing photos with the people you know. You follow people, and
your home feed shows their posts in the order they were posted. Klar runs as a website at
[klarsocial.eu](https://www.klarsocial.eu) and [klarsocial.de](https://www.klarsocial.de). On
a phone you can add it to your home screen, and then it opens like an app.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/profile-dark.png" />
  <img src="images/profile-light.png" width="300" alt="A profile with avatar, bio, follower counts and a grid of photo posts" />
</picture>

*A profile: name, bio, counts and a grid of posts that loads more as you scroll.*

## The words Klar uses

| Word | Meaning |
| --- | --- |
| Home feed | The posts of the people you follow, newest first. It is never ranked. |
| Discovery | Posts from across Klar, newest first. Private accounts only appear for their followers. |
| Personalised Discovery | An opt-in setting. When it is on, Klar stores which posts you like, unlike or comment on, for a ranking of Discovery that is *not yet* built. Switching it off deletes what was stored. |
| Private account | An account whose posts only its approved followers see. Following it sends a *follow request*. |
| Block | Ends follows in both directions. A blocked person can't follow you, like or comment, and neither of you sees the other's posts. |
| Direct message | A private message between two people who follow each other. |
| Report | A signed-in user tells the team that a post, comment, profile or message breaks the rules. |
| Notice | A report about illegal content through the public form, by anyone, with or without an account. The sender follows it through a private link. |
| Rights claim | A report about copyright or a similar right through its own public form. Rights claims are possible for posts only. |
| Automatic first response | Some report reasons hide the content at once or put it behind a warning until a moderator has looked. See [Moderation](reference/moderation.md). |
| Statement of reasons | What the author of moderated content receives: what happened, on which ground, and whether it was automated. |
| Objection | The author's answer to a statement of reasons. It is possible once per decision, within six months, and a person reviews it. |
| Strike | Points an account gets when the team removes its content. Each type of violation has fixed points, which expire except for the most severe types. |
| Measure | A warning, a suspension for 7 or 30 days, or a permanent suspension. The total of an account's points suggests one, and an admin decides. |
| Evidence record | An encrypted copy of reported content that is likely illegal, kept so that deleting the content doesn't destroy the evidence. Every opening is logged with a reason. |
| Legal update | A short summary of a change to the terms or the privacy policy. Existing users see it in the app and get it by email. |
| Official account | An account with a verified address at klarsocial.eu, the only kind that may use staff names such as "klar". |
| Account lock | An admin locks an account that looks taken over. It is signed out everywhere, and its owner gets a link to set a new password. |

## How the parts fit together

Klar has two programs: the **backend**, which holds the data and answers the API, and the
**frontend**, which draws the pages. In production, all containers run in one Bunny.net Magic
Containers app and reach each other on `localhost`.

| Part | What it does | Code |
| --- | --- | --- |
| Frontend | Draws the pages, in German or English. A passcode gate keeps the site private before launch; it does not protect the API. | `klar-web/` (Next.js 16, React 19) |
| Backend | The API at `api.klarsocial.eu`. Signs people in, stores posts, sends emails and notifications, and runs the hourly clean-up jobs. | `Klar/` (Rust, axum, sqlx) |
| Database | All data except files. The backend applies its migrations at start. | PostgreSQL 18, `deploy/postgres` |
| Valkey | Passes live notifications between backend instances, and holds the 30-second tickets for the notification stream. Nothing in it has to survive a restart. | `deploy/valkey` |
| Storage | Photos in a Bunny.net storage zone in Germany, delivered by a CDN through signed links that expire. Evidence copies go to a second zone without a public address. | `Klar/src/storage.rs` |
| Backup sidecar | Saves the database to a private storage zone every night and keeps 14 days. | `deploy/postgres-backup` |
| Email | Sign-up, password reset, statements of reasons and legal updates, through Scaleway in Paris. MailHog catches them on your machine. | `Klar/src/email.rs` |

The browser talks to the backend directly. It sends a short-lived access token (15 minutes)
with each request and gets a new one with a refresh token, which changes on every use. The
notification stream is a long-lived connection; it opens with a single-use ticket, so no token
ever appears in a URL.

When someone posts, the backend writes the post into the feed of every follower right away.
Reading the home feed is then one quick lookup, and following or blocking someone fills or
cleans up that feed.

## Where the data lives

- The app runs on Bunny.net in EU data centres: Frankfurt all the time, other EU sites and the
  UK when they are needed. The EU treats the UK as safe for personal data (an *adequacy
  decision*), so no extra safeguards are needed.
- Photos are stored in Germany. Location and camera data (EXIF) are removed on upload.
- Emails are sent through Scaleway, a French provider, from its Paris region.
- Healthchecks.io in Latvia gets a short "still running" signal from the servers. It receives no
  user data.

What Klar stores, how long it keeps it and what the data download contains is listed in
[Data and retention](reference/data.md).
