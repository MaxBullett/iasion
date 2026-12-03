-- Transactions with their flows, checkpoints, and opening balances made of one of each
-- (S-004; ADR-0010, ADR-0011, ADR-0013, ADR-0015, ADR-0033). Each fact has an identity
-- table and an append-only versions table (ADR-0033, decision 5). Amounts are exact,
-- NUMERIC(28, 10): `rust_decimal` decodes them, and amounts below 10^18 in magnitude
-- leave room for sums (ADR-0033, decision 11; docs/conventions.md). That an amount is
-- in whole minor units, and that a transaction's flows net to zero, are the Ledger's
-- invariants, checked before writing.

CREATE TABLE ledger.transactions (
    id uuid PRIMARY KEY
);

-- A transaction's valid time is a closed interval of civil dates, one date when first
-- and last are the same (ADR-0009, ADR-0014). Intervals come with S-006.
CREATE TABLE ledger.transaction_versions (
    transaction_id uuid NOT NULL REFERENCES ledger.transactions (id),
    version integer NOT NULL CHECK (version >= 1),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    recorded_by uuid NOT NULL,
    voids boolean NOT NULL DEFAULT false,
    valid_first date NOT NULL,
    valid_last date NOT NULL CHECK (valid_last >= valid_first),
    PRIMARY KEY (transaction_id, version)
);

-- The flows of one version of a transaction. A flow keeps its ID across the versions of
-- its transaction (ADR-0016). R1 counts EUR only.
CREATE TABLE ledger.flows (
    transaction_id uuid NOT NULL,
    version integer NOT NULL,
    flow_id uuid NOT NULL,
    account_id uuid NOT NULL REFERENCES ledger.accounts (id),
    amount numeric(28, 10) NOT NULL,
    unit text NOT NULL CHECK (unit = 'EUR'),
    PRIMARY KEY (transaction_id, version, flow_id),
    FOREIGN KEY (transaction_id, version)
        REFERENCES ledger.transaction_versions (transaction_id, version)
);

CREATE INDEX flows_account_id ON ledger.flows (account_id);

CREATE TABLE ledger.checkpoints (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES ledger.accounts (id)
);

-- A position observed at the end of `date` (ADR-0007, ADR-0014).
CREATE TABLE ledger.checkpoint_versions (
    checkpoint_id uuid NOT NULL REFERENCES ledger.checkpoints (id),
    version integer NOT NULL CHECK (version >= 1),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    recorded_by uuid NOT NULL,
    voids boolean NOT NULL DEFAULT false,
    date date NOT NULL,
    balance numeric(28, 10) NOT NULL,
    unit text NOT NULL CHECK (unit = 'EUR'),
    PRIMARY KEY (checkpoint_id, version)
);

-- An opening balance is one fact whose parts, a checkpoint and a transaction, belong to
-- it alone and are written together (ADR-0015). Its date and balance are its
-- checkpoint's. That an account has at most one non-void opening balance is the
-- Account's invariant, checked under the account's lock (ADR-0015, ADR-0051).
CREATE TABLE ledger.opening_balances (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES ledger.accounts (id),
    checkpoint_id uuid NOT NULL UNIQUE REFERENCES ledger.checkpoints (id),
    transaction_id uuid NOT NULL UNIQUE REFERENCES ledger.transactions (id)
);

CREATE INDEX opening_balances_account_id ON ledger.opening_balances (account_id);

CREATE TABLE ledger.opening_balance_versions (
    opening_balance_id uuid NOT NULL REFERENCES ledger.opening_balances (id),
    version integer NOT NULL CHECK (version >= 1),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    recorded_by uuid NOT NULL,
    voids boolean NOT NULL DEFAULT false,
    PRIMARY KEY (opening_balance_id, version)
);
