# Change the database

The database structure changes through *migrations*: SQL files in `Klar/migrations/`, applied
in the order of their names. The backend applies the ones it hasn't applied yet every time it
starts, in production too. A migration that fails stops the backend from starting, so try it
on production-shaped data first (step 5).

## Steps

1. Create the file:

   ```sh
   cd Klar
   cargo sqlx migrate add add_post_location
   ```

   This creates `migrations/<timestamp>_add_post_location.sql`.

2. Write the SQL. Keep to these rules:
   - A migration is never edited once it is on `main`. Fix a mistake with a new one.
   - Counters such as `follower_count` or `like_count` are stored in their rows. When a
     migration changes the rows they count, it updates them too.
   - Usernames keep their case. Compare them with `LOWER(username) = LOWER($1)`.
   - A statement that can't run inside a transaction, such as `CREATE INDEX CONCURRENTLY`,
     needs `-- no-transaction` as the file's first line, and must be the file's only
     statement.

3. Apply it locally. Restart the backend, or run:

   ```sh
   cargo sqlx migrate run
   ```

4. Update the queries. Queries written with the `query!` macros are checked against the
   database at compile time. After changing one, save the new query descriptions to
   `Klar/.sqlx/` (this needs the local database running) and commit them:

   ```sh
   cargo sqlx prepare
   ```

   CI builds with `SQLX_OFFLINE=true`, so it fails when `.sqlx/` is out of date.

5. Try it on production-shaped data. With [prod-snapshot](../../tools/prod-snapshot/README.md)
   set up:

   ```sh
   tools/prod-snapshot/snapshot.sh refresh
   tools/prod-snapshot/snapshot.sh migrate
   ```

   `migrate` applies exactly what the backend would apply at start, and shows any `WARNING` a
   migration raises.

6. Add an integration test for the new behaviour, and run the
   [checks and tests](checks-and-tests.md).

## Before you add a table or column with personal data

Klar is run under the GDPR. For new personal data, decide how long it is kept, make sure it is
deleted with the account, and add it to the data download (`GET /users/me/export`). The current
rules are in [Data and retention](../reference/data.md).
