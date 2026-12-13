# Klar documentation

Klar is a photo-sharing social network with a chronological home feed, run under EU law. New
here? Start with the [introduction](introduction.md), then [install](installation.md) the stack
on your machine.

## Getting started

- [Introduction](introduction.md): what Klar does, the words it uses, how the parts fit
  together and where the data lives.
- [Installation](installation.md): run the backend, the frontend, the database, Valkey and
  MailHog on your machine, and make yourself an admin.

## Guides

Each guide walks through one task.

- [Run the checks and tests](guides/checks-and-tests.md)
- [Change the database](guides/database-changes.md)
- [Change the terms or the privacy policy](guides/legal-changes.md)
- [Announce changes in "What's new"](guides/whats-new.md)
- [Change a text or its translation](guides/texts.md)
- [Deploy to Bunny.net](guides/deploy-bunny.md)
- [Work with a copy of production data](../tools/prod-snapshot/README.md)

## Reference

Complete lists of everything you can set or look up.

- [Configuration](reference/configuration.md): the environment variables of every container.
- [Commands](reference/commands.md): npm scripts, Cargo commands, helper scripts and the GitHub
  workflows.
- [HTTP API](reference/http-api.md): every route the backend answers.
- [Moderation](reference/moderation.md): report reasons, automatic first responses, strikes,
  measures and limits.
- [Data and retention](reference/data.md): what Klar stores, for how long, what the data
  download contains, and the sub-processors.

## For the team

- [Admin runbook](admin-runbook.md): how the moderation team handles reports, objections,
  evidence and locked accounts.
- [Manual checks](manual-checks.md): what to test by hand in a browser before merging.
- [Browser tests](../klar-web/e2e/README.md): what the Playwright tests cover and how to run
  them.
