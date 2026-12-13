# Klar

Klar is a photo-sharing social network with a chronological home feed. You see the posts of
the people you follow, newest first, and no algorithm decides what comes next. It is for people
who want to keep up with friends and family without ads, tracking or a ranking in between.

Klar is built and run from Germany under EU law. It is **pre-launch**:
[klarsocial.eu](https://www.klarsocial.eu) sits behind a passcode while a small group of friends
and family test it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/app-dark.png" />
  <img src="docs/images/app-light.png" alt="Three phone screens: the home feed, a post with its comments, and a direct-message conversation" />
</picture>

*The home feed, a post with its comments, and a direct-message conversation. The accounts and
photos are made up for these pictures.*

[![Klar-Stack](https://readme.cards/c/oAJKhl8xR2Hn.svg)](https://readme.cards)

## Why Klar

- **Chronological, always.** The home feed shows every post from the people you follow, newest
  first. Nothing is boosted, hidden or reordered.
- **No ads, no tracking.** There are no analytics or advertising cookies. Your browser only
  keeps what Klar needs to work, such as your sign-in and your language.
- **Your data stays yours.** Download your posts, messages and other data in one ZIP file, and
  delete your account at once, without a waiting period.
- **Fair moderation.** Klar follows the EU Digital Services Act. When the team acts against your
  content, you learn why and can object; a person reviews the objection.
- **Hosted in the EU.** Klar runs on Bunny.net in EU data centres and the UK, which an EU
  adequacy decision covers. Photos are stored in Germany.

## Features

- Photo posts with a caption. Location and camera data are removed on upload.
- Public or private profiles. A private account approves its followers.
- Likes, threaded comments with @mentions, and live notifications.
- Direct messages between people who follow each other, with replies, reactions and read
  receipts.
- Discovery: posts from across Klar, newest first. A personalised Discovery is *not yet* built.
- Reports on posts, comments, profiles and messages, and a public form for reporting illegal
  content without an account.
- A statement of reasons for every moderation decision about your content, and a way to object.
- German and English, light and dark, and an app icon for your home screen.

## Getting started

You need Rust 1.97, Node.js 20, PostgreSQL, Valkey or Redis, and MailHog
([details](docs/installation.md)).

```sh
cargo install sqlx-cli --version '^0.8'      # once
cp Klar/.env.example Klar/.env
cp klar-web/.env.example klar-web/.env.local
(cd Klar && cargo sqlx database create)
cd klar-web && npm install && npm run dev
```

Then open <http://localhost:3001/register> and create an account. The confirmation email waits
in MailHog at <http://localhost:8025>.

## Documentation

- [Introduction](docs/introduction.md): how Klar works, the words it uses, and where the data
  lives.
- [Installation](docs/installation.md): run the whole stack on your machine.
- [Guides](docs/README.md#guides): tests and checks, database changes, legal pages, release
  notes, texts and translations, deploying to Bunny.net.
- [Reference](docs/README.md#reference): every setting, command and API route, the moderation
  rules, and what Klar stores for how long.

## License

[GNU Affero General Public License v3.0](LICENSE).
