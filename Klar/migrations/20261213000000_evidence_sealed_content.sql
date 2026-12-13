-- Preserved text is encrypted like the preserved files (evidence_crypto.rs):
-- `sealed` holds the encrypted JSON of a version, bound to its row id.
-- `content` only holds plaintext when no encryption key is configured; the
-- evidence sweeper seals such rows (and every row written before this
-- migration) as soon as a key is set, and clears `content`.
ALTER TABLE evidence_versions
    ADD COLUMN sealed BYTEA,
    -- The account behind the preserved item, kept outside the encrypted
    -- part: the report queue and moderation decisions look it up in SQL
    -- once the item and its account are gone. Not a foreign key, since the
    -- evidence outlives the account.
    ADD COLUMN author_id UUID,
    ALTER COLUMN content DROP NOT NULL;

UPDATE evidence_versions SET author_id = (content->'author'->>'id')::uuid WHERE content IS NOT NULL;

ALTER TABLE evidence_versions
    ADD CONSTRAINT evidence_versions_one_form CHECK ((content IS NULL) <> (sealed IS NULL));

-- The sweeper's lookup of rows still waiting to be sealed.
CREATE INDEX idx_evidence_versions_unsealed ON evidence_versions (captured_at) WHERE sealed IS NULL;
