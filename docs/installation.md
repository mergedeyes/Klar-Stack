# Installation

This page sets up Klar on your own machine: the backend, the frontend, a database, Valkey and
a mail catcher. To put Klar online, see [Deploy to Bunny.net](guides/deploy-bunny.md).

## 1. Install the tools

| Tool | Version | What for |
| --- | --- | --- |
| [Rust](https://rustup.rs) | 1.97, as in CI | Builds and runs the backend. |
| [Node.js](https://nodejs.org) | 20 | Runs the frontend. |
| [PostgreSQL](https://www.postgresql.org) | 18 | The database. |
| [Valkey](https://valkey.io) or Redis | any recent | Live notifications. |
| [MailHog](https://github.com/mailhog/MailHog) | any | Catches the emails Klar sends, so none leave your machine. `npm run dev` starts it as `mailhog`, so that command must work. |
| sqlx-cli | 0.8 | Creates the database and applies migrations. Install it with `cargo install sqlx-cli --version '^0.8'`. |

If you'd rather run PostgreSQL and Valkey in Docker:

```sh
docker run -d --name klar-postgres -p 5432:5432 -e POSTGRES_PASSWORD=postgres postgres:18
docker run -d --name klar-valkey -p 6379:6379 valkey/valkey:9.2-alpine
```

## 2. Configure the backend

Copy the example settings:

```sh
cp Klar/.env.example Klar/.env
```

Then open `Klar/.env` and check two values:

- `DATABASE_URL`: the user, password and database name for your PostgreSQL. With the Docker
  command above, the example value works as it is.
- `JWT_SECRET`: replace it with a long random string, for example the output of
  `openssl rand -hex 32`.

The example stores photos on disk (`STORAGE_PROVIDER=local`) and sends emails to MailHog. Every
variable is explained in [Configuration](reference/configuration.md).

## 3. Configure the frontend

```sh
cp klar-web/.env.example klar-web/.env.local
```

The example points the frontend at the backend on port 3000. You don't need to change it.

## 4. Create the database

```sh
cd Klar
cargo sqlx database create
```

This creates the database named in `DATABASE_URL`. The tables come later: the backend applies
all migrations in `Klar/migrations/` when it starts.

## 5. Start everything

```sh
cd klar-web
npm install
npm run dev
```

`npm run dev` frees the ports it needs, then starts three things side by side:

| Name in the log | What | Address |
| --- | --- | --- |
| `MAIL` | MailHog | SMTP on port 1025, inbox at <http://localhost:8025> |
| `RUST` | The backend, after applying pending migrations | <http://localhost:3000> |
| `NODE` | The frontend, once the backend answers | <http://localhost:3001> |

The first start compiles the backend, which takes a few minutes. When one of the three stops,
the others stop too.

## 6. Sign up

1. Open <http://localhost:3001/register> and create an account.
2. Open MailHog at <http://localhost:8025> and click the link in the confirmation email.
3. Sign in.

A new account follows nobody, so the home feed starts empty. Sign up a second account in a
private window, post a photo there and follow it from the first.

## 7. Make yourself an admin

Admins see the moderation pages under **Settings**. An account is an admin when its address is
in `ADMIN_EMAILS` and it is verified.

1. In `Klar/.env`, put your account's address in `ADMIN_EMAILS`. Several addresses are separated
   by commas.
2. Stop `npm run dev` with Ctrl+C and start it again.

How the team works with these pages is described in the [admin runbook](admin-runbook.md).

## If something goes wrong

- **"Rate limit exceeded" while signing up several accounts.** Sign-in and sign-up allow 15
  requests per minute from one address. Set `AUTH_RATE_LIMIT_PER_MIN=1000` in `Klar/.env` for
  local work.
- **The backend stops with `DATABASE_URL must be set in .env` or `JWT_SECRET must not be empty`.**
  `Klar/.env` is missing or the value is empty.
- **Photos don't show.** Check that `NEXT_PUBLIC_STORAGE_URL` in `klar-web/.env.local` is
  `http://localhost:3000/media` and that `STORAGE_PROVIDER=local` is set in `Klar/.env`.
- **Real data to try things on.** [prod-snapshot](../tools/prod-snapshot/README.md) builds an
  anonymised copy of the production database on your machine.
