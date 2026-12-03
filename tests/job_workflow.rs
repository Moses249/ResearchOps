use researchops::job_research::{
    journal::Journal,
    report::{escape, fragment, parse_manifest},
    sources::{approved_url, public_ip},
};
use serde_json::json;
#[test]
fn run_and_session_status_share_a_snapshot_during_completion() {
    let dir = tempfile::tempdir().unwrap();
    let journal = Journal::open(&dir.path().join("snapshot.db")).unwrap();
    for _ in 0..64 {
        let run = journal.create("kr_daily", "2026-11-30").unwrap();
        let id = run["id"].as_str().unwrap().to_string();
        let session = journal.begin(&id).unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let worker_barrier = barrier.clone();
        let worker_journal = journal.clone();
        let worker_id = id.clone();
        let worker = std::thread::spawn(move || {
            worker_barrier.wait();
            worker_journal
                .finish(
                    &worker_id,
                    &session,
                    &json!({"code":"missing_connection"}),
                    false,
                )
                .unwrap();
        });
        barrier.wait();
        let observed = journal.detail(&id).unwrap();
        match observed["session"]["status"].as_str().unwrap() {
            "running" => assert_eq!(observed["status"], "IN_PROGRESS"),
            "completed" => assert_eq!(observed["status"], "PARTIAL"),
            state => panic!("unexpected session state: {state}"),
        }
        worker.join().unwrap();
        assert_eq!(journal.detail(&id).unwrap()["status"], "PARTIAL");
    }
}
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
    assert_eq!(j.session_counts(&session).unwrap()["verification"], 1);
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
    assert!(j.matches_profile(id, "original").unwrap());
    assert!(!j.matches_profile(id, "different").unwrap());
}
#[test]
fn uncertain_work_allows_original_credential_repair_and_fences_workspace_switches() {
    use researchops::job_research::{
        postgres::effective_fingerprint,
        profile::{DatabaseConfig, JobProfile},
        types::Role,
    };
    let dir = tempfile::tempdir().unwrap();
    let j = Journal::open(&dir.path().join("scope.db")).unwrap();
    let profile: JobProfile = serde_json::from_str(include_str!(
        "../docs/integrations/job-profile.example.json"
    ))
    .unwrap();
    let database:DatabaseConfig=serde_json::from_value(json!({"url":"postgres://user:old@db.exampleprojectref0000.supabase.co/postgres","schema":"private_jobs","workspace_id":uuid::Uuid::new_v4()})).unwrap();
    let run = j.create("kr_daily", "2026-12-01").unwrap();
    let id = run["id"].as_str().unwrap();
    let fingerprint =
        effective_fingerprint(&profile.fingerprint(&database).unwrap(), Role::KrDaily);
    j.bind_profile(id, &fingerprint).unwrap();
    let proof = j
        .begin_readback(
            id,
            "session",
            "original-proof-group",
            &json!({}),
            &json!({"observed":"pending"}),
        )
        .unwrap();
    assert!(j.has_uncertain().unwrap());
    let mut repaired = database.clone();
    repaired.url = repaired.url.replace(":old@", ":new@");
    j.ensure_reconnect(&profile, &repaired).unwrap();
    let mut switched = database.clone();
    switched.workspace_id = Some(uuid::Uuid::new_v4());
    assert!(j.ensure_reconnect(&profile, &switched).is_err());
    j.abort_readback(proof, "transaction_rolled_back").unwrap();
    assert!(!j.has_uncertain().unwrap());
    j.ensure_reconnect(&profile, &switched).unwrap();
}
#[test]
fn report_bodies_and_proof_events_are_append_only_and_hash_checked() {
    use researchops::job_research::journal::ArtifactRecord;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("integrity.db");
    let journal = Journal::open(&path).unwrap();
    let run = journal.create("weekly", "2026-11-30").unwrap();
    let id = journal
        .save_artifact(ArtifactRecord {
            run: run["id"].as_str().unwrap(),
            input_hash: "source",
            template_hash: "template",
            html: "<p>market 5.0</p>",
            plain: "market 5.0",
            manifest: &json!({}),
            gates: &json!({"ready":true}),
        })
        .unwrap();
    let db = rusqlite::Connection::open(path).unwrap();
    assert!(db
        .execute(
            "UPDATE job_artifacts SET html='<p>market 9.0</p>',plain='market 9.0' WHERE id=?1",
            [&id]
        )
        .is_err());
    assert!(db
        .execute("DELETE FROM job_artifacts WHERE id=?1", [&id])
        .is_err());
    // Simulate corruption bypassing the append-only guard; the persisted body hash must still reject it.
    db.execute_batch("DROP TRIGGER job_artifacts_no_UPDATE")
        .unwrap();
    db.execute(
        "UPDATE job_artifacts SET html='<p>market 9.0</p>',plain='market 9.0' WHERE id=?1",
        [&id],
    )
    .unwrap();
    assert!(journal.artifact(&id).is_err());
}
#[test]
fn market_snapshot_proof_requires_the_original_run_and_actual_readback_hash() {
    let dir = tempfile::tempdir().unwrap();
    let j = Journal::open(&dir.path().join("market.db")).unwrap();
    let run = j.create("weekly", "2026-11-30").unwrap();
    let id = run["id"].as_str().unwrap();
    let proof=j.record_market_observation(id,"fixture",&json!({"source":"https://example.org/official","body":"Observed 2026-10 5.0","fetched_at":1})).unwrap();
    j.verify_market_observation(id, &proof).unwrap();
    let other = j.create("weekly", "2026-11-30").unwrap();
    assert!(j
        .verify_market_observation(other["id"].as_str().unwrap(), &proof)
        .is_err());
    let mut forged = proof;
    forged["sha256"] = json!("model-generated-claim");
    assert!(j.verify_market_observation(id, &forged).is_err());
}
#[tokio::test]
async fn model_auth_failure_remains_infrastructure_and_can_recover_after_reconnection() {
    use researchops::{
        job_research::assessment,
        provider::{ConnectionConfig, Provider},
    };
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let proposal = json!({"country":"KR","company":"Example","title":"Engineer","location":"Seoul","location_quote":"Seoul","supplemental_eligible":true,"known_deadline":null,"deadline_quote":null,"salary_quote":null,"keywords":["Rust","SQL"],"decisive_requirement":"Rust SQL","scope_eligible":true,"entry_eligible":true,"remote_scope":null,"evidence_grade":"V4","eligibility":"unknown","work_track":"local","remote_status":"unconfirmed","remote_evidence":"","scores":[30,20,18,8,8],"score_reasons":["Rust","Rust","SQL","SQL","Rust"],"official_body_observed":true,"application_verified":false,"corroborated_at":null,"evidence_url":"https://careers.example.org/req","quote":"Rust SQL","exclusion_reason":null});
    let worker = std::thread::spawn(move || {
        for index in 0..3 {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let mut length = 0;
            loop {
                line.clear();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                if let Some(v) = line.to_lowercase().strip_prefix("content-length:") {
                    length = v.trim().parse::<usize>().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let (status, reply) = if index == 0 {
                ("401 Unauthorized", json!({"error":"revoked fixture key"}))
            } else {
                let content = if index == 1 {
                    proposal.clone()
                } else {
                    json!({"approved":true,"reasons":[]})
                };
                (
                    "200 OK",
                    json!({"choices":[{"message":{"content":content.to_string()}}]}),
                )
            };
            let text = reply.to_string();
            write!(stream,"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",text.len()).unwrap();
        }
    });
    let connection = || {
        Provider::new(ConnectionConfig {
            provider: Default::default(),
            base_url: url.clone(),
            researcher_model: "fixture".into(),
            verifier_model: "fixture".into(),
            api_key: "fixture".into(),
        })
        .unwrap()
    };
    let body = "Example Engineer Seoul Rust SQL";
    let error = assessment::reviewed(
        &connection(),
        body,
        "https://careers.example.org/req",
        "Platform",
        None,
        None,
        researchops::engine::now(),
    )
    .await
    .unwrap_err();
    assert!(
        assessment::is_infrastructure(&error),
        "authentication failure is not candidate evidence"
    );
    let recovered = assessment::reviewed(
        &connection(),
        body,
        "https://careers.example.org/req",
        "Platform",
        None,
        None,
        researchops::engine::now(),
    )
    .await
    .unwrap();
    assert_eq!(recovered.0.company, "Example");
    worker.join().unwrap();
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
