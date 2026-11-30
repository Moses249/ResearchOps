# ResearchOps interactive UX mockup

Open `index.html` directly in a browser, or serve this directory with a local static server. The current workspace preview uses http://127.0.0.1:8790/.

This standalone Korean prototype explores the [draft UX plan](../../../docs/features/research-workspace-ux.md): overview, saved research configurations, execution history, settings, first-visit guidance, a three-step setup dialog, results/evidence, and simulated new-run/resume flows.

Revision 2 responds to choice overload: one emphasized next action on Home, compact research rows, contextual execution/edit/history controls, and visible local-mode defaults with optional advanced choices. See [UX decisions and primary sources](UX-DECISIONS.md). The execution-history route remains accessible from My research. These are design hypotheses, not participant-validated improvements.

The brand iteration restores paper-and-teal styling and the ResearchOps wordmark while retaining the focused flow. The header switches between Korean and English. Localization covers navigation, setup, results and settings; the prototype still makes no model/API calls. See the [English decision record](UX-DECISIONS.en.md).

Report-first iteration: Home previews the latest available research report. Completed/partial-result actions open a full reading page: summary, key findings, question-level answers, linked fictional sources and contextual gaps. Material improvement is offered after reading and opens the relevant questions/material step. Running/interrupted executions retain progress/resume views. The report page and Markdown download share the same fictional report model in Korean/English.

All records, quotes, connection states and execution outcomes are fictional. Changes exist only in page memory and reset on reload. There are no backend/API calls, credential inputs or external dependencies. Export produces an explicitly labeled fictional Markdown report. The existing Rust app and its database are unchanged.

Browser checks performed: overview layout, result inspection, setup/save, new execution and interrupted-state preview, Settings, first-visit guidance and keyboard Escape. JavaScript syntax checked with Node. Responsive CSS is included; this is not a completed accessibility audit or participant usability validation.
