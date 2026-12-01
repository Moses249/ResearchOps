# Isolated TLS fixture

`server.key` is a deliberately public test key for the fake hostname
`db.xxxxxxxxxxxxxxxxxxxx.supabase.co`. It must never be trusted or used outside the
UUID-isolated Docker verification network. The test certificate is not a provider
credential and is excluded from application images by the build-context allowlist.

The Docker check maps this fake hostname only to its own PostgreSQL container and
exercises the regular Supabase adapter with VerifyFull, owner checks and pinned
contract/template readback. This proves adapter behavior, not production access.
