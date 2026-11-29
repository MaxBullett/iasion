# 0054: Third-party license notices are generated at build time and served by the app

- Status: accepted
- Date: 2026-11-29

## Context

The published image (ADR-0040) contains third-party code: the crates compiled into the
server, and the packages bundled into the frontend. Most of their licenses (MIT, BSD,
ISC, Zlib, Apache-2.0 and the rest of the allow list in `deny.toml`, ADR-0039) ask that
the copyright and license notice go with every copy; Apache-2.0 also asks for a
`NOTICE` file where a package has one, and the SIL Open Font License asks for the
license text with the font. The allow list decides which licenses may come in; nothing
yet carries their texts. The minified bundle keeps no license comments, and the image
has no notices file. Only Manrope's license is served, at `/licenses/manrope.txt`
(OQ-045).

What the image holds, as of this decision:

- **Server:** 212 third-party crates in the normal dependency graph of `iasion-server`
  for `x86_64-unknown-linux-gnu`. Every one ships a license file in its package.
- **Frontend:** seven packages have modules in the bundle (`vue`'s runtime parts
  `@vue/reactivity`, `@vue/runtime-core`, `@vue/runtime-dom`, `@vue/shared`, then
  `vue-router`, `openapi-fetch` and `@fontsource-variable/manrope`), each with a
  `LICENSE`. `pnpm licenses list --prod` names 66, because it also lists what the
  build uses (the Vue compiler, Rolldown and their dependencies), which is not in the
  bundle.
- **Base image:** the distroless layer carries its Debian packages' copyright files in
  `/usr/share/doc/`.

Dependabot (`.github/dependabot.yml`) opens pull requests that change the lockfiles,
and it cannot run repository commands on them.

## Decision

1. **Covered: third-party code that the build puts into the image.** The crates
   compiled into the server binary, and the packages whose modules or assets end up
   in the built frontend. Not covered: tools that only build (they are not in the
   image), and the base image's packages, which carry their own copyright files.
2. **Generated at build time from what was built, never committed.** The notices
   follow the lockfiles, so a committed copy would change with every dependency update
   and a check for drift would fail every Dependabot pull request. Which licenses are
   allowed stays the job of the supply-chain check (ADR-0039, decisions 13 and 14).
3. **Frontend: a Vite plugin in the repository** lists the packages whose modules are
   in the bundle, from the module IDs of the output chunks, and writes
   `licenses/frontend.txt` into the build: each package's name and version, and the
   license and notice files from its package directory (`LICENSE*`, `LICENCE*`,
   `COPYING*`, `NOTICE*`). It replaces the plugin that copies Manrope's license;
   Manrope is one of the packages, and `/licenses/manrope.txt` goes away.
4. **Server: `cargo xtask notices`** lists the third-party crates in the normal
   dependency graph of `iasion-server` for the image's target, from `cargo metadata`,
   and writes the same kind of file from the license and notice files in each crate's
   source. The Dockerfile runs it in the server stage and copies the result to
   `/app/web/licenses/server.txt`.
5. **A text shared by several packages is written once,** under the list of packages
   it covers. Apache-2.0 texts are mostly identical, and MIT texts differ by their
   copyright line, so they stay apart.
6. **A package without a license file fails the build,** naming it. None has one today;
   how such a package gets its text is decided when the first one appears.
7. **The app serves them under `/licenses/`,** next to the frontend's files. They have
   no content hash, so they are outside `/assets/`, where the server caches files as
   immutable; like `index.html`, they are revalidated on every load. They are plain
   text, which the Content-Security-Policy does not affect.
8. **Tested where they are built.** The end-to-end tests check that
   `/licenses/frontend.txt` names Vue and Manrope with their license texts; the image
   job checks that `/licenses/server.txt` is served and names a crate the server
   depends on directly. The grouping of texts has unit tests in `xtask`.
9. **Not decided here:** whether the app links to `/licenses/` from a view.

## Alternatives considered

- **A committed notices file, checked for drift in CI, like `openapi.json`
  (ADR-0036):** changes would be visible in review, but every dependency update
  changes the file, and Dependabot's pull requests would fail until someone
  regenerates it by hand.
- **`pnpm licenses list --prod` for the frontend:** no plugin needed, but it lists
  about ten times the packages that are in the bundle, so the notices would say the
  image contains code it does not.
- **`cargo-about` for the crates:** an established generator with templates, but one
  more pinned tool in the workspace image and in CI, for the crates only; the frontend
  would still need its own way. `cargo metadata` and the crates' own files cover what
  the image needs today.
- **A Rollup license plugin (such as `rollup-plugin-license`) for the frontend:** one
  more dependency under the release-age rules (ADR-0043, decision 7), written for
  Rollup, while Vite 8 builds with Rolldown; whether it works there is unverified. The
  module IDs a plugin needs are part of Rolldown's output chunks.
- **License comments kept in the bundle:** they cover JavaScript only, not the font or
  the server, and they depend on each package having written them.

## Consequences

- OQ-045 is resolved by this ADR.
- The plugin from the Manrope fix (`web/vite.config.ts`) is replaced, and its
  end-to-end test moves to `/licenses/frontend.txt`. `docs/design/README.md` (Type)
  points to the new file.
- Building the image also builds `xtask` in the server stage, which makes that stage
  slower.
- A dependency update changes the notices with no extra step; a package that comes
  without a license file stops the build until it is dealt with.
- `docs/deployment.md` says where the notices are in the image.
