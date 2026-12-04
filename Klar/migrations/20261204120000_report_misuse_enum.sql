-- A pseudo-reason for decisions about misuse of the reporting channels
-- (DSA Art. 23), like 'copyright' for rights claims: decisions need a
-- reason, but nobody can file a report with it (VALID_REASONS). Alone in
-- its file because a value added by ADD VALUE can't be used in the same
-- transaction.
ALTER TYPE report_reason ADD VALUE IF NOT EXISTS 'report_misuse';
