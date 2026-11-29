-- The household and its parties (S-001; ADR-0033, decision 5: an identity table and an
-- append-only versions table per versioned thing). The application role may only read
-- and insert here (the schema's default privileges).

-- One household per instance (ADR-0024): `singleton` admits one row (ADR-0051,
-- decision 5).
CREATE TABLE household.households (
    id uuid PRIMARY KEY,
    singleton boolean NOT NULL DEFAULT true UNIQUE CHECK (singleton)
);

-- What never changes about a party: its household, whether it is a member (a party
-- never crosses the boundary, ADR-0025) and whether it is the opening party
-- (ADR-0011, ADR-0048).
CREATE TABLE household.parties (
    id uuid PRIMARY KEY,
    household_id uuid NOT NULL REFERENCES household.households (id),
    member boolean NOT NULL,
    opening boolean NOT NULL DEFAULT false,
    CHECK (NOT (member AND opening))
);

-- Exactly one opening party per household; first setup writes it (ADR-0011).
CREATE UNIQUE INDEX parties_one_opening_party ON household.parties (household_id) WHERE opening;

-- The household's versions: its time zone, an IANA name (ADR-0030, ADR-0049). Recorded
-- time is the transaction's (ADR-0033, decision 10); recorded by a member (ADR-0028).
CREATE TABLE household.household_versions (
    household_id uuid NOT NULL REFERENCES household.households (id),
    version integer NOT NULL CHECK (version >= 1),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    recorded_by uuid NOT NULL REFERENCES household.parties (id),
    time_zone text NOT NULL CHECK (time_zone <> ''),
    PRIMARY KEY (household_id, version)
);

-- A party's versions: its kind and name. A system party has no name, every other party
-- one that is stored trimmed and is not empty (ADR-0029, ADR-0048). Members are natural
-- persons (S-001); that a party never changes kind to or from system (ADR-0025) is the
-- context's rule.
CREATE TABLE household.party_versions (
    party_id uuid NOT NULL REFERENCES household.parties (id),
    version integer NOT NULL CHECK (version >= 1),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    recorded_by uuid NOT NULL REFERENCES household.parties (id),
    voids boolean NOT NULL DEFAULT false,
    kind text NOT NULL CHECK (
        kind IN ('natural_person', 'legal_entity', 'institution', 'public_body', 'aggregate', 'system')
    ),
    name text CHECK (name = btrim(name) AND name <> ''),
    PRIMARY KEY (party_id, version),
    CHECK ((kind = 'system') = (name IS NULL))
);
