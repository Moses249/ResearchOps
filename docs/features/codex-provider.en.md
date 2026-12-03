> **phase:** implement · owner @Moses249 · release unassigned

# Codex account model connection

[한국어](codex-provider.md) · [Setup](../codex-connection.md) · [Project Design](../project/Design.md)

## Plan

Use host ChatGPT-authenticated Codex for research/verification without a separate model API key. Retain the API adapter and separate Brave search. Billing, credit purchases, email and production DB changes are excluded.

On 2026-12-03 the maintainer waived skill approval stages and requested immediate implementation. These criteria describe the simplified scope; separate Plan/Design waits are omitted. AGENTS.md independent QA remains.

| AC | Completion criteria |
| --- | --- |
| AC-1 | Bilingual API/Codex selection, unsaved/configured/tested states; selection/GET never infer. Preserve API compatibility/history. Saving replaces active model settings as before; previous-provider secrets are not automatically retained. |
| AC-2 | Official App Server checks ChatGPT auth, quota and models; official CLI passes real synthetic JSON tests for both roles. OAuth stays on the host. |
| AC-3 | Native Windows/Docker Desktop loopback bridge with local secret, Host/Origin/CSRF, 256KB request, one concurrent call, 27-second work and 1MB output bounds. Anonymous/foreign-Origin requests cannot consume quota. |
| AC-4 | Fail closed on unknown included permission or additional/unlimited credits. Stop at 95% observed base windows. No API fallback, purchases, top-ups or reset redemption; no unconditional zero-cost promise. |
| AC-5 | New ephemeral conversation per role, existing semantic validation/feedback/retry limits. Disable user config, project documents, shell, Code Mode, apps, browser and delegation tools; read-only sandbox. Reject tool events/unexpected errors/truncation/duplicate final messages. |
| AC-6 | Preserve encrypted settings, active-work guards, untested restore and checkpoint recovery. Account change requires reconnect. Never force-restart active bridge work. Model success cannot grant business COMPLETE. |
| AC-7 | Formatting/clippy/naming, existing tests, negatives, actual Native/Docker role tests and independent read-only QA; state unverified boundaries. |

## Design

`ConnectionConfig.provider` is `api`/`codex`, defaulting legacy settings to `api`. Codex URLs accept localhost or Docker Desktop `host.docker.internal:8791/v1` only; existing remote API HTTPS rules remain.

Rust `codex-bridge` binds only `127.0.0.1:8791`. A Windows helper creates a random connection secret in a user-only ACL directory and registers it. Existing encrypted model-settings policy may store this bridge secret; OAuth is never extracted/copied. All browser Origins are rejected.

Before each inference, official App Server stdio must report personal ChatGPT plan, `ordinaryUsageAllowed=true`, the `codex` base bucket, no additional credits and observed quota windows below 95%. Unknown/API-key/usage-based-workspace states fail closed. An in-memory account hash detects changes; public responses omit account IDs/email.

Inference uses official `codex exec --ignore-user-config --ignore-rules --ephemeral` in an empty directory. Remove API environment variables, force ChatGPT, disable tools and apply read-only/no-approval policy. Require one JSON final message, completed event and successful exit. Only the exact known Code Mode-disabled diagnostic is benign. Timeout/cancellation kills the owned subprocess.

Codex mutations and actual model-consuming entry points enforce CSRF. Model tests hold an activity lease. The helper reuses a running bridge by default; `-Restart` requires authenticated idle-only graceful shutdown. No common engine/evidence/DB schema change.

## Verification

Record final observed results after verification. Synthetic tests consume allowance. Production DB, reports and mail require separate adapter observation.

[Official App Server](https://learn.chatgpt.com/docs/app-server) · [Non-interactive execution](https://learn.chatgpt.com/docs/non-interactive-mode) · [Authentication](https://learn.chatgpt.com/docs/auth)
