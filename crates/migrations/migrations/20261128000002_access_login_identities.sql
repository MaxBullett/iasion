-- Login identities (S-001, S-014; ADR-0024, ADR-0026). The email and the member never
-- change: mapping an identity to another member is removing it and mapping the email
-- anew (ADR-0026). A removal is a version that voids it. The member is a party of the
-- Household context, referred to by ID only (ADR-0033, decision 3).
CREATE TABLE access.login_identities (
    id uuid PRIMARY KEY,
    -- Trimmed and lowercased (ADR-0037, decision 8).
    email text NOT NULL CHECK (email = lower(btrim(email)) AND email <> ''),
    member uuid NOT NULL
);

CREATE INDEX login_identities_email ON access.login_identities (email);

CREATE TABLE access.login_identity_versions (
    login_identity_id uuid NOT NULL REFERENCES access.login_identities (id),
    version integer NOT NULL CHECK (version >= 1),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    recorded_by uuid NOT NULL,
    voids boolean NOT NULL DEFAULT false,
    PRIMARY KEY (login_identity_id, version)
);
