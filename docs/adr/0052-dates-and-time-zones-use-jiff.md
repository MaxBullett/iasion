# 0052: Dates, instants and time zones use jiff, with jiff-sqlx at the database

- Status: accepted
- Date: 2026-11-28
- Refines: ADR-0049

## Context

ADR-0049 chose chrono and chrono-tz for dates, instants and time zones (decisions 2
to 4) and rejected jiff because sqlx cannot decode its types. Both premises have since
proved wrong or outdated:

- The RustSec advisory database marks chrono (RUSTSEC-2026-0543) and chrono-tz
  (RUSTSEC-2026-0555) as unmaintained, all versions affected, with no safe upgrade.
  cargo-deny fails the supply-chain check on them (ADR-0039). The chrono advisory
  recommends jiff or `time` instead.
- jiff-sqlx 1.0, from jiff's author, encodes and decodes jiff's `Timestamp` and
  `civil::Date` for sqlx 0.9 on PostgreSQL (`timestamptz` and `date`), through
  wrapper types. ADR-0049 looked only at sqlx's own features.

utoipa describes jiff 0.2 only (its `jiff_0_2` feature); jiff is at 1.0. jiff's
`tz::TimeZone::get` looks an IANA name up ignoring case and reports its canonical
spelling; it returns jiff's "unknown" zone for `Etc/Unknown` instead of an error.

## Decision

1. **Dates and instants use jiff 1.0:** a civil date is `jiff::civil::Date` and an
   instant `jiff::Timestamp`, each wrapped in the shared kernel's own types, as in
   ADR-0049. This replaces ADR-0049, decision 2.
2. **At the database, jiff-sqlx converts them** (`jiff_sqlx::Date` and
   `jiff_sqlx::Timestamp`, named as column types in the queries). sqlx's `chrono`
   feature is not used.
3. **Time zones use jiff, with the IANA database compiled in** (its
   `tzdb-bundle-always` feature); the system's time zone files are never read, so
   development, CI and the image agree on what today is. This replaces ADR-0049,
   decision 3, and keeps its reason.
4. **The household's time zone is stored as its canonical IANA name,** as jiff's
   database spells it. A name is looked up ignoring case, so "asia/tokyo" is stored
   as "Asia/Tokyo". A name the database does not know, and `Etc/Unknown`, are rejected
   with a typed error. This replaces ADR-0049, decision 4.
5. **jiff's clock is disallowed outside `app` and `server`:** `jiff::Timestamp::now`
   and `jiff::ZonedDateTime::now` join the disallowed methods in `clippy.toml` (ADR-0034,
   decision 6).
6. **The API describes a date as a string of format `date`** by hand, until utoipa
   supports jiff 1.0 (ADR-0036, decision 13: dates are `YYYY-MM-DD`).

ADR-0049's decisions 1 (UUIDv7) and 5 (today computed in `app`) stand.

## Alternatives considered

- **Keep chrono and accept the advisories in `deny.toml`:** an unmaintained crate
  would hold the time zone rules that today depends on, with no one to ship their
  updates.
- **The `time` crate:** sqlx supports it directly, but its time zone support needs a
  further crate (time-tz), whose current release is a release candidate.
- **jiff with conversions written by hand in each query:** jiff-sqlx does exactly that
  once, from the same author as jiff.

## Consequences

- The workspace drops chrono, chrono-tz and sqlx's `chrono` feature, and gains jiff and
  jiff-sqlx.
- Queries that read or write a date or an instant name the jiff-sqlx type of the
  column, e.g. `recorded_at AS "recorded_at: jiff_sqlx::Timestamp"`.
- A newer time zone database arrives as an update of jiff's bundled database, like any
  other dependency.
- When utoipa supports jiff 1.0, its feature can replace the hand-written format.
