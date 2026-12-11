#!/usr/bin/env bash
# MailHog for `npm run dev`, without its per-request chatter: every API call
# of the web UI (including a keepalive every few seconds while it's open)
# and every line of each SMTP conversation. Startup lines and anything
# mentioning an error still show.
set -o pipefail
mailhog 2>&1 | awk '
  /^\[APIv[12]\]/ { next }
  /^\[SMTP / && !/[Ee]rror/ { next }
  { print; fflush() }
'
