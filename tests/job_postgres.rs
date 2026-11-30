//! Minimal stub functions verify client transaction semantics, not production function certification.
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
    CREATE TABLE {s}.candidate_scores(run_id text,country text,job_key text,source_batch_id text,assessed_at timestamptz,scope_eligible boolean,entry_eligible boolean,eligibility text,grade text,application_status text,evidence_date date,evidence_urls jsonb,evidence_detail text,requirements_detail text,exclusion_reason text,technical int,qualification int,career int,brand_or_region int,conditions int,fit_score int GENERATED ALWAYS AS(technical+qualification+career+brand_or_region+conditions) STORED,kr_work_track text,remote_scope text,remote_korea_status text,remote_evidence text,company text,title text,location text,known_deadline timestamptz,PRIMARY KEY(run_id,country,job_key));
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
