# Run the checks and tests

CI runs the same checks on every pull request (`.github/workflows/ci.yml`); running them first
saves a round trip. CI skips the backend or frontend jobs when a pull request doesn't touch that
part.

## Steps

1. **Lint the backend.** Clippy is Rust's linter; CI treats every warning as an error.

   ```sh
   cd Klar
   SQLX_OFFLINE=true cargo clippy --locked --all-targets --features integration-tests -- -D warnings
   ```

   `SQLX_OFFLINE=true` checks the SQL queries against the saved descriptions in `Klar/.sqlx/`
   instead of a live database.

2. **Run the backend tests.** The integration tests in `Klar/src/integration_tests/` run the
   API against a real PostgreSQL and Valkey. Each test creates its own database, so
   `DATABASE_URL` must name a server where your user may create databases.

   ```sh
   cd Klar
   DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres \
   REDIS_URL=redis://127.0.0.1:6379 \
   SQLX_OFFLINE=true cargo test --locked --features integration-tests
   ```

   Without `--features integration-tests`, only the unit tests run.

3. **Check the frontend.** The type checker and ESLint, as in CI:

   ```sh
   cd klar-web
   npx tsc --noEmit
   npx eslint src e2e playwright.config.ts --max-warnings 0
   ```

4. **Run the browser tests.** The Playwright tests in `klar-web/e2e/` drive a real browser
   against a running stack. Start the stack with a throwaway database and these settings in
   `Klar/.env`:

   ```ini
   AUTH_RATE_LIMIT_PER_MIN=1000
   GENERAL_RATE_LIMIT_PER_MIN=10000
   ADMIN_EMAILS=e2e-admin@example.test
   ```

   Then, with the stack running:

   ```sh
   cd klar-web
   npx playwright install chromium        # once
   E2E_BASE_URL=http://localhost:3001 E2E_API_URL=http://127.0.0.1:3000 \
   E2E_DATABASE_URL=postgres://postgres:postgres@localhost:5432/klar \
   npm run test:e2e
   ```

   `E2E_DATABASE_URL` lets the tests verify accounts and make the admin directly in the
   database, so point it only at a throwaway database. Without it, the tests that need a
   verified account or an admin skip themselves. See the
   [browser tests README](../../klar-web/e2e/README.md) for what they cover.

5. **Check by hand.** For a change to how the app behaves, copy the matching sections of
   [manual-checks.md](../manual-checks.md) into the pull request's test plan, and tick them off
   in a browser.

## New behaviour gets a test

- Backend behaviour: an integration test in `Klar/src/integration_tests/`.
- Behaviour only a real page shows: a Playwright test in `klar-web/e2e/`.
- Something worth checking by hand again later: a new entry in
  [manual-checks.md](../manual-checks.md).
