# Iasion

Self-hosted household finance modeling: a stock-flow ledger, contracts that generate
cash flows, and stochastic projections for deciding where the next unit of money
should go.

> In Greek myth, Iasion and Demeter are the parents of Plutus, god of wealth.
> Wealth as the product of work and time, not luck.

## Status

Pre-alpha. It can set up a household, register counterparties and accounts, and record,
correct and void money in, money out and transfers. The views that make sense of it, such
as the balance sheet, are not there yet. The [story map](docs/story-map.md#stories) says
what is built.

## What it is

- A single, consistent model of a household's finances: income, costs, accounts,
  assets, liabilities, investments, taxes and benefits.
- A small kernel of stock-flow primitives, with everything domain-specific
  (instruments, importers, jurisdictions, strategies) as plugins.
- Projections as distributions from a shared scenario engine, not single numbers.
- Self-hosted. Your financial data stays with you.

## Documentation

| Document | Content |
|---|---|
| [goal-and-requirements.md](goal-and-requirements.md) | Vision, principles, scope |
| [architecture.md](architecture.md) | Contexts, stack, decisions |
| [docs/primitives.md](docs/primitives.md) | Kernel primitives and invariants |
| [docs/glossary.md](docs/glossary.md) | Ubiquitous language |
| [docs/conventions.md](docs/conventions.md) | Domain and code patterns |
| [docs/story-map.md](docs/story-map.md) | User activities, tasks, stories |
| [docs/releases/](docs/releases/) | Release definitions |
| [docs/design/](docs/design/README.md) | Design system |
| [docs/adr/](docs/adr/) | Why expensive decisions were made |
| [docs/open-questions.md](docs/open-questions.md) | Unresolved decisions |
| [docs/development.md](docs/development.md) | Working on Iasion: running it, tests, CI |
| `crates/*/SPEC.md` | How each context, the views and the API work |
| [docs/deployment.md](docs/deployment.md) | Running an instance: setup, updates, backups |
| [AGENTS.md](AGENTS.md) | Rules for AI coding agents (also `CLAUDE.md`) |

## Development approach

Spec-driven and test-first. Specs are the source of truth, tests are derived from
acceptance criteria, code follows. See [ADR-0001](docs/adr/0001-spec-driven-test-first.md).

## Development

Needs Docker with Compose; everything else is pinned in the repository.

```sh
./dev up      # the app on http://localhost:5173; the first build takes a few minutes
./dev down    # stops everything; the dev database stays
```

[docs/development.md](docs/development.md) has the rest: commands, tests, git hooks and CI.

## License

AGPL-3.0-or-later ([ADR-0042](docs/adr/0042-license-agpl-3-or-later.md)).

Iasion is free software: you can redistribute it and/or modify it under the terms of the
GNU Affero General Public License as published by the Free Software Foundation, either
version 3 of the License, or (at your option) any later version.

Iasion is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY;
without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR
PURPOSE. See the GNU Affero General Public License in [LICENSE](LICENSE) for more
details.
