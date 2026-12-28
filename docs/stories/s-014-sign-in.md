# S-014: Sign in

- Release: R1
- Rules:
  - [Access](../../crates/access/SPEC.md)

As a household member, I want to reach Iasion with my existing Cloudflare Access login, so
that the household's data is not exposed and I do not manage another password.

## Acceptance criteria

- Given a request with a valid Cloudflare Access JWT for an email that is a login identity
  of a member, then the request is served in that member's context.
- Given a request without a valid Access JWT, then it is rejected, even if an email header
  is present.
- Given a valid Access JWT for an email not mapped to any member, then access is denied.
- Given member Sam without a login identity, when I map an email to Sam as a login
  identity, then requests with a valid Access JWT for that email are served in Sam's
  context.
- Given I map an email to Sam as a login identity, then I am told that Sam can sign in
  once the Cloudflare Access policy allows that email.
- Given a login identity that is mapped to a member, when I map it to another member, then
  it is rejected: a login identity belongs to one member. A member may have several login
  identities, or none.
- Given a household with two login identities, when I remove one, then requests with a
  valid Access JWT for that email are denied afterwards.
- Given a household with exactly one login identity, when I remove it, then it is rejected
  with a typed error: a household always has at least one login identity.
- Given a household exists, then the email named for first setup has no role: a request
  for it is served only if that email is a login identity of a member.
- Given a request served in Alex's context, when it records, corrects or voids a fact,
  then the new version records Alex as the member who recorded it, next to its recorded
  time.
- Given a request that is denied, then nothing about it is stored with the household's
  data. It appears in operational logs only.
