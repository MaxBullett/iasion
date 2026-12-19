-- The transactions a member recorded, latest first, in pages (ADR-0074, decision 8):
-- the flow form's recent entries read them by who recorded a version and when, with
-- the transaction's ID to break ties, so a page ends at an exact place.
CREATE INDEX transaction_versions_by_recorder
    ON ledger.transaction_versions (recorded_by, recorded_at, transaction_id);
