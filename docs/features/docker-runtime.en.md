> **phase:** release · owner @Moses249 · release unassigned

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

### Runtime and interfaces

Preserve the existing queue, journal, recovery and credential policies from [Project Design](../project/Design.md). Compose has one app service; the database remains the existing Supabase project. Add no local PostgreSQL service or production migration.

- Explicit `serve --container` alone selects internal `0.0.0.0` listening. Keep the existing `web::serve(db, addr)` loopback check and native CLI defaults; a separate container entry point reuses the common router without breaking callers.
- Publish fixed `127.0.0.1:8790:8790`. Keep Host/Origin/CSRF and Supabase validation unchanged. Browser and Google callback instructions use `http://127.0.0.1:8790`.
- Default image command uses `/var/lib/researchops/researchops.db` with `serve --container --port 8790`. Existing CLI commands remain available. Add no security-disable environment variable.

### Image, persistence and process

Use an official Rust builder and Debian slim runtime in a multi-stage build, pinning verified versions/digests during implementation and building with `Cargo.lock` and `cargo build --locked --release`. No new Rust dependency is needed. Runtime contains the binary, CA certificates and curl for health checks.

Use a default-deny `.dockerignore` allowing only Cargo manifests/lock, `src`, `web`, `migrations`, included synthetic example and Dockerfile. Do not copy the whole workspace. Exclude `.git`, `.tools`, `private`, `data`, attachments, recovery files, databases and environment files even from builder context.

Use a fixed nonroot UID/GID and an owned `/var/lib/researchops` directory so a new named volume retains writable ownership. Compose uses read-only rootfs, writable data volume, bounded `/tmp` tmpfs, `cap_drop: ALL`, `no-new-privileges`, and `init: true`. No Docker socket, privileged mode or host networking.

Stop with SIGINT and a 30-second grace period to use the existing Axum Ctrl+C shutdown path. Existing startup recovery marks interrupted work incomplete; termination never implies business completion. Normal `docker compose down` retains the volume. Rollback stops the new container and keeps the previous native workspace unchanged.

### Configuration and user flow

Load the private profile from a host file through the existing UI into session memory. Do not automatically store/inject profiles, DB URLs, API keys or OAuth tokens into image/volume/Compose environment. Public Compose has no production identifiers or secrets. Restart requires reconnection, and the existing UI explains missing connections. Document an optional read-only mount for a non-secret CA certificate when needed; do not bake host paths into the image.

### Impact

| Files | Responsibility |
| --- | --- |
| `Dockerfile`, `.dockerignore` | Pinned stages, minimal context, nonroot user/data path |
| `compose.yaml` | Localhost publish, volume, health, process/security settings |
| `src/main.rs`, `src/web.rs` | Explicit container listen option/common router; native protection |
| `tests/http.rs` | Native non-loopback rejection/defaults and API regressions |
| `scripts/check-docker.ps1` | Actual health/API/security/recreation checks in a unique Compose project |
| `.github/workflows/docker.yml` | Image build and isolated smoke CI |
| `README.md`, `docs/integrations/docker.md`, `docs/integrations/docker.en.md` | Bilingual startup/connections/shutdown/restart/recovery |
| `docs/features/docker-runtime.md`, `docs/features/docker-runtime.en.md` | Design and observed verification evidence |

The job SQL/OAuth/assessment/report logic, database schemas and Cargo dependencies are read-only dependencies for this change. Update Impact before expanding scope.

### AC mapping and verification strategy

| AC | Design and performed checks to add |
| --- | --- |
| 1 | Native non-loopback rejection/default regression; actual image build, Compose health/home, published-address inspect |
| 2 | Actual synthetic research/report in isolated volume → container recreation → identical ID/content readback; no native PC DB mount |
| 3 | Compare valid localhost mutations against wrong Host/Origin/missing CSRF; retain unchanged Supabase adapter regressions |
| 4 | Context export/image inspection excludes secret canaries; verify actual UID, rootfs read-only/data writable, capabilities/security |
| 5 | Set a synthetic session connection; recreation clears configured state while retaining history. Check Google callback port with fake OAuth configuration without real authorization/email |
| 6 | fmt/strict clippy/regressions and Docker smoke CI, fresh read-only QA, bilingual documentation. Fixture success is distinct from operational completion |

Smoke checks use unique project/port/volume resources and remove only their own resources, never the user's runtime volume. Production load, SaaS authentication and public deployment are out of scope.

### Alternatives and rationale

Host networking and privileged containers are unnecessary. Copying the remote database changes identity/policy/permission boundaries and is outside the chosen scope. Prefer an explicit container listening option over an extra reverse proxy/forwarding process, retaining a single Rust process and common router.

### Proposed task decomposition

After Design confirmation, publish the live AC-tagged checklist on the issue.

| Task | Deliverable | AC |
| --- | --- | --- |
| T1 | Container entry point/native protection/regressions | 1, 3, 5 |
| T2 | Minimal context/nonroot image | 1, 2, 4 |
| T3 | Localhost Compose/volume/health/shutdown | 1, 2, 5 |
| T4 | Actual isolated Docker smoke/CI/independent QA | 1–6 |
| T5 | Bilingual connections/recovery instructions and verification record | 1–6 |

## Verification

- **Tester:** fresh read-only `/root/docker_runtime_qa`.
- **verdict:** PASS for Docker implementation at `d512721`; latest-head CI is rechecked after documentation changes.

| AC | Observed result |
| --- | --- |
| 1 | PASS: actual Linux image/health/home and localhost publish; native non-loopback rejection/CLI boundaries |
| 2 | PASS: actual synthetic research/report retained with identical ID/body after recreation; no user native DB mount |
| 3 | PASS: wrong Host/Origin and missing CSRF rejected; unchanged Supabase/TLS/pin paths retained regression coverage |
| 4 | PASS: exported context excluded private/data/.tools/.env canaries; actual UID10001/read-only rootfs/writable data/capability drops; no privileged/host networking/socket |
| 5 | PASS: fake OAuth callback matches published port; recreation clears session credentials but preserves history; persistent settings explicitly remain follow-up #10 |
| 6 | PASS: fmt/strict clippy, full gate 81 passed/zero failed/one inherited ignored; all four native PG tests actually ran; Docker/Linux/Windows/PostgreSQL/naming CI passed |

Independent cases covered rootfs denial/data writes, duplicate DB server locking, disconnected execution returning `202 → PARTIAL / database_connection_missing`, invalid CLI options and SIGINT exit0. The reviewer cleaned only their own disposable resources.

Linux CI initially passed every functional case then failed hidden canary cleanup. Adding scoped `-Force` fixed it. The reviewer independently reproduced the original failure on Linux PowerShell7.5.13, verified hidden/ordinary own canaries are removed while an unrelated sentinel remains, and the fixed head passed all CI.

### Dimensions exercised

Applied functional, boundary/negative, persistence, security, interface and recovery checks. Regression applied to CLI dispatch, existing main/agents/HTTP `web::serve` callers, common router/shutdown, job connection protection/startup recovery, context inclusion and bilingual guidance. Production DB writes, real credentials/Gmail, SaaS authentication and production load were outside packaging scope and unexecuted. Container/fixture success is not operational research completion.

The user Docker app actually runs healthy at localhost:8790 on a separate volume. Existing Supabase/native workspaces were not migrated or changed. Backend selection and encrypted persistence proceed separately under #10.

## Checkpoint record

2026-11-30: maintainer requested Docker setup, completed reboot, and selected retaining the existing Supabase database. Approval of this new runtime Plan is recorded separately.


2026-11-30: maintainer withdrew the migration proposal and confirmed continuing the original Plan (ㄱ), approving Plan commit 36ea38e. Advanced to design. The Design/T1–T5 above await separate confirmation; implementation approval is not inferred.

2026-11-30: Design and T1–T5 at 2b85f86 approved by @Moses249 in chat (응 그렇게 해줘). Implementation starts; Supabase/archive and credential-memory boundaries remain unchanged.

2026-11-30: implement→test gate passed (full regression and CI); test→release gate passed with fresh independent QA including the Linux cleanup correction. No version/milestone release is implied.
