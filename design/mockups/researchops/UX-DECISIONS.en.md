# Reducing choice overload — prototype decisions

English companion to [the Korean record](UX-DECISIONS.md). These are design hypotheses for an isolated prototype, not participant-validated improvements to the production app.

| Principle / primary source | Application |
| --- | --- |
| [Hick–Hyman law, NN/g](https://www.nngroup.com/videos/hicks-law-long-menus/) | Reduce competing execution/configuration actions. Do not infer a universal optimal menu size from choice-reaction-time research. |
| [Progressive disclosure, NN/g](https://www.nngroup.com/articles/progressive-disclosure/) | Open a research configuration to reveal its next action, editing and history. Optional naming and method changes remain discoverable through descriptive disclosure labels. |
| [Primary-action hierarchy, GOV.UK](https://design-system.service.gov.uk/components/button/) | One filled primary action on Home; create is secondary and rows open the selected research. This is a prototype policy, not a universal law. |
| [Recognition rather than recall, NN/g](https://www.nngroup.com/articles/recognition-and-recall/) | Retain names, status and last-run context. Do not hide everything behind unlabeled icons. |
| [Defaults, NN/g](https://www.nngroup.com/videos/the-danger-of-defaults/) | New configurations visibly default to local passage retrieval. AI use is a deliberate change, with external-transfer implications shown in the summary. |

Home no longer shows four statistics cards or the full execution table. Navigation prioritizes Home and My research; Settings remains accessible, and Run history is reached from My research. Research rows open contextual actions instead of displaying run/edit controls repeatedly. Purpose is required, naming is optional, and the last setup step confirms visible defaults.

The next-task rule uses interrupted runs, then evidence gaps, then active runs. It is a transparent state-based prototype rule, not AI prioritization. Every research configuration remains selectable.

## Brand and bilingual iteration — 2026-11-29

The user identified the **original application's “Follow the evidence.” screen** as the preferred atmosphere/logo and requested continued Korean/English support. Restore its paper-and-teal palette, ResearchOps text wordmark, subtle borders and generous spacing while retaining the reduced choices; remove the prototype's lightning logo. A single language switch avoids doubling every label on screen. Both languages cover navigation, setup, results and settings; form option identities remain stable across localized labels. User-entered material is not translated by a model or sent to a service.

## Validation

### Report-first result review — 2026-11-29

User feedback clarified that result review should open the research report, rather than a status/error summary. First visits begin with setup/execution; a returning Home with an available report previews the latest report and offers reading. Readers encounter summary, key findings, question-level answers and linked sources, with evidence gaps and improvement directions in context. Supporting-material edits follow report reading and create a future run while preserving the current report. Running/interrupted states remain distinct progress/resume views. Korean/English reading and Markdown export use the same fictional report model.

Check the emphasized Home action, discoverability of secondary tasks, keyboard/focus behavior, both-language flows and narrow layouts. Real users must still perform tasks before claiming better comprehension or lower decision effort. Button counts and principle citations alone cannot establish success.
