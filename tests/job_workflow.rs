use researchops::job_research::{
    journal::Journal,
    report::{escape, fragment, parse_manifest},
    sources::{approved_url, public_ip},
};
use serde_json::json;
#[test]
fn restart_preserves_runs_and_fences_duplicate_execution() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jobs.db");
    let j = Journal::open(&path).unwrap();
    let run = j.create("kr_daily", "2026-11-29").unwrap();
    let id = run["id"].as_str().unwrap();
    let session = j.begin(id).unwrap();
    assert!(j.begin(id).is_err());
    j.event(id, &session, "verification", &json!({"task":1}))
        .unwrap();
    assert_eq!(j.recover().unwrap(), 1);
    let recovered = j.detail(id).unwrap();
    assert_eq!(recovered["status"], "PARTIAL");
    assert_eq!(recovered["session"]["status"], "interrupted");
    j.bind_preparation(id, "old-preparation", "2026-11-27")
        .unwrap();
    assert_eq!(j.detail(id).unwrap()["seed_as_of"], "2026-11-27");
    assert_eq!(j.detail(id).unwrap()["report_as_of"], "2026-11-29");
    let session = j.begin(id).unwrap();
    j.finish(id, &session, &json!({"code":"adapter_missing"}), false)
        .unwrap();
    assert!(j.finish(id, &session, &json!({}), true).is_err());
    let artifact = j
        .save_artifact(researchops::job_research::journal::ArtifactRecord {
            run: id,
            input_hash: "inputs",
            template_hash: "template",
            html: "<p>Observed</p>",
            plain: "Observed",
            manifest: &json!({}),
            gates: &json!({"ready":false}),
        })
        .unwrap();
    assert_eq!(j.artifact(&artifact).unwrap()["html"], "<p>Observed</p>");
    assert_eq!(j.artifacts(id).unwrap().len(), 1);
}
#[test]
fn a_second_server_cannot_recover_a_live_workers_database() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("server.db");
    let provider = std::sync::Arc::new(tokio::sync::RwLock::new(None));
    let first = researchops::job_research::api::router(&db, provider.clone()).unwrap();
    assert!(researchops::job_research::api::router(&db, provider.clone()).is_err());
    drop(first);
    assert!(researchops::job_research::api::router(&db, provider).is_ok());
}
#[test]
fn recovery_keeps_a_runs_original_profile_scope() {
    let dir = tempfile::tempdir().unwrap();
    let j = Journal::open(&dir.path().join("scope.db")).unwrap();
    let r = j.create("kr_daily", "2026-11-30").unwrap();
    let id = r["id"].as_str().unwrap();
    j.bind_profile(id, "original").unwrap();
    j.bind_profile(id, "original").unwrap();
    assert!(j.bind_profile(id, "different").is_err());
}
#[test]
fn pending_readbacks_survive_restart_and_require_the_actual_payload_hash() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("proof.db");
    let j = Journal::open(&path).unwrap();
    let r = j.create("kr_daily", "2026-11-30").unwrap();
    let id = r["id"].as_str().unwrap();
    let session = j.begin(id).unwrap();
    let proof = j
        .begin_readback(
            id,
            &session,
            "archive-scope",
            &json!({"country":"KR","attempt_id":"synthetic-attempt"}),
            &json!({"observed":"actual source"}),
        )
        .unwrap();
    j.recover().unwrap();
    let reopened = Journal::open(&path).unwrap();
    let pending = reopened.pending_readbacks("archive-scope").unwrap();
    assert_eq!(pending.len(), 1);
    assert!(pending[0]["payload"].get("recovery_payload").is_none());
    assert!(reopened
        .resolve_readback(proof, &json!({"observed":"different"}))
        .is_err());
    assert_eq!(
        reopened.pending_readbacks("archive-scope").unwrap().len(),
        1
    );
    reopened
        .resolve_readback(proof, &json!({"observed":"actual source"}))
        .unwrap();
    assert!(reopened
        .pending_readbacks("archive-scope")
        .unwrap()
        .is_empty());
}
#[tokio::test]
async fn uncertain_write_errors_are_not_blindly_retried() {
    use researchops::job_research::postgres::{retry_sql, RetrySafety};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let count = AtomicUsize::new(0);
    let result: anyhow::Result<()> = retry_sql(RetrySafety::RollbackOnly, || async {
        count.fetch_add(1, Ordering::SeqCst);
        Err(sqlx::Error::Io(std::io::Error::new(
            std::io::ErrorKind::ConnectionReset,
            "response lost",
        ))
        .into())
    })
    .await;
    assert!(result.is_err());
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
#[test]
fn source_network_scope_rejects_private_and_rebinding_targets() {
    for ip in [
        "127.0.0.1",
        "10.0.0.1",
        "169.254.169.254",
        "172.31.0.1",
        "192.168.0.1",
        "100.64.0.1",
        "0.0.0.0",
        "::1",
        "::ffff:127.0.0.1",
        "fc00::1",
        "2001:db8::1",
    ] {
        assert!(!public_ip(ip.parse().unwrap()), "{ip}");
    }
    assert!(public_ip("8.8.8.8".parse().unwrap()));
    assert!(public_ip("2606:4700:4700::1111".parse().unwrap()));
    let hosts = vec!["careers.example.org".into()];
    for url in [
        "http://careers.example.org/x",
        "https://evil.example/x",
        "https://user:password@careers.example.org/x",
        "https://careers.example.org:444/x",
    ] {
        assert!(approved_url(url, &hosts).is_err());
    }
    assert!(approved_url("https://careers.example.org/job/1", &hosts).is_ok());
}
#[test]
fn ats_end_proof_is_scoped_and_html_never_invents_pagination_completion() {
    use researchops::job_research::sources::decode_page;
    let lever=decode_page("lever_api","https://api.lever.co/v0/postings/synthetic?mode=json&skip=0&limit=1",r#"[{"id":"one","text":"Senior engineer","hostedUrl":"https://jobs.lever.co/synthetic/one"}]"#).unwrap();
    assert_eq!(lever["items"].as_array().unwrap().len(), 1);
    assert!(lever["next_cursor"].as_str().unwrap().contains("skip=1"));
    assert!(lever["terminal_evidence"].is_null());
    let last = decode_page(
        "lever_api",
        "https://api.lever.co/v0/postings/synthetic?mode=json&skip=1&limit=1",
        "[]",
    )
    .unwrap();
    assert!(last["terminal_evidence"].is_string());
    let greenhouse=decode_page("greenhouse_api","https://boards-api.greenhouse.io/v1/boards/synthetic/jobs",r#"{"jobs":[{"id":1,"title":"Role","absolute_url":"https://careers.example.org/1"}],"meta":{"total":2}}"#).unwrap();
    assert!(greenhouse["terminal_evidence"].is_null());
    let html = decode_page(
        "html",
        "https://careers.example.org/",
        "<html><body><a href='/role/one'>Role</a><script>loadJobs()</script></body></html>",
    )
    .unwrap();
    assert_eq!(html["items"].as_array().unwrap().len(), 1);
    assert!(html["terminal_evidence"].is_null());
    let next = decode_page(
        "html",
        "https://careers.example.org/",
        "<a rel='next' href='?page=2'>Next</a>",
    )
    .unwrap();
    assert!(next["next_cursor"].as_str().unwrap().contains("page=2"));
}
#[test]
fn literal_slots_are_escaped_once_and_actual_manifest_is_required() {
    let t = json!({"paragraph":"<p>{{CONTENT}}</p>"});
    assert_eq!(
        fragment(
            &t,
            "paragraph",
            &[("CONTENT", escape("<script>{{CONTENT}} &"))]
        )
        .unwrap(),
        "<p>&lt;script&gt;{{CONTENT}} &amp;</p>"
    );
    assert!(fragment(&t, "paragraph", &[]).is_err());
    assert!(parse_manifest("<h2>1. Only one</h2>", "1. Only one").is_err());
}
#[tokio::test]
async fn network_budget_counts_actual_attempts_and_reserves_persistence_time() {
    use researchops::job_research::sources::{
        request_permit, request_timeout, RequestBudget, REQUEST_BUDGET,
    };
    use std::{sync::Arc, time::Duration};
    let budget = Arc::new(RequestBudget::new(Duration::from_secs(60), 2));
    REQUEST_BUDGET
        .scope(budget.clone(), async {
            request_permit().unwrap();
            request_permit().unwrap();
            assert!(request_permit().is_err());
            assert_eq!(budget.used(), 2);
            assert_eq!(budget.remaining(), 0);
        })
        .await;
    let short = Arc::new(RequestBudget::new(Duration::from_secs(10), 100));
    REQUEST_BUDGET
        .scope(short.clone(), async {
            assert!(request_timeout().is_err());
            assert!(request_permit().is_err());
            assert_eq!(short.used(), 0);
        })
        .await;
    assert!(request_permit().is_ok());
}
