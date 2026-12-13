# Configuration

Every container is configured with environment variables. On your machine, the backend reads
them from `Klar/.env` and the frontend from `klar-web/.env.local`; the `.env.example` files next
to them are a starting point. Variables set in the environment win over the files. In
production, the values are filled in on Bunny.net; each Dockerfile declares its variables, so
Bunny lists them.

An empty value counts as unset, except where a table says otherwise.

## Backend

### Required

The backend stops at start when one of these is missing.

| Variable | Description | Example |
| --- | --- | --- |
| `DATABASE_URL` | The PostgreSQL connection string. | `postgres://postgres:postgres@localhost:5432/klar` |
| `JWT_SECRET` | Signs the access tokens. Changing it makes the current access tokens invalid; browsers then get new ones with their refresh token. Must not be empty. | Output of `openssl rand -hex 32` |
| `EMAIL_PROVIDER` | How emails are sent: `local` (plain SMTP without login, for MailHog), `ionos` (SMTP with login), `resend` (the Resend API) or `scaleway` (Scaleway Transactional Email). | `local` |

### Server

| Variable | Default | Description |
| --- | --- | --- |
| `HOST` | `0.0.0.0` | The address the server listens on. |
| `PORT` | `3000` (`8080` in the image) | The port the server listens on. |
| `BASE_URL` | `http://localhost:<PORT>` | The site's address. Links in emails start with it. Set it to the frontend's address, such as `https://www.klarsocial.eu`. |
| `CORS_ORIGINS` | `http://localhost:5173` | The sites whose pages may call the API, comma-separated. On your machine: `http://localhost:3001`. |
| `REDIS_URL` | `redis://127.0.0.1:6379` | Valkey or Redis, for live notifications across backend instances and for the notification-stream tickets. In production with the password: `redis://:<password>@127.0.0.1:6379`. |
| `ADMIN_EMAILS` | (empty) | Addresses whose accounts are admins, comma-separated, case doesn't matter. An account only counts once its address is verified. Admins also get the alert emails. |
| `ENV` | (empty) | `production` marks the sign-in cookies `Secure` and `SameSite=None`, which browsers need across the `.eu` and `.de` sites. Otherwise they are `SameSite=Lax`. The API itself uses the `Authorization` header. |
| `RUST_LOG` | `info,sqlx::postgres::notice=warn` | Which log lines are written, in [`tracing` filter syntax](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/filter/struct.EnvFilter.html). `debug` also logs every request and routine user action. |
| `NO_COLOR` | (empty) | Any value turns off colours in the log, for log viewers that show them as codes. |

### Rate limits and proxies

| Variable | Default | Description |
| --- | --- | --- |
| `AUTH_RATE_LIMIT_PER_MIN` | `15` | Requests per minute and address to sign-up, sign-in and the other `/auth` routes, the public notice and rights-claim forms, and `/internal/legal-updates`. Raise it for local work and browser tests. |
| `GENERAL_RATE_LIMIT_PER_MIN` | `500` | Requests per minute and address to all other routes. |
| `TRUSTED_PROXY_HOPS` | `1` | How many proxies in front of the backend add to `X-Forwarded-For`. The client's address is taken from that many entries from the right; anything further left could be made up by the client. `1` is right behind Bunny's CDN. |
| `DEBUG_CLIENT_IP` | `false` | `true` turns on `GET /debug/client-ip`, which shows what the server sees of the caller's address, for checking `TRUSTED_PROXY_HOPS`. Leave it off otherwise. |

### Email

| Variable | Default | Description |
| --- | --- | --- |
| `SMTP_HOST` | `localhost` | The SMTP server for `local` and `ionos`. For `scaleway`, the region (`fr-par` when empty). Not used by `resend`. |
| `SMTP_PORT` | `1025` | The SMTP port for `local` and `ionos`. 1025 is MailHog's. |
| `SMTP_PASS` | (empty) | The credentials. `ionos`: the mailbox password. `resend`: the API key. `scaleway`: the secret key and the project id, separated by `\|`, as `SECRET_KEY\|PROJECT_ID`. Not used by `local`. |
| `SMTP_FROM` | `noreply@klar.social` | The sender address. With `ionos`, also the login. |
| `EMAIL_REPLY_TO` | `kontakt@klarsocial.eu` | Where replies go. Set but empty: no `Reply-To` header. |

### Storage

| Variable | Default | Description |
| --- | --- | --- |
| `STORAGE_PROVIDER` | `bunny` | Where photos are stored: `s3` (Bunny's S3-compatible API, as in production), `local` (on disk, for development) or `bunny` (Bunny's own storage API). |
| `S3_STORAGE_ENDPOINT` | — | With `s3`, required. The storage endpoint, such as `https://de-s3.storage.bunnycdn.com`. |
| `S3_STORAGE_BUCKET` | — | With `s3`, required. The storage zone's name. |
| `S3_STORAGE_ACCESS_KEY` | the bucket | The access key id. On Bunny, it is the zone's name, so it can stay empty. |
| `S3_STORAGE_SECRET_ACCESS_KEY` | — | With `s3`, required. The zone's password. The older name `S3_STORAGE_SECRET_KEY` also works. |
| `S3_STORAGE_REGION` | from the endpoint | The region for request signing, such as `de` for `de-s3.storage.bunnycdn.com`. |
| `S3_PUBLIC_STORAGE_URL` | — | With `s3`, required. The CDN address photos are served from, such as `https://cdn.klarsocial.eu`. |
| `BUNNY_STORAGE_ENDPOINT`, `BUNNY_STORAGE_BUCKET`, `BUNNY_STORAGE_ACCESS_KEY`, `BUNNY_PUBLIC_STORAGE_URL` | — | With `bunny`, all required: endpoint, zone name, zone password and CDN address. |
| `LOCAL_STORAGE_DIR` | `./uploads` | With `local`: the folder for photos. The backend serves it under `/media`. |
| `LOCAL_STORAGE_PUBLIC_URL` | `http://localhost:3000` | With `local`: the backend's own address, for photo links. |
| `BUNNY_TOKEN_KEY` | (empty) | The pull zone's token authentication key. Photo links are then signed and expire after 6 to 12 hours. Without it, links are not signed. Not used with `local`. |
| `BUNNY_API_KEY` | (empty) | A Bunny.net API key. Deleted photos are then cleared from the CDN at once. Without it, the CDN keeps its copy until it expires. |

### Evidence

Evidence copies of reported content go to their own storage zone and are encrypted. See
[Moderation](moderation.md#evidence).

| Variable | Default | Description |
| --- | --- | --- |
| `EVIDENCE_S3_STORAGE_BUCKET` | — | The evidence zone's name. It must not be the photo zone. |
| `EVIDENCE_S3_STORAGE_SECRET_ACCESS_KEY` | — | The evidence zone's password. Without both values, files of reported content that gets deleted stay where they are until the zone is configured. |
| `EVIDENCE_S3_STORAGE_ENDPOINT` | `S3_STORAGE_ENDPOINT` | The evidence zone's endpoint. |
| `EVIDENCE_LOCAL_STORAGE_DIR` | `./evidence` | With `STORAGE_PROVIDER=local`: the folder for evidence files. |
| `EVIDENCE_ENCRYPTION_KEY` | (empty) | At least 32 characters. Encrypts evidence files and text. Without it, files stay at their original place and text is stored unencrypted; the hourly job encrypts them once a key is set. With `STORAGE_PROVIDER=local`, a fixed development key is used instead. Changing it makes existing copies unreadable. |
| `EVIDENCE_RETENTION_DAYS` | `183` | How long evidence is kept after a removal decision, unless a legal hold is set. |

### Deploy and monitoring

| Variable | Default | Description |
| --- | --- | --- |
| `LEGAL_UPDATES_TOKEN` | (empty) | The frontend deploy sends it to publish [legal-update notices](../guides/legal-changes.md). Empty turns the endpoint off. Must match the GitHub secret of the same name. |
| `UPTIME_HEALTHCHECK_URL` | (empty) | A [Healthchecks.io](https://healthchecks.io) check. Every 5 minutes the backend checks its database and Valkey, then pings the check, or its `/fail` address when something is wrong. |

## Frontend

The `NEXT_PUBLIC_` variables are built into the pages, so they must be set when the frontend is
built: in `.env.local` locally, and as GitHub variables for the deploy.

| Variable | Default | Description |
| --- | --- | --- |
| `NEXT_PUBLIC_API_URL` | — | Required. The backend's address, such as `http://localhost:3000` or `https://api.klarsocial.eu`. |
| `NEXT_PUBLIC_STORAGE_URL` | — | Where photos are served from: `http://localhost:3000/media` locally, the CDN address in production. |
| `NEXT_PUBLIC_SITE_URL` | `https://www.klarsocial.eu` | The site's own address, for absolute links in link previews. |
| `SITE_ACCESS_PASSCODE` | (empty) | The passcode for the pre-launch gate. Empty turns the gate off. The gate only guards pages, not the API. |
| `TRUSTED_PROXY_HOPS` | `1` | As for the backend; used to rate-limit passcode attempts per address. |
| `UPTIME_HEALTHCHECK_URL` | (empty) | A Healthchecks.io check. Every 5 minutes the frontend renders its own `/welcome` page and pings the check, or `/fail` when the page doesn't render. |
| `ENABLE_COEP` | (empty) | `true` adds the `Cross-Origin-Embedder-Policy: require-corp` header. Off by default, because it blocks images loaded from the CDN outside Next's image handling. |
| `PORT` | `3000` in the image | The port the frontend listens on. `npm run dev` uses 3001. |

### Browser tests

| Variable | Default | Description |
| --- | --- | --- |
| `E2E_BASE_URL` | `http://localhost:3001` | The frontend the tests open. |
| `E2E_API_URL` | `http://127.0.0.1:3000` | The backend the tests call to set up users and posts. |
| `E2E_DATABASE_URL` | (empty) | A throwaway database the tests may write to directly, to verify accounts and make an admin. Without it, those tests skip. |

## Database container

| Variable | Default | Description |
| --- | --- | --- |
| `POSTGRES_USER` | `klar` | The database user. |
| `POSTGRES_DB` | `klar` | The database name. |
| `POSTGRES_PASSWORD` | (empty) | Required; the container refuses to start without it. |
| `POSTGRES_HOST_AUTH_METHOD` | `scram-sha-256` | How passwords are checked. |
| `POSTGRES_SSL_CERT`, `POSTGRES_SSL_KEY` | (empty) | A certificate and key for TLS. Without them, the container makes a self-signed one, which is enough for the connection on `localhost`. |

## Backup sidecar

| Variable | Default | Description |
| --- | --- | --- |
| `PGHOST`, `PGPORT`, `PGUSER`, `PGDATABASE` | `localhost`, `5432`, `klar`, `klar` | The database to back up. |
| `PGPASSWORD` | — | Required. The database password. |
| `S3_ENDPOINT` | — | Required. The backup zone's S3 endpoint. |
| `S3_BUCKET` | — | Required. The backup zone's name. |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | — | Required. The zone's name and password. |
| `S3_PREFIX` | `backups` | The folder in the zone. |
| `RETENTION_DAYS` | `14` | Backups older than this are deleted. |
| `BACKUP_TIME` | `03:00` | When the daily backup runs, `HH:MM` in UTC. A missed backup is caught up when the container starts. |
| `BACKUP_RETRY_SECONDS` | `3600` | The wait after a failed backup. |
| `BACKUP_TOLERANCE_MINUTES` | `20` | A backup taken up to this many minutes before `BACKUP_TIME` counts for that day's slot, so a catch-up run shortly before isn't followed by another. |
| `HEALTHCHECK_URL` | (empty) | A Healthchecks.io check, pinged after every backup, or its `/fail` address when one fails. |

## Valkey

| Variable | Default | Description |
| --- | --- | --- |
| `VALKEY_PASSWORD` | (empty) | Required; the container refuses to start without it. Use something URL-safe, such as the output of `openssl rand -hex 32`, since it also goes into the backend's `REDIS_URL`. |
