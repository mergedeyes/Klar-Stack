# Commands

## npm scripts

Run these in `klar-web/`.

| Command | What it does |
| --- | --- |
| `npm run dev` | Frees ports 3000, 3001, 1025 and 8025, then starts MailHog, the backend (after applying pending migrations) and the frontend's development server on port 3001, which reloads on changes. When one stops, the others stop too. |
| `npm run build` | Builds the frontend for production. |
| `npm run prod` | Like `dev`, but runs a production build: the backend from `Klar/target/release/Klar` with `ENV=production`, the frontend with `next start`. Build both first (`cargo build --release` in `Klar/`, `npm run build` here). |
| `npm run test:e2e` | Runs the browser tests. Needs the stack running; see [Run the checks and tests](../guides/checks-and-tests.md). |
| `npm run lint` | Runs ESLint with the project's settings. CI runs `npx eslint src e2e playwright.config.ts --max-warnings 0`. |
| `npm run clean` | Stops whatever listens on ports 3000, 3001, 1025 and 8025. |

`npm run dev` and `npm run prod` are put together from smaller scripts, which also work on
their own: `start:mailhog`, `start:backend`, `start:frontend`, `dev:base` (the frontend
without waiting for the backend), `start:base`, `run:backend:prod` and `run:frontend:prod`.

## Cargo

Run these in `Klar/`.

| Command | What it does |
| --- | --- |
| `cargo run` | Builds and starts the backend. It applies pending migrations at start. |
| `cargo build --release` | Builds an optimised backend into `target/release/Klar`. |
| `SQLX_OFFLINE=true cargo clippy --locked --all-targets --features integration-tests -- -D warnings` | The lint CI runs. Fails on any warning. |
| `SQLX_OFFLINE=true cargo test --locked --features integration-tests` | Unit and integration tests. Needs `DATABASE_URL` (a server where databases may be created) and `REDIS_URL`. |
| `cargo sqlx database create` | Creates the database in `DATABASE_URL`. |
| `cargo sqlx migrate add <name>` | Creates a new migration file in `migrations/`. |
| `cargo sqlx migrate run` | Applies pending migrations without starting the backend. |
| `cargo sqlx prepare` | Saves the descriptions of all `query!` macros to `.sqlx/`, for builds without a database. Needs the local database. |

The `sqlx` commands come from sqlx-cli: `cargo install sqlx-cli --version '^0.8'`.

## Helper scripts

| Script | What it does |
| --- | --- |
| `tools/prod-snapshot/snapshot.sh` | Builds an anonymised copy of the production database from the latest backup, in a container on your machine. See its [README](../../tools/prod-snapshot/README.md) for all subcommands. |
| `python3 .github/scripts/legal_notices.py check origin/main HEAD` | Checks that a change to the terms or the privacy policy comes with a notice, and that every notice file is valid. CI runs it on pull requests. |
| `python3 .github/scripts/legal_notices.py publish` | Publishes the notice files to the backend once the new legal pages are live. The frontend deploy runs it. |
| `node tools/build-app-icons.mjs <branding folder>` (in `klar-web/`) | Builds the app icons, the favicon and the icon list for the picker from the branding folder's `icons.json`. Commit the result. |
| `scripts/sync_prod_to_local.py` | Restores the latest production backup into your local database, then anonymises it with `scripts/anonymize_local_db.sql`. Unlike `tools/prod-snapshot`, the real data is in your local database until the anonymisation has run. |
| `scripts/sync_local_media.py` | After `sync_prod_to_local.py`: downloads the photos and avatars of a sample of posts (the most, middle and least liked and commented) into the local storage folder, with a read-only key. |

## GitHub workflows

| Workflow | When it runs | What it does |
| --- | --- | --- |
| CI (`ci.yml`) | Every pull request, or by hand | Backend: clippy, unit and integration tests. Frontend: type check and ESLint. Then the browser tests against a full stack. Parts a pull request doesn't touch are skipped. |
| Legal notices (`legal-notices.yml`) | Every pull request | `legal_notices.py check`. The label `legal: no notice` lets a typo fix through. |
| Build and deploy backend (`backend.yml`) | Push to `main` that changes `Klar/` | Builds the backend image and switches the `backend` container to it. |
| Build and deploy frontend (`frontend.yml`) | Push to `main` that changes `klar-web/` | Sets the legal pages' *Stand* dates, builds the image, switches the `frontend` container, then publishes new legal notices. |
| Build and deploy db image (`db-image.yaml`) | Push to `main` that changes `deploy/postgres/` | Builds the database image and switches the `db` container. |
| Build and deploy backup sidecar (`backup-sidecar.yml`) | Push to `main` that changes `deploy/postgres-backup/` | Builds the backup image and switches the `db-backup` container. |
| Build and deploy valkey image (`valkey-image.yml`) | Push to `main` that changes `deploy/valkey/`, or by hand | Builds the Valkey image and switches the `redis` container. |

A newer run of a deploy workflow cancels one that is still running.
