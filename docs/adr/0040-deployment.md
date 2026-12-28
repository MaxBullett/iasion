# 0040: One image on a VM of its own, which fetches its updates and can go back

- Status: accepted
- Date: 2026-11-18

## Context

One person runs the instance, on their own hardware, behind Cloudflare Access. Setup and updates
should need as little of them as possible. A backup has to come before every migration (ADR-0033).
How to run it is in [deployment.md](../deployment.md).

## Decision

Code cites these by number, so the numbers stay.

1. **One image holds backend and frontend.** The app has one origin.
2. **It has no shell** (distroless), and the app does not run as root.
3. **It is published in GitHub's registry,** tagged with the commit and `main`.
4. **A dedicated Linux VM,** not a system container.
5. **Podman runs the containers as root inside the VM,** which is the boundary. Each is a systemd unit.
6. **The units:** app, migration, PostgreSQL, `cloudflared` and backup. No port is published.
7. **Secrets are Podman secrets.** Other settings come from a file on the host.
8. **The host pulls updates,** every 15 minutes. CI has no credentials for it.
9. **An update is a backup, then the migration, then the new app.** If the app does not report ready,
   Podman goes back to the previous image. The app does not start while migrations are pending.
10. **Every migration leaves the previous release working,** since going back runs it on the new
    schema.
11. **A migration that removes something,** other than a constraint, is marked `contract`, ships a release later, and runs only
    after its backup was restored once as proof. Until that is built, it is refused.
12. **A dump every night and before every migration,** encrypted and copied off the VM with restic.
13. **No point-in-time recovery.** Up to a day of entries can be lost.
14. **Restoring is practised by hand** from time to time.
15. **`cloudflared` only connects outwards.**
16. **Logs go to journald.** Health checks run on the VM, never through the tunnel.
17. **`deploy/` holds the generic files and an install script** that can run again.
18. **An optional cloud-init file** runs it on a fresh VM.
19. **The docs describe a generic VM,** never a particular one.

## Alternatives considered

- **Docker with Compose:** nothing maintained pulls updates, and a script of our own could not go
  back.
- **A system container, or Podman without root:** nested namespaces and ID mapping make setup
  harder, and the VM isolates already.
- **CI pushing to the host:** GitHub would hold its credentials, and the host an open door.
- **Serving the frontend separately:** a second origin (ADR-0037).
- **Kubernetes, or Ansible:** too much for one host and one service.
- **Continuous archiving:** more parts than a household's data needs.

## Consequences

- Removing a column or table takes two releases. ADR-0013 made the one exception.
- A merge to `main` is live within about 15 minutes.
