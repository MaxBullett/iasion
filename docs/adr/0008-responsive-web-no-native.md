# 0008: A responsive web app, no native app and no WASM frontend

- Status: accepted
- Date: 2026-11-15

## Context

Iasion is used on desktop and phone, always online, behind Cloudflare Access. Agents do most of the
frontend work. They have to render a screen, use it and check the result without a person, which
works well with a DOM and badly with native renderers.

## Decision

1. **One responsive web app** in Vue and TypeScript (ADR-0003), for desktop and phone browsers.
2. **Installable on phones** as a progressive web app. Offline use is not a goal.
3. **No native app and no native shell** such as Tauri, Capacitor or Electron.
4. **No Rust/WASM frontend.**
5. **Agents must be able to test it.** How is in `docs/conventions.md`, Frontend.

## Alternatives considered

- **Leptos or Dioxus:** domain types shared with the backend, but still before 1.0, with interfaces
  that change between versions, and few charting libraries.
- **React Native or Expo:** the usual way to native apps, which are not needed.
- **Flutter:** renders outside the DOM and leaves TypeScript.
- **A native shell around the web app:** nothing needs it, and it adds a second way through
  Cloudflare Access. The first thing to look at if that changes.

## Consequences

- One codebase, one deployment, one set of tests.
- Every layout works from phone width up. Phone screens are designed, not shrunk.
- Accessible markup is a requirement, because the accessibility tree is what agents read.
