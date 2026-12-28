# 0042: The license is AGPL-3.0-or-later

- Status: accepted
- Date: 2026-11-26

## Context

Iasion is public and meant to be self-hosted. Someone could offer a changed version as a service
without publishing the changes. The build tools also need an exact license identifier.

## Decision

1. **GNU Affero General Public License, version 3 or any later version.**
2. **`AGPL-3.0-or-later`** is stated in the Cargo workspace and in `web/package.json`.
3. **`LICENSE` is the unchanged text.** The README says "or any later version".
4. **No license headers in files.**

## Alternatives considered

- **MIT or Apache-2.0:** more adoption, but allows closed forks as a service.
- **GPL-3.0:** does not cover use over a network.
- **AGPL-3.0-only:** moving to a later version would need the consent of every contributor.

## Consequences

- Whoever runs a changed version for others has to publish its source.
- Compiled-in plugins (ADR-0005) are very likely derivative works and must be compatible.
- Every dependency must be compatible, which CI checks.
- Licensing it differently as well is possible only while contributions allow it (OQ-007).
