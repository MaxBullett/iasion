# Development

How to run Iasion while working on it, test it, and what CI does. How code is written is in
[conventions.md](conventions.md), branches and commits in [AGENTS.md](../AGENTS.md), and running
an instance in [deployment.md](deployment.md).

## Running it

Needs Docker with Compose. Everything else is pinned in the repository. `./dev` drives it from
the host, in any shell; on Windows, from WSL or Git Bash.

```sh
./dev up      # the app on http://localhost:5173; the first build takes a few minutes
./dev down    # stops everything; the dev database stays
```

`./dev up` creates `.env` from `.env.example` if there is none. Its placeholder values work for
development. Then it starts:

| Service | What it is |
|---|---|
| `db` | PostgreSQL on port 5432, with the same roles and grants as in production, so that a missing grant fails here first |
| `access-dev` | Stands in for Cloudflare Access: serves the public half of a dev key pair, kept in `.dev/` |
| `api` | The backend on port 8080, which also serves the last built frontend |
| `web` | The Vite dev server on port 5173, which passes `/api` on to `api` with a dev token for the setup email |

All of them listen on `127.0.0.1` only.

After a change:

| You changed | Do |
|---|---|
| Frontend code | Nothing, the browser reloads. If it does not, set `IASION_DEV_POLL=1` in `.env` |
| Rust code, a migration, `Cargo.toml` or `.env` | `./dev restart`. If the build fails, it says why, and the running API stays |
| Frontend dependencies | `./dev restart web` |

`./dev help` lists every command. The others you need:

| Command | What it does |
|---|---|
| `./dev seed` | Fills the empty dev database with [seed data](#seed-data); `--wipe` empties it first |
| `./dev check` | Everything CI's `rust` job checks, without the tests |
| `./dev test` | Every Rust test |
| `./dev x web-check` | Everything CI's `web` job runs |
| `./dev e2e` | The end-to-end tests in Chromium; `--all` adds Firefox |
| `./dev x <command>` | Any `cargo xtask` command |
| `./dev psql` | psql on the dev database, with the rights the app has |
| `./dev token` | A dev token, to call the API on port 8080 in the header `Cf-Access-Jwt-Assertion` |
| `./dev down --wipe` | Also removes the dev database |

It runs from one checkout at a time. In a second git worktree, `./dev` refuses and names the
checkout it runs from.

### Seed data

`./dev seed` starts everything and loads the reference household
([fixtures/README.md](../fixtures/README.md)) with three full months of flows and the month still
running. You are signed in as Alex.

- It refuses a database that has a household. `./dev seed --wipe` **deletes the dev database** and
  starts over, also when the dates have grown old: they follow the day it is loaded.
- It goes through the application layer, as a member's input does, so every rule holds for it.
- It holds one of each: a fee, a transfer, a refund, an interval, a salary with tax withheld, a
  correction, a void, and an account that is not tracked.
- It is in `crates/app/examples/seed/`. A story that adds something to record adds it there.

### Without `./dev`

`cargo xtask` runs every check and test, and CI calls the same commands. `./dev` only forwards to
it. `cargo xtask` without a command lists them.

- **In the devcontainer,** use `cargo xtask` directly. `./dev` does not run inside it, but works on
  the host next to it.
- **With your own toolchain:** Rust from `rust-toolchain.toml`, Node from `.node-version`, and
  pnpm from `web/package.json`.
  1. `mkdir -p .dev/access/public`, then `docker compose up -d` for the database and `access-dev`.
  2. `cargo run -p iasion-server -- migrate`, then `cargo run -p iasion-server -- serve`.
  3. In `web/`: `pnpm install`, then `pnpm dev`.

  Some commands need more: `check`, `sqlx-prepare` and `e2e` need `psql`, `check` and `shellcheck`
  need shellcheck, and `supply-chain` needs cargo-deny. With direnv, `.envrc` loads `.env`.

### Git hooks

Install them once per clone: `git config core.hooksPath .githooks`. The devcontainer does it.
They need git, grep, and Docker or a local Betterleaks of the pinned version.

They refuse a commit, a commit message or a push that contains a secret, or a term from
`.private-terms`. That file is yours alone and gitignored: one term per line, matched
ignoring case, `#` for comments. A hook says where it found a term, and never prints it.

## Tests

| What | Where | Covers |
|---|---|---|
| Unit and property tests | Next to the code | Rules and invariants of one context |
| Acceptance tests | `crates/app/tests/`, a file per story | The criteria in the story map, against a real database |
| API tests | `crates/api/tests/` | Routes, statuses and problems, with a stand-in for the application layer |
| Migration tests | `crates/migrations/tests/` | What a migration does to data that is there |
| Web unit tests | Next to the code in `web/src/` | View logic, without rendering, against mocked answers typed like the real API |
| End-to-end tests | `web/e2e/` | The built app in a browser, at desktop width and 360 px |

- **A database test** (`#[sqlx::test]`) gets a fresh database with every migration applied.
- **An end-to-end test** gets a database and a server of its own, and starts without a
  household. None touches the dev database, and none depends on another. The database of a
  failed test stays until the next run, to look into.
- A golden test that needs a file from `fixtures/private/` is skipped where that is missing, as
  in CI.
- Before pushing a change to layout or input, run `./dev e2e --all`. Some faults show only in
  Firefox.
- Nothing runs in Safari. What matters on an iPhone has to be tried on one.

## What the checks enforce

| Rule | Check |
|---|---|
| A crate depends only on those the [context map](../architecture.md) allows | `cargo xtask deps` |
| Only `api` and `server` know axum | `cargo xtask deps` |
| Domain code compiles without the database code: sqlx is only in a context's `pg` module, behind the feature `postgres` | `cargo xtask features` |
| Only `app` and `server` read the clock or make random values | clippy, `clippy.toml` |
| Queries match the schema | `.sqlx/`, checked against a fresh database |
| A migration has a proper name and touches one context's schema | `cargo xtask migrations` |
| `openapi.json` and the frontend's types match the code | `cargo xtask check`, `web-check` |
| A version pinned in several places is the same in all | `cargo xtask pins` |
| Shell scripts are sound | shellcheck |
| Links between documents lead to a file and a heading, the ADR index is complete, no document cites a deleted ADR, and an ADR has at most 700 words | `cargo xtask docs` |

After changing a query, run `./dev x sqlx-prepare`. After changing the API, run `./dev x openapi`.
Both write files that are committed.

### Migrations

Plain SQL in `crates/migrations/migrations/`, named `<timestamp>_<context>_<name>.sql`.

- One that has been applied is never edited. The app refuses to start if it was. For a new
  one you want to change, `./dev down --wipe` starts over.
- There is no way back but the backup taken before each update.
- They add. One that removes something is refused for now, except for a constraint: that removes
  no data, and the previous release can still write what it wrote before.
  ([ADR-0040](adr/0040-deployment.md))
- They never change what a stored version says.
  ([ADR-0033](adr/0033-persistence-postgresql-versioned-facts.md))

## CI

GitHub Actions, on GitHub's own runners. The workflow `ci` runs for every pull request and every
push to `main`:

| Job | What it does |
|---|---|
| `secrets` | Scans every commit for secrets, and tests the git hooks |
| `docs` | Links between documents, the ADR index and the length of ADRs |
| `rust` | The checks, the migrations on an empty database, whether the app starts, every Rust test |
| `web` | Install from the lockfile, lint, format, types, unit tests, the generated types |
| `e2e` | The end-to-end tests in Chromium and Firefox, in four parts. A failed run keeps its traces for 7 days |
| `supply-chain` | Licenses, known vulnerabilities and sources of dependencies |
| `image` | Builds the image and runs it as on a host |
| `publish` | On `main` only, once all others pass: pushes the image that was tested |

- A pull request that changes only Markdown outside `web/` skips all but `secrets` and `docs`. A
  new check that reads Markdown must not be skipped with them.
- CI cannot check private terms, because the list is private. For real names, the hooks and
  review are all there is.
- A new job has to be added to the required checks by hand, see below.

## Dependencies

- Licenses are checked against the allow list in `deny.toml`, for crates and web packages
  alike. All must fit with AGPL-3.0.
- Crates come from crates.io only.
- A web package is installed three days after its release at the earliest, so that a hijacked
  one is usually gone by then. For an urgent fix, `minimumReleaseAgeExclude` in
  `web/pnpm-workspace.yaml` lets one through. Its install scripts do not run unless listed there.
- GitHub Actions are pinned by commit.
- Dependabot proposes updates every week.
- **License notices** of everything in the image are collected while building it, never
  committed. A package without a license file fails the build.
- **TypeScript** stays at 5.9 until the linter and the client generator support a newer major.
- **Dates** use jiff, with the time zone database compiled in, so that development, CI and
  the image agree on what today is.

## GitHub settings

Set by hand, so this list is what to compare them with.

- **General → Pull Requests:** squash merging on, rebase merging and merge commits off, delete head
  branches automatically.
- **Rules → Rulesets,** one for the default branch, active, with nobody who can bypass it:
  - Restrict deletions, block force pushes, require linear history and signed commits.
  - Require a pull request, with 0 approvals, all comments resolved, and squash as the only way
    to merge.
  - Require these checks, on a branch that is up to date: `secrets`, `docs`, `rust`, `web`,
    `e2e`, `supply-chain`, `image`.
- **Actions → General:** actions must be pinned to a full commit; workflows can only read contents
  and packages, and cannot create or approve pull requests; workflows of outside contributors
  need approval.
- **Security:** secret scanning with push protection, Dependabot alerts and security updates.
