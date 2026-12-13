# Deploy to Bunny.net

Klar runs as one [Magic Containers](https://bunny.net/magic-containers/) app on Bunny.net. The
app's containers share `localhost`, so the backend reaches the database and Valkey without
anything being open to the internet. A push to `main` builds new images and rolls them out.

## The containers

| Container name | Image | Built from | Settings |
| --- | --- | --- | --- |
| `frontend` | `ghcr.io/<owner>/klar-frontend` | `klar-web/Dockerfile` | [Frontend](../reference/configuration.md#frontend) |
| `backend` | `ghcr.io/<owner>/klar-backend` | `Klar/Dockerfile` | [Backend](../reference/configuration.md#backend) |
| `db` | `ghcr.io/<owner>/klar-db` | `deploy/postgres/` | [Database](../reference/configuration.md#database-container) |
| `db-backup` | `ghcr.io/<owner>/klar-db-backup` | `deploy/postgres-backup/` | [Backup sidecar](../reference/configuration.md#backup-sidecar) |
| `redis` | `ghcr.io/<owner>/klar-valkey` | `deploy/valkey/` | [Valkey](../reference/configuration.md#valkey) |

The workflows find the containers by these names. Each Dockerfile declares its environment
variables with `ENV`, so Bunny lists them when you add the container and you only fill in the
values.

## Steps

1. **Create the storage zones** on Bunny.net:
   - a zone for photos in Germany, with a pull zone (Bunny's CDN) in front of it. Turn on token
     authentication in the pull zone, so photo links only work while they are signed;
   - a zone for evidence copies, *without* a pull zone, so it has no public address;
   - a zone for database backups, also without a pull zone.

2. **Create the Magic Containers app** with the five containers above, and fill in their
   settings. Generate the secrets with `openssl rand -hex 32`. `VALKEY_PASSWORD` also goes into
   the backend's `REDIS_URL`, as `redis://:<password>@127.0.0.1:6379`.

3. **Point the domains at the app**: the site (`www.klarsocial.eu`, `www.klarsocial.de`) at
   the frontend, and the API (`api.klarsocial.eu`) at the backend.

4. **Set up GitHub.** In the repository's settings, under *Secrets and variables → Actions*:

   | Kind | Name | Value |
   | --- | --- | --- |
   | Variable | `APP_ID` | The Magic Containers app's id. Without it, the workflows build images but deploy nothing. |
   | Variable | `NEXT_PUBLIC_API_URL` | The API's address, such as `https://api.klarsocial.eu`. Built into the frontend. |
   | Variable | `NEXT_PUBLIC_STORAGE_URL` | The pull zone's address, such as `https://cdn.klarsocial.eu`. Built into the frontend. |
   | Variable | `SITE_URL` | The live site, such as `https://www.klarsocial.eu`. The deploy waits for new legal pages there. |
   | Secret | `BUNNYNET_API_KEY` | A Bunny.net API key, for updating the containers. |
   | Secret | `LEGAL_UPDATES_TOKEN` | The same value as the backend's `LEGAL_UPDATES_TOKEN`, for publishing legal-update notices. |

5. **Push to `main`.** Each part has its own workflow, which runs when its folder changes:

   | Workflow | Runs on changes to | Updates |
   | --- | --- | --- |
   | Build and deploy backend | `Klar/` | `backend` |
   | Build and deploy frontend | `klar-web/`, `.github/scripts/legal_notices.py` | `frontend` |
   | Build and deploy db image | `deploy/postgres/` | `db` |
   | Build and deploy backup sidecar | `deploy/postgres-backup/` | `db-backup` |
   | Build and deploy valkey image | `deploy/valkey/` | `redis` |

   Each workflow builds the image, pushes it to the GitHub container registry tagged with the
   commit, and switches the container to it. A newer push cancels a deploy of the same part
   that is still running. The frontend deploy also sets the legal pages' *Stand* date and
   publishes new [legal-update notices](legal-changes.md).

6. **Check that it works.**
   - `https://api.klarsocial.eu/health` answers `{"status":"ok","database":"connected"}`
     when the backend reaches the database, and `503` when it doesn't.
   - Behind Bunny's CDN, the client's address arrives in `X-Forwarded-For`. To check that
     `TRUSTED_PROXY_HOPS` picks the right entry, set `DEBUG_CLIENT_IP=true` on the backend for a
     moment and open `/debug/client-ip`. Set it back to `false` afterwards.
   - Set `UPTIME_HEALTHCHECK_URL` on the backend and the frontend, and `HEALTHCHECK_URL` on the
     backup sidecar, each to its own [Healthchecks.io](https://healthchecks.io) check. Then you
     hear about an outage or a missed backup.

## Database migrations in production

The backend applies new migrations when it starts. Before you merge a pull request with
migrations, try them on a copy of production data, as described in
[Change the database](database-changes.md).
