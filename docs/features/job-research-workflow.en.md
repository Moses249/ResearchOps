> **phase:** release · owner @Moses249 · release unassigned

# Job research workflow

[한국어](job-research-workflow.md) · [Project Plan](../project/Plan.en.md) · [Project Design](../project/Design.en.md)

## Plan

### Outcome and completion

Connect the supplied job research contracts to a resumable Rust workflow. Prioritize this use case over general UX redesign. Produce a fixed-format report from current, assessed job evidence and market sources, and let the user address missing evidence from that report.

Implementation is separate from operation. This plan covers adapters, policies, screens, and verification. It does not authorize production database changes, queue claims, email sending, or scheduling changes. On 2026-11-29 the maintainer authorized read-only inspection of existing contracts, templates, structures, and functions.

### Source interpretation and observed baseline

- Private execution, integrated Korean daily, and weekly Ranking & Report contracts are the requirements source. Never publish raw attachments, personal profiles, project identifiers, pinned digests, or recipient addresses.
- The final integrated daily-role override takes precedence. Korean Discovery, Audit, Verification, and ranking preparation interleave eligible work; global completion of one stage is not a prerequisite for another. Daily workers cannot finalize weekly rankings or send reports.
- Korean remote work is an independent search scope. Officially confirmed eligibility to work while residing in Korea is distinct from unknown eligibility.
- Weekly reporting covers Korea and Canada. A complete Canadian daily-role specification was not supplied, so do not invent that role. Consume existing Canadian evidence and perform supplementary search/priority verification allowed by the weekly contract; missing coverage remains incomplete.
- Read-only inspection confirmed pinned execution/template bodies, queue/archive/assessment/ranking/receipt structures, and 17 function definitions/signatures. Existing atomic page commit, leased verification completion, and assessment/freshness/priority gates are reusable. This is not evidence of operational search, ranking, or delivery success.
- Existing generic execution deliberately blocks weekly completion without adapters. Add actual adapters and proofs instead of deleting these gates. Depend on execution-contract PR #3 without assuming it is merged.

### User journey

1. **Connect:** settings explain database, search/source, model, and email connectivity and permissions. Handle secrets on the server. Research/report preparation can proceed without email connectivity.
2. **Start/resume:** choose job research and start. A profile supplies scope, criteria, and template; advanced choices stay collapsed. Offer unfinished work first.
3. **Run:** interleave discovery, independent audit, verification, and preparation. Show observed progress, blockers, and next eligible time.
4. **Read:** offer 'Open report' only for an actual generated artifact. Show onboarding before the first run, progress during execution, and timestamps/missing evidence for partial artifacts.
5. **Improve:** link evidence, qualification, and remote-location gaps to relevant verification work. Append new observations and invalidate/rebuild affected assessments and reports.
6. **Deliver:** use a separately authorized account/recipient scope. Distinguish prepared, send outcome unknown, and verified in Sent.

### Workflow and report scope

| Work | Included behavior | Completion evidence |
| --- | --- | --- |
| Korean daily discovery | Source weekday rotation, default 60% new/40% unfinished, independent remote search, classification of every returned item | Observed manifests, actual cursor/end proof, atomic commit and readback |
| Omission audit | Independent search paths respecting contract time/lease conditions, including eligible prior runs | Historical-evidence-based omission categories; no invented market-wide omission rate |
| Verification/preparation | Same-posting body/status/requirements/location/deadline checks; invalidate changed assessments/priority evidence | Source-batch-linked verification/assessment and explicit failures/unknowns |
| Weekly ranking | Korean local/remote and Canadian Best Fit/Entry, complete assessment and priority verification | Full assessment, latest-batch agreement, actual ranking readback |
| Report | Real market statistics, official outlook/news, postings, pinned HTML/plain text | Manifest parsed from actual bodies, database validation, size/render checks |
| Delivery | Duplicate checks, saved intent, authorized send, lost-response recovery | Sent message ID, subject, recipients/content match, persisted receipt readback |

The fixed section order is **1 → 2 → 6 → 6-A → 7 → 3 → 3-A → 3-B → 4 → 5 → 5-A → 8**. Korean local/remote lists each contain at most 10; Canadian Best Fit/Entry each at most 3 with no overlap. Never fabricate entries to fill quotas. Additional and unconfirmed-remote lists retain their contracted placement and eligibility rules.

### Acceptance criteria

| ID | Verifiable requirement |
| --- | --- |
| AC-1 | Fetch and validate actual contract/template bodies, versions, and pins. Mismatch, lookup failure, or missing connectivity blocks the affected work/report/delivery gate. Fixtures never count as production evidence. |
| AC-2 | Enforce role, country, allowed operations, and KST dates on the server. Korean daily workers cannot claim Canadian daily queues, finalize weekly rankings, or send mail. Manual/resume paths share policy. |
| AC-3 | Recover unfinished work, expired leases, and missing readbacks first; interleave eligible discovery/audit/verification/preparation. Respect the six-hour audit and active-lease conditions. Zero claims never imply completion. |
| AC-4 | Profile the specified weekday sources and separate Korean remote search. Classify every actually returned page item as candidate/excluded with reasons; retain actual cursor/end evidence. A completed response does not prove entire-market coverage. |
| AC-5 | Use existing atomic functions for archive/manifest/queue page commits. Distinguish partial observations from no-observation failure; reject stale tokens, expired leases, and mismatched replay. Recover lost commit responses through readback. |
| AC-6 | Link verification to actual same-posting body/application evidence and observation times. Access failure does not imply closure. Append and verification completion share a transaction; false completion rolls it back. Independent audits classify omissions using historical discovery/verification evidence. |
| AC-7 | Distinguish V1–V5 evidence grades from S–D fit grades. Check V2/V3 corroboration within 14 days, application status, mandatory qualifications, and Korean-resident remote eligibility. Confirmed recommendations require V1 plus qualifications met; unknown remote eligibility belongs in the waiting list. |
| AC-8 | Load job/personal conditions from a private profile. Do not prefilter discovery by degree/title/experience; assess actual requirements. Verify Korean weights 35/25/20/10/10, Canadian weights 35/30/15/5/15, technical minimum 20, fit minimum 60, and contracted exclusions. Scores are not hiring probabilities. |
| AC-9 | Assess every seeded candidate or record explicit exclusion/unknown reasons. A newer source batch resets affected assessment and priority checks. Verify top 30 Korean local/remote and top 12 per Canadian track; record same-posting LinkedIn display/private/unavailable state and check time. |
| AC-10 | Require complete assessment, freshness, priority/LinkedIn attempts, and actual finalized-ranking readback before final report readiness. Verify deduplication, maximum list sizes, and supplementary search/limitations for short lists. |
| AC-11 | Preserve the latest valid unfinished preparation run ID and seed date. A preparation/report date conflict returns an explicit compatibility blocker. Never overwrite dates or substitute a new run to bypass validation without an approved resolution. |
| AC-12 | Produce all 12 sections in fixed order. Check four market-direction rows, recent 3–5-month official statistics (Korean new job openings/Canadian seasonally adjusted unemployment), inline zero-axis bars with units/maxima, 3–5 official news items, at least three specified NOC rows per city plus two additional region/occupation rows, available real seven-day events, job lists, and exactly three actions. Never fabricate missing statistics or infer hiring probabilities from macro data. |
| AC-13 | Use actual pinned HTML fragments verbatim, changing only permitted escaped slots, row counts, and bar widths. Parse actual HTML/plain text to extract section/direction/top-job manifests and compare with database rankings. Check the 90KB UTF-8 HTML limit and desktop/mobile rendering; distinguish structural-only checks. |
| AC-14 | Separate report preparation from delivery completion. Before sending, verify authorized account/recipients, duplicate status, artifact, and readback. Query Sent before retrying a lost response. No delivery/business COMPLETE without actual message ID, subject, recipients/content match, and receipt readback. |
| AC-15 | Provide equivalent Korean/English screens, settings, errors, and recovery information. Support keyboard use, labels, focus, and status announcements throughout start→progress→actual report→evidence improvement. Preserve the logo and 'Follow the evidence.' atmosphere. Do not translate the pinned Korean report implicitly. |
| AC-16 | Declare finite timeouts, request/body limits, at most two SQL retries, and execution budgets. On limits/errors/missing credentials preserve actual before/after counts, error, persistence outcome, last success, and next cursor/eligible time. Keep secrets/personal information out of logs, browser responses, and public Git. |
| AC-17 | Isolated fixture/adapter tests cover restart, expired leases, duplicate/lost responses, stale assessment, unknown remote eligibility, missing statistics, template tampering, manifest mismatch, and unconfirmed delivery. Pass regression checks and fresh read-only QA. Record operational verification separately from test success. |

### Implementation roadmap and verification boundaries

Ordering expresses dependencies, not delivery-time promises. Populate AC-tagged issue tasks after Design approval.

| Stage | Reviewable outcome | Main ACs |
| --- | --- | --- |
| 1. Execution integration | Private connection profile, contract preflight, role policy, recovery/transaction adapters | 1–6, 11, 16 |
| 2. Job assessment | Evidence grade, eligibility, remote rules, scoring, invalidation, priority checks/ranking | 7–10 |
| 3. Report | Official market sources, pinned HTML/plain text, body manifests, incomplete gates | 12–13 |
| 4. User journey | Connection guidance, one start/resume action, progress, actual report, evidence improvement, Korean/English | 15 |
| 5. Delivery/recovery verification | Deduplication, Sent readback, receipts, fault scenarios, independent QA | 14, 16–17 |

### Dependencies, assumptions, and design decisions

- Depend on common execution PR #3 and preservation of existing data. Adopt only needed parts of the separate UX prototype/plan in the subsequent approved design.
- The Rust runtime needs database connectivity, actual search/official-source access, a model, and Gmail OAuth. This chat's tool connections are not transferable application credentials. Missing connections remain explicit blockers.
- **Observed date conflict:** seed rejects changing a run date, while manifest validation requires today's date. Compare a versioned interface separating preparation/report dates and other solutions in Design. Production changes need separate review/authorization. A compatibility blocker does not count as a completed report.
- Design must specify SQL score/grade semantics, contract compatibility, role privileges, transactional connection mechanics, and actual search coverage boundaries.
- Keep app/settings/docs bilingual. An English fixed report needs a separately approved template and is outside automatic generation in this feature.
- Exclude a new Canadian daily role, scheduling installation/changes, production schema migrations, public hosting, rebranding, and a wholesale generic UX rewrite. Weekly completion may be blocked if Canadian evidence is unavailable.
- Release/milestone remains unassigned. Verify personal local operation within finite budgets; do not promise entire-internet coverage or a fixed completion time.

## Design

### Decisions

Follow the adapter, SQL authority, readback, and completion boundaries in [Project Design](../project/Design.en.md). Preserve document-research APIs and their SQLite queue. Implement job research as a typed domain with an external PostgreSQL adapter. Do not parse private operational prose as the existing JSON `Policy`: map pinned external contract versions to reviewed typed policies, never arbitrary SQL or executable instructions.

| Area | Choice and rationale | Rejected alternative |
| --- | --- | --- |
| Database | `sqlx` PostgreSQL with Tokio/rustls, prepared queries, explicit transactions; lock a supported stable version/TLS feature during implementation. Pool maximum 4, connection/statement timeouts | Separate REST calls cannot guarantee atomic append plus verification finish |
| Search | `reqwest` Brave Web Search plus official ATS/API/HTML adapters. Search discovers postings and every returned result enters a manifest | Snippets do not prove posting body, application availability, or residence eligibility |
| Extraction/review | Existing OpenAI-compatible Provider with independent researcher/verifier inputs, responses, and citations; Rust checks structure, source spans, policy, and scores | Model-generated SQL/completion statements/hiring probabilities are not evidence |
| HTML | `scraper` for source/report DOM parsing. Assemble literal pinned fragments without DOM reserialization | Newly recreated styling or regex-only manifest checks |
| Gmail | Installed-app OAuth PKCE/state/loopback callback; `reqwest` Gmail API; `base64`/`mailparse` for multipart MIME composition/readback | SMTP acknowledgement cannot replace Sent verification |
| Secrets | Server-session memory, optional environment injection; reconnect after restart. Return only configured/tested/capability information | No secrets in localStorage, SQLite, Git, or recovery diagnostics |

References: [SQLx](https://docs.rs/sqlx/latest/sqlx/), [Brave Web Search](https://api-dashboard.search.brave.com/app/documentation/web-search/get-started), [scraper](https://docs.rs/scraper/latest/scraper/), [Google installed-app OAuth](https://developers.google.com/identity/protocols/oauth2/native-app), [Gmail sending](https://developers.google.com/workspace/gmail/api/guides/sending), [Gmail raw format](https://developers.google.com/workspace/gmail/api/reference/rest/v1/Format). Search pagination does not establish coverage beyond returned pages. For JavaScript-only/login-blocked pages, try official APIs/alternative official routes and record access limitations. General browser automation is outside this feature.

### Impact: implementation entry file set

New modules are proposed paths. Split files within these boundaries as needed; update this table before expanding beyond them.

| Files | Responsibility |
| --- | --- |
| `src/job_research/{mod,types,profile,policy}.rs` | Domain types, private profiles, versioned contract mapping, role capabilities |
| `src/job_research/{postgres,coordinator,journal}.rs` | Bound SQL/existing functions, interleaving, status snapshots, supplemental SQLite journal |
| `src/job_research/{sources,assessment,ranking,market}.rs` | Search/source adapters, independent audit, grades/scores, priority verification, official market data |
| `src/job_research/{report,delivery,api}.rs` | Pinned rendering, body manifest, Gmail/outbox, job handlers |
| `src/{lib,web,execution,provider,main}.rs` | Registration, router/state, shared diagnostic/budget utilities, model inputs, CLI |
| `src/{engine,contracts,checkpoints}.rs` | Read existing schema/policy/preservation boundaries; only additive local migration changes as needed |
| `web/{index.html,app.js,job-research.html,job-research.js,i18n.js}` | Preserve branding; dedicated job entry, connections, actual report, shared translation keys; register HTML/JS routes |
| `tests/{job_policy,job_workflow,job_report,job_delivery,job_postgres,job_http}.rs`, `tests/fixtures/job_research/` | AC/fault tests with synthetic personal data/templates |
| `tests/{execution_contract,http,migration}.rs` | Existing execution/API/additive-migration regression checks |
| `Cargo.toml`, `Cargo.lock`, `.gitignore` | Database/HTML/OAuth/MIME dependencies and private-file exclusions |
| `.github/workflows/job-research.yml` | Integration CI with isolated PostgreSQL service |
| `README.md`, `docs/{README,architecture}.md`, `docs/integrations/job-research{,.en}.md`, `docs/features/job-research-workflow{,.en}.md`, `docs/project/Glossary{,.en}.md` | Connection/permission/recovery guidance, bilingual specification and verification |

### State, data, and authority

- `JobProfile`: ID/version, KR-daily/weekly role, permitted sources/weekdays/lanes, private personal criteria, database reference/allowed schema, contract/template pins, recipient allowlist, budgets. Publish only secret-free shape examples. Read private profile server-side; do not return its body to the browser.
- `JobRunRef`: application run ID, remote search/preparation ID, `seed_as_of`, `report_as_of`, role, contract/template SHA-256 snapshots. Convert UTC observations explicitly to KST. Never replace the seed date with the reporting date.
- `Observation`: source/country/Req identity/direct URL/fetched time/raw hash/source spans/access outcome/page cursor. Remote archive owns history; temporary bounded downloads remain in memory and outside public Git.
- `Assessment`: source-batch-linked `evidence_grade=V1..V5`, separate `fit_band=S..D`, component scores/reasons, eligibility/work track/Korean-residence evidence/deadline. Explicitly map database `grade` to evidence grade. Inspect generated `fit_score` metadata/formula during preflight; block persistence/finalization if it disagrees with Rust calculation.
- Remote SQL owns queues, leases, archive, current assessments, priority evidence, and finalized rankings. Add local `job_runs`, `job_sessions`, `job_events`, `job_artifacts`, `job_delivery_intents`, and `job_delivery_events` for UI correlation, diagnostics, artifacts, and delivery intent. Do not mirror the remote task queue. Preserve existing research tables and published migrations.
- `ReportArtifact`: run/dates, hashes of ordered batch/assessment/ranking inputs and market snapshots, template hash, HTML/plain bytes, extracted manifests, gate outcomes, generation time. Preserve old artifacts and mark them stale when inputs change.
- Business states: `IN_PROGRESS/PARTIAL/COMPLETE`; report: `draft/blocked/ready/stale`; delivery: `prepared/sending/sent_unconfirmed/verified/failed`. Preview/model approval/202/send API success does not establish COMPLETE. Daily completion concerns its contracted scope, never the entire web. Weekly COMPLETE also requires contracted delivery evidence.
- No distributed transaction between local/remote databases. Recover a remote commit followed by local failure through task/batch readback. Before sending, require both local intent and remote REPORT preparation records and their readbacks; either failure blocks send.

### Coordination, independent review, and retries

1. **Preflight:** validate connection generation/profile/pins; inspect contracts/templates/function/column capabilities read-only; check role permissions; inspect unfinished work, leases, and missing readbacks. Connection tests use SELECT/HTTP reads/OAuth account checks, never claim/send. Operational capability requires separate explicit activation.
2. **Scheduling:** implement the default 60% today/40% unfinished as three/two selections per five, falling back when one category has no eligible work. Prefer older unfinished work within lanes; round-robin eligible lanes to avoid starvation. Register sources/recover only within role scope. Existing SQL decides audit eligibility; expose the remaining wait.
3. **Discovery/audit:** freeze actual returned pages before classification. Match manifest candidate/exclusion counts to observed items. Use atomic page functions, partial-observation functions, or no-observation failure functions accordingly. Map the original seven-day rotation and separate remote paths in the private registry. Give audit distinct search paths and use historical timelines for omission categories.
4. **Verification:** valid lease → official same-Req body/application evidence → structured researcher proposal → independent verifier review of source spans/missing conditions → Rust policy checks. Rejection returns reasons and cited fields to the same task. Allow at most two model revisions, then persist unknown/blocked. Append and finish share a transaction; false finish rolls back. Do not hold write transactions across network requests.
5. **Assessment/weekly:** new batches invoke existing seed with the original identity/date to reset stale assessments/priority checks. Component maxima are KR 35/25/20/10/10 and CA 35/30/15/5/15 with cited reasons. Fit bands: S≥90/A≥80/B≥70/C≥60/D<60. Classify ineligible/excluded/remote-unknown candidates explicitly; complete assessment before priority and actual LinkedIn attempts. Preserve display/private/unavailable outcomes without equating displays to completed applications. SELECT finalized results independently.
6. **Limits/stops:** request timeout 30s, connect 10s; source/search responses at most 2MB each, model 1MB; session default 900s/maximum 3600s; batch default 20/maximum 100; total network requests 200/session; two model revisions. Bound requests by remaining budget/lease with a 5s persistence reserve; do not invent lease extensions. Retry 429/transient HTTP at most twice with backoff/Retry-After. Retry transient SQL at most twice only after confirmed rollback. Never blindly replay uncertain commits/sends. Work other eligible tasks during waits; otherwise preserve PARTIAL with exact next eligibility.

### Reports and date compatibility

The market registry specifies official URL/API, series ID, units, seasonal adjustment, publication/reference periods, and fetched time per section. Do not substitute unrelated metrics for Korean new job openings or Canadian seasonally adjusted unemployment. NOC 21231/21222/21211 require three rows per Calgary/Vancouver/Toronto plus two other region/occupation rows, preserving outlook periods. Official-source failure leaves visible missing data in a draft and blocks readiness. Include only observed news/future events and record insufficient coverage.

Render typed data into the fixed 12 sections. Validate actual private fragment keys/allowed placeholders and reject unknown slots. Escape inserted content and permit HTTPS links only; preserve fragment bytes. Parse generated HTML DOM and generated plain text independently for section order, four direction rows, and top identity/rank/recommendation. Never copy expected database values into the observed manifest or add unapproved hidden markers. Check contracted styles/widths/fonts and 90KB UTF-8. Perform actual 1280px desktop/390px mobile rendering during QA; distinguish real pinned-template checks from synthetic fixture checks.

**Date choice:** never recreate/rename preparation or UPDATE `ranking_runs.as_of`. Same-day preparation uses the existing validator. Older preparation resumes/assesses using its original ID/date and permits draft reading, but blocks readiness/send with `report_date_interface_unavailable`. An application-only `report_as_of` cannot establish database validation.

**Separate operational proposal:** introduce a versioned validation interface accepting an explicit reporting date and immutable preparation identity, preserving contract/template versions, latest assessment, actual manifests, duplicate keys, and existing gates. This feature implements capability detection/blocking; it does not install that interface in production. Cross-date end-to-end delivery remains incomplete until this dependency is resolved; a blocker never counts as a completed report.

### Delivery contract

Start Google OAuth only from the user's connection action. Keep PKCE verifier/state in server memory with short TTL, single use, and validated loopback callback. Separate read/send capability, requesting `gmail.readonly` and `gmail.send`; keep refresh/access tokens in session memory. Verify the account against the private allowlist using profile lookup. Reject cross-origin setting/execution POSTs with Host/origin checks and server-issued CSRF tokens; isolate the OAuth callback under state validation.

Use artifact hash+report date+allowed recipient scope as a duplicate key; enforce unique local intent and compare-and-set transitions. Search Sent by subject/date, then compare actual content. Require local intent plus remote REPORT preparation/readback before send. Recheck freshness, permissions, dates, and manifest immediately before sending. Compose multipart/alternative HTML/plain text and reject unauthorized To/Cc/Bcc.

After sending, fetch actual message ID and verify Sent label, From/To/Cc/Bcc, subject, decoded HTML/plain text, F1, and top postings. Missing required fields, including unverifiable Bcc, leave delivery unverified. Compare decoded content hashes and extracted manifests after MIME transport decoding. Lost response/crash becomes `sent_unconfirmed`; query Sent first. A negative search alone never permits immediate resend; wait through propagation/read failures and require operator judgment plus duplicate checks for explicit retry. Append verified receipts to remote REPORT and local delivery events and read back both before verified status.

### API and screens

Preserve existing endpoints; add `/api/job-research`. Deny unknown input fields; errors use code/message/retryable/stage. Return sanitized capabilities/status only. Execution returns 202+session ID and uses GET polling. Duplicate start on the same run returns 409. After restart reconcile remote leases and local active sessions.

| API | Purpose |
| --- | --- |
| `GET/PUT /connections/{kind}`, `POST /connections/{kind}/test` | DB/search/model/mail configuration/status/read-only test; DELETE disconnects |
| `POST /oauth/google/start`, `GET /oauth/google/callback` | User-started OAuth and state-validated callback |
| `GET /profiles`, `GET/POST /runs` | Sanitized presets/history and creation by preset ID |
| `GET /runs/{id}`, `POST /runs/{id}/execute` | Stage/counts/gates/recovery and manual/resume execution |
| `GET /runs/{id}/reports`, `GET /reports/{artifact}` | Preserved artifacts and actual HTML/plain download |
| `POST /runs/{id}/improvements` | Typed verification requests from report gaps; no arbitrary SQL/URL execution |
| `POST /reports/{artifact}/deliver`, `GET /reports/{artifact}/delivery` | Separately authorized delivery and observed receipt state |

Serve report HTML separately with restrictive CSP and a sandbox iframe blocking scripts/forms/navigation. Use textContent for ordinary UI/external data. Initially show purpose and one 'Start research' action; switch to 'View progress' while running and 'Open report' when an actual artifact exists. Prioritize summary/postings/sources/evidence gaps; collapse SQL/agent logs. Use DB/search/model/mail connection cards and guide only currently needed connections. Share KO/EN dictionary keys with missing-translation checks and label/focus/aria-live/390px accessibility review. Do not translate the pinned report through UI dictionaries.

### AC mapping and test strategy

| AC | Design owner | Verification evidence |
| --- | --- | --- |
| 1 | Profile/Postgres preflight and report pins | Tampered/missing/unsupported-adapter fixtures; operational reads recorded separately |
| 2 | Typed role/capability/API | Deny KR→CA, weekly finalize/send; KST boundaries |
| 3 | Recovery/round robin | Fake clock, six-hour/active-lease/zero-claim/restart cases |
| 4 | Source registry/page manifests | Seven-day rotation, remote query, counts/cursors/partial pages |
| 5 | Atomic functions/journal | Isolated transaction rollback, stale lease, duplicate/lost responses |
| 6 | Verification/audit/cited review | Same Req, rejected citations, false-finish rollback, historical omission categories |
| 7 | Evidence/eligibility policy | V1–V5, 14-day boundary, access failure, unknown remote eligibility, confirmed rules |
| 8 | Deterministic scoring/private profile | Weights/maxima/thresholds/ineligibility; no premature discovery filtering |
| 9 | Seed/priority adapters | Batch invalidation, full assessment, priority sizes, LinkedIn states |
| 10 | Ranking readback gates | Freshness, deduplication, short quotas, incomplete priority rejection |
| 11 | Separate dates/capabilities | Immutable prior identity/date, same-day success, compatibility blocker |
| 12 | Typed market data/section builder | Units/periods/official sources, missing data, NOC counts, actual events, three actions |
| 13 | Literal renderer/DOM+text parser | Slots/tampering/mismatches/90KB/desktop-mobile rendering |
| 14 | Gmail/outbox/REPORT receipts | Lost send response, duplicates, content/recipient mismatch, failed receipt readback |
| 15 | Job UI/i18n | KO/EN state parity, actual artifact links, keyboard/mobile |
| 16 | Budgets/secure client/diagnostics | Timeout/body limits/retry count, redaction, origin/CSRF/network boundary |
| 17 | Tests and independent QA | AC evidence, fmt/clippy/test/conventions, operational limitations |

Use synthetic source/template/Gmail services and isolated PostgreSQL, never production fixtures. Ordinary CI needs no external credentials; add an integration job with an ephemeral PostgreSQL service. Fresh independent read-only QA verifies every AC. Actual operational reads/writes/sends are tested only within their respective permissions and otherwise explicitly marked unperformed.

### Operational risks

Validate database TLS certificates and allowed schema identifiers. Schema names cannot be value-bound: validate then quote identifiers and bind all values. Never give source/model text SQL authority. Inspect existing role privileges without modifying RLS/grants. Source URLs require HTTPS, allowed hosts, public IPs, validated redirect hops, and actual connection-IP checks against private/loopback/DNS rebinding. Domain changes require private registry updates. Do not bypass login/access blocks.

Diagnostics record task/batch/session IDs, actual counts, stages/gates, retries, delays, and cursors while redacting secrets from SQL parameters. Preserve ignored local recovery files on database failure. Rollback stops new work/delivery and returns to the previous binary without deleting remote history. Back up/reopen-check additive local migrations. Track PR #3 dependency, missing runtime credentials, cross-date validator conflict, and official-source access limitations separately.

### Proposed tasks

After Design approval, transfer these to the issue's live checkboxes in this implementation order.

| Task | Reviewable output | ACs |
| --- | --- | --- |
| T1 | Typed domain/private profile, role/pin/capability preflight, sanitized connection status | 1, 2, 16 |
| T2 | Postgres functions/transactions/readback, supplemental local journal, date compatibility | 3, 5, 6, 11, 16 |
| T3 | Brave/official sources, weekday registry, manifests, independent audit, interleaving | 3, 4, 6 |
| T4 | Source-based researcher/verifier, bounded revisions, eligibility/remote/scoring | 6, 7, 8 |
| T5 | Stale seed/priority/LinkedIn, full assessment, finalized-ranking readback | 9, 10, 11 |
| T6 | Official market snapshots, 12-section contract, missing-data gates | 12 |
| T7 | Pinned-fragment renderer, HTML/plain parsing, manifest/size/freshness gates | 1, 10, 12, 13 |
| T8 | OAuth/Gmail/outbox, deduplication, uncertain-response recovery, REPORT receipt | 14, 16 |
| T9 | Async API/CLI, branded KO/EN screens, actual report, evidence improvement | 2, 15, 16 |
| T10 | Isolated DB/HTTP/Gmail fault tests, regression/CI, rendering, independent QA, bilingual operating guide | 1–17 |

## Verification

Development verification, 2026-11-30: implemented typed profile/contract preflight, PostgreSQL transactions/readback, interleaved execution, source assessment and priority checks, report rendering, Gmail outbox, bilingual runtime screens and connection guides. Local fmt/clippy and regression tests including the existing functionality were run. No local PostgreSQL environment is available; the transaction fixture's execution evidence comes from separate CI. Desktop 1280px and mobile 390px checks covered the actual home screen, connection dialog and language switch; no mobile horizontal overflow was observed. The separate full pinned-report layout result is recorded below.

Subsequent hardening connects V2 to an observed same-URL official list and V3 to an archived official body plus fresh confirmation. Configured Korean local/remote and Canadian track searches persist pages and resume. An archive-lock fence recovers pre-write interruptions; changed private criteria invalidate assessment/priority state under the same preparation ID. Model authentication and DB failures preserve pending assessments instead of excluding jobs. Explicit improvement requests can reset V4 assessments once. Delivery deduplication scopes sender, recipients, date, HTML and plain hashes, with next-day Sent reconciliation. Report/proof ledgers are append-only and body hashes are verified.

A separate explicit layout test rendered the actual private pinned template with 26 synthetic cards, market/outlook data and additional listings. The artifact was approximately 37KB, below 90KB, and observed at desktop and 390px mobile widths. Replacing long outlook URLs with short source links removed mobile overflow: iframe clientWidth/scrollWidth were 274/274. This validates layout, not synthetic facts as operational evidence.

Official market bodies, observed fetch times and reviewed data are archived in REPORT batches with payload readback and preserved in an append-only local event. Reports reference the batch/event/hash proof, which is checked against the original run before a new send. Fixtures cover missing proofs, cross-run references and incorrect hashes. Plain reports retain source URLs too.

Independent reviewers `/root/job_workflow_qa` and fresh `/root/job_workflow_final_audit` inspected code, callers and negative cases. The fresh audit ended at a usage limit before its final verdict. Reported defects received fixes/regressions, but final independent PASS remains unconfirmed. Native claim/commit six-hour/lease gates and the full ranking finalizer were metadata/code-reviewed, not executed as original functions in an isolated database. PostgreSQL CI actually ran client append/finish rollback, failure observations, two transient retries, assessment source-batch/CAS, policy invalidation and attempt fencing. Official numeric/date citations currently require literal ISO source labels. The phase stays implement pending final QA. No production writes, queue claims, email sends or schedule changes were performed.

Subsequent fresh read-only reviewer `/root/job_release_readonly_check` found no new P1 defects in the current code. Review covered role/contracts, assessment/CAS/fencing, private criteria, priority checks, market snapshot proof, body hashes, Gmail/API/UI, with regression applied through `provider/main/web/i18n`. The reviewer independently reproduced a report-switch P2 race using the actual function in a Node VM and verified that the fix ignores late responses for another report. Delivery-status preservation and same-artifact send-response handling were checked too. Release PASS remains withheld pending native queue/ranking integration, real-data reports and full accessibility verification. Weekly diagnostic counts now derive from actual stored assessment/priority events.

### 2026-11-30 native integration follow-up

This record supersedes the earlier lack of local PostgreSQL/native-function execution evidence. Schema-normalized metadata fixtures ran on isolated PostgreSQL 17.12. They contain no production rows, contract bodies or pins; the employer-exclusion name is synthetic. No production writes occurred.

- Native claim/commit: six-hour audit delay, active/expired leases, concurrent claims, stale tokens, atomic rejection, identical replay/readback, pagination and partial-observation preservation passed.
- Native finish exposed a payload mismatch: verification now uses `verification_status=verified` separately from `application_status=active/closed`, preserving actual application observation time and body hash.
- Native seed/finalize/manifest: all 30 synthetic candidates assessed, missing remote/priority checks blocked, four lists capped at 10/10/3/3, Canadian lists disjoint, tracking aliases deduplicated, changed card/order rejected, fresh source invalidation and preparation-date conflict checked.
- Official job evidence uses the intersection of `official_job_hosts` and discovery permissions, including redirects. LinkedIn retains its separate lookup path. Canonical identity strips known attribution parameters while preserving requisition query identifiers.
- Full regression: 79 passed, zero failed, one ignored; fmt and strict clippy passed. The ignored private pinned-template layout test was executed separately. All four PostgreSQL tests actually ran.
- Local bilingual keyboard checks covered connection-dialog Enter/Tab/Escape and focus return, opening a stored synthetic report, and improvement requests leading to missing-connection guidance. Synthetic reports remain incomplete and are not operational evidence.

Fresh independent QA and follow-up PR CI verdicts are recorded separately. External account setup, operational report generation and real email delivery remain unexecuted.

### Independent final verification — 2026-11-30

- **Tester:** `/root/job_native_final_qa` (fresh read-only).
- **verdict:** PASS — software fixture scope at `6f3a1e5`; PR #6 head `4d492d6` passed Linux/Windows regressions, native PostgreSQL and naming CI. Advanced to release; merging and operational execution remain separate.
- The ATS-alias P2 was fixed; the reviewer independently reran policy boundaries and native weekly ranking. No remaining P1/P2 findings.

| AC | Result and boundary/negative evidence |
| --- | --- |
| 1–2 | PASS: pin/role negatives retained; safe profile defaults and fingerprint invalidation |
| 3–5 | PASS: native six-hour/lease/concurrency/stale-token/atomic rollback/replay/partial-page execution |
| 6 | PASS: native separate verified/application payload, observation time/hash, retained failure rollback |
| 7–8 | PASS: evidence/eligibility/score boundaries retained; official-host call paths inspected |
| 9 | PASS: full assessment/priority prerequisites; retained stale/CAS/fence regressions |
| 10 | PASS: native 10/10/3/3, CA disjointness, ATS dedup, manifest tampering and new-source invalidation |
| 11 | PASS: preparation-date conflict; independently rejected prior-day finalized report |
| 12–14 | PASS (fixtures): market/render/MIME/outbox evidence retained; operational generation/delivery unexecuted |
| 15 | PASS (exercised fixture/disconnected UI): bilingual keyboard/focus return/stored report/improvement dialog |
| 16 | PASS: timeout/budget/redaction/SSRF coverage; restricted official redirects |
| 17 | PASS (fixtures): 79 passed/zero failed/one explicit ignored, all four native PG tests executed; independent negatives added |

Independent SQL additionally rejected short TOP without limitations, verified failed finalization left zero rows, accepted shortage with search evidence/reason, and rejected a prior-day report. The disposable QA schema was removed and its absence verified.

#### Dimensions exercised

| Dimension | Application / evidence |
| --- | --- |
| Functional, boundary, negative | Applied: AC table and retained gate regressions |
| Concurrency and data integrity | Applied: claims/leases/atomic rollback/latest inputs/CAS/fences |
| Interface and failure recovery | Applied: native functions/generated score/manifest and Gmail fixtures |
| Security and accessibility | Applied: role/secrets/hosts/redirects and exercised keyboard flow |
| Regression | Applied: daily verify/prepare, weekly assessment/priority/corroboration, persistence/profile fingerprints, report handoff, separate LinkedIn fetch |
| Production load and live delivery | Skipped: outside production execution/send authorization; no load or real-account completion claim |

## Checkpoint record

2026-11-29: maintainer @Moses249 approved the bilingual Plan at commit `11d3cd6` by replying '응 진행하자' to its checkpoint question. Advanced phase to design. The design and T1–T10 task proposal await review; implementation approval is not inferred.

2026-11-29: Design and T1–T10 approved by @Moses249 (reply: ㄱㄱ), based on commit bc9f52f. Implementation begins; production operations remain separately controlled.
