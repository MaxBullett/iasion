# 0036: The API's description is generated from the code, and the client from the description

- Status: accepted
- Date: 2026-11-18

## Context

The frontend's types must not drift from the backend (ADR-0003). `AGENTS.md` says that specs are
never generated from code. The description is not a spec in that sense: it states the code's
interface, while the [API spec](../../crates/api/SPEC.md) states the rules.

## Decision

Code cites these by number, so the numbers stay.

1. **Code first.** utoipa generates OpenAPI 3.1 from the backend's code.
2. **The description is committed,** and CI fails if it does not match the code.
3. **The frontend's types are generated from it** and committed, with the same check.
4. **The client is openapi-fetch,** typed by them.
5. **Tests mock the API with MSW,** typed by them too, with data written by hand.
6. **JSON over HTTP.** Queries are GET, commands are POST.
7. **A correction or void names the version it replaces** (ADR-0010).
8. **The acting member comes from the sign-in,** never from the request.
9. **Errors are RFC 9457 problem details,** each with a stable `type`.
10. **No version in the URL.** Frontend and backend ship together.
11. **Field names are glossary terms.**
12. **Amounts are decimal strings.** JavaScript reads JSON numbers as floating point.
13. **Dates are `YYYY-MM-DD`,** instants RFC 3339 in UTC.
14. **A share is a numerator and a denominator.**
15. **Flags of a figure are fields of their own** (ADR-0021).
16. **IDs are opaque.**
17. **API tests cover routes, statuses and problems.** Domain rules are tested below the API.
18. **axum is the framework,** with tower's middleware. Only `api` and `server` know it.

## Alternatives considered

- **A description written by hand:** every change is made twice.
- **Generating without committing:** changes to the API would not show in a review.
- **GraphQL or gRPC-web:** more tooling, and nothing needs it.
- **orval:** its mocks hold random data. **@hey-api/openapi-ts** was still before 1.0, and **aide** has
  a smaller community than utoipa.
- **actix-web:** mature and the second choice, but tower's middleware does not plug in.
  **Dropshot, poem, salvo, warp, Rocket:** small communities or long gaps between releases. **Loco**
  brings an ORM.

## Consequences

- Backend and frontend change in one commit.
- Clients we do not ship ourselves will need versions (OQ-053).
