# Valkey (the open-source Redis fork) as a container inside Klar's Magic
# Containers app, next to the backend. It replaces Upstash: the backend only
# uses it for pub/sub (live notifications and sign-out events, fanned out to
# every open stream) and the 30-second stream tickets, so nothing in it has to
# survive a restart and it runs without persistence.
#
# The containers of one app share localhost, so it listens on the loopback
# interface only and is never reachable from outside the app. The password is
# a second line of defence against the other containers (Postgres, the
# backup sidecar, the frontend).
FROM valkey/valkey:9.2-alpine

# Filled in on Bunny. Empty makes the entrypoint refuse to start, rather than
# run an open server. Use something URL-safe (e.g. `openssl rand -hex 32`),
# since it also goes into the backend's REDIS_URL.
ENV VALKEY_PASSWORD=""

COPY entrypoint.sh /usr/local/bin/klar-valkey-entrypoint.sh
RUN chmod +x /usr/local/bin/klar-valkey-entrypoint.sh

USER valkey
ENTRYPOINT ["klar-valkey-entrypoint.sh"]
