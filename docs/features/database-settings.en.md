> **phase:** test · owner @Moses249 · release unassigned

# Database selection and persistent connection settings

[한국어](database-settings.md) · [Docker runtime](docker-runtime.en.md) · [Project Design](../project/Design.md)

## Plan

### Request and purpose

Support Local DB and Supabase as user-selectable settings, while keeping this maintainer's active environment on Supabase. Persist settings and encrypted secrets so connections do not require manual re-entry on every restart. This is feature #10, following Docker runtime #9.

### Scope and boundaries

- Select the research archive and connection-settings store: local or Supabase. The current user's default is the existing Supabase project.
- Preserve existing native/Docker journals and report files in place. This is not a migration of all application SQLite history into Supabase.
- Persist general profiles/settings in the selected store and restore encrypted secrets. Distinguish saved settings from a successfully tested connection.
- Bootstrap authentication needs separate secure storage: accessing saved settings must not depend on first reading credentials from that same inaccessible DB. Chat MCP authentication is not an application PostgreSQL password.
- Backend selection does not automatically migrate/delete data, change production schemas or send email.

### User flow

Select Supabase → supply the initial connection once and permit saving → verify settings storage and actual connectivity → restart → restore the same backend and connection. Local users initialize a versioned local workspace and use the same research flow. Restore failures expose a reason and reconnection action rather than claiming completion.

### Acceptance criteria

| AC | Observable behavior |
| --- | --- |
| AC-1 | Bilingual Local/Supabase selection is saved and actually restored on restart. Keep this user's choice Supabase. Switching alone never migrates/deletes data or starts research. |
| AC-2 | Local mode uses an actual initialized PostgreSQL workspace for the existing research/assessment/ranking/report flow. Supabase retains project/schema/pin/TLS checks. Operational initialization does not hardcode TEST fixtures or production identifiers. |
| AC-3 | Persist general profiles/settings in the chosen workspace. Protect API keys, DB credentials and OAuth client/refresh secrets with authenticated encryption; omit them from responses/logs/images/Git. Allow explicitly forgetting saved connections. |
| AC-4 | After initial setup, securely stored bootstrap authentication restores settings without repeated manual input. Keep the encryption key separate from database ciphertext and images. Key loss, DB failure or tampering blocks restoration and provides safe reconnection/recovery guidance. |
| AC-5 | Runs, leases, preparation identities, reports and delivery intents stay bound to their original workspace. Active/uncertain work cannot switch stores to bypass authorization/freshness/deduplication. Preserve history. |
| AC-6 | Isolated tests cover real adapters, restart restoration, bad keys/tampering/unavailability/forget/switch boundaries. Secret canaries must be absent from plaintext DB values, logs, APIs and images. Pass fresh independent read-only QA and CI. |
| AC-7 | Bilingual UI/docs distinguish saved, connected, restore failed and reconnect needed. Explain local initialization, backups/key retention, current Supabase preservation and recovery; separately identify unperformed operational verification. |

### Dependencies and operational boundary

Reuse Docker runtime #9 and the existing archive contracts. Users still supply initial DB authentication and provider keys; this feature does not issue credentials. Design will specify schema/permission changes and encryption/bootstrap details for confirmation. Prepare concrete, reviewable production changes before applying them within authorized scope. Never publish actual secrets.

No milestone/version is assigned; PRs target `dev`. The Docker feature's current memory-only policy remains until this feature is implemented and verified; do not claim persistence already exists.

## Design

### Architecture and storage boundary

Review proposed project ADR [0001](../project/ADR/0001-persistent-connections.md) together with this Design. Default this user to Supabase. Introduce `DatabaseBackend` (supabase/local) and UUID `workspace_id`; missing backend in old JSON means Supabase. Preserve existing journal/report files and archive contracts.

A new `src/settings/` service separates selection, encryption, PostgreSQL envelopes, bootstrap and restoration. Share existing research SQL while explicitly separating Local and Supabase connection/preflight policies. Local selection cannot disable TLS checks on a Supabase URL.

### Persistent configuration and encryption

Use a private `researchops_settings` schema with a version marker, workspace metadata and encrypted connection envelopes in the selected PostgreSQL store. Encrypt whole profile/model/search/Google payloads. Persist only envelope version, key ID, nonce, ciphertext and nonsecret references. Decrypted values exist transiently in runtime memory, never in GET responses, diagnostics, logs or images.

Use RustCrypto XChaCha20-Poly1305 and OS CSPRNG, pinning dependencies in Cargo.lock. Generate a fresh 24-byte nonce per write and a 32-byte key. Authenticate version/backend/workspace/configuration kind as AAD. Do not implement cryptography manually or expose secret types through Debug/public serialization.

### Initial connection and bootstrap

The Supabase connection is entered once. Persist an encrypted minimal local bootstrap (DB connection/workspace reference) alongside the journal so startup can reach the remote envelope store without a circular dependency. Do not keep plaintext local provider-key/profile copies. Verify remote write/readback before atomically replacing the bootstrap; failed saves retain the previous workspace. Use revision CAS and idempotent attempt IDs for concurrent/replayed saves. Persistence/readback must succeed before replacing active runtime connections; consult both core and job active-work guards.

Docker uses a nonroot one-shot `key-init` service to generate a master key once in a dedicated key volume. Mount it read-only in the app, separate from app/DB data; no keys in images or environment. Existing keys are not regenerated on restart; missing/corrupt keys with encrypted data require recovery rather than silent replacement. Compose orders initialization/startup under one command without privileged mode, sockets or host networking.

Native Windows uses user-scoped Windows Credential Manager. Headless Linux supports explicitly initialized owner-only key files. Missing key storage blocks persistent saving instead of falling back to plaintext. Backups distinguish data from key retention. The threat boundary protects database dumps, not compromise of the trusted host/Docker administrator.

Restore with finite timeouts; unavailable DB must not block the settings screen/local history. Saved, restored and connection-tested are separate states. Existing role/contract/pin preflight remains required before work. Never extract MCP sessions/tokens.

### Local and Supabase backends

Provide optional local PostgreSQL through a Compose profile and initialization helper. Generate passwords automatically in role-separated secrets, keep the DB port unpublished by default, and initialize a nonsuperuser app role, real versioned archive schema and local contract/template. Do not use TEST fixtures as operational initialization. Local identity/pins/proof groups are distinct from Supabase; never promote synthetic evidence to operational results.

Native Local connections are loopback-only; container Local permits only the explicitly configured internal service. Preserve Supabase project/schema/TLS checks and never silently reinterpret a Supabase profile as a local identity. If the local service is unavailable, retain the active selection and explain local Compose profile initialization; give the web app no Docker daemon access.

Prepare reviewable versioned Supabase settings SQL, applied only by explicit storage initialization, never startup or GET. Reject unexpected existing schema/version/owner. Grant nothing to anon/authenticated/PUBLIC and enable RLS as defense in depth. Leave the research archive schema/data unchanged.

### API, UI and switching

Remember inactive workspaces through encrypted minimal connection pointers. Prepare a non-active recovery pointer before a save attempt; update the active bootstrap only after remote readback. After a lost first-save response, selecting that pointer authenticates and restores the actual DB record. Validate a new target's profile/database together through an atomic connection path; restore existing targets through the selection API. Uncertain work still permits reconnection matching the original fingerprint so recovery remains possible. The existing document-research connection form uses the same CSRF boundary.

`/api/settings/storage` exposes redacted status and backend selection/saving; initialization, restore and forget are separate CSRF/Host/Origin-protected POST actions. Existing job/model handlers pass validated configurations through the shared persistence service. Blank secret fields do not erase saved keys; explicit forget does. Missing key/schema or failed persistence is visible, never reported saved.

The bilingual connection dialog displays backend/workspace/save/connection/restore state and actionable errors, without returning secret values. Prioritize this user's Supabase selection and one-time setup followed by restart restoration.

Include backend/workspace in fingerprints and archive proof groups. Reject switching during active sessions or uncertain delivery. Preserve old incomplete runs/reports/receipts under their original workspace; do not reinterpret old IDs. Preserve untagged historical records as readable legacy Supabase history; require verified original profile-fingerprint matching before resuming/sending, without overwriting append-only events or receipts. Forget removes only that saved configuration/secret and bootstrap reference, preserving research history. OAuth client/refresh secrets follow the same envelope policy and never trigger sending automatically.

### Impact

| Files | Responsibility |
| --- | --- |
| `src/settings/{mod,types,crypto,keys,bootstrap,postgres,service,api}.rs` | Backend/workspace/envelopes, key storage, save/restore/forget and redacted API |
| `src/{lib,main,web,provider}.rs` | Registration, key/local-init CLI, model saves and startup restore |
| `src/job_research/{api,profile,postgres,journal,delivery}.rs` | Backend connection/preflight, workspace fencing and OAuth persistence |
| `web/{job-research.html,job-research.js,i18n.js,app.js}` | Bilingual backend/persistence/error/forget UI |
| `migrations/`, `supabase/migrations/`, `db/local/` | Additive journal metadata and versioned settings/local initialization; generate Supabase files through CLI |
| `Cargo.toml`, `Cargo.lock` | Verified crypto/OS key store dependencies |
| `Dockerfile`, `compose.yaml`, `.dockerignore`, `scripts/check-docker.ps1` | Separate key/init resources, optional local DB, context isolation and checks |
| `tests/{settings,settings_postgres,http,job_workflow,job_postgres,job_delivery}.rs`, `tests/fixtures/settings/` | Encryption/restore/switch/adapter and regression cases |
| `.github/workflows/{docker,job-research}.yml` | Actual isolated backend tests |
| `README.md`, `docs/integrations/{settings,settings.en,docker,docker.en}.md` | Setup, connections, key retention/backups/recovery and compatibility |
| `docs/project/{Design.md,ADR/0001-persistent-connections.md}`, `docs/features/database-settings{,.en}.md` | Cross-feature persistence policy and verification evidence |

### AC mapping, verification and tasks

| Task | Design and verification | AC |
| --- | --- | --- |
| T1 | Typed backend/workspace, backward-compatible identity and redacted status | 1, 5, 7 |
| T2 | AEAD/key providers/atomic bootstrap readback; nonce/AAD, tamper/wrong key/key loss/DB failure | 3, 4, 6 |
| T3 | Private settings store and actual local initialization; cloud TLS/namespace rejection and preservation | 2, 3, 6 |
| T4 | Save/restore/forget/status UI/API, current Supabase selection and restart restoration | 1, 3, 4, 7 |
| T5 | Reject active/uncertain switching; original run/report/receipt fencing and OAuth regressions | 5, 6 |
| T6 | Actual Docker/PG restarts, both backend adapters, canaries, independent QA/CI and bilingual recovery docs | 1–7 |

Never test with operational secrets or production DBs. Exercise Supabase policy through isolated TLS/metadata adapter fixtures; review concrete SQL/permissions before applying actual storage initialization within authorized scope. Automatic backend migration, SaaS multi-user hosting and key-rotation UI are excluded. Future rotation requires atomic re-encryption of existing records.

## Verification

Implementation gate observed at `0bd42a0`: formatting, locked all-target clippy, 89 passing tests (one existing private-template test ignored), actual isolated non-superuser PostgreSQL/HTTP, Docker TLS/backend/restart/outage/canary checks, naming and Linux/Windows CI passed. Independent criterion verification follows. Production Supabase and actual email remain unverified.

## Checkpoint record

2026-11-30: maintainer requested user-selectable backends with their own environment on Supabase. Approval of this Plan is recorded separately.

2026-11-30: Plan 73434f8 approved by @Moses249 (계획대로 진행). Current user remains on Supabase. Design confirmation follows before implementation.

2026-12-01: Design fbd4f41, ADR0001 and T1–T6 approved by @Moses249 (ㅇㅇ ㄱㄱ). Current user remains on Supabase. Implementation begins.
