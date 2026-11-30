> **phase:** planning · owner @Moses249 · release unassigned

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

To follow Plan confirmation: backend contract initialization, bootstrap/key management, save/restore/forget APIs and workspace-switch fencing.

## Verification

Requirements only. Backend selection and persistent connection settings have not been implemented or verified.

## Checkpoint record

2026-11-30: maintainer requested user-selectable backends with their own environment on Supabase. Approval of this Plan is recorded separately.
