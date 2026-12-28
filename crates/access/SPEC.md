# Access

Which member a signed-in request is.

Refers to Household's members by ID. Terms are in the [glossary](../../docs/glossary.md).
Links to ADRs lead to reasons, not to further rules.

Parts marked **not built** are decided, but no story has built them yet.

## Two questions, two places

| Question | Who answers |
|---|---|
| Who gets through to the app? | Cloudflare Access, by a list of emails kept by hand in its dashboard ([deployment](../../docs/deployment.md)) |
| Which member is it? | Iasion, by its login identities |

The app stores no passwords and holds no credentials for Cloudflare. It cannot see or change
the list. ([ADR-0037](../../docs/adr/0037-authentication.md))

## Login identities

A login identity maps an email to a member.

- An email maps to one member. A member may have several login identities, or none.
- Emails are stored and compared trimmed and in lower case.
- Neither the email nor the member of a login identity ever changes. Moving an email to another
  member means removing it and mapping it again.
- Removing one adds a last version. It stays stored.
- The household always has at least one.

**Not built (S-014):** mapping and removing emails in the app. Until then, only the login
identity from first setup exists.

- Mapping an email that already maps to another member is rejected.
- After mapping one, the app says that the member can sign in once Cloudflare Access lets that
  email through. The app cannot tell whether it does.
- Removing one takes effect with the next request, whatever Cloudflare Access still lets
  through.
- Removing the last one is rejected. What counts is that it exists, not whether anyone can
  still sign in with it.

## First setup

While no household exists, only first setup is served, and only for the email in the
environment variable `IASION_SETUP_EMAIL`. First setup maps that email to the first member. If
the variable is empty, nobody can run it.

Once a household exists, the variable means nothing. It is not a way back in.

## Who a request is

1. The request must carry a valid token of Cloudflare Access.
2. The token must name an email.
3. No household yet: the email must be the one for first setup.
4. Otherwise a current login identity must map the email to a current member. The request is
   served as that member, and what it records says so.

| Failure | Answer |
|---|---|
| No token, or not a valid one | 401 |
| No email in the token, or an email that is not let in | 403 |
| No key to check the token with | 503 |

The answer never says why a token was refused. The log does.

### Checking the token

This code is in `crates/api`, because it is about the HTTP request.

- Only the header `Cf-Access-Jwt-Assertion` is read, never a cookie or a header with an email.
- The token is signed with RS256, by a key of the team that its `kid` names.
- `aud` contains the application's tag (`IASION_ACCESS_AUD`), and `iss` is the team's domain
  (`IASION_ACCESS_TEAM_DOMAIN`).
- `exp` and `nbf` hold, with 60 seconds of tolerance. All four claims are required.

The keys come from the team's certs endpoint and are kept in memory:

- They are fetched when the server starts, then every hour, and when a token names an unknown
  key, but for that at most once a minute.
- If fetching fails, or brings no usable key, the ones held stay.
- Without any key, every request is refused.

There is no setting that turns this off. In development, a local tool issues tokens and
serves the keys, and the same code checks them.

## Logs

Sign-ins and refused requests are not facts of the household, so they are not in the database.
A refused request is logged with its reason and a request ID. Logs contain no email and no
token.

## Losing the last way in

If nobody can sign in any more, because an email is gone or Cloudflare Access no longer lets it
through, someone with access to the server has to add a login identity. **Not built:** a
command for that.

## Storage

PostgreSQL schema `access`, which only this crate reads and writes. A login identity has a row
with its email and member, and a table of versions, to which the application can only add.
([ADR-0033](../../docs/adr/0033-persistence-postgresql-versioned-facts.md))

## What other contexts ask

Household asks whether a login identity maps to a member before it voids them. **Not built
(S-015).**

## Stories

S-001 is built for first setup, and S-014 in part: a request is served as the member its email
maps to.
