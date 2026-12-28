# AGENTS.md

This project is **spec-driven**. Specs live in the repo next to the code and are the
source of truth. Code may be generated or hand-written, but it must match the specs.
Specs are never generated from code.

## Where things are

| File | Purpose |
|---|---|
| `goal-and-requirements.md` | Vision, scope, MVP boundary |
| `architecture.md` | Contexts, dependency rules, stack |
| `docs/primitives.md` | Core kernel primitives and their invariants |
| `docs/glossary.md` | Ubiquitous language. Use these terms exactly. |
| `docs/conventions.md` | Domain patterns (binding) and code conventions |
| `docs/story-map.md` | Activities, tasks, stories, with IDs and what is built |
| `docs/releases/` | Release definitions: scope, done criteria, enablers |
| `docs/open-questions.md` | Unresolved decisions and unknowns |
| `docs/adr/` | Why decisions that are expensive to reverse were made (index in `docs/adr/README.md`). Not needed to learn how something works. |
| `docs/design/` | Design system: principles, patterns, charts, components (tokens in `web/src/styles/tokens.css`) |
| `fixtures/` | Test fixtures. `fixtures/private/` is gitignored. |
| `crates/<context>/SPEC.md` | Per-context spec |

Read `goal-and-requirements.md`, `docs/primitives.md`, `docs/glossary.md` and
`docs/conventions.md` before any task.

`CLAUDE.md` is a symlink to this file. Edit `AGENTS.md` only.

## Rules

1. **No silent assumptions.** If a spec does not answer a question you need answered,
   add an entry to `docs/open-questions.md` and stop or ask. Do not pick an answer yourself.
2. **Domain rules need a source.** Any rule about tax, law, banking conventions, day-count
   conventions, benefits or similar must cite a primary source in the spec (statute,
   official publication, contract document). Uncited domain rules are open questions,
   not facts.
3. **Use the glossary.** Do not invent new domain terms. If a new term is needed, propose
   a glossary entry in the same change.
4. **Specs change with code.** When you change a boundary, contract, invariant or decision,
   update the corresponding spec in the same change.
5. **Specs say what is true, ADRs say why.** A spec stands on its own: nobody needs an ADR
   to learn how something works. Write an ADR only for a decision that is expensive to
   reverse, about a page long, with the alternatives that lost. Everything else, such as
   details of the interface or of an endpoint, goes into the spec, and its reasons into
   the pull request. When a decision changes, its ADR changes in the same pull request;
   git keeps the old one. An ADR that no longer decides anything is deleted, and its line
   in the index says where its content went.
6. **Never commit personal data or secrets.** See "Personal data and secrets" below. This
   rule has no exceptions and overrides convenience.
7. **Traceability.** Stories have IDs (`S-###`), activities (`A#`) and tasks (`A#.#`) too. Specs reference
   the stories they cover. Tests reference the spec section or story they verify.
   A story without a spec, or a spec without tests, is incomplete.

## Personal data and secrets

This repository is public (or will be). Everything committed, including commit messages
and history, must be safe to publish.

### Never in the repo

- **Personal data of real people**, the maintainers and their families included: names,
  addresses, contact details, dates of birth, employers, health or family details.
- **Real financial data:** account numbers, IBANs, card numbers, balances, amounts,
  salaries, merchants or counterparties taken from someone's actual records, and any
  real document (statements, payslips, contracts, tax assessments).
- **Secrets:** API keys, tokens, passwords, private keys, certificates, database
  connection strings, session cookies, Cloudflare Access credentials or service tokens.
- **Details of a specific deployment:** hostnames, domains, IP addresses, internal
  network layout, hypervisor or VM names. Deployment docs describe generic setups.

### Instead

- Examples, specs, tests and fixtures use the **reference household** defined in
  `fixtures/README.md`. Do not invent other people when the reference household fits.
- Amounts in examples are synthetic. Placeholder companies use obviously fictional
  names (e.g. "ACME GmbH", "Corner Grocer").
- Real documents for local golden tests live in `fixtures/private/` (gitignored).
  Tests that need them skip cleanly when they are absent.
- Configuration that differs per instance or is secret comes from environment
  variables. `.env` is gitignored; `.env.example` lists every variable with a
  placeholder value and is the only env file that may be committed.
- Commits use the author's GitHub no-reply email address.

### When something slips

- If you notice personal data or a secret in a change, **stop**: do not commit, remove
  it, and tell the human.
- If it is already committed, a follow-up commit does not fix it. Tell the human: the
  history must be rewritten before pushing (or, if pushed, rewritten and force-pushed),
  and any leaked secret must be revoked and rotated regardless.
- Never paste personal data or secrets into issues, pull requests, commit messages,
  logs, test output or error messages either.

### Automated checks

Decided in `docs/adr/0039-ci-and-secret-scanning.md` and
`docs/adr/0041-git-hooks-in-shell.md`:

- **Git hooks** in `.githooks/` scan every commit, commit message and push with
  Betterleaks, and check them against a local, gitignored denylist of private terms
  (`.private-terms`: one term per line, matched ignoring case; `#` starts a comment).
  Install them once per clone with `cargo xtask install-hooks`, or without Rust with
  `git config core.hooksPath .githooks`. They need a local Betterleaks of the pinned
  version or Docker.
- **CI** scans every commit of a pull request with the same Betterleaks version. It
  cannot check private terms, because the list is private: for real names, the local
  hooks and review are the only checks.

Do not claim a change passed these checks unless they ran.

## Git and commits

### Branches and merging

- Never commit directly to `main`. Every change happens on a branch and lands through a
  pull request.
- One branch per story, decision or chore. Name: `<type>/<id>-<slug>`, e.g.
  `feat/s-006-record-spending`, `docs/adr-0013-persistence`, `chore/secret-scanning`.
  Use the most specific ID available (story, ADR, OQ); omit it only for chores without one.
- Every pull request that changes something a person can run has a **How to test**
  section. It lists the steps to try the change in the dev environment, from setup to
  result, each with the result to expect, including requests or inputs that must be
  rejected. The commands run as given, and use only placeholders and the reference
  household. The section doubles as the human's acceptance check before merging.
- Pull requests are squash-merged by default. The squash commit on `main` follows the
  message format below and is the record that history readers rely on.
- `main` requires signed commits, and GitHub cannot sign the commits a rebase merge
  writes, so squash-merging is the only way in.
- An ADR that a story needs goes on the story's branch and lands with the story, in
  its squash commit (Workflow per story). A decision no story carries, such as a tool
  or an infrastructure choice, gets a pull request of its own.
- Avoid stacking branches. Where one has to build on another that is not merged yet,
  bring it up to date by merging `main` into it, not by rebasing: no pushed history is
  rewritten, and the squash merge leaves the merge commit off `main`.

### Commits on a branch

- One logical change per commit. Commit after each green step (tests and checks pass).
  Exception: the reviewed-tests step of the story workflow may be committed while
  failing; squash-merging keeps `main` green.
- Do not mix unrelated changes (e.g. a refactor and a feature) in one commit; split
  them.
- Never rewrite history that has been pushed and shared, except to remove personal data
  or secrets (see above), and only with the human's go-ahead.

### Message format

[Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<scope>): <summary>

<body: what changed and why, wrapped at 72 characters>

Refs: <IDs>
```

- **type:** `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`.
- **scope:** a bounded context (`household`, `ledger`), a crate or frontend area, or a
  doc area (`adr`, `story-map`, `release`, `agents`). Optional for repo-wide changes.
- **summary:** imperative, lower case, no trailing period, at most 72 characters.
  "record aggregate flows over an interval", not "Added stuff".
- **body:** required unless the summary says everything. Explain why, not how.
- **Refs trailer:** required whenever the change relates to a story, ADR or open
  question, e.g. `Refs: S-006, ADR-0009`. This keeps `git log --grep S-006` useful.
- Breaking changes to an API or persisted format: `!` after the type/scope and a
  `BREAKING CHANGE:` trailer.
- Commit messages follow the personal data rules: no real names, amounts or
  instance details.

## Workflow per story

1. Confirm the story and its acceptance criteria (Given/When/Then) exist in the spec.
   Create the story branch. A question the specs do not answer is resolved in that
   branch: an open question, and an ADR if it needs one (rules 1 and 5).
   The ADR stays `proposed` while the story is built, and what building and testing teach
   goes into it. Its status turns `accepted` in the branch's last commit before the merge.
2. Write tests from the acceptance criteria first. Commit them. Stop for human review of
   the tests.
3. Implement until tests pass, committing each green step. Do not change tests to make
   them pass without review.
4. Update specs and glossary if anything changed, in the same branch, and mark the story
   as built in the story map.
5. Open a pull request titled like the final squash commit, listing the story ID, the
   acceptance criteria covered and the ADRs it accepts, with a How to test section that
   walks through them in the dev environment. Merging it accepts those ADRs.

An event storming or a similar exercise is a tool for writing specs, not a spec: its
results go into the specs, and the document is deleted once they are there. A question that
is answered shrinks to a line in `docs/open-questions.md`, and its answer goes into the spec.

## Testing expectations

- Property-based tests for invariants (e.g. positions sum to zero over all accounts).
- Golden tests against real-world artifacts where they exist (e.g. a bank's amortization
  schedule). Fixtures containing personal data must not be committed; use anonymized
  or synthetic equivalents.

## Status

R1 (`docs/releases/r1.md`) is in progress. The story map says which stories are built.
Next: the app shell (OQ-049), then S-009.
