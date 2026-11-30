//! Isolated native-contract integration plus stubs for injected transaction failures.
#![cfg(debug_assertions)]
use researchops::job_research::{postgres::Archive, profile::JobProfile, types::Country};
use serde_json::json;

#[tokio::test]
async fn isolated_postgres_rolls_back_rejected_finish_and_preserves_failure_observations() {
    let Ok(url) = std::env::var("JOB_RESEARCH_TEST_DATABASE_URL") else {
        eprintln!("isolated PostgreSQL test not run: JOB_RESEARCH_TEST_DATABASE_URL absent");
        return;
    };
    let parsed = reqwest::Url::parse(&url).unwrap();
    assert!(
        matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "::1")),
        "fixture database must be loopback"
    );
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    let schema = format!("fixture_jobs_{}", uuid::Uuid::new_v4().simple());
    let s = researchops::job_research::profile::quoted_schema(&schema).unwrap();
    let ddl = format!(
        r#"CREATE SCHEMA {s};
    CREATE TABLE {s}.batches(batch_id text PRIMARY KEY,country text NOT NULL,payload jsonb NOT NULL,checked_at timestamptz NOT NULL DEFAULT clock_timestamp());
    CREATE VIEW {s}.latest_candidate_observations AS SELECT DISTINCT ON(b.country,c->>'job_key') b.country,c->>'job_key' AS job_key,b.batch_id FROM {s}.batches b CROSS JOIN LATERAL jsonb_array_elements(coalesce(b.payload->'candidates','[]')) c ORDER BY b.country,c->>'job_key',b.checked_at DESC,b.batch_id DESC;
    CREATE TABLE {s}.candidate_scores(run_id text,country text,job_key text,source_batch_id text,assessed_at timestamptz,scope_eligible boolean,entry_eligible boolean,eligibility text,grade text,application_status text,evidence_date date,evidence_urls jsonb,evidence_detail text,requirements_detail text,exclusion_reason text,technical int,qualification int,career int,brand_or_region int,conditions int,fit_score int GENERATED ALWAYS AS(technical+qualification+career+brand_or_region+conditions) STORED,kr_work_track text,remote_scope text,remote_korea_status text,remote_evidence text,company text,title text,location text,known_deadline timestamptz,canonical_identity text,PRIMARY KEY(run_id,country,job_key));
    CREATE TABLE {s}.priority_verification_queue(run_id text,country text,job_key text,state text,attempted_at timestamptz,evidence text,linkedin_state text,linkedin_display text,linkedin_url text,linkedin_checked_at timestamptz);
    CREATE TABLE {s}.ranking_runs(run_id text PRIMARY KEY,model_version text NOT NULL,finalized_at timestamptz,mode text DEFAULT 'weekly',created_at timestamptz DEFAULT now());
    CREATE TABLE {s}.search_queue(country text,state text);
    CREATE TABLE {s}.omission_audit(country text,classification text);
    CREATE TABLE {s}.verification_queue(country text,job_key text,lease_token uuid,lease_until timestamptz,state text,evidence_batch_id text,PRIMARY KEY(country,job_key));
    CREATE FUNCTION {s}.append_batch(country text,payload jsonb) RETURNS text LANGUAGE plpgsql AS $fn$
    DECLARE bid text; BEGIN bid:=md5(random()::text); INSERT INTO {s}.batches(batch_id,country,payload) VALUES(bid,country,payload); RETURN bid; END $fn$;
    CREATE SEQUENCE {s}.retry_counter;
    CREATE FUNCTION {s}.transient_fixture() RETURNS int LANGUAGE plpgsql AS $fn$ BEGIN
      IF nextval('{s}.retry_counter')<=2 THEN RAISE EXCEPTION 'synthetic serialization retry' USING ERRCODE='40001'; END IF; RETURN 42;
    END $fn$;
    CREATE FUNCTION {s}.finish_verification(c text,k text,t uuid,b text,r text) RETURNS boolean LANGUAGE plpgsql AS $fn$
    DECLARE n int; BEGIN
      IF b IS NULL AND coalesce(r,'')='' THEN RAISE EXCEPTION 'failure reason required'; END IF;
      UPDATE {s}.verification_queue SET state=CASE WHEN b IS NULL THEN 'retry' ELSE 'verified' END,evidence_batch_id=b
      WHERE country=c AND job_key=k AND lease_token=t AND lease_until>now() AND state='leased';
      GET DIAGNOSTICS n=ROW_COUNT; RETURN n=1;
    END $fn$;"#
    );
    sqlx::raw_sql(&ddl).execute(&pool).await.unwrap();
    let profile:JobProfile=serde_json::from_value(json!({"id":"synthetic","version":"1","role":"kr_daily","project_ref":"synthetic","schema":schema,"contract":{"version":"v2.0","md5":format!("{:x}",md5::compute("synthetic execution"))},"template":{"version":"report-template-v2","md5":format!("{:x}",md5::compute("synthetic template"))},"sources":[],"target_roles":["Platform"],"excluded_employers":[],"personal_context":"Synthetic only","allowed_sender":"sender@example.org","allowed_recipients":["recipient@example.org"],"allow_operations":true,"allow_delivery":false})).unwrap();
    let archive = Archive::from_fixture(pool.clone(), &schema, profile).unwrap();
    let value: i32 = researchops::job_research::postgres::retry_sql(
        researchops::job_research::postgres::RetrySafety::RollbackOnly,
        || async {
            Ok(
                sqlx::query_scalar(&format!("SELECT {s}.transient_fixture()"))
                    .fetch_one(&pool)
                    .await?,
            )
        },
    )
    .await
    .unwrap();
    assert_eq!(value, 42);
    let token = uuid::Uuid::new_v4();
    sqlx::query(&format!("INSERT INTO {s}.verification_queue VALUES('KR','req',$1,now()+interval '5 minutes','leased',NULL)")).bind(token).execute(&pool).await.unwrap();
    assert!(archive
        .finish_verification(
            Country::KR,
            "req",
            uuid::Uuid::new_v4(),
            Some(json!({"observation":"must roll back"})),
            None
        )
        .await
        .is_err());
    let count: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {s}.batches"))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let batch = archive
        .finish_verification(
            Country::KR,
            "req",
            token,
            Some(json!({"observation":"actual partial body"})),
            Some("application could not be confirmed"),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        archive.batch_readback(&batch).await.unwrap()["observation"],
        "actual partial body"
    );
    let state: (String, Option<String>) = sqlx::query_as(&format!(
        "SELECT state,evidence_batch_id FROM {s}.verification_queue"
    ))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(state, ("retry".into(), None));
    assert!(archive.claim_verification(Country::CA).await.is_err());
    let market = researchops::job_research::coordinator::envelope(
        Vec::new(),
        json!({"synthetic_market":"actual fixture archive"}),
    );
    assert!(archive.market_record(&market).await.is_err());
    let mut weekly = archive.clone();
    weekly.profile.role = researchops::job_research::types::Role::Weekly;
    let market_batch = weekly.market_record(&market).await.unwrap();
    assert_eq!(weekly.batch_readback(&market_batch).await.unwrap(), market);
    assessment_provenance(&archive, &pool, &s).await;
    sqlx::raw_sql(&format!("DROP SCHEMA {s} CASCADE"))
        .execute(&pool)
        .await
        .unwrap();
}

async fn assessment_provenance(archive: &Archive, pool: &sqlx::PgPool, s: &str) {
    use researchops::job_research::{policy, postgres::AssessmentWrite, types::Assessment};
    let a:Assessment=serde_json::from_value(json!({"country":"KR","company":"Example","title":"Engineer","location":"Seoul","location_quote":"Seoul","supplemental_eligible":true,"known_deadline":null,"deadline_quote":null,"salary_quote":null,"scope_eligible":true,"entry_eligible":true,"remote_scope":null,"evidence_grade":"V1","eligibility":"meets","work_track":"local","remote_status":"unconfirmed","remote_evidence":"","scores":[30,20,18,8,8],"score_reasons":["Rust","Rust","Rust","Rust","Rust"],"official_body_observed":true,"application_verified":true,"corroborated_at":null,"evidence_url":"https://careers.example.org/req","quote":"Rust","exclusion_reason":null})).unwrap();
    let v = policy::assess(&a, "Rust", crate_now()).unwrap();
    sqlx::query(&format!(
        "INSERT INTO {s}.batches(batch_id,country,payload) VALUES('initial','KR',$1)"
    ))
    .bind(json!({"candidates":[{"job_key":"req"}]}))
    .execute(pool)
    .await
    .unwrap();
    sqlx::raw_sql(&format!("INSERT INTO {s}.candidate_scores(run_id,country,job_key,source_batch_id) VALUES('run','KR','req','initial'); INSERT INTO {s}.priority_verification_queue VALUES('run','KR','req','attempted',now(),'old evidence','visible','old display','https://example.org',now());")).execute(pool).await.unwrap();
    sqlx::raw_sql(&format!(
        "INSERT INTO {s}.ranking_runs(run_id,model_version,finalized_at) VALUES('run','legacy-model',NULL);"
    ))
    .execute(pool)
    .await
    .unwrap();
    archive.ensure_preparation_policy("run").await.unwrap();
    let observation = json!({"candidates":[{"job_key":"req","source_body":"Rust"}],"client_attempt_id":"assessment-fixture"});
    let write = AssessmentWrite {
        run: "run",
        key: "req",
        source_batch: "initial",
        assessment: &a,
        verdict: &v,
        observation: &observation,
        refresh: false,
    };
    let new = archive.save_assessment(write).await.unwrap().unwrap();
    assert_eq!(archive.batch_readback(&new).await.unwrap(), observation);
    let row: (String, i32, String) = sqlx::query_as(&format!(
        "SELECT source_batch_id,fit_score,company FROM {s}.candidate_scores WHERE job_key='req'"
    ))
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(row, (new.clone(), 84, "Example".into()));
    let priority: (String, String, Option<String>) = sqlx::query_as(&format!(
        "SELECT state,linkedin_state,linkedin_display FROM {s}.priority_verification_queue"
    ))
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(priority, ("pending".into(), "pending".into(), None));
    assert!(
        archive.save_assessment(write).await.unwrap().is_none(),
        "old source cannot overwrite refreshed assessment"
    );
    let mut bad = v.clone();
    bad.fit_score = 99;
    let changed = AssessmentWrite {
        source_batch: &new,
        verdict: &bad,
        refresh: true,
        ..write
    };
    assert!(archive.save_assessment(changed).await.is_err());
    let count: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM {s}.batches WHERE payload->>'client_attempt_id'='assessment-fixture'"
    ))
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        count, 1,
        "score disagreement rolls back observation append too"
    );
    let nonce = uuid::Uuid::new_v4().to_string();
    assert!(archive
        .recover_assessment_attempt(Country::KR, &nonce)
        .await
        .unwrap()
        .is_none());
    let late = json!({"candidates":[{"job_key":"req"}],"client_attempt_id":nonce});
    assert!(
        archive
            .save_assessment(AssessmentWrite {
                source_batch: &new,
                observation: &late,
                refresh: true,
                ..write
            })
            .await
            .unwrap()
            .is_none(),
        "a delayed cancelled transaction must never append"
    );
    let mut next = archive.clone();
    next.profile.personal_context = "New private criteria".into();
    next.policy_fingerprint = researchops::engine::hash("changed private criteria");
    next.ensure_preparation_policy("run").await.unwrap();
    let pending: bool = sqlx::query_scalar(&format!(
        "SELECT assessed_at IS NULL FROM {s}.candidate_scores WHERE job_key='req'"
    ))
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(
        pending,
        "changed criteria must invalidate old scores under the same preparation ID"
    );
    assert!(
        archive
            .save_assessment(AssessmentWrite {
                source_batch: &new,
                refresh: true,
                ..write
            })
            .await
            .is_err(),
        "an older policy cannot overwrite newer criteria"
    );
    for n in 0..25 {
        sqlx::query(&format!("INSERT INTO {s}.candidate_scores(run_id,country,job_key,source_batch_id) VALUES('run','CA',$1,'initial')")).bind(format!("ca-{n}")).execute(pool).await.unwrap();
    }
    let pending = archive.candidates("run").await.unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["country"], "KR");
    sqlx::raw_sql(&format!("UPDATE {s}.candidate_scores SET assessed_at=now() WHERE country='KR'; UPDATE {s}.verification_queue SET state='verified'; INSERT INTO {s}.omission_audit VALUES('KR','unknown');")).execute(pool).await.unwrap();
    assert!(
        !archive.daily_complete().await.unwrap(),
        "unknown audit causes cannot establish business completion"
    );
    sqlx::raw_sql(&format!(
        "UPDATE {s}.omission_audit SET classification='not_discovered'"
    ))
    .execute(pool)
    .await
    .unwrap();
    assert!(
        archive.daily_complete().await.unwrap(),
        "cleared KR work does not require CA daily assessments"
    );
}
fn crate_now() -> i64 {
    researchops::engine::now()
}

async fn native_fixture() -> Option<(Archive, sqlx::PgPool, String)> {
    let Ok(url) = std::env::var("JOB_RESEARCH_TEST_DATABASE_URL") else {
        eprintln!("native contract fixture not run: isolated PostgreSQL absent");
        return None;
    };
    assert!(matches!(
        reqwest::Url::parse(&url).unwrap().host_str(),
        Some("127.0.0.1" | "localhost" | "::1")
    ));
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(8)
        .connect(&url)
        .await
        .unwrap();
    let schema = format!("fixture_native_{}", uuid::Uuid::new_v4().simple());
    let ddl = include_str!("fixtures/job_research/native.sql").replace("__SCHEMA__", &schema);
    sqlx::raw_sql(&ddl).execute(&pool).await.unwrap();
    let body = format!("Synthetic execution xxxxxxxxxxxxxxxxxxxx {schema}");
    let template=json!({"version":"report-template-v2","section_order":researchops::job_research::policy::SECTION_ORDER,"frame":"<main>{{CONTENT}}</main>","h1":"<h1>{{TITLE}}</h1>","h2":"<h2>{{HEADING}}</h2>","paragraph":"<p>{{CONTENT}}</p>","normal_table":"<table>{{ROWS}}</table>","normal_td":"<td>{{CONTENT}}</td>","card":"<table data-top=\"{{ESCAPED_MANIFEST_JSON}}\"><tr><td><strong>{{RANK_COMPANY_TITLE}}</strong><div>{{REGION_WORK_TYPE_SCORE_GRADE_RECOMMENDATION}}</div><p>{{TECH_REQUIREMENTS_SALARY_IF_KNOWN}}</p><p>{{FIT_AND_BARRIERS}}</p><p>{{LINKEDIN_DISPLAY_AND_DATE}}</p><p>{{OFFICIAL_AND_LINKEDIN_LINKS}}</p></td></tr></table>"}).to_string();
    sqlx::query(&format!("INSERT INTO {schema}.execution_contracts(version,body) VALUES('v2.0',$1),('report-template-v2',$2)")).bind(&body).bind(&template).execute(&pool).await.unwrap();
    let profile:JobProfile=serde_json::from_value(json!({"id":"native-fixture","version":"1","role":"weekly","project_ref":"xxxxxxxxxxxxxxxxxxxx","schema":schema,"contract":{"version":"v2.0","md5":format!("{:x}",md5::compute(body))},"template":{"version":"report-template-v2","md5":format!("{:x}",md5::compute(template))},"sources":[],"target_roles":["Platform engineer"],"excluded_employers":[],"personal_context":"Synthetic Rust experience","canada_work_authorization_confirmed":true,"allowed_sender":"sender@example.org","allowed_recipients":["recipient@example.org"],"allow_operations":true,"allow_delivery":false})).unwrap();
    let archive = Archive::from_fixture(pool.clone(), &schema, profile).unwrap();
    assert_eq!(archive.preflight().await.unwrap()["verified"], true);
    Some((archive, pool, schema))
}
async fn drop_native(pool: &sqlx::PgPool, schema: &str) {
    assert!(schema.starts_with("fixture_native_"));
    let quoted = researchops::job_research::profile::quoted_schema(schema).unwrap();
    sqlx::raw_sql(&format!("DROP SCHEMA {quoted} CASCADE"))
        .execute(pool)
        .await
        .unwrap();
}
fn native_candidate(key: &str) -> serde_json::Value {
    json!({"job_key":key,"company":"Fixture Employer","title":format!("Platform Engineer {key}"),"region":"Seoul","direct_url":format!("https://careers.example.org/jobs/{key}"),"verification_status":"unconfirmed"})
}
fn native_manifest(key: &str) -> serde_json::Value {
    json!([{"item_id":key,"job_key":key,"title":format!("Platform Engineer {key}"),"url":format!("https://careers.example.org/jobs/{key}"),"disposition":"candidate","exclusion_reason":null}])
}

#[tokio::test]
async fn native_queue_contract_enforces_delay_leases_atomic_pages_and_verified_payload() {
    use researchops::job_research::{
        coordinator::{envelope, verification_candidate},
        policy,
        postgres::PageCommit,
        sources,
        types::*,
    };
    let Some((archive, pool, s)) = native_fixture().await else {
        return;
    };
    sqlx::raw_sql(&format!("INSERT INTO {s}.search_sources(source_id,country,weekday,lane,label,entry_point,entry_kind) VALUES('discovery','KR',0,'discovery','Synthetic discovery','https://careers.example.org/list','list'),('audit','KR',0,'audit','Synthetic independent audit','https://careers.example.org/independent','list');")).execute(&pool).await.unwrap();
    let today = researchops::execution::kst_date(crate_now());
    archive.start_daily("native-run", &today, 1).await.unwrap();
    assert!(
        archive
            .claim_search(Country::KR, "audit", Some("native-run"))
            .await
            .unwrap()
            .is_none(),
        "unattempted discovery delays audit for six hours"
    );
    sqlx::query(&format!(
        "UPDATE {s}.search_runs SET opened_at=now()-interval '7 hours'"
    ))
    .execute(&pool)
    .await
    .unwrap();
    let original = archive
        .claim_search(Country::KR, "discovery", Some("native-run"))
        .await
        .unwrap()
        .unwrap();
    assert!(
        archive
            .claim_search(Country::KR, "audit", Some("native-run"))
            .await
            .unwrap()
            .is_none(),
        "an active discovery lease still blocks audit after six hours"
    );
    let task = original["task_id"].as_i64().unwrap();
    sqlx::query(&format!(
        "UPDATE {s}.search_queue SET lease_until=now()-interval '1 second' WHERE task_id=$1"
    ))
    .bind(task)
    .execute(&pool)
    .await
    .unwrap();
    let audit = archive
        .claim_search(Country::KR, "audit", Some("native-run"))
        .await
        .unwrap()
        .unwrap();
    let reclaimed = archive
        .claim_search(Country::KR, "discovery", Some("native-run"))
        .await
        .unwrap()
        .unwrap();
    assert_ne!(original["lease_token"], reclaimed["lease_token"]);
    let payload = envelope(vec![native_candidate("a")], json!({"synthetic":true}));
    let page = PageCommit {
        country: Country::KR,
        task,
        token: uuid::Uuid::parse_str(reclaimed["lease_token"].as_str().unwrap()).unwrap(),
        items: native_manifest("a"),
        observed: 1,
        next: Some("https://careers.example.org/list?page=2"),
        terminal: None,
        payload: payload.clone(),
    };
    let stale = PageCommit {
        token: uuid::Uuid::parse_str(original["lease_token"].as_str().unwrap()).unwrap(),
        ..page.clone()
    };
    assert!(archive.commit_page(stale).await.is_err());
    let mismatched = PageCommit {
        items: native_manifest("missing-from-archive"),
        ..page.clone()
    };
    assert!(archive.commit_page(mismatched).await.is_err());
    let count: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {s}.batches"))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0, "rejected checkpoint rolls back append");
    let batch = archive.commit_page(page.clone()).await.unwrap();
    assert_eq!(
        archive.commit_page(page.clone()).await.unwrap(),
        batch,
        "lost response uses native idempotent readback"
    );
    assert!(
        archive
            .commit_page(PageCommit {
                payload: envelope(vec![native_candidate("a")], json!({"changed":true})),
                ..page
            })
            .await
            .is_err(),
        "different replay cannot replace the committed page"
    );
    let actual = archive.batch_readback(&batch).await.unwrap();
    assert_eq!(actual["candidates"], payload["candidates"]);
    assert_eq!(actual["manifest_items"], native_manifest("a"));
    let next = archive
        .claim_search(Country::KR, "discovery", Some("native-run"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(next["cursor"], "https://careers.example.org/list?page=2");
    archive
        .commit_page(PageCommit {
            country: Country::KR,
            task: next["task_id"].as_i64().unwrap(),
            token: uuid::Uuid::parse_str(next["lease_token"].as_str().unwrap()).unwrap(),
            items: json!([]),
            observed: 0,
            next: None,
            terminal: Some("Synthetic fixture's observed final page"),
            payload: envelope(Vec::new(), json!({"synthetic":true})),
        })
        .await
        .unwrap();
    archive
        .commit_page(PageCommit {
            country: Country::KR,
            task: audit["task_id"].as_i64().unwrap(),
            token: uuid::Uuid::parse_str(audit["lease_token"].as_str().unwrap()).unwrap(),
            items: native_manifest("audit-only"),
            observed: 1,
            next: None,
            terminal: Some("Synthetic independent page end"),
            payload: envelope(
                vec![native_candidate("audit-only")],
                json!({"synthetic":true}),
            ),
        })
        .await
        .unwrap();
    let audit_history = archive
        .audit_history("native-run", "audit-only")
        .await
        .unwrap();
    assert_eq!(audit_history["discovery_complete"], true);
    assert_eq!(policy::audit_classification(&audit_history), "unknown");
    let unknown: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM {s}.omission_audit WHERE classification='unknown'"
    ))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(unknown, 1);
    let (one, two) = tokio::join!(
        archive.claim_verification(Country::KR),
        archive.claim_verification(Country::KR)
    );
    let one = one.unwrap().unwrap();
    let two = two.unwrap().unwrap();
    assert_ne!(
        one["job_key"], two["job_key"],
        "concurrent workers cannot claim the same job"
    );
    let key = one["job_key"].as_str().unwrap();
    let url = format!("https://careers.example.org/jobs/{key}");
    let a = fixture_assessment(Country::KR, &url, WorkTrack::Local);
    let html="<body>Fixture Employer Platform Engineer Seoul Rust experience<form>Apply<input type='email'></form></body>";
    let body = sources::body_text(html);
    let application = sources::observe_application(html, &url, &["careers.example.org".into()])
        .await
        .unwrap()
        .unwrap();
    let verdict = policy::assess(&a, &body, crate_now()).unwrap();
    let candidate = verification_candidate(
        key,
        &a,
        &verdict,
        &json!({"url":url,"body":body,"sha256":researchops::engine::hash(html),"checked_at":chrono::Utc::now().to_rfc3339()}),
        Some(&application),
        None,
        &[],
    );
    assert_eq!(candidate["verification_status"], "verified");
    assert_eq!(candidate["application_status"], "active");
    let token = uuid::Uuid::parse_str(one["lease_token"].as_str().unwrap()).unwrap();
    let verified = archive
        .finish_verification(
            Country::KR,
            key,
            token,
            Some(envelope(vec![candidate], json!({"synthetic":true}))),
            None,
        )
        .await
        .unwrap()
        .unwrap();
    let state: (String, String) = sqlx::query_as(&format!(
        "SELECT state,evidence_batch_id FROM {s}.verification_queue WHERE job_key=$1"
    ))
    .bind(key)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(state, ("verified".into(), verified));
    let daily = archive.for_role(Role::KrDaily).unwrap();
    assert!(daily.claim_verification(Country::CA).await.is_err());
    assert!(archive.snapshot().await.unwrap()["audit"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["classification"] == "unknown"));
    drop_native(&pool, &s).await;
}

fn fixture_assessment(
    country: researchops::job_research::types::Country,
    url: &str,
    track: researchops::job_research::types::WorkTrack,
) -> researchops::job_research::types::Assessment {
    use researchops::job_research::types::*;
    Assessment {
        country,
        company: "Fixture Employer".into(),
        title: "Platform Engineer".into(),
        location: if country == Country::KR {
            "Seoul"
        } else {
            "Toronto"
        }
        .into(),
        location_quote: if country == Country::KR {
            "Seoul"
        } else {
            "Toronto"
        }
        .into(),
        supplemental_eligible: true,
        known_deadline: None,
        deadline_quote: None,
        salary_quote: None,
        keywords: ["Rust".into(), "experience".into()],
        decisive_requirement: "Rust experience".into(),
        scope_eligible: true,
        entry_eligible: true,
        remote_scope: if track == WorkTrack::Remote {
            Some("Korea".into())
        } else {
            None
        },
        evidence_grade: EvidenceGrade::V1,
        eligibility: Eligibility::Meets,
        work_track: track,
        remote_status: if track == WorkTrack::Remote {
            RemoteStatus::Confirmed
        } else {
            RemoteStatus::Unconfirmed
        },
        remote_evidence: if track == WorkTrack::Remote {
            "Korea residence allowed".into()
        } else {
            String::new()
        },
        scores: if country == Country::KR {
            [30, 20, 18, 8, 8]
        } else {
            [30, 25, 12, 4, 12]
        },
        score_reasons: std::array::from_fn(|_| "Rust experience".into()),
        official_body_observed: true,
        application_verified: true,
        corroborated_at: None,
        evidence_url: url.into(),
        quote: "Rust experience".into(),
        exclusion_reason: None,
    }
}

#[tokio::test]
async fn native_weekly_ranking_requires_current_assessments_priorities_and_exact_manifest() {
    use researchops::job_research::{
        policy,
        postgres::{AssessmentWrite, PriorityObservation},
        types::*,
    };
    let Some((archive, pool, s)) = native_fixture().await else {
        return;
    };
    let today = researchops::execution::kst_date(crate_now());
    let mut jobs = Vec::new();
    for (country, track, prefix, count) in [
        (Country::KR, WorkTrack::Local, "local", 12),
        (Country::KR, WorkTrack::Remote, "remote", 11),
        (Country::CA, WorkTrack::Local, "ca", 7),
    ] {
        for i in 0..count {
            let key = format!("{prefix}-{i:02}");
            // Two independently discovered URLs refer to exactly the same requisition.
            let url = if prefix == "local" && i == 0 {
                "https://jobs.lever.co/fixture/69d81331-57ec-4a83-9b4a-0ecdefbcfed3".to_string()
            } else if prefix == "local" && i == 11 {
                "https://jobs.lever.co/fixture/69d81331-57ec-4a83-9b4a-0ecdefbcfed3/apply?utm_source=other".to_string()
            } else {
                format!("https://careers.example.org/jobs/{key}")
            };
            let mut candidate = native_candidate(&key);
            candidate["direct_url"] = json!(url);
            let batch: String = sqlx::query_scalar(&format!("SELECT {s}.append_batch($1,$2)"))
                .bind(country.as_str())
                .bind(researchops::job_research::coordinator::envelope(
                    vec![candidate],
                    json!({"synthetic":true}),
                ))
                .fetch_one(&pool)
                .await
                .unwrap();
            jobs.push((country, track, key, url, batch));
        }
    }
    assert_eq!(archive.seed("weekly-native", &today).await.unwrap(), 30);
    assert!(
        archive.seed("weekly-native", "2000-01-01").await.is_err(),
        "recovery must not replace the preparation date"
    );
    archive
        .ensure_preparation_policy("weekly-native")
        .await
        .unwrap();
    assert!(
        archive.finalize("weekly-native").await.is_err(),
        "unassessed candidates must block finalization"
    );
    for (country, track, key, url, batch) in &jobs {
        let a = fixture_assessment(*country, url, *track);
        let v = policy::assess(
            &a,
            "Rust experience Seoul Toronto Korea residence allowed",
            crate_now(),
        )
        .unwrap();
        let observation = json!({"schema_version":3,"pending_queue":[],"search_log":[],"statistics":{},"candidates":[{"job_key":key,"company":a.company,"title":a.title,"region":a.location,"direct_url":url,"source_body":"Rust experience Seoul Toronto Korea residence allowed"}],"client_attempt_id":format!("native-{key}")});
        archive
            .save_assessment(AssessmentWrite {
                run: "weekly-native",
                key,
                source_batch: batch,
                assessment: &a,
                verdict: &v,
                observation: &observation,
                refresh: false,
            })
            .await
            .unwrap()
            .unwrap();
    }
    assert!(
        archive.finalize("weekly-native").await.is_err(),
        "an independent remote search is mandatory"
    );
    archive.record_weekly_search("weekly-native",&json!({"scope":"KR_REMOTE","method":"synthetic independent official ATS response","result":"eleven synthetic remote postings archived"})).await.unwrap();
    assert!(
        archive.finalize("weekly-native").await.is_err(),
        "LinkedIn and priority checks cannot be skipped"
    );
    loop {
        let priorities = archive.priorities("weekly-native").await.unwrap();
        if priorities.is_empty() {
            break;
        }
        for row in priorities {
            let country = if row["country"] == "KR" {
                Country::KR
            } else {
                Country::CA
            };
            archive
                .record_priority(
                    "weekly-native",
                    country,
                    row["job_key"].as_str().unwrap(),
                    PriorityObservation {
                        evidence: "Synthetic fixture application observed",
                        linkedin_state: "unavailable",
                        linkedin_url: None,
                        display: None,
                    },
                )
                .await
                .unwrap();
        }
    }
    let rankings = archive.finalize("weekly-native").await.unwrap();
    let rows = rankings.as_array().unwrap();
    assert_eq!(rows.len(), 26);
    for (section, count) in [
        ("KR_TOP", 10),
        ("KR_REMOTE", 10),
        ("CA_BEST", 3),
        ("CA_ENTRY", 3),
    ] {
        assert_eq!(
            rows.iter().filter(|r| r["section"] == section).count(),
            count
        );
    }
    assert_eq!(
        rows.iter()
            .filter(|r| r["job_key"] == "local-00" || r["job_key"] == "local-11")
            .count(),
        1,
        "tracking aliases must occupy one rank"
    );
    let ca: std::collections::HashSet<_> = rows
        .iter()
        .filter(|r| r["country"] == "CA")
        .map(|r| r["job_key"].as_str().unwrap())
        .collect();
    assert_eq!(
        ca.len(),
        6,
        "Canadian entry and best lists must be disjoint"
    );
    assert_eq!(
        archive.ranking_status("weekly-native").await.unwrap()["coverage_status"],
        "full_assessment"
    );
    let top:Vec<_>=rows.iter().map(|r|json!({"section":r["section"],"rank":r["rank"],"job_key":r["job_key"],"fit_score":r["fit_score"],"grade":r["grade"],"recommendation":r["recommendation"]})).collect();
    let manifest = json!({"section_order":policy::SECTION_ORDER,"directions":["📈 Synthetic Korea","➡️ Synthetic Canada","📉 Synthetic local","❔ Synthetic remote"],"top_cards":top});
    assert!(archive
        .validate_manifest("weekly-native", &manifest)
        .await
        .unwrap());
    let mut tampered = manifest.clone();
    tampered["top_cards"][0]["fit_score"] = json!(1);
    assert!(archive
        .validate_manifest("weekly-native", &tampered)
        .await
        .is_err());
    let mut tampered = manifest.clone();
    tampered["section_order"] = json!(["1", "2"]);
    assert!(archive
        .validate_manifest("weekly-native", &tampered)
        .await
        .is_err());
    let changed = researchops::job_research::coordinator::envelope(
        vec![native_candidate("local-00")],
        json!({"synthetic":true}),
    );
    let _: String = sqlx::query_scalar(&format!("SELECT {s}.append_batch('KR',$1)"))
        .bind(changed)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        archive
            .validate_manifest("weekly-native", &manifest)
            .await
            .is_err(),
        "new source observations invalidate an already finalized report"
    );
    drop_native(&pool, &s).await;
}

#[tokio::test]
async fn native_partial_pages_preserve_observations_without_claiming_completion() {
    use researchops::job_research::coordinator::envelope;
    let Some((archive, pool, s)) = native_fixture().await else {
        return;
    };
    sqlx::query(&format!("INSERT INTO {s}.search_sources(source_id,country,weekday,lane,label,entry_point,entry_kind) VALUES('partial','KR',0,'discovery','Synthetic partial','https://careers.example.org/list','list')")).execute(&pool).await.unwrap();
    let today = researchops::execution::kst_date(crate_now());
    archive
        .start_daily("partial-native", &today, 1)
        .await
        .unwrap();
    let task = archive
        .claim_search(Country::KR, "discovery", Some("partial-native"))
        .await
        .unwrap()
        .unwrap();
    let id = task["task_id"].as_i64().unwrap();
    let token = uuid::Uuid::parse_str(task["lease_token"].as_str().unwrap()).unwrap();
    let payload = envelope(
        vec![native_candidate("partial-job")],
        json!({"synthetic":"truncated actual response"}),
    );
    let batch = archive
        .partial_search(
            id,
            token,
            &native_manifest("partial-job"),
            "No terminal page evidence",
            &payload,
        )
        .await
        .unwrap();
    assert_eq!(
        archive.batch_readback(&batch).await.unwrap()["candidates"],
        payload["candidates"]
    );
    let state: String = sqlx::query_scalar(&format!(
        "SELECT state FROM {s}.search_queue WHERE task_id=$1"
    ))
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_ne!(state, "done");
    let manifest: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {s}.discovery_manifest"))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        manifest, 0,
        "partial observations cannot establish page completeness"
    );
    let queued: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM {s}.verification_queue WHERE job_key='partial-job'"
    ))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(queued, 1, "partial candidate remains verifiable");
    assert!(archive
        .partial_search(
            id,
            token,
            &native_manifest("partial-job"),
            "stale replay",
            &payload
        )
        .await
        .is_err());
    drop_native(&pool, &s).await;
}
