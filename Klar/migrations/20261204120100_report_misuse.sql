-- Misuse of the reporting channels (DSA Art. 23(2)-(4)): an admin can mark
-- a dismissed report or a declined rights claim as manifestly unfounded.
-- Only those count towards a warning and, after it, a suspension of the
-- person's reports (report_misuse.rs). A report that was merely dismissed
-- (filed in good faith, but no violation found) never counts.
ALTER TABLE reports ADD COLUMN manifestly_unfounded BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE rights_claims ADD COLUMN manifestly_unfounded BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX idx_reports_unfounded ON reports (reporter_id, reviewed_at) WHERE manifestly_unfounded;

-- Measures against an account are moderation decisions like any other, so
-- they come with a statement of reasons and an objection.
ALTER TABLE moderation_decisions DROP CONSTRAINT IF EXISTS moderation_decisions_restriction_check;
ALTER TABLE moderation_decisions ADD CONSTRAINT moderation_decisions_restriction_check
    CHECK (restriction IN ('removed', 'hidden', 'flagged', 'warning', 'suspended', 'banned',
                           'reports_warning', 'reports_suspended'));

-- While set and in the future, the account's reports are refused, except
-- CSAM and terrorism, which still reach the queue without automatic action.
ALTER TABLE users ADD COLUMN reports_suspended_until TIMESTAMPTZ;
ALTER TABLE users ADD COLUMN reports_suspension_decision_id UUID REFERENCES moderation_decisions(id) ON DELETE SET NULL;

-- The same measures against someone who uses the public forms (notices,
-- rights claims) without an account, identified by email address. The
-- statement goes out by email; objections arrive by email too and are
-- recorded here. Deleted a year after the measure ends (retention.rs).
-- ⚖️ Retention period and email-based objection pending legal review.
CREATE TABLE notifier_measures (
    id              UUID NOT NULL DEFAULT uuid_generate_v7() PRIMARY KEY,
    email           TEXT NOT NULL,
    measure         TEXT NOT NULL CHECK (measure IN ('warning', 'suspension')),
    -- Only for a suspension.
    suspended_until TIMESTAMPTZ,
    -- What the email told the person, verbatim.
    statement       TEXT NOT NULL,
    unfounded_count INT NOT NULL,
    -- No foreign keys, so the record keeps who acted after that account goes.
    decided_by      UUID NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    lifted_at       TIMESTAMPTZ,
    lifted_by       UUID,
    lift_note       TEXT
);

CREATE INDEX idx_notifier_measures_email ON notifier_measures (LOWER(email), created_at DESC);
