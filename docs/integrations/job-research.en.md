# Connecting job research

[한국어](job-research.md) · [Feature contract](../features/job-research-workflow.en.md)

Run `cargo run --locked -- serve` (Windows: `scripts/dev.ps1`) and open `http://127.0.0.1:8787`. The home page is job research; the existing document evidence workspace remains at `/evidence`. Connect a private profile, PostgreSQL, search, and models in Settings before starting. Google is needed for delivery.

## Private profile

Copy the [synthetic example](job-profile.example.json) into the ignored `private/` directory and replace its values. Example project IDs, hashes and addresses are not production values and will not pass preflight. Import the file in Settings. The profile contains personal criteria: keep it out of Git. Profiles and credentials stay in server memory and must be reconnected after restart; they are not saved in browser storage.

- `project_ref` and `schema` scope the connection. Supported versions are `v2.0` and `report-template-v2`. MD5 values must match the exact contract/template bodies; SHA-256 snapshots are also recorded. Arbitrary contract versions or model-generated SQL are not executed.
- `role: weekly` is the maximum capability, allowing weekly work and a derived Korean daily worker. Daily execution filters out Canadian sources and disables delivery. A `kr_daily` profile cannot gain weekly privileges.
- Source IDs must match the existing database inventory. `weekday` uses Monday=1 through Sunday=7; 0 means every day. `lane` is `discovery` or `audit`. The app does not bootstrap an empty production inventory.
- Collection `entry_kind` values are `brave_query`, `lever_api`, `greenhouse_api`, and `html`. `entry_point` is a query or an actual official list URL. `allowed_hosts` lists exact hosts for posting bodies, application paths and LinkedIn; subdomains are not automatically allowed. Independent Korean remote discovery requires a Brave source with `scope: KR_REMOTE`.
- Put independently verified employer career hosts in `official_job_hosts`. Outside the recognized Lever/Greenhouse hosts, both this list and `allowed_hosts` must permit the host before official-evidence assessment. Discovery permission alone does not promote LinkedIn or third-party boards into official evidence. Unconfirmed hosts leave candidates limited or pending re-verification.
- `market_sources` supplies up to 15 official URLs for statistics, outlooks, news and events. Bodies must expose actual recent monthly values, publication dates, NOC/region/outlook periods. Login-only, JavaScript-only, or undated material cannot establish completion.
- `canada_work_authorization_confirmed` defaults to false. Unknown authorization remains conditional.
- Both operational flags default to false. Connection testing is read-only. Queue claims and archive/assessment writes require `allow_operations`; actual sending also requires `allow_delivery`. Permission to inspect metadata in chat does not authorize those operations.

## Connection settings

1. PostgreSQL: use the scoped project's direct or session pooler URL, matching schema and an optional root-certificate file path. TLS certificates and hostnames are verified. Keep database passwords out of profile JSON and Git.
2. Brave: enter the search API key. Search results establish discovery, not posting contents or an active application path.
3. Models: provide an OpenAI-compatible Chat Completions URL, Researcher/Verifier model IDs and an API key. JSON object responses are required. Private criteria and observed public bodies are sent to that provider. Proposals pass citation/policy checks and a separate verifier conversation, with at most two revisions.
4. Google: enter installed OAuth client credentials, then use the displayed authorization link. Scopes are `gmail.readonly` and `gmail.send`. The account must match the profile's sender allowlist. The redirect is `http://127.0.0.1:PORT/api/job-research/oauth/google/callback` on the running app's port. Sending requires a separate delivery action.

Supabase/Gmail tools connected to this chat do not transfer credentials to the Rust app. Missing connections remain explicit blockers.

## Execution and recovery

Execution is asynchronous, with progress from actual journals. A session allows 900 seconds and 200 HTTP/model attempts, reserving time for persistence. SQL retries are limited to two after known transient rollbacks. Unknown write outcomes are reconciled through readback instead of blind replay. Local SQLite preserves readback proofs, reports and delivery intents. A `<db>.jobs.lock` prevents concurrent servers using the same database.

Reports open only after an artifact exists. Drafts expose missing evidence and improvement actions. Changed sources, templates or dates invalidate delivery; unavailable freshness checks remain unverified. Report readiness and delivery completion are separate. Sent-message contents and REPORT receipts must be read back before business completion. A lost send response triggers a Sent lookup, never an automatic resend.

Existing unfinished preparation IDs and seed dates are preserved. If the deployed database cannot validate today's report against an older seed date, execution stops with `report_date_interface_unavailable`. It does not change dates or replace the preparation run to bypass the gate. Production interface changes need separate review.

`researchops --db PATH jobs --run RUN_ID` reads local status. Adding `--execute --port 8787` resumes through an already running, connected local app. Do not pass credentials as CLI arguments. This command does not install a schedule.

## Verification boundary

Isolated PostgreSQL and Gmail fixtures validate client transactions and recovery; they do not prove production collection, reporting or delivery. Original private contracts/templates are not committed. Missing official evidence never becomes invented values or quota-filling jobs. Independent QA and remaining development work are tracked in the feature issue and PR.
