> **phase:** planning · owner @Moses249 · release unassigned

# Research and verification through the Codex account

[한국어](codex-provider.md) · [Project Plan](../project/Plan.md) · [Project Design](../project/Design.md) · [Persistent settings](database-settings.en.md)

## Plan

### Purpose

Use the user's existing ChatGPT-authenticated Codex allowance for ResearchOps model work without requiring a separate model API key. Add an official Codex connection alongside the existing OpenAI-compatible Chat Completions adapter and retain evidence, verification, retry and recovery contracts.

Included usage is not an unlimited free API. Availability and allowance depend on account, plan and service policy. ResearchOps will not change billing, purchased-credit or automatic top-up settings.

### Scope

- Bilingual **Codex account / API key** selection, with no model API-key field required for Codex.
- Official Codex App Server managed ChatGPT authentication, working in Native Windows and the existing Docker runtime. Codex owns login/token refresh.
- Separate Researcher/Verifier conversations with existing structured-response validation and bounded retries. Separate conversations using one model do not guarantee independent judgment.
- Only models actually available to the account, preferring an eligible lower-cost model; no silent upgrade to an expensive model.
- Explicit stopping on limits/auth expiry/unavailable services, without paid API fallback, credit purchases or allowance circumvention.
- Preserve API settings, database selection, history and reports. Do not copy Codex authentication into Supabase, application volumes, images, logs or the browser.

Brave search stays separate. Replacing it with Codex web search, issuing API keys, payments, subscription changes, unlimited use, multi-user hosting, automatic email and production DB changes are excluded. The current Supabase connection failure remains a separate validation issue.

### User flow

Choose Codex → check installation, ChatGPT authentication and model access → user completes official sign-in if needed → test Researcher/Verifier with synthetic inputs → save selection → run/resume research. Limits or failures preserve the original progress and a concrete resume location.

### Acceptance criteria

| AC | Verifiable result |
| --- | --- |
| AC-1 | Bilingual selection and distinct missing-install/login-needed/connected/tested/limit-blocked states; preserve API configuration/history. Startup/selection/GET do not perform model work. |
| AC-2 | Observe ChatGPT authentication through official Codex interfaces and perform real synthetic JSON calls on an eligible model. API-key authentication cannot masquerade as included usage; no direct auth extraction/copying. |
| AC-3 | Real Native Windows and Docker integration with authenticated boundaries and bounded size/concurrency/time. Anonymous/external/invalid-Origin requests cannot consume Codex usage; no blanket weakening of network protections. |
| AC-4 | Distinguish observed allowance exhaustion, rate limits, logout, unavailable model, disconnect and timeout; stop finitely without automatic API fallback/payment/top-up. Fail closed when included-only usage cannot be established; do not claim exact per-request consumption prediction. |
| AC-5 | Isolate role conversations and preserve JSON validation, feedback and retry caps. Reject corrupt/truncated/duplicate output and unexpected tool execution. Source/model text cannot directly execute arbitrary shell/DB/mail work; refuse environments where required permissions cannot be restricted. |
| AC-6 | Restore selection/non-secret model preferences under existing settings policy without copying Codex OAuth credentials. Restoration is not fresh verification. Preserve active-work guards and reject stale account/test identity. |
| AC-7 | Cancellation/limits/failure preserve run/evidence/report/receipt and unfinished position. Model success alone never grants business COMPLETE. Regress API mode and workspace fencing. |
| AC-8 | Protocol/auth/limit/error negatives, real Codex synthetic calls, Native/Docker and API regression; formatting/clippy/naming/appropriate tests/CI and fresh independent read-only QA. Production reports/email remain unverified until observed through real adapters. |
| AC-9 | Bilingual guidance explains included usage, pre-existing account billing/credits, stopping, login/resume and separate Brave connection. Do not change account billing or promise unconditional zero extra cost. |

### Dependencies and design inputs

Preserve unmerged Docker PR #11 and settings PR #12 ancestry; target `dev` without assuming merge authorization. CLI installation and ChatGPT login are observed, but model access, remaining allowance, actual calls and Docker connection are not yet verified. Design will specify host/container transport, permission isolation, supported protocol version, exact resource bounds and stop/readback semantics, with shared auth boundaries recorded in Project Design/ADR. Supabase connectivity/persistence and Brave credentials remain explicit environmental prerequisites. No milestone is selected; throughput SLA is excluded, bounded execution/error handling included.

### Primary references

[Codex App Server](https://learn.chatgpt.com/docs/app-server), [Authentication](https://learn.chatgpt.com/docs/auth), [Pricing](https://learn.chatgpt.com/docs/pricing).

## Design

To be written after Plan confirmation; implementation decisions and detailed tasks are not approved yet.

## Verification

Planning only. The Codex model connection has not been implemented or verified.

## Checkpoint record

2026-12-03: maintainer requested the official Codex connection using included allowance ("응 그거 해줘"). Confirmation of this concrete Plan/AC artifact is recorded separately.
