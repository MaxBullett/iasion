-- A transaction's optional note, part of its version (S-005; glossary, Note). It is
-- stored trimmed, and a note that is empty after trimming is no note (ADR-0061,
-- decision 7), so an empty string is never stored.
ALTER TABLE ledger.transaction_versions
    ADD COLUMN note text CHECK (note IS NULL OR note <> '');
