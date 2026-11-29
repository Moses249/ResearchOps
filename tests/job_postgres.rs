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
    CREATE TABLE {s}.batches(batch_id text PRIMARY KEY,country text NOT NULL,payload jsonb NOT NULL);
    CREATE TABLE {s}.verification_queue(country text,job_key text,lease_token uuid,lease_until timestamptz,state text,evidence_batch_id text,PRIMARY KEY(country,job_key));
    CREATE FUNCTION {s}.append_batch(country text,payload jsonb) RETURNS text LANGUAGE plpgsql AS $fn$
    DECLARE bid text; BEGIN bid:=md5(random()::text); INSERT INTO {s}.batches VALUES(bid,country,payload); RETURN bid; END $fn$;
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
    sqlx::raw_sql(&format!("DROP SCHEMA {s} CASCADE"))
        .execute(&pool)
        .await
        .unwrap();
}
