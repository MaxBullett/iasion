# 0037: Cloudflare Access decides who gets in, Iasion who they are

- Status: accepted
- Date: 2026-11-18

## Context

The instance is behind Cloudflare Access, which adds a signed token to every request it lets
through. Cloudflare's documentation says to read it from the header `Cf-Access-Jwt-Assertion`, as the
cookie may not arrive, and to check its signature, audience, issuer and times. Its keys rotate.
Something also has to say which member a request is, and who the first one is. How it works is in
the [Access spec](../../crates/access/SPEC.md).

## Decision

Code cites these by number, so the numbers stay.

1. **Only that header is read,** never the cookie or a header with an email.
2. **The token is verified in full:** RS256, key, audience, issuer and times.
3. **Team and audience come from the environment.**
4. **The library is `jsonwebtoken`,** with its defaults overridden where they are too loose.
5. **Keys are fetched at startup and kept in memory,** and refreshed.
6. **Without a key, nothing is served.**
7. **The email in the token is looked up as a login identity.** The mapping from email to member is
   kept in the app, on its own, not as an attribute of the member. Its last entry cannot be removed.
8. **Emails are compared trimmed and in lower case.**
9. **A layer in `api` does this for every request.** While no household exists, only first setup is
   served, and only for the email that an environment variable names.
10. **Commands take only `application/json`,** and no other origin is allowed.
11. **A command must carry the app's own `Origin`.** The browser sends the cookie with requests from
    other sites too, and Access would then add the token.
12. **No switch turns authentication off.** Development has its own keys and token tool.
13. **Tests below the API need no token.** API tests use a test key pair.
14. **Logs contain no email and no token.**
15. **The list in Cloudflare Access stays closed and kept by hand.** The app has no credentials for
    Cloudflare.

## Alternatives considered

- **Trusting the email header:** whoever reaches the server without passing Access could set it.
- **An Access policy that admits every verified email:** anyone on the internet would reach the
  server, with only the app's check in the way.
- **The app updating the list in Cloudflare:** the token for that could change every list in the
  account.
- **Sign-in built into the app:** a large, sensitive part to build and run.
- **The first person to sign in becomes the first member:** whoever comes first owns the instance.
- **The setup email as a way back in:** a second entrance that never closes.
- **Relying on the cookie's SameSite setting:** it is set in Cloudflare and can change unnoticed.
- **A flag that disables authentication in development:** it can reach production.

## Consequences

- Letting a member in takes two steps, one in the app and one in Cloudflare.
- If the last login identity is lost, someone with access to the server has to help.
- Clients that are machines are not covered.
