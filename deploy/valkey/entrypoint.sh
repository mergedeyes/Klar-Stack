#!/bin/sh
set -eu

if [ -z "${VALKEY_PASSWORD:-}" ]; then
  echo "VALKEY_PASSWORD is empty -- refusing to start an unprotected server" >&2
  exit 1
fi

# The password goes in through stdin as a config line (the heredoc), not
# as a command-line argument, so it doesn't show up in the process list.
# exec keeps valkey-server as PID 1, so it gets Bunny's SIGTERM directly.
# --save "" and --appendonly no: no snapshots or append-only file, since
# pub/sub messages and 30-second tickets don't need to outlive a restart.
# maxmemory: the tickets are tiny and expire on their own; the cap only
# guards against a runaway, and evicts keys instead of refusing writes.
exec valkey-server - \
  --bind 127.0.0.1 -::1 \
  --port 6379 \
  --protected-mode yes \
  --save "" \
  --appendonly no \
  --maxmemory 64mb \
  --maxmemory-policy allkeys-lru <<CONF
requirepass $VALKEY_PASSWORD
CONF
