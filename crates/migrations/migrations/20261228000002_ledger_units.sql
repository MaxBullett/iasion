-- Amounts are in the household's currency, which need not be EUR (S-017). That each is in
-- the one of its time is checked by the command that writes it. `flows_by_account`, which
-- only releases before 20261227000001 wrote, stays as it is.
ALTER TABLE ledger.flows DROP CONSTRAINT flows_unit_check1;
ALTER TABLE ledger.flows
    ADD CONSTRAINT flows_unit_code CHECK (unit ~ '^[A-Z]{3}$');

ALTER TABLE ledger.checkpoint_versions DROP CONSTRAINT checkpoint_versions_unit_check;
ALTER TABLE ledger.checkpoint_versions
    ADD CONSTRAINT checkpoint_versions_unit_code CHECK (unit ~ '^[A-Z]{3}$');
