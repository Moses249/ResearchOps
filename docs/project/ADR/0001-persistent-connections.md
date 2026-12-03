# ADR 0001 — Persistent encrypted connection settings

Status: accepted and implemented, 2026-12-01; maintainer approved feature #10 Design fbd4f41. Independent verification passed for implementation 0bd42a0; production credential setup remains explicit.

Current connections live only in server memory. The maintainer requested Local/Supabase selection and restoration across restarts while keeping their active environment on Supabase. This changes the shared credential policy and workspace identity model, not just the Docker image.

Decision:

- Persist encrypted configuration envelopes in the selected PostgreSQL workspace. Include backend/workspace/configuration kind in authenticated encryption metadata. No plaintext secrets in API responses, logs, images or journal diagnostics.
- Retain a minimal encrypted local bootstrap to reach the chosen DB. Protect its master key separately: dedicated read-only app key volume in Docker, user-scoped Credential Manager on Windows, explicitly initialized owner-only key file on headless Linux.
- Generate keys once with OS randomness; never silently replace missing keys for encrypted data. A DB/ciphertext backup alone cannot restore secrets without the original key. Keep key retention separate from data backups.
- Supabase preserves project/schema/pin/TLS checks. Local uses explicit initialization and a distinct workspace identity. Selecting a backend does not migrate or delete data.
- Bind active runs/reports/receipts to their original workspace. Preserve legacy history and append-only evidence; reject unsafe switching and require verified identity before resumption/delivery.
- Restore saved settings with bounded read-only connection checks; never execute production DDL, job claims or email on startup. Storage schema initialization is an explicit reviewed action.

The current memory-only implementation remains until feature #10 is implemented and verified. SaaS identity, public hosting, automatic migration and key-rotation UI are excluded. The trusted host/Docker administrator remains inside the trust boundary.

Detailed impact, API and AC mapping: [한국어](../../features/database-settings.md#design) / [English](../../features/database-settings.en.md#design).
