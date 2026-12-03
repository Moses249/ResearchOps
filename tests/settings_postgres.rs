//! Real isolated PostgreSQL, using a non-superuser role and the operational local migration.
use anyhow::Result;
use researchops::{
    job_research::{
        postgres::Archive,
        profile::{DatabaseConfig, JobProfile},
    },
    settings::{
        crypto::MasterKey,
        keys::KeyLocation,
        local,
        postgres::{self, SettingsStore},
        service::{SavedConnections, SettingsService},
        types::{DatabaseBackend, EncryptionContext, Identity},
    },
};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn actual_local_archive_and_encrypted_store_restore_without_superuser() -> Result<()> {
    let Ok(url) = std::env::var("JOB_RESEARCH_TEST_DATABASE_URL") else {
        eprintln!("PostgreSQL settings test not executed: database URL absent");
        return Ok(());
    };
    let mut parsed = reqwest::Url::parse(&url)?;
    assert!(matches!(
        parsed.host_str(),
        Some("127.0.0.1" | "localhost" | "::1")
    ));
    let admin = sqlx::PgPool::connect(&url).await?;
    let scope = format!("fixture_settings_{}", Uuid::new_v4().simple());
    sqlx::query(&format!(
        "CREATE ROLE {scope} LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD 'fixture-only'"
    ))
    .execute(&admin)
    .await?;
    sqlx::query(&format!("CREATE DATABASE {scope} OWNER {scope}"))
        .execute(&admin)
        .await?;
    parsed.set_username(&scope).unwrap();
    parsed.set_password(Some("fixture-only")).unwrap();
    parsed.set_path(&scope);
    let config = DatabaseConfig {
        url: parsed.into(),
        schema: "research_archive".into(),
        root_certificate: None,
        backend: DatabaseBackend::Local,
        workspace_id: Some(Uuid::new_v4()),
    };
    let result = exercise(config).await;
    sqlx::query(&format!("DROP DATABASE {scope} WITH (FORCE)"))
        .execute(&admin)
        .await?;
    sqlx::query(&format!("DROP ROLE {scope}"))
        .execute(&admin)
        .await?;
    result
}
async fn exercise(config: DatabaseConfig) -> Result<()> {
    let source: JobProfile = serde_json::from_value(
        json!({"id":"synthetic","version":"1","role":"weekly","project_ref":"xxxxxxxxxxxxxxxxxxxx","schema":"research_archive","contract":{"version":"v2.0","md5":"00000000000000000000000000000000"},"template":{"version":"report-template-v2","md5":"00000000000000000000000000000000"},"sources":[],"target_roles":["Rust engineer"],"excluded_employers":[],"personal_context":"private-profile-canary","allowed_sender":"sender@example.org","allowed_recipients":[],"allow_operations":true,"allow_delivery":false}),
    )?;
    let profile = local::initialize(&config, &source).await?;
    assert_ne!(profile.project_ref, source.project_ref);
    let archive = Archive::connect(&config, profile.clone()).await?;
    archive.preflight().await?;
    // Initialization is repeatable only for the exact original identity and pins.
    local::initialize(&config, &source).await?;
    let mut other = config.clone();
    other.workspace_id = Some(Uuid::new_v4());
    assert!(local::initialize(&other, &source).await.is_err());
    let pool = postgres::connect(&config, &profile.project_ref).await?;
    let store = SettingsStore::new(pool.clone());
    store.verify().await?;
    let key = MasterKey::generate()?;
    let identity = Identity {
        backend: DatabaseBackend::Local,
        workspace_id: Uuid::new_v4(),
    };
    let context = EncryptionContext::new(identity.clone(), "connections");
    let encrypted = key.seal(&context, b"private-secret-canary")?;
    let attempt = Uuid::new_v4();
    assert_eq!(store.save(&identity, 0, attempt, &encrypted).await?, 1);
    assert_eq!(store.save(&identity, 0, attempt, &encrypted).await?, 1);
    let next = key.seal(&context, b"next-private-canary")?;
    assert!(store
        .save(&identity, 0, Uuid::new_v4(), &next)
        .await
        .is_err());
    assert!(store.save(&identity, 1, attempt, &next).await.is_err());
    assert_eq!(store.save(&identity, 1, Uuid::new_v4(), &next).await?, 2);
    assert!(
        store.save(&identity, 0, attempt, &encrypted).await.is_err(),
        "a lost response cannot activate an older superseded snapshot"
    );
    let (_, readback) = store.read(&identity).await?.unwrap();
    assert_eq!(&*key.open(&context, &readback)?, b"next-private-canary");
    let dir = tempfile::tempdir()?;
    let journal = dir.path().join("app.db");
    let keys = KeyLocation::File(dir.path().join("key-volume/master.key"));
    let mut service = SettingsService::with_key(&journal, keys.clone());
    let saved = SavedConnections {
        profile: Some(profile.clone()),
        database: Some(config.clone()),
        search_key: Some("private-search-canary".into()),
        ..Default::default()
    };
    service.initialize(&saved).await?;
    service.save(&saved).await?;
    let raw: Vec<serde_json::Value> =
        sqlx::query_scalar("SELECT envelope FROM researchops_settings.workspaces")
            .fetch_all(&pool)
            .await?;
    assert!(!serde_json::to_string(&raw)?.contains("private-"));
    let mut restarted = SettingsService::with_key(&journal, keys);
    let restored = restarted.restore().await?.unwrap();
    assert_eq!(
        restored.search_key.as_deref(),
        Some("private-search-canary")
    );
    assert_eq!(restarted.status()["restored"], true);
    assert!(!restarted.status().to_string().contains("private-"));
    // A crash after remote commit but before activating the bootstrap is recoverable
    // through the encrypted, non-active workspace intent.
    std::fs::remove_file(journal.with_extension("settings-bootstrap.enc"))?;
    let mut interrupted = SettingsService::with_key(
        &journal,
        KeyLocation::File(dir.path().join("key-volume/master.key")),
    );
    assert!(interrupted.restore().await?.is_none());
    let known = interrupted.targets()?;
    assert_eq!(known.len(), 1);
    interrupted
        .select_checked(&known[0].identity, |_| Ok(()))
        .await?;
    assert!(interrupted.status()["restored"].as_bool().unwrap());
    // Forget removes settings only; the archive and its pinned contract remain.
    restarted.forget().await?;
    archive.preflight().await?;
    assert!(restarted.restore().await?.is_none());
    store.forget(&identity, 2).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM researchops_settings.workspaces")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count, 0);
    improvement_scope_http(&config, &profile).await?;
    Ok(())
}

struct Preview(std::process::Child);
impl Drop for Preview {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
async fn improvement_scope_http(config: &DatabaseConfig, profile: &JobProfile) -> Result<()> {
    use researchops::job_research::{
        journal::{ArtifactRecord, Journal},
        postgres::effective_fingerprint,
        types::Role,
    };
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("http.db");
    let mut process = Command::new(env!("CARGO_BIN_EXE_researchops"))
        .arg("--db")
        .arg(&path)
        .args(["serve", "--port", "0"])
        .env("RESEARCHOPS_KEY_FILE", dir.path().join("key"))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut stdout = BufReader::new(process.stdout.take().unwrap());
    let mut line = String::new();
    stdout.read_line(&mut line)?;
    let _process = Preview(process);
    let port: u16 = line.trim().rsplit(':').next().unwrap().parse()?;
    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(15))
        .build()?;
    let state: serde_json::Value = client
        .get(format!("{base}/api/job-research/connections"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let csrf = state["csrf"].as_str().unwrap();
    client
        .put(format!("{base}/api/job-research/connections/profile"))
        .header("X-ResearchOps-CSRF", csrf)
        .json(profile)
        .send()
        .await?
        .error_for_status()?;
    client
        .put(format!("{base}/api/job-research/connections/database"))
        .header("X-ResearchOps-CSRF", csrf)
        .json(config)
        .send()
        .await?
        .error_for_status()?;
    client
        .post(format!("{base}/api/job-research/connections/database/test"))
        .header("X-ResearchOps-CSRF", csrf)
        .json(&json!({}))
        .send()
        .await?
        .error_for_status()?;
    let initialized: serde_json::Value = client
        .post(format!("{base}/api/settings/storage/initialize"))
        .header("X-ResearchOps-CSRF", csrf)
        .json(&json!({}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(initialized["initialized"], true);
    assert_eq!(initialized["saved"], true);
    let journal = Journal::open(&path)?;
    let parent = journal.create(
        "weekly",
        &researchops::execution::kst_date(researchops::engine::now()),
    )?;
    let id = parent["id"].as_str().unwrap();
    let fingerprint = effective_fingerprint(&profile.fingerprint(config)?, Role::Weekly);
    journal.bind_profile(id, &fingerprint)?;
    journal.bind_preparation(id, "original-preparation", "2026-12-01")?;
    let artifact = journal.save_artifact(ArtifactRecord {
        run: id,
        input_hash: "fixture",
        template_hash: "fixture",
        html: "<p>incomplete fixture</p>",
        plain: "incomplete fixture",
        manifest: &json!({}),
        gates: &json!({"missing":["full_assessment_readback"]}),
    })?;
    let input = json!({"artifact_id":artifact,"gap":"full_assessment_readback"});
    let child: serde_json::Value = client
        .post(format!("{base}/api/job-research/runs/{id}/improvements"))
        .header("X-ResearchOps-CSRF", csrf)
        .json(&input)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert!(journal.matches_profile(child["id"].as_str().unwrap(), &fingerprint)?);
    assert_eq!(
        journal.detail(child["id"].as_str().unwrap())?["remote_id"],
        "original-preparation"
    );
    let mut changed = profile.clone();
    changed.version = "changed".into();
    client
        .put(format!("{base}/api/job-research/connections/profile"))
        .header("X-ResearchOps-CSRF", csrf)
        .json(&changed)
        .send()
        .await?
        .error_for_status()?;
    client
        .post(format!("{base}/api/job-research/connections/database/test"))
        .header("X-ResearchOps-CSRF", csrf)
        .json(&json!({}))
        .send()
        .await?
        .error_for_status()?;
    let rejected = client
        .post(format!("{base}/api/job-research/runs/{id}/improvements"))
        .header("X-ResearchOps-CSRF", csrf)
        .json(&input)
        .send()
        .await?;
    assert_eq!(rejected.status(), reqwest::StatusCode::CONFLICT);
    Ok(())
}
