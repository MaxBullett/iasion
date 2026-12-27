-- A flow goes from one account to another (ADR-0013). Until here it was a signed change to
-- one account, and a payment two of them, listed one after the other. Every version's
-- flows are written again, once, in the new shape. The old rows stay in
-- `ledger.flows_by_account`, which nothing reads, but the previous release does not run
-- on this schema: going back is restoring the backup taken before the update.

ALTER TABLE ledger.flows RENAME TO flows_by_account;
ALTER TABLE ledger.flows_by_account RENAME CONSTRAINT flows_pkey TO flows_by_account_pkey;
ALTER INDEX ledger.flows_account_id RENAME TO flows_by_account_account_id;

-- The flows of one version of a transaction, in the order of `position`. A flow keeps its
-- ID across the versions of its transaction (ADR-0016). The amount has no sign; that only
-- an opening balance's is zero, and that it is in whole minor units, are the Ledger's
-- invariants, checked before writing. R1 counts EUR only.
CREATE TABLE ledger.flows (
    transaction_id uuid NOT NULL,
    version integer NOT NULL,
    flow_id uuid NOT NULL,
    from_account uuid NOT NULL REFERENCES ledger.accounts (id),
    to_account uuid NOT NULL REFERENCES ledger.accounts (id),
    amount numeric(28, 10) NOT NULL CHECK (amount >= 0),
    unit text NOT NULL CHECK (unit = 'EUR'),
    position integer NOT NULL CHECK (position >= 1),
    PRIMARY KEY (transaction_id, version, flow_id),
    UNIQUE (transaction_id, version, position),
    FOREIGN KEY (transaction_id, version)
        REFERENCES ledger.transaction_versions (transaction_id, version),
    CHECK (from_account <> to_account)
);

CREATE INDEX flows_from_account ON ledger.flows (from_account);
CREATE INDEX flows_to_account ON ledger.flows (to_account);

-- Two rows make a flow: the first and second of a version, the third and fourth, and so
-- on. Rows without a position (0) are first versions, whose IDs keep the order. The
-- negative row is the account the flow leaves. Only an opening balance of zero has none:
-- there the account's row comes first, and the flow goes to it. The flow keeps the
-- smaller ID of the two, which is the same one in every version, whichever way the flow
-- went.
INSERT INTO ledger.flows
    (transaction_id, version, flow_id, from_account, to_account, amount, unit, position)
SELECT
    first.transaction_id,
    first.version,
    LEAST(first.flow_id, second.flow_id),
    CASE WHEN first.amount < 0 THEN first.account_id ELSE second.account_id END,
    CASE WHEN first.amount < 0 THEN second.account_id ELSE first.account_id END,
    abs(first.amount),
    first.unit,
    (first.place + 1) / 2
FROM (
    SELECT *, row_number() OVER by_version AS place
    FROM ledger.flows_by_account
    WINDOW by_version AS (PARTITION BY transaction_id, version ORDER BY position, flow_id)
) AS first
JOIN (
    SELECT *, row_number() OVER by_version AS place
    FROM ledger.flows_by_account
    WINDOW by_version AS (PARTITION BY transaction_id, version ORDER BY position, flow_id)
) AS second
    ON second.transaction_id = first.transaction_id
    AND second.version = first.version
    AND second.place = first.place + 1
WHERE first.place % 2 = 1;

-- What each version changes on each account is what it was, or nothing is migrated.
DO $$
BEGIN
    IF EXISTS (
        SELECT 1
        FROM (
            SELECT transaction_id, version, account_id, amount
            FROM ledger.flows_by_account
            UNION ALL
            SELECT transaction_id, version, from_account, amount FROM ledger.flows
            UNION ALL
            SELECT transaction_id, version, to_account, -amount FROM ledger.flows
        ) AS changes
        GROUP BY transaction_id, version, account_id
        HAVING sum(amount) <> 0
    ) THEN
        RAISE EXCEPTION 'the flows of a transaction do not pair up; nothing was changed';
    END IF;
END
$$;
