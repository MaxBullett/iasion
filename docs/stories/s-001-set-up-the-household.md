# S-001: Set up the household

- Task: A1.1 Set up household
- Release: R1
- Rules:
  - [Household: first setup](../../crates/household/SPEC.md#first-setup)
  - [Household: names](../../crates/household/SPEC.md#names)
  - [Access: first setup](../../crates/access/SPEC.md#first-setup)

As a household member, I want to create our household with its members, so that everything
recorded later is attributed to the right people.

## Acceptance criteria

- Given no household exists and a request from the email named for first setup, when I run
  first setup with member "Alex", then the household exists, Alex is a member party inside
  the boundary, and that email is mapped to Alex.
- Given no household exists and a request from any other email, then first setup is
  refused.
- Given a household exists, when first setup is run again, then it is rejected: an
  instance holds one household.
- Given a household exists, when I add a member, then the new member is inside the
  boundary and existing facts are unchanged.
- Given a member, when I look at their party kind, then it is natural person.
- Given first setup, then it asks for the household's time zone, prefilled from the
  browser, and "today" is evaluated in that time zone from then on.
- Given first setup, when the time zone is not one of the IANA time zones, then it is
  rejected.
- Given first setup or adding a member, when the name is empty after trimming, then it is
  rejected.
- Given member Alex, when I add member " alex", then I am warned that a party with that
  name exists, and can still proceed.

Builds the first criterion of S-014 (a request is served in the context of the member its
login identity maps to): adding a member needs it, and once a household exists the email
named for first setup has no role of its own.
