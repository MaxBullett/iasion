# 0050: The Access policy stays an allowlist, kept by hand

- Status: accepted
- Date: 2026-11-28
- Refines: ADR-0024, ADR-0037, ADR-0040

## Context

Cloudflare Access decides who reaches the instance, and login identities decide who
they are (ADR-0024). Members and their login identities are managed in the app, but a
newly mapped email still cannot sign in until the Access policy lets it through, and
that policy lives in the Cloudflare account, outside the app. Members may also be
added without a login identity, for accounting only (ADR-0024: a member may have
none).

Cloudflare's documentation (2026-11) says:
- an Access policy can include a rule group, a list of emails among other things,
  reused across policies, and rule groups can be updated through the API
  (`PUT /accounts/{account_id}/access/groups/{group_id}`);
- the permission for that, "Access: Groups Write", applies to the whole account; a
  token cannot be limited to one group or application;
- email selectors are checked at login, not continuously;
- a user consumes a seat with every authentication event.

The Cloudflare account that hosts an instance may protect other applications as well.

## Decision

1. **Access stays an allowlist.** Its policy admits only the household's emails, so a
   request from anyone else never reaches the server. A policy that admits every
   verified email, leaving the decision to the app alone, is not used.
2. **The app holds no Cloudflare credentials.** It does not change the Access policy.
3. **The allowlist is a rule group,** referred to by the application's policy, so that
   adding an email is one edit in one place. The deployment docs describe it.
4. **Mapping an email in the app says what is left to do:** the member can sign in once
   the Access policy allows that email. The app cannot tell whether it does, and says
   so rather than guessing.
5. **Removing a login identity in the app takes effect at once,** whatever Access still
   allows: the app denies an email that is no login identity on every request
   (S-014). Removing it from the rule group as well is cleanup.
6. **The login method is the instance's choice.** The app verifies the Access token
   however it was obtained (ADR-0037). The deployment docs suggest a login method and
   a session long enough that signing in is rare.

## Alternatives considered

- **A policy that admits every verified email, the app deciding alone:** members could
  be added entirely in the app, but anyone on the internet would reach the server and
  only the app's check would turn them away. Their sign-ins would also count against
  the account's seats.
- **The app updates the rule group through the API:** no manual step, but the token it
  needs can change every rule group in the account, so a flaw in Iasion would open the
  other applications that account protects.
- **Groups of an identity provider** (e.g. a team or a mailing group): no token in the
  app, but members are then managed in a second place outside the app as well.
- **Authentication in the app** (an OpenID Connect client, sessions of its own): no
  dependency on Cloudflare, but a large, security-sensitive part to build and run, for
  a need R1 does not have. Multi-household hosting is out of scope
  (`goal-and-requirements.md`).

## Consequences

- Letting a member sign in takes two steps: mapping the email in the app, and adding it
  to the rule group. It happens about once per person.
- S-014 gains a criterion for the message after mapping.
- The deployment docs gain the rule group in their Access setup and a section on
  letting a member sign in.
- Should the manual step become a burden, syncing the group from the app can be
  reconsidered, with a token scoped as narrowly as Cloudflare then allows.
