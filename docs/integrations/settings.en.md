# Database selection and encrypted settings

[한국어](settings.md)

Supabase is the default. Local uses a separate PostgreSQL workspace. Switching does not migrate archive data or remove existing SQLite runs, reports, or delivery records.

## First Supabase connection

1. Open **Connection settings** and load your private research profile.
2. Enter the PostgreSQL URL and the profile's schema. MCP OAuth does not provide the application's PostgreSQL password; the initial connection URL is required once.

   Use Supabase's Session pooler on IPv4-only networks. The app includes the official Supabase CA and always retains certificate/hostname verification. A supplied CA file overrides the default. Do not disable TLS verification for `self-signed certificate`/`UntrustedRoot` errors. [CA provenance](../../src/settings/supabase-root-2021.md)
3. Verify the read connection, review the initialization SQL, then choose **Initialize settings storage and encrypt**. Only this explicit action prepares `researchops_settings`. The original research schema is unchanged. Use the DB role that owns the settings schema/tables.
4. Subsequent model, search, and Google changes are encrypted in that store. Blank secret fields preserve the existing secret for the same connection. Forgetting is explicit.

Saved, restored, and verified are separate states. Restart restoration does not mark archive contracts, templates, models, or Google accounts freshly verified. Research and delivery never start automatically.

## Local PostgreSQL

```sh
docker compose --profile local up -d --build --wait
```

Choose Local and a separate schema. In Docker, an empty URL uses the internal application credential. Submitting explicitly initializes the local archive, contract and report template. Search criteria are reused; production contract text, hashes and records are not copied, and delivery authorization is reset.

The database publishes no host port. The application role is not a superuser. Native Local accepts loopback connections; Docker additionally accepts only the configured internal service. Native users supply an independently prepared PostgreSQL URL.

Return through **Saved workspaces**. To register another target atomically, stage its private profile, then submit its database connection. Failed validation preserves the active workspace. Active execution and uncertain writes/delivery block switches; reconnecting the exact original workspace for reconciliation is allowed. Improvements inherit their parent's scope.

## Keys, backup and recovery

XChaCha20-Poly1305 authenticates backend/workspace/kind/version with a fresh nonce. The active encrypted bootstrap changes only after DB write/readback. Local files contain minimal encrypted DB pointers. A non-active recovery pointer is prepared before a save attempt; after a lost response, selecting that workspace reads and authenticates the actual DB record.

- **Docker:** a nonroot one-shot service initializes `researchops-key`; the app mounts it read-only. Preserve the app data, archive DB and key volumes. Keep key backups separate from DB dumps. Preserve Local root/app credential volumes too. Ordinary shutdown must not use `down --volumes`, which deletes stored data.
- **Windows Native:** the current user's Windows Credential Manager stores the key. Keep the same user and journal path; the credential name is scoped to that path.
- **Headless Linux:** set `RESEARCHOPS_KEY_FILE` and explicitly run `researchops --db <journal> settings-key-init`. The key must be a 32-byte owner-only file. Keep its backup separate from DB dumps.

Missing keys or an unavailable DB leave the local history/settings UI accessible with a restore failure. Recover the original key and connection, then restore. Existing encrypted pointers prevent silent key regeneration. Non-active recovery pointers appear in the workspace picker. Replacing a lost key cannot decrypt old records.

**Forget this workspace connection** removes its remote settings record and local pointer, then clears active secrets. Research, reports, delivery history and other workspace settings remain. Remote deletion failures are not reported as success.

Encryption protects a DB dump; it does not protect against complete host/Docker administrator compromise. Production Supabase access, the first real research report and actual email delivery remain unverified until observed through their real adapters.
