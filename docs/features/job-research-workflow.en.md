> **phase:** planning · owner @Moses249 · release unassigned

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

Pending Plan approval. A separate Design checkpoint will cover the date conflict resolution and actual connection privileges.

## Verification

Not implemented. Metadata inspection above does not establish operational completion or acceptance-criteria passes.

## Checkpoint record

2026-11-29: drafted from the new request, private source requirements, and authorized read-only metadata inspection. Awaiting Plan approval; no Design/implementation approval is inferred.
