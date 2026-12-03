use super::{
    crypto::Envelope,
    types::{DatabaseBackend, Identity},
};
use crate::job_research::profile::{quoted_schema, DatabaseConfig};
use anyhow::{ensure, Result};
use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
    ConnectOptions, PgPool, Row,
};
use std::{str::FromStr, time::Duration};
use uuid::Uuid;

pub const INITIALIZE_SQL: &str =
    include_str!("../../supabase/migrations/20261130151100_encrypted_settings.sql");

/// Shared by archive and settings connections; URL query options cannot weaken this policy.
pub fn connect_options(config: &DatabaseConfig, project: &str) -> Result<PgConnectOptions> {
    quoted_schema(&config.schema)?;
    let mut options = PgConnectOptions::from_str(&config.url)
        .map_err(|_| anyhow::anyhow!("invalid database connection"))?
        .options([("statement_timeout", "10000"), ("lock_timeout", "3000")])
        .disable_statement_logging();
    match config.backend {
        DatabaseBackend::Supabase => {
            ensure!(
                project.len() == 20
                    && project
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
                "invalid project scope"
            );
            let direct = options.get_host() == format!("db.{project}.supabase.co");
            let pooled = options.get_host().ends_with(".pooler.supabase.com")
                && options.get_username().ends_with(&format!(".{project}"));
            ensure!(
                (direct || pooled) && options.get_database() == Some("postgres"),
                "connection outside pinned Supabase project scope"
            );
            options = options.ssl_mode(PgSslMode::VerifyFull);
            if let Some(cert) = &config.root_certificate {
                options = options.ssl_root_cert(cert);
            } else {
                options = options
                    .ssl_root_cert_from_pem(include_bytes!("supabase-root-2021.crt").to_vec());
            }
        }
        DatabaseBackend::Local => {
            let internal = std::env::var("RESEARCHOPS_LOCAL_DB_HOST").ok();
            let container = std::env::var("RESEARCHOPS_CONTAINER").as_deref() == Ok("1");
            let host = options.get_host();
            ensure!(
                matches!(host, "localhost" | "127.0.0.1" | "::1")
                    || (container && internal.as_deref() == Some(host) && host == "local-db"),
                "local database must use loopback or the configured Compose service"
            );
            ensure!(
                config.workspace_id.is_some(),
                "local workspace identity required"
            );
            options = options.ssl_mode(PgSslMode::Disable);
        }
    }
    Ok(options)
}
pub async fn connect(config: &DatabaseConfig, project: &str) -> Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(connect_options(config, project)?)
        .await
        .map_err(|_| {
            anyhow::anyhow!("database connection failed; check credentials, TLS and network")
        })
}
#[derive(Clone)]
pub struct SettingsStore {
    pool: PgPool,
}
impl SettingsStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn verify(&self) -> Result<()> {
        let owned:bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_namespace WHERE nspname='researchops_settings' AND nspowner=(SELECT oid FROM pg_roles WHERE rolname=current_user))").fetch_one(&self.pool).await?;
        ensure!(owned, "settings schema missing or owner mismatch");
        let valid:bool=sqlx::query_scalar("SELECT count(*)=3 AND bool_and(c.relowner=(SELECT oid FROM pg_roles WHERE rolname=current_user) AND c.relrowsecurity) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='researchops_settings' AND c.relkind='r' AND c.relname IN ('schema_version','workspaces','attempts')").fetch_one(&self.pool).await?;
        ensure!(valid, "settings table ownership or security mismatch");
        let version: i32 = sqlx::query_scalar(
            "SELECT version FROM researchops_settings.schema_version WHERE singleton",
        )
        .fetch_one(&self.pool)
        .await?;
        ensure!(version == 1, "unsupported settings schema version");
        Ok(())
    }
    pub async fn initialize(&self) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(7245093261001)")
            .execute(&mut *tx)
            .await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_namespace WHERE nspname='researchops_settings')",
        )
        .fetch_one(&mut *tx)
        .await?;
        if !exists {
            sqlx::Executor::execute(&mut *tx, INITIALIZE_SQL).await?;
        }
        tx.commit().await?;
        self.verify().await
    }
    pub async fn read(&self, identity: &Identity) -> Result<Option<(i64, Envelope)>> {
        self.verify().await?;
        let row=sqlx::query("SELECT backend,revision,envelope FROM researchops_settings.workspaces WHERE workspace_id=$1").bind(identity.workspace_id).fetch_optional(&self.pool).await?;
        row.map(|r| {
            ensure!(
                r.get::<String, _>("backend") == backend(identity.backend),
                "workspace backend mismatch"
            );
            Ok((
                r.get("revision"),
                serde_json::from_value(r.get("envelope"))?,
            ))
        })
        .transpose()
    }
    /// One attempt can be retried after a lost response, but cannot overwrite a later revision.
    pub async fn save(
        &self,
        identity: &Identity,
        expected: i64,
        attempt: Uuid,
        envelope: &Envelope,
    ) -> Result<i64> {
        self.verify().await?;
        ensure!(
            expected >= 0
                && envelope.context.identity == *identity
                && envelope.context.kind == "connections",
            "invalid settings identity"
        );
        let payload = serde_json::to_value(envelope)?;
        let hash = crate::engine::hash(&payload.to_string());
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
            .bind(identity.workspace_id.to_string())
            .execute(&mut *tx)
            .await?;
        if let Some(r)=sqlx::query("SELECT expected_revision,payload_hash,revision FROM researchops_settings.attempts WHERE workspace_id=$1 AND attempt_id=$2").bind(identity.workspace_id).bind(attempt).fetch_optional(&mut *tx).await? {
            ensure!(r.get::<i64,_>("expected_revision")==expected && r.get::<String,_>("payload_hash")==hash,"attempt payload mismatch");
            let revision=r.get("revision");
            let current=sqlx::query("SELECT revision,envelope FROM researchops_settings.workspaces WHERE workspace_id=$1 AND backend=$2").bind(identity.workspace_id).bind(backend(identity.backend)).fetch_one(&mut *tx).await?;
            ensure!(current.get::<i64,_>("revision")==revision && current.get::<serde_json::Value,_>("envelope")==payload,"idempotent save superseded; restore current settings");
            tx.commit().await?; return Ok(revision);
        }
        let next = expected
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("revision overflow"))?;
        let n=sqlx::query("INSERT INTO researchops_settings.workspaces(workspace_id,backend,revision,envelope) SELECT $1,$2,1,$4 WHERE $3=0 OR EXISTS(SELECT 1 FROM researchops_settings.workspaces WHERE workspace_id=$1 AND backend=$2 AND revision=$3) ON CONFLICT(workspace_id) DO UPDATE SET revision=researchops_settings.workspaces.revision+1,envelope=$4,updated_at=now() WHERE researchops_settings.workspaces.revision=$3 AND researchops_settings.workspaces.backend=$2").bind(identity.workspace_id).bind(backend(identity.backend)).bind(expected).bind(&payload).execute(&mut *tx).await?.rows_affected();
        ensure!(n == 1, "settings revision conflict; restore before saving");
        sqlx::query("INSERT INTO researchops_settings.attempts VALUES($1,$2,$3,$4,$5)")
            .bind(identity.workspace_id)
            .bind(attempt)
            .bind(expected)
            .bind(hash)
            .bind(next)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        let (revision, actual) = self
            .read(identity)
            .await?
            .ok_or_else(|| anyhow::anyhow!("settings readback missing"))?;
        ensure!(
            revision == next && serde_json::to_value(actual)? == payload,
            "settings readback changed"
        );
        Ok(next)
    }
    pub async fn forget(&self, identity: &Identity, revision: i64) -> Result<()> {
        self.verify().await?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM researchops_settings.attempts WHERE workspace_id=$1")
            .bind(identity.workspace_id)
            .execute(&mut *tx)
            .await?;
        let n=sqlx::query("DELETE FROM researchops_settings.workspaces WHERE workspace_id=$1 AND backend=$2 AND revision=$3").bind(identity.workspace_id).bind(backend(identity.backend)).bind(revision).execute(&mut *tx).await?.rows_affected();
        ensure!(n == 1, "settings revision conflict");
        tx.commit().await?;
        Ok(())
    }
}
fn backend(value: DatabaseBackend) -> &'static str {
    match value {
        DatabaseBackend::Supabase => "supabase",
        DatabaseBackend::Local => "local",
    }
}
