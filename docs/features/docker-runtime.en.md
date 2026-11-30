> **phase:** planning · owner @Moses249 · release unassigned

# Docker runtime

[한국어](docker-runtime.md) · [Project Plan](../project/Plan.md) · [Project Design](../project/Design.md)

## Plan

### Purpose and background

After Docker Desktop installation and reboot, the Linux engine and official hello-world container were actually verified. The maintainer chose to retain the existing Supabase database. Run ResearchOps through Docker Compose while preserving the archive and existing local workspace.

The server currently enforces loopback listening, preventing access through ordinary container port publishing. Add an explicit container runtime setting while retaining native loopback defaults and Supabase project/pin/TLS checks.

### Scope

- Reproducible Rust image, Compose startup/shutdown, health checks and persistence.
- Publish only on host localhost; explicitly permit only the listening needed inside the container.
- Preserve existing Supabase and profile/search/model/Google connection screens.
- A new container uses a separate local journal; do not overwrite or automatically migrate the existing PC SQLite files.
- Korean/English setup, restart, connections and recovery guidance with isolated validation.

Excluded: new local PostgreSQL, Supabase data migration/schema changes, public hosting, automatic email or scheduler installation. Operational completion still requires actual research/delivery evidence.

### User flow

Start Compose → open localhost app → load the existing private profile and connect Supabase/search/models → run research. Google and delivery remain separate actions after report review. History survives restart; session connections require re-entry.

### Acceptance criteria

| AC | Observable behavior |
| --- | --- |
| AC-1 | Documented Compose commands build/start the app; actual `/health` and home requests succeed. Publish only on `127.0.0.1`; ordinary native serving remains loopback-only by default. |
| AC-2 | Real runs/reports survive container recreation in a named volume. Existing PC SQLite/Supabase data is not automatically changed/migrated. Normal shutdown instructions do not delete volumes. |
| AC-3 | Preserve Supabase project/schema/pin/TLS and Host/Origin/CSRF protections. Reject wrong Origin and tokenless mutations; do not introduce a local-DB bypass. |
| AC-4 | Exclude private profiles, attachments, credentials, databases, recovery files and `.tools` from build context/image. Run as nonroot without Docker socket mounts, privileged mode or host networking. |
| AC-5 | Preserve session-memory connection policy. Explain reconnection after restart. Keep localhost published port and Google callback guidance consistent. Missing connections or fixture success never imply operational completion. |
| AC-6 | Execute image/HTTP/restart/persistence/security-negative checks in Docker, retain regression checks, and pass fresh independent read-only QA. Bilingual instructions include startup/shutdown/resume and verification limits. |

### Dependencies and assumptions

Docker Desktop/Compose and the Linux engine were verified on this PC. Docker cannot generate search/model keys or Supabase connection credentials; the user supplies them. Gmail OAuth is separate. Container validation does not mutate production data or send real email. Existing API/data-format changes are not a goal.

No milestone/version is assigned; PRs target `dev`. Propose localhost port 8790 to avoid existing app instances.

## Design

To be written after Plan confirmation.

## Verification

Only Docker installation and hello-world execution have been verified. The ResearchOps image/Compose/container runtime has not yet been implemented or verified.

## Checkpoint record

2026-11-30: maintainer requested Docker setup, completed reboot, and selected retaining the existing Supabase database. Approval of this new runtime Plan is recorded separately.
