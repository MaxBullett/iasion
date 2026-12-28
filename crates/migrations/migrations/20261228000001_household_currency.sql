-- The reporting currency of the household (S-017), an ISO 4217 code. Which codes there are
-- is the kernel's to know. Every household before this counted in EUR; the default also
-- lets the previous release go on writing versions after a rollback.
ALTER TABLE household.household_versions
    ADD COLUMN currency text NOT NULL DEFAULT 'EUR'
        CONSTRAINT household_versions_currency_code CHECK (currency ~ '^[A-Z]{3}$');
