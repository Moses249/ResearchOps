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
