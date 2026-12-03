# Run with Docker

[한국어](docker.md) · [Connection guide](job-research.en.md)

With Docker Desktop's Linux engine and Compose running, execute from the repository root:

```sh
docker compose -p researchops up --build -d --wait
```

Open <http://127.0.0.1:8790>. Research data stays in the existing Supabase project. This does not create PostgreSQL, migrate data or overwrite the native SQLite workspace. A newly started container has an empty local history.

Use Connections to load the existing private profile, then connect the Supabase direct/session URL, search key and models. This chat's MCP authentication is not the application's PostgreSQL connection. Keep keys out of chat, Git, Dockerfile and Compose. Google is needed only for delivery; its callback is `http://127.0.0.1:8790/api/job-research/oauth/google/callback`. Perform operational research/email only within the user's requested scope.

Connections are initially session-only. Explicitly enable **Initialize settings storage and encrypt** to persist encrypted settings in Supabase or Local PostgreSQL and restore them after restart. A separate `researchops-key` volume holds the key; the app mounts it read-only. Start Local with `docker compose --profile local up -d --build --wait`. See [setup, key backup and recovery](settings.en.md). Keep the original profile in the host's ignored `private/` folder; it is excluded from the image.

History and reports persist in the project's `researchops-data` named volume. Normal shutdown and restart:

```sh
docker compose -p researchops down
docker compose -p researchops up -d --wait
```

Do not add `--volumes` for normal shutdown: it deletes history. Update using `up --build -d --wait`. Back up the volume before recovery and preserve the native workspace separately. To roll back, stop the container and launch the existing native app with its original DB path. There is no automatic copying or Supabase schema change.

```sh
docker compose -p researchops ps
docker compose -p researchops logs --tail 100 app
```

For startup failure, check the Linux engine, port 8790 conflicts and volume write permissions. Inspect DB authentication/network issues through Connections. Keep the same `-p researchops` project name: another project uses a different volume.

If a custom CA certificate is required, use a separate Compose override mounting only that certificate read-only at `/run/certs/database.pem`, then enter the container path in the app. Do not mount the whole private directory or Docker socket.

Run `pwsh ./scripts/check-docker.ps1` with PowerShell 7.2+ for development verification. It uses a unique isolated project/volume and synthetic inputs, cleaning only its own resources. It never accesses production Supabase or Gmail. Native checks use `scripts/dev.ps1`. The explicit `serve --container` option enables internal container listening; native defaults remain loopback-only.
