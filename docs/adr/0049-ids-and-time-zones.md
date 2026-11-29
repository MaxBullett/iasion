# 0049: IDs are UUIDv7; dates and time zones use chrono with a built-in time zone database

- Status: accepted
- Date: 2026-11-28
- Refines: ADR-0030, ADR-0033, ADR-0034
- Refined by: ADR-0052

## Context

S-001 writes the first entities, so the first IDs, recorded times and the household's
time zone. Every entity has its own newtype ID (`docs/conventions.md`), IDs are opaque
to the client (ADR-0036, decision 16), and randomness and the clock are allowed only in
`app` and `server` (ADR-0034, decision 6). Nothing said how IDs are made, or which
library knows the IANA time zones that today depends on (ADR-0030).

sqlx 0.9 decodes `uuid`, `date` and `timestamptz` into the types of the `uuid` and
`chrono` crates (its `uuid` and `chrono` features), and utoipa describes them (its
features of the same names). It has no support for jiff. The image's base,
`distroless/cc`, brings its own time zone files, the dev and CI images others.

## Decision

1. **Every ID is a UUID of version 7,** made in `app`, stored as `uuid`, and wrapped in
   a newtype per entity in the context that owns it. The `uuid` crate makes them.
2. **Dates and instants use chrono:** a civil date is `chrono::NaiveDate` and an
   instant `chrono::DateTime<Utc>`, each wrapped in the shared kernel's own types.
   Domain code never calls chrono's clock; `chrono::Utc::now` joins the disallowed
   methods in `clippy.toml`.
3. **Time zones use chrono-tz,** which compiles the IANA time zone database into the
   binary. The system's time zone files are never read, so development, CI and the
   image agree on what today is. A newer database arrives as an update of chrono-tz,
   like any other dependency.
4. **The household's time zone is stored as its IANA name,** as chrono-tz spells it. A
   name chrono-tz does not know is rejected with a typed error.
5. **Today is computed in `app`:** the current instant from the clock, converted to a
   civil date in the household's time zone (ADR-0030).

## Alternatives considered

- **UUIDv4:** as opaque, but random order makes every index insert land anywhere.
  Version 7 sorts by creation time. The time it carries is no secret in an app whose
  versions record their recorded time anyway.
- **Database-generated IDs:** a command that spans contexts needs the IDs before it
  writes (ADR-0028: the first member records the versions that create it).
- **jiff:** a better date API, but sqlx cannot decode it, so every query would convert
  by hand at the boundary.
- **The `time` crate:** supported by sqlx, but its time zone support needs a further
  crate and reads the system's files.
- **The system's time zone database:** dev, CI and the image could disagree about a
  zone whose rules changed.

## Consequences

- The workspace gains `uuid`, `chrono` and `chrono-tz`, and the `uuid` and `chrono`
  features of sqlx and utoipa.
- A change in time zone rules waits for a chrono-tz release and an update of the
  image.
