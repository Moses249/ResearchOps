use researchops::job_research::delivery::{mime, verify_mime, Gmail, GoogleConfig};
#[test]
fn sent_receipt_checks_actual_decoded_content_and_all_recipients() {
    let recipients = vec!["one@example.org".into(), "two@example.org".into()];
    let html = "<p>확인된 보고서 &amp; evidence</p>";
    let plain = "확인된 보고서 & evidence";
    let message = mime(
        "sender@example.org",
        &recipients,
        "일자리 리서치 2026-11-29",
        html,
        plain,
    )
    .unwrap();
    verify_mime(
        message.as_bytes(),
        "sender@example.org",
        &recipients,
        "일자리 리서치 2026-11-29",
        html,
        plain,
    )
    .unwrap();
    assert!(verify_mime(
        message.as_bytes(),
        "sender@example.org",
        &recipients,
        "other",
        html,
        plain
    )
    .is_err());
    assert!(verify_mime(
        message.as_bytes(),
        "sender@example.org",
        &recipients[..1],
        "일자리 리서치 2026-11-29",
        html,
        plain
    )
    .is_err());
    assert!(verify_mime(
        message.as_bytes(),
        "sender@example.org",
        &recipients,
        "일자리 리서치 2026-11-29",
        "<p>changed</p>",
        plain
    )
    .is_err());
    let with_cc = message.replacen("MIME-Version:", "Cc: extra@example.org\r\nMIME-Version:", 1);
    assert!(verify_mime(
        with_cc.as_bytes(),
        "sender@example.org",
        &recipients,
        "일자리 리서치 2026-11-29",
        html,
        plain
    )
    .is_err());
    assert!(mime(
        "sender@example.org",
        &recipients,
        "subject\r\nBcc: attacker@example.org",
        html,
        plain
    )
    .is_err());
}
#[test]
fn oauth_requires_loopback_and_uses_pkce_and_single_state() {
    let mut gmail = Gmail::new(GoogleConfig {
        client_id: "client".into(),
        client_secret: "secret".into(),
    })
    .unwrap();
    assert!(gmail
        .start("https://attacker.example/callback".into())
        .is_err());
    let url = gmail
        .start("http://127.0.0.1:8787/api/job-research/oauth/google/callback".into())
        .unwrap();
    let parsed = reqwest::Url::parse(&url).unwrap();
    let q: std::collections::HashMap<_, _> = parsed.query_pairs().collect();
    assert_eq!(q.get("code_challenge_method").unwrap(), "S256");
    assert!(!q.contains_key("code_verifier"));
    assert!(!url.contains("secret"));
    assert!(!gmail.connected());
}

#[cfg(debug_assertions)]
mod wire {
    use super::*;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use researchops::job_research::{
        delivery::{deliver, ArchiveFuture, DeliveryArchive},
        journal::{ArtifactRecord, Journal},
        policy::SECTION_ORDER,
        profile::JobProfile,
        report::draft,
    };
    use serde_json::{json, Value};
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc, Mutex,
        },
        time::{Duration, Instant},
    };
    struct FakeArchive {
        profile: JobProfile,
        template: Value,
        changed: AtomicBool,
        change_on_prepare: bool,
    }
    impl DeliveryArchive for FakeArchive {
        fn profile(&self) -> &JobProfile {
            &self.profile
        }
        fn preflight(&self) -> ArchiveFuture<'_, Value> {
            Box::pin(async {
                Ok(json!({"template_sha256":researchops::engine::hash(&self.template.to_string())}))
            })
        }
        fn rankings<'a>(&'a self, _: &'a str) -> ArchiveFuture<'a, Value> {
            Box::pin(async {
                Ok(if self.changed.load(Ordering::SeqCst) {
                    json!([{"changed":true}])
                } else {
                    json!([])
                })
            })
        }
        fn template(&self) -> ArchiveFuture<'_, Value> {
            Box::pin(async { Ok(self.template.clone()) })
        }
        fn validate_manifest<'a>(&'a self, _: &'a str, _: &'a Value) -> ArchiveFuture<'a, bool> {
            Box::pin(async { Ok(true) })
        }
        fn report_record<'a>(&'a self, payload: &'a Value) -> ArchiveFuture<'a, String> {
            Box::pin(async move {
                if self.change_on_prepare && payload["report"].is_object() {
                    self.changed.store(true, Ordering::SeqCst);
                }
                Ok("synthetic-readback-batch".into())
            })
        }
    }
    fn fixture(changed: bool) -> (tempfile::TempDir, Journal, FakeArchive, String, String) {
        fixture_at(
            changed,
            &researchops::execution::kst_date(researchops::engine::now()),
        )
    }
    fn fixture_at(
        changed: bool,
        date: &str,
    ) -> (tempfile::TempDir, Journal, FakeArchive, String, String) {
        let dir = tempfile::tempdir().unwrap();
        let journal = Journal::open(&dir.path().join("delivery.db")).unwrap();
        let run = journal.create("weekly", date).unwrap();
        let id = run["id"].as_str().unwrap();
        journal
            .bind_preparation(id, "synthetic-preparation", date)
            .unwrap();
        let template = json!({"section_order":SECTION_ORDER,"frame":"<main>{{CONTENT}}</main>","h1":"<h1>{{TITLE}}</h1>","h2":"<h2>{{HEADING}}</h2>","paragraph":"<p>{{CONTENT}}</p>","normal_table":"<table>{{ROWS}}</table>","normal_td":"<td>{{CONTENT}}</td>"});
        // Synthetic artifact and archive gates only: this is not production report evidence.
        let artifact = draft(&template, date, &[]).unwrap();
        let market_proof=journal.record_market_observation(id,"fixture",&json!({"synthetic":true,"source":"https://example.org/fixture","body":"Synthetic fixture only"})).unwrap();
        let saved = journal
            .save_artifact(ArtifactRecord {
                run: id,
                input_hash: "synthetic",
                template_hash: &researchops::engine::hash(&template.to_string()),
                html: &artifact.html,
                plain: &artifact.plain,
                manifest: &artifact.manifest,
                gates: &json!({"ready":true,"ranking_sha256":researchops::engine::hash("[]"),"market_observation":market_proof}),
            })
            .unwrap();
        let profile:JobProfile=serde_json::from_value(json!({"id":"synthetic","version":"1","role":"weekly","project_ref":"xxxxxxxxxxxxxxxxxxxx","schema":"fixture_jobs","contract":{"version":"v2.0","md5":format!("{:x}",md5::compute("synthetic execution"))},"template":{"version":"report-template-v2","md5":format!("{:x}",md5::compute("synthetic template"))},"sources":[],"target_roles":["Platform"],"excluded_employers":[],"personal_context":"Synthetic only","allowed_sender":"sender@example.org","allowed_recipients":["recipient@example.org"],"allow_operations":true,"allow_delivery":true})).unwrap();
        (
            dir,
            journal,
            FakeArchive {
                profile,
                template,
                changed: AtomicBool::new(false),
                change_on_prepare: changed,
            },
            saved,
            id.into(),
        )
    }
    fn server(expected: usize) -> (String, Arc<Mutex<Vec<String>>>, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let captured = requests.clone();
        let thread = std::thread::spawn(move || {
            let mut sent: Option<String> = None;
            let end = Instant::now() + Duration::from_secs(15);
            while captured.lock().unwrap().len() < expected && Instant::now() < end {
                let (mut stream, _) = match listener.accept() {
                    Ok(v) => v,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(e) => panic!("{e}"),
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let mut length = 0usize;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                }
                assert!(length <= 200_000);
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                drop(reader);
                captured.lock().unwrap().push(first.trim().into());
                if first.starts_with("POST ") {
                    let value: Value = serde_json::from_slice(&body).unwrap();
                    sent = Some(value["raw"].as_str().unwrap().to_string());
                    drop(stream);
                    continue;
                }
                let value = if first.contains("/messages/msg123") {
                    json!({"id":"msg123","labelIds":["SENT"],"internalDate":(researchops::engine::now()*1000).to_string(),"raw":sent.as_ref().unwrap()})
                } else if sent.is_some() {
                    json!({"messages":[{"id":"msg123"}]})
                } else {
                    json!({"messages":[]})
                };
                let text = value.to_string();
                write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",text.len(),text).unwrap();
                stream.flush().unwrap();
            }
            if let Some(raw) = sent {
                assert!(!URL_SAFE_NO_PAD.decode(raw).unwrap().is_empty());
            }
        });
        (base, requests, thread)
    }
    #[tokio::test]
    async fn lost_send_response_queries_sent_and_never_resends() {
        let (_dir, journal, archive, artifact, run) = fixture(false);
        let (base, requests, thread) = server(5);
        let mut gmail = Gmail::from_fixture(&base, "sender@example.org").unwrap();
        let first = deliver(&archive, &journal, &mut gmail, &artifact)
            .await
            .unwrap();
        assert_eq!(first["status"], "sent_unconfirmed");
        assert_eq!(journal.detail(&run).unwrap()["status"], "IN_PROGRESS");
        let second = deliver(&archive, &journal, &mut gmail, &artifact)
            .await
            .unwrap();
        assert_eq!(second["status"], "verified");
        assert_eq!(journal.detail(&run).unwrap()["status"], "COMPLETE");
        thread.join().unwrap();
        assert_eq!(
            requests
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.starts_with("POST "))
                .count(),
            1
        );
        assert_eq!(requests.lock().unwrap().len(), 5);
    }
    #[tokio::test]
    async fn source_changes_during_sent_scan_block_the_send() {
        let (_dir, journal, archive, artifact, _) = fixture(true);
        let (base, requests, thread) = server(1);
        let mut gmail = Gmail::from_fixture(&base, "sender@example.org").unwrap();
        assert!(deliver(&archive, &journal, &mut gmail, &artifact)
            .await
            .is_err());
        thread.join().unwrap();
        assert_eq!(requests.lock().unwrap().len(), 1);
        assert!(!requests.lock().unwrap()[0].starts_with("POST "));
        assert_eq!(
            journal.artifact_deliveries(&artifact).unwrap()[0]["status"],
            "prepared"
        );
    }
    #[tokio::test]
    async fn uncertain_delivery_reconciles_after_midnight_without_a_new_send() {
        let timestamp = researchops::engine::now() - 86400;
        let date = researchops::execution::kst_date(timestamp);
        let (_dir, journal, archive, artifact, run) = fixture_at(false, &date);
        let a = journal.artifact(&artifact).unwrap();
        let html = a["html"].as_str().unwrap();
        let plain = a["plain"].as_str().unwrap();
        let duplicate = researchops::job_research::delivery::delivery_key(
            "sender@example.org",
            &archive.profile.allowed_recipients,
            &date,
            html,
            plain,
        );
        let intent = journal.prepare_delivery(&artifact, &duplicate).unwrap();
        let intent_id = intent["id"].as_str().unwrap();
        journal.claim_delivery(intent_id).unwrap();
        journal
            .delivery_event(
                intent_id,
                "sent_unconfirmed",
                &json!({"code":"lost_response_before_midnight"}),
            )
            .unwrap();
        // Current rankings have changed too; recovery verifies the historical sent body.
        archive.changed.store(true, Ordering::SeqCst);
        let raw = URL_SAFE_NO_PAD.encode(
            mime(
                "sender@example.org",
                &archive.profile.allowed_recipients,
                &format!("일자리 리서치 · {date}"),
                html,
                plain,
            )
            .unwrap(),
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            for _ in 0..3 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                assert!(first.starts_with("GET "), "recovery must not resend");
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                }
                let value = if first.contains("/messages/msgold") {
                    json!({"id":"msgold","labelIds":["SENT"],"internalDate":(timestamp*1000).to_string(),"raw":raw})
                } else {
                    json!({"messages":[{"id":"msgold"}]})
                };
                let text = value.to_string();
                write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",text.len(),text).unwrap();
            }
        });
        let mut gmail = Gmail::from_fixture(&base, "sender@example.org").unwrap();
        let result = deliver(&archive, &journal, &mut gmail, &artifact)
            .await
            .unwrap();
        assert_eq!(result["status"], "verified");
        assert_eq!(journal.detail(&run).unwrap()["status"], "COMPLETE");
        thread.join().unwrap();
    }
    #[tokio::test]
    async fn identical_report_from_another_sender_cannot_reuse_a_verified_intent() {
        let (_dir, journal, mut archive, artifact, _) = fixture(false);
        let a = journal.artifact(&artifact).unwrap();
        let date = researchops::execution::kst_date(researchops::engine::now());
        let key = researchops::job_research::delivery::delivery_key(
            "sender@example.org",
            &archive.profile.allowed_recipients,
            &date,
            a["html"].as_str().unwrap(),
            a["plain"].as_str().unwrap(),
        );
        let original = journal.prepare_delivery(&artifact, &key).unwrap();
        journal
            .delivery_event(
                original["id"].as_str().unwrap(),
                "verified",
                &json!({"message_id":"from-account-a"}),
            )
            .unwrap();
        archive.profile.allowed_sender = "other@example.org".into();
        let (base, requests, thread) = server(2);
        let mut gmail = Gmail::from_fixture(&base, "other@example.org").unwrap();
        let result = deliver(&archive, &journal, &mut gmail, &artifact)
            .await
            .unwrap();
        assert_ne!(result["id"], original["id"]);
        assert_eq!(result["status"], "sent_unconfirmed");
        thread.join().unwrap();
        assert_eq!(
            requests
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.starts_with("POST "))
                .count(),
            1
        );
    }
    #[tokio::test]
    async fn missing_market_snapshot_proof_blocks_a_new_send() {
        let (_dir, journal, archive, artifact, run) = fixture(false);
        let a = journal.artifact(&artifact).unwrap();
        let unproven = journal
            .save_artifact(ArtifactRecord {
                run: &run,
                input_hash: "unproven",
                template_hash: a["template_hash"].as_str().unwrap(),
                html: a["html"].as_str().unwrap(),
                plain: a["plain"].as_str().unwrap(),
                manifest: &a["manifest"],
                gates: &json!({"ready":true,"ranking_sha256":researchops::engine::hash("[]")}),
            })
            .unwrap();
        let mut gmail = Gmail::from_fixture("http://127.0.0.1:9", "sender@example.org").unwrap();
        let error = deliver(&archive, &journal, &mut gmail, &unproven)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("market observation proof"));
        assert!(journal.artifact_deliveries(&unproven).unwrap().is_empty());
    }
}
