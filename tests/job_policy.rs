use researchops::job_research::{
    policy::*,
    profile::{quoted_schema, Pin},
    types::*,
};
#[test]
fn canonical_urls_remove_attribution_without_merging_requisitions() {
    let clean = "https://careers.example.org/jobs?jobId=42&team=infra";
    assert_eq!(
        canonical_job_identity(
            "https://CAREERS.example.org/jobs?utm_source=mail&team=infra&jobId=42#apply"
        )
        .unwrap(),
        clean
    );
    assert_ne!(
        canonical_job_identity(clean).unwrap(),
        canonical_job_identity("https://careers.example.org/jobs?jobId=43&team=infra").unwrap()
    );
    assert!(canonical_job_identity("http://example.org/job").is_err());
    let lever = "https://jobs.lever.co/fixture/69d81331-57ec-4a83-9b4a-0ecdefbcfed3";
    assert_eq!(
        canonical_job_identity(lever).unwrap(),
        canonical_job_identity(&format!("{lever}/apply?lever-source=mail")).unwrap()
    );
    assert_ne!(
        canonical_job_identity(lever).unwrap(),
        canonical_job_identity(&lever.replace("fixture/", "another/")).unwrap()
    );
    assert_eq!(
        canonical_job_identity("https://boards.greenhouse.io/fixture/jobs/123").unwrap(),
        canonical_job_identity("https://job-boards.greenhouse.io/fixture/jobs/123?gh_src=mail")
            .unwrap()
    );
    assert_ne!(
        canonical_job_identity("https://boards.greenhouse.io/fixture/jobs/123").unwrap(),
        canonical_job_identity("https://boards.greenhouse.io/fixture/jobs/124").unwrap()
    );
}
#[test]
fn discovery_hosts_do_not_automatically_become_official_evidence() {
    let profile: researchops::job_research::profile::JobProfile = serde_json::from_str(
        include_str!("../docs/integrations/job-profile.example.json"),
    )
    .unwrap();
    assert!(profile.is_official_job_host("careers.example.org"));
    assert!(profile.is_official_job_host("jobs.lever.co"));
    assert!(!profile.is_official_job_host("www.linkedin.com"));
    assert!(!profile.is_official_job_host("careers.example.org.attacker.example"));
    assert!(!profile.is_official_job_host("subdomain.careers.example.org"));
}
fn assessment() -> Assessment {
    Assessment {
        country: Country::KR,
        company: "Example employer".into(),
        title: "Platform engineer".into(),
        location: "Seoul".into(),
        location_quote: "Seoul".into(),
        supplemental_eligible: true,
        known_deadline: None,
        deadline_quote: None,
        salary_quote: None,
        keywords: ["Rust".into(), "experience".into()],
        decisive_requirement: "Rust experience".into(),
        scope_eligible: true,
        entry_eligible: true,
        remote_scope: None,
        evidence_grade: EvidenceGrade::V1,
        eligibility: Eligibility::Meets,
        work_track: WorkTrack::Local,
        remote_status: RemoteStatus::Unconfirmed,
        remote_evidence: String::new(),
        scores: [30, 20, 18, 8, 8],
        score_reasons: std::array::from_fn(|_| "Rust experience".into()),
        official_body_observed: true,
        application_verified: true,
        corroborated_at: None,
        evidence_url: "https://careers.example.org/job/123".into(),
        quote: "Rust experience".into(),
        exclusion_reason: None,
    }
}
#[test]
fn role_and_pin_boundaries() {
    assert!(authorize(Role::KrDaily, Country::CA, Operation::Verify).is_err());
    assert!(authorize(Role::KrDaily, Country::KR, Operation::Finalize).is_err());
    assert!(authorize(Role::KrDaily, Country::KR, Operation::Discover).is_ok());
    assert!(authorize(Role::Weekly, Country::CA, Operation::Verify).is_ok());
    let p = Pin {
        version: "v2.0".into(),
        md5: format!("{:x}", md5::compute("body")),
    };
    assert!(p.verify("body").is_ok());
    assert!(p.verify("tampered").is_err());
    for s in ["public", "a;DROP TABLE x", "a.b", "\"x\"", ""] {
        assert!(quoted_schema(s).is_err());
    }
    assert_eq!(quoted_schema("private_jobs").unwrap(), "\"private_jobs\"");
}
#[test]
fn native_adapter_kinds_map_to_the_existing_registry_contract() {
    use researchops::job_research::profile::SourceDefinition;
    use serde_json::json;
    for (adapter, registry) in [
        ("brave_query", "query"),
        ("lever_api", "list"),
        ("greenhouse_api", "list"),
        ("html", "list"),
    ] {
        let source:SourceDefinition=serde_json::from_value(json!({"id":"synthetic","country":"KR","weekday":0,"lane":"discovery","label":"Synthetic","entry_point":"https://careers.example.org/list","entry_kind":adapter,"allowed_hosts":["careers.example.org"]})).unwrap();
        assert_eq!(source.registry_kind().unwrap(), registry);
    }
}
#[test]
fn evidence_is_distinct_from_fit_and_residence() {
    let mut a = assessment();
    let v = assess(&a, "Rust experience", 2_000_000).unwrap();
    assert_eq!(v.fit_band, "A");
    assert_eq!(v.recommendation, "confirmed");
    a.work_track = WorkTrack::Remote;
    assert_eq!(
        assess(&a, "Rust experience", 2_000_000)
            .unwrap()
            .recommendation,
        "waiting"
    );
    a.remote_status = RemoteStatus::Confirmed;
    assert!(assess(&a, "Rust experience", 2_000_000).is_err());
    a.remote_evidence = "Korea residence allowed".into();
    a.remote_scope = Some("Korea".into());
    assert!(assess(&a, "Rust experience; Korea residence allowed", 2_000_000).is_ok());
    a.application_verified = false;
    assert!(assess(&a, "Rust experience", 2_000_000).is_err());
}
#[test]
fn excluded_remote_residence_is_not_an_unknown_waiting_candidate() {
    let mut a = assessment();
    a.work_track = WorkTrack::Remote;
    a.remote_status = RemoteStatus::Ineligible;
    assert!(assess(&a, "Rust experience", 2_000_000).is_err());
    a.remote_evidence = "US residents only".into();
    let v = assess(&a, "Rust experience; US residents only", 2_000_000).unwrap();
    assert_eq!(v.recommendation, "excluded");
    assert!(!v.waiting);
}
#[test]
fn audit_causes_require_observed_history_and_completed_discovery() {
    use serde_json::json;
    assert_eq!(
        audit_classification(
            &json!({"discovery_complete":false,"prior_manifest":{"disposition":"candidate"},"verification":{"state":"pending"}})
        ),
        "unknown"
    );
    assert_eq!(
        audit_classification(&json!({"discovery_complete":true,"prior_manifest":null})),
        "unknown"
    );
    assert_eq!(
        audit_classification(
            &json!({"discovery_complete":true,"prior_manifest":{"disposition":"candidate"},"verification":{"state":"pending"}})
        ),
        "discovered_not_verified"
    );
    assert_eq!(
        audit_classification(
            &json!({"discovery_complete":true,"prior_manifest":{"disposition":"candidate"},"verification":{"state":"verified"}})
        ),
        "not_discovered"
    );
    assert_eq!(
        audit_classification(
            &json!({"discovery_complete":true,"prior_manifest":{"disposition":"excluded"}})
        ),
        "unknown"
    );
}
#[test]
fn corroboration_score_and_quote_boundaries() {
    let mut a = assessment();
    a.evidence_grade = EvidenceGrade::V2;
    a.corroborated_at = Some(2_000_000 - 14 * 86400);
    assert_eq!(
        assess(&a, "Rust experience", 2_000_000)
            .unwrap()
            .recommendation,
        "conditional"
    );
    a.corroborated_at = Some(2_000_000 - 14 * 86400 - 1);
    assert!(assess(&a, "Rust experience", 2_000_000).is_err());
    a.evidence_grade = EvidenceGrade::V4;
    a.scores[0] = 36;
    assert!(assess(&a, "Rust experience", 2_000_000).is_err());
    a.scores[0] = 19;
    assert_eq!(
        assess(&a, "Rust experience", 2_000_000)
            .unwrap()
            .recommendation,
        "excluded"
    );
    assert!(assess(&a, "unrelated document", 2_000_000).is_err());
}
#[test]
fn recovery_does_not_replace_seed_date() {
    assert!(!report_date_gate("2026-11-27", "2026-11-29", "2026-11-29").passed);
    assert!(report_date_gate("2026-11-29", "2026-11-29", "2026-11-29").passed);
    assert_eq!((0..5).filter(|n| prefer_today(*n)).count(), 3);
}
#[test]
fn empty_lane_does_not_end_other_eligible_work() {
    let mut lanes = LaneRotation::default();
    assert!(!lanes.observe(0, false));
    assert!(!lanes.observe(1, false));
    assert!(!lanes.observe(2, true));
    assert!(!lanes.observe(3, false));
    assert!(!lanes.observe(0, false));
    assert!(!lanes.observe(1, false));
    assert!(lanes.observe(2, false));
}
