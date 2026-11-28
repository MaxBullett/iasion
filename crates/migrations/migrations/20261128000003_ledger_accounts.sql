-- Accounts with their owners and ownership shares (S-001 for the opening party's
-- implicit account; ADR-0013, ADR-0019, ADR-0033). Parties are the Household context's,
-- referred to by ID only (ADR-0033, decision 3).
CREATE TABLE ledger.accounts (
    id uuid PRIMARY KEY,
    -- The party whose implicit account this is, if it is one: one per party (ADR-0013).
    implicit_for uuid UNIQUE
);

CREATE TABLE ledger.account_versions (
    account_id uuid NOT NULL REFERENCES ledger.accounts (id),
    version integer NOT NULL CHECK (version >= 1),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    recorded_by uuid NOT NULL,
    voids boolean NOT NULL DEFAULT false,
    PRIMARY KEY (account_id, version)
);

-- The owners of one version of an account, each with an exact share, reduced, with a
-- positive denominator (ADR-0019, ADR-0033, decision 12). That the shares sum to 1 is
-- the Account's invariant.
CREATE TABLE ledger.account_owners (
    account_id uuid NOT NULL,
    version integer NOT NULL,
    party uuid NOT NULL,
    numerator bigint NOT NULL CHECK (numerator > 0),
    denominator bigint NOT NULL CHECK (denominator > 0 AND numerator <= denominator),
    PRIMARY KEY (account_id, version, party),
    FOREIGN KEY (account_id, version) REFERENCES ledger.account_versions (account_id, version)
);
