-- What an admin adds to one evidence record beyond the default copy
-- (evidence.rs), only while the data still exists: the author's email
-- address and registration date ('account'), or for a reported message the
-- ten messages before it ('context'). Each takes a reason, which is also
-- logged as a 'supplemented' event, and is encrypted like the versions
-- (evidence_crypto.rs). The sweeper deletes it together with the record's
-- versions when the record is purged.
CREATE TABLE evidence_supplements (
    id           UUID NOT NULL DEFAULT uuid_generate_v7() PRIMARY KEY,
    evidence_id  UUID NOT NULL REFERENCES evidence_records(id) ON DELETE CASCADE,
    kind         TEXT NOT NULL CHECK (kind IN ('account', 'context')),
    captured_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    -- The event log keeps the admin's id even once their account is gone.
    captured_by  UUID REFERENCES users(id) ON DELETE SET NULL,
    reason       TEXT NOT NULL,
    sealed       BYTEA NOT NULL,
    UNIQUE (evidence_id, kind)
);
