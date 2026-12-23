-- The order of a version's flows (ADR-0075, decision 13): a correction keeps the IDs of
-- the flows it continues, so their order is no longer the order of the movements. Flows
-- are read by position, then ID. Those written before, or by the previous release after a
-- rollback, have position 0 and are first versions, whose IDs keep the order.
ALTER TABLE ledger.flows
    ADD COLUMN position integer NOT NULL DEFAULT 0 CHECK (position >= 0);
