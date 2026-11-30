> **phase:** planning · draft · 2026-11-29 · owner @Moses249

# ResearchOps UI/UX improvement plan

English companion to the [Korean plan](research-workspace-ux.md). Shared scope and AC IDs; no separate approval.

## Plan

### Purpose and user decision

The user requested web research and planning before implementation, and selected **repeated research execution, management and configuration** as the primary purpose.

Proposed positioning: a personal research operations tool for configuring repeated research, monitoring executions and inspecting evidence-backed results in one place. Proposed introduction: “Repeated research, from setup to results.” Do not promise automatic scheduling before a scheduler exists.

References: [Project Plan](../project/Plan.en.md), [Project Design](../project/Design.en.md), [execution contracts](execution-completion-contract.en.md). This is an unapproved planning draft, not implementation. No application code, database, GitHub issue or PR is changed by this planning task.

### Current interface diagnosis

Heuristic observations from `web/index.html` and `web/app.js`, not participant-test findings:

- Abstract English headline and a large creation form obscure the product's operational purpose.
- New research inputs, existing results and technical controls compete on one screen.
- Objective tabs and UUIDs do not clearly distinguish reusable configuration from individual executions.
- Contracts, PARTIAL, readbacks, SQL and hashes require implementation knowledge to interpret.
- Processing completion, evidence sufficiency and model review need distinct explanations.
- Similar emphasis on many buttons makes the next action unclear.

### Research and design hypotheses

Official sources checked 2026-11-29. Product patterns are references, not evidence that ResearchOps already supports those capabilities.

| Source | Evidence and proposed application |
| --- | --- |
| [NN/g: Progressive Disclosure](https://www.nngroup.com/articles/progressive-disclosure/) | Prioritize frequent actions; put SQL, hashes and raw logs in clearly labeled technical details. |
| [NN/g: Empty States](https://www.nngroup.com/articles/empty-state-interface-design/) | Explain purpose and provide direct first-configuration/example pathways. |
| [NN/g: Recognition and Recall](https://www.nngroup.com/articles/recognition-and-recall/) | Provide contextual examples, configuration summaries and reuse paths. |
| [n8n: Executions](https://docs.n8n.io/build/understand-workflows/understand-executions/view-all-executions.md) | Separate configuration and execution history; provide status/time filters and distinguish recovery from a new run. Do not copy n8n retry semantics. |
| [NotebookLM: Beginner Guide](https://blog.google/innovation-and-ai/products/notebooklm-beginner-tips/) | Connect results to supplied-source passages for inspection. |
| [Elicit: Workflow Guide](https://support.elicit.com/en/articles/14757543-getting-started-with-elicit-which-workflow-should-i-use) | Explain starts through user purposes and outputs, before internal agent roles. |
| [W3C: Labels](https://www.w3.org/WAI/tutorials/forms/labels/), [Status Messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) | Persistent meaningful labels, accessible errors and non-disruptive status announcements. |

These are hypotheses to test with users, not claims of a proven optimal layout.

### Proposed information architecture

| Area | User question | Content |
| --- | --- | --- |
| Overview | What needs attention now? | Active executions, actionable exceptions, recent results, create research |
| My research | What am I repeatedly investigating? | Saved configurations, last run, run now, edit configuration |
| Execution history | What happened previously? | Research/date/status filters, results/evidence, recovery |
| Settings | Where do I configure connections and execution? | AI connection/testing, default mode, advanced execution limits |

Counts must reflect actual stored data. Do not invent due tasks or next scheduled runs. Link each configuration to its own execution history.

### Core journeys and language

First visit → understand purpose → create configuration or explore an example. Setup → name/objective → questions/sources → confirm execution mode → save → run now. Repeat → inspect saved configuration/materials → create a **new execution** preserving history. Recovery → inspect interruption/cause → **continue the selected interrupted execution**. Results → open the report → read summary/key findings/question-level answers → inspect linked sources and contextual gaps → optionally improve material for a new run. A status/error summary does not replace the report; export matches the reading content. Configuration edits affect future executions, never historical inputs or contracts.

Use Korean-first plain language and semantically aligned English copy. On 2026-11-29 the user requested continued English/Korean support; the prototype provides a language switch while retaining input data in its original language. Explain system states separately from result readiness. COMPLETE means configured conditions met, not factual correctness or human approval. Example: “Evidence found for 2 of 3 questions; add material to investigate the remaining question.”

Show cause-specific actions: reconnect AI, resume interrupted work, inspect unsupported questions or revise sources for a new execution. Describe local keyword retrieval honestly; do not label it AI analysis. A stored URL reference is not a fetched web page. Keep IDs, SQL, hashes, batches/readbacks and raw events available through technical details, while causes and next actions remain visible without opening them.

### Scope and dependencies

The existing core supports runs/contracts/recovery. **Reusable research configurations and their execution-history linkage require planned storage/API capabilities**; they are not an existing UI-only feature. Design must settle configuration versions, historical linkage, defaults and source reuse. API keys remain server-session memory only, never configuration data.

Exclude scheduler installation, automatic web collection, PDF parsing, external DB/Gmail adapters, node editors, automatic result diffs and collaboration/authorization. Establish manual repeat execution first; plan extensions separately.

### Roadmap

| Order | Priority | Deliverable / exit condition |
| --- | --- | --- |
| 1. Product/problem agreement | P0 | This Plan, purpose, journeys, scope and AC review |
| 2. Information architecture/wireframes | P0 | First/returning overview, configuration, execution detail and connection settings; scenario walkthrough |
| 3. Usability validation | P0 | Clickable prototype, participant observations and revisions; meet AC-1/2/6 before implementation |
| 4. Core operational experience | P1 | Approved Design/tasks, minimal configuration storage/API and UI for save/new execution/history, plain states/settings |
| 5. Integration/regression | P1 | Accessibility, responsive layout, errors/recovery, history and credential restart checks; independent QA plus participant tasks |
| 6. Convenience/extensions | P2 | Evidence-driven filtering improvements and separately planned scheduling/integrations after core usability succeeds |

Estimate timing after wireframes and configuration/API scope are understood. Do not begin with CSS or visual styling alone.

### Proposed acceptance criteria

Numerical thresholds are proposed targets, not measured results. Five participants are a formative test to uncover confusion, not statistical proof. Do not record human-usability PASS without actual participant observations.

| ID | Verifiable condition |
| --- | --- |
| AC-1 | At least 4 of 5 new users explain the purpose as configuring/executing/managing repeated research and find the primary start action after 10 seconds of viewing. |
| AC-2 | At least 4 of 5 complete example setup → first execution → result/evidence inspection → new execution from the same settings without facilitator help; record times/errors/blockages. |
| AC-3 | Repeat execution creates a new execution identity and preserves prior inputs/results. Resume recovers only the selected interrupted run without duplicate work/results. |
| AC-4 | Overview counts, attention items, recent results and filters match actual data. Verify empty/running/partial/failed/expired/database-error states. |
| AC-5 | Connection/save/test/disconnect/reconnect after restart are discoverable in Settings. Missing credentials provide a reason/action; keys never leak to URLs/database/logs/configuration copies. |
| AC-6 | At least 4 of 5 distinguish execution termination from evidence sufficiency, and new execution from resume, choosing the correct exception action. |
| AC-7 | Results expose quotations, sources and unsupported questions. Local retrieval/model review/human review remain distinct; no unsupported feature promises. |
| AC-8 | Keyboard-only setup/run/settings/results/recovery; persistent labels, visible/restored focus, accessible progress/errors and states beyond color. |
| AC-9 | At 360/768/1280px, primary controls/status/content remain usable without clipping/overlap. Verify long names, Korean/English, long sources and extensive history. |
| AC-10 | Preserve contracts, business gates, fencing, persistence/readbacks, immutable ledgers and historical queries; retain technical diagnostics and pass regressions plus independent QA. |

### Validation and decisions

Measure current task baseline → test wireframes/clickable prototype → revise → repeat tasks after implementation. Tasks: first configuration, repeat new execution, exception resolution, reconnect and historical source inspection. Code tests and agent QA cannot substitute for human comprehension testing.

The primary purpose is user-confirmed. On 2026-11-29 the user preferred the original application's “Follow the evidence.” atmosphere/logo while retaining the simplified flow, and requested English/Korean support. The prototype reflects this direction, without granting production implementation approval. This Plan's scope/criteria await review. Detailed Design must settle configuration/version fields, source reuse and language-switch implementation scope. No dates, milestone or version release assigned.

## Design

After Plan review: information architecture, low-fidelity screens, state/copy matrix, minimal data/API changes and implementation checklist.

## Verification

No implementation or participant testing performed. Research and heuristic diagnosis are not verification PASS.
