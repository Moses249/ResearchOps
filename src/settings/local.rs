use super::{postgres, types::DatabaseBackend};
use crate::job_research::profile::{quoted_schema, DatabaseConfig, JobProfile, Pin};
use anyhow::{ensure, Result};
pub const ARCHIVE_SQL: &str = include_str!("../../db/local/archive-v1.sql");
pub const TEMPLATE: &str = include_str!("../../db/local/report-v1.json");
pub fn initialize_secrets(
    root: &std::path::Path,
    app: &std::path::Path,
    pgdata: &std::path::Path,
) -> Result<()> {
    use std::io::Write;
    let root_file = root.join("password");
    let app_file = app.join("password");
    let url_file = app.join("url");
    if root_file.exists() && app_file.exists() && url_file.exists() {
        return Ok(());
    }
    ensure!(
        !root_file.exists()
            && !app_file.exists()
            && !url_file.exists()
            && !pgdata.join("PG_VERSION").exists(),
        "existing database credentials incomplete; restore secret volumes"
    );
    std::fs::create_dir_all(root)?;
    std::fs::create_dir_all(app)?;
    let root_password = super::crypto::MasterKey::generate()?.id();
    let app_password = super::crypto::MasterKey::generate()?.id();
    for (file, value) in [
        (root_file, root_password),
        (app_file, app_password.clone()),
        (
            url_file,
            format!("postgres://researchops:{app_password}@local-db/researchops"),
        ),
    ] {
        let mut options = std::fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o644);
        }
        let mut file = options.open(file)?;
        file.write_all(value.as_bytes())?;
        file.sync_all()?;
    }
    Ok(())
}
/// Explicitly derive a separate local contract from the user's search criteria.
/// Never copy production contract text, hashes, records, or delivery authorization.
pub async fn initialize(config: &DatabaseConfig, source: &JobProfile) -> Result<JobProfile> {
    ensure!(
        config.backend == DatabaseBackend::Local,
        "local backend required"
    );
    let workspace = config
        .workspace_id
        .ok_or_else(|| anyhow::anyhow!("local workspace required"))?;
    let schema = quoted_schema(&config.schema)?;
    let project = crate::engine::hash(&format!("local:{workspace}"))[..20].to_string();
    let contract=format!("ResearchOps local-job-v1; workspace {workspace}; project {project}; schema {}; observed evidence only; daily KR discovery; weekly KR/CA assessment, ranking and report; delivery requires explicit permission and verified readback.",config.schema);
    let mut profile = source.clone();
    profile.project_ref = project;
    profile.schema = config.schema.clone();
    profile.id = format!("local-{workspace}");
    profile.allow_delivery = false;
    profile.contract = Pin {
        version: "local-job-v1".into(),
        md5: format!("{:x}", md5::compute(&contract)),
    };
    profile.template = Pin {
        version: "local-report-v1".into(),
        md5: format!("{:x}", md5::compute(TEMPLATE)),
    };
    profile.validate()?;
    let pool = postgres::connect(config, &profile.project_ref).await?;
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(7245093261002)")
        .execute(&mut *tx)
        .await?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_namespace WHERE nspname=$1)")
            .bind(&config.schema)
            .fetch_one(&mut *tx)
            .await?;
    if exists {
        let owned:bool=sqlx::query_scalar("SELECT nspowner=(SELECT oid FROM pg_roles WHERE rolname=current_user) FROM pg_namespace WHERE nspname=$1").bind(&config.schema).fetch_one(&mut *tx).await?;
        ensure!(owned, "local schema owner mismatch");
        let actual: uuid::Uuid = sqlx::query_scalar(&format!(
            "SELECT workspace_id FROM {schema}.local_workspace WHERE singleton AND version=1"
        ))
        .fetch_one(&mut *tx)
        .await?;
        ensure!(
            actual == workspace,
            "local workspace mismatch; restore the original identity"
        );
        for (version, body) in [
            (&profile.contract.version, contract.as_str()),
            (&profile.template.version, TEMPLATE),
        ] {
            let actual: String = sqlx::query_scalar(&format!(
                "SELECT body FROM {schema}.execution_contracts WHERE version=$1"
            ))
            .bind(version)
            .fetch_one(&mut *tx)
            .await?;
            ensure!(actual == body, "local contract changed");
        }
        tx.commit().await?;
        postgres::SettingsStore::new(pool).initialize().await?;
        return Ok(profile);
    }
    let sql = ARCHIVE_SQL.replace("__SCHEMA__", &schema);
    sqlx::Executor::execute(&mut *tx, sql.as_str()).await?;
    sqlx::Executor::execute(&mut *tx,format!("CREATE TABLE {schema}.local_workspace(singleton boolean PRIMARY KEY CHECK(singleton),workspace_id uuid NOT NULL,version integer NOT NULL); ALTER TABLE {schema}.local_workspace ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON {schema}.local_workspace TO CURRENT_USER USING(true) WITH CHECK(true); REVOKE ALL ON {schema}.local_workspace FROM PUBLIC;").as_str()).await?;
    sqlx::query(&format!(
        "INSERT INTO {schema}.local_workspace VALUES(true,$1,1)"
    ))
    .bind(workspace)
    .execute(&mut *tx)
    .await?;
    for (version, body) in [
        (&profile.contract.version, contract.as_str()),
        (&profile.template.version, TEMPLATE),
    ] {
        sqlx::query(&format!(
            "INSERT INTO {schema}.execution_contracts(version,body) VALUES($1,$2)"
        ))
        .bind(version)
        .bind(body)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    postgres::SettingsStore::new(pool).initialize().await?;
    Ok(profile)
}
