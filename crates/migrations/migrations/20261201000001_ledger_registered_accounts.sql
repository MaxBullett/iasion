-- Registered accounts (S-003, ADR-0055): each version of an account records its name
-- and its institution. A registered account has a name, stored trimmed and not empty
-- (ADR-0029, ADR-0055, decision 1), and an institution or none (ADR-0027). An implicit
-- account has neither (ADR-0013). Parties are the Household context's, referred to by
-- ID only (ADR-0033, decision 3), so that the institution is of kind institution is
-- checked when registering, not here.
ALTER TABLE ledger.account_versions
    ADD COLUMN name text CHECK (name = btrim(name) AND name <> ''),
    ADD COLUMN institution uuid;
