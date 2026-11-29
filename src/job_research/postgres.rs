use super::{
    profile::{quoted_schema, DatabaseConfig, JobProfile},
    types::*,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
    ConnectOptions, PgPool, Row,
};
use std::{str::FromStr, time::Duration};
use uuid::Uuid;

#[derive(Clone)]
pub struct Archive {
    pool: PgPool,
    schema: String,
    pub profile: JobProfile,
}
impl Archive {
    pub async fn connect(config: &DatabaseConfig, profile: JobProfile) -> Result<Self> {
        profile.validate()?;
        let schema = quoted_schema(&config.schema)?;
        let mut options = PgConnectOptions::from_str(&config.url)
            .map_err(|_| anyhow::anyhow!("invalid PostgreSQL connection"))?
            .ssl_mode(PgSslMode::VerifyFull)
            .options([("statement_timeout", "10000"), ("lock_timeout", "3000")])
            .disable_statement_logging();
        if let Some(cert) = &config.root_certificate {
            options = options.ssl_root_cert(cert);
        }
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .acquire_timeout(Duration::from_secs(10))
            .connect_with(options)
            .await
            .map_err(|_| {
                anyhow::anyhow!(
                    "database connection failed; check credentials, TLS certificate and network"
                )
            })?;
        Ok(Self {
            pool,
            schema,
            profile,
        })
    }
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
    pub async fn preflight(&self) -> Result<Value> {
        let mut hashes = Vec::new();
        let mut template = Value::Null;
        for pin in [&self.profile.contract, &self.profile.template] {
            let body: String = sqlx::query_scalar(&format!(
                "SELECT body FROM {}.execution_contracts WHERE version=$1",
                self.schema
            ))
            .bind(&pin.version)
            .fetch_one(&self.pool)
            .await
            .context("contract lookup failed")?;
            pin.verify(&body)?;
            hashes.push(crate::engine::hash(&body));
            if pin.version == self.profile.template.version {
                template = serde_json::from_str(&body)?;
            }
        }
        ensure!(
            template["section_order"] == json!(super::policy::SECTION_ORDER),
            "template section order mismatch"
        );
        let functions:Vec<String>=sqlx::query_scalar("SELECT p.proname::text FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname=$1 AND NOT p.prosecdef").bind(self.schema.trim_matches('"')).fetch_all(&self.pool).await?;
        for name in [
            "claim_search",
            "claim_verification",
            "commit_search_page",
            "record_partial_search",
            "fail_search",
            "append_batch",
            "finish_verification",
            "seed_ranking",
            "enqueue_ranking_priority",
            "finalize_ranking",
            "validate_report_manifest",
        ] {
            ensure!(
                functions.iter().any(|n| n == name),
                "required database capability missing: {name}"
            );
        }
        let generated:Option<String>=sqlx::query_scalar("SELECT generation_expression FROM information_schema.columns WHERE table_schema=$1 AND table_name='candidate_scores' AND column_name='fit_score'").bind(self.schema.trim_matches('"')).fetch_one(&self.pool).await?;
        ensure!(
            generated.as_ref().is_some_and(|s| [
                "technical",
                "qualification",
                "career",
                "brand_or_region",
                "conditions"
            ]
            .iter()
            .all(|c| s.contains(c))),
            "score formula capability unavailable"
        );
        Ok(
            json!({"verified":true,"contract_sha256":hashes[0],"template_sha256":hashes[1],"operations_enabled":self.profile.allow_operations,"delivery_enabled":self.profile.allow_delivery}),
        )
    }
    pub async fn template(&self) -> Result<Value> {
        let body: String = sqlx::query_scalar(&format!(
            "SELECT body FROM {}.execution_contracts WHERE version=$1",
            self.schema
        ))
        .bind(&self.profile.template.version)
        .fetch_one(&self.pool)
        .await?;
        self.profile.template.verify(&body)?;
        Ok(serde_json::from_str(&body)?)
    }
    fn permit(&self, country: Country, op: Operation) -> Result<()> {
        super::policy::authorize(self.profile.role, country, op)?;
        ensure!(
            self.profile.allow_operations,
            "operational writes are disabled in this profile"
        );
        Ok(())
    }
    pub async fn snapshot(&self) -> Result<Value> {
        let queues=sqlx::query(&format!("SELECT country,state,count(*)::bigint AS count FROM {}.verification_queue GROUP BY country,state",self.schema)).fetch_all(&self.pool).await?;
        let counts:Vec<Value>=queues.into_iter().filter(|r|self.profile.role==Role::Weekly || r.get::<String,_>("country")=="KR").map(|r|json!({"country":r.get::<String,_>("country"),"state":r.get::<String,_>("state"),"count":r.get::<i64,_>("count")})).collect();
        Ok(json!({"verification":counts}))
    }
    pub async fn claim_verification(&self, country: Country) -> Result<Option<Value>> {
        self.permit(country, Operation::Verify)?;
        let row: Option<Value> = sqlx::query_scalar(&format!(
            "SELECT to_jsonb(q) FROM {}.claim_verification($1) q",
            self.schema
        ))
        .bind(country.as_str())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }
    pub async fn claim_search(
        &self,
        country: Country,
        lane: &str,
        run: Option<&str>,
    ) -> Result<Option<Value>> {
        ensure!(matches!(lane, "discovery" | "audit"), "invalid search lane");
        self.permit(
            country,
            if lane == "audit" {
                Operation::Audit
            } else {
                Operation::Discover
            },
        )?;
        Ok(sqlx::query_scalar(&format!(
            "SELECT to_jsonb(q) FROM {}.claim_search($1,$2,$3) q",
            self.schema
        ))
        .bind(country.as_str())
        .bind(lane)
        .bind(run)
        .fetch_optional(&self.pool)
        .await?)
    }
    /// Atomic append + finish; false MUST roll back the append.
    pub async fn finish_verification(
        &self,
        country: Country,
        key: &str,
        token: Uuid,
        payload: Option<Value>,
        reason: Option<&str>,
    ) -> Result<Option<String>> {
        self.permit(country, Operation::Verify)?;
        let mut tx = self.pool.begin().await?;
        let batch: Option<String> = if let Some(payload) = payload {
            Some(
                sqlx::query_scalar(&format!("SELECT {}.append_batch($1,$2)", self.schema))
                    .bind(country.as_str())
                    .bind(payload)
                    .fetch_one(&mut *tx)
                    .await?,
            )
        } else {
            None
        };
        let ok: bool = sqlx::query_scalar(&format!(
            "SELECT {}.finish_verification($1,$2,$3,$4,$5)",
            self.schema
        ))
        .bind(country.as_str())
        .bind(key)
        .bind(token)
        .bind(&batch)
        .bind(reason)
        .fetch_one(&mut *tx)
        .await?;
        if !ok {
            tx.rollback().await?;
            anyhow::bail!("verification lease rejected; transaction rolled back");
        }
        tx.commit().await?;
        Ok(batch)
    }
    pub async fn commit_page(
        &self,
        country: Country,
        task: i64,
        token: Uuid,
        items: Value,
        observed: i32,
        next: Option<&str>,
        terminal: Option<&str>,
        payload: Value,
    ) -> Result<String> {
        self.permit(country, Operation::Discover)?;
        ensure!(
            items
                .as_array()
                .is_some_and(|v| v.len() == observed as usize),
            "manifest observation count mismatch"
        );
        let result: String = sqlx::query_scalar(&format!(
            "SELECT {}.commit_search_page($1,$2,$3,$4,$5,$6,$7)",
            self.schema
        ))
        .bind(task)
        .bind(token)
        .bind(items)
        .bind(observed)
        .bind(next)
        .bind(terminal)
        .bind(payload)
        .fetch_one(&self.pool)
        .await?;
        Ok(result)
    }
    pub async fn preparation(&self) -> Result<Option<Value>> {
        Ok(sqlx::query_scalar(&format!("SELECT to_jsonb(r) FROM {}.ranking_runs r WHERE finalized_at IS NULL AND mode='weekly' ORDER BY created_at DESC,run_id LIMIT 1",self.schema)).fetch_optional(&self.pool).await?)
    }
    pub async fn seed(&self, id: &str, date: &str) -> Result<i32> {
        self.permit(Country::KR, Operation::Prepare)?;
        Ok(sqlx::query_scalar(&format!(
            "SELECT {}.seed_ranking($1,$2::date,'weekly')",
            self.schema
        ))
        .bind(id)
        .bind(date)
        .fetch_one(&self.pool)
        .await?)
    }
    pub async fn finalize(&self, id: &str) -> Result<Value> {
        self.permit(Country::KR, Operation::Finalize)?;
        let _: i32 = sqlx::query_scalar(&format!("SELECT {}.finalize_ranking($1)", self.schema))
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        self.rankings(id).await
    }
    pub async fn rankings(&self, id: &str) -> Result<Value> {
        let rows: Vec<Value> = sqlx::query_scalar(&format!(
            "SELECT to_jsonb(r) FROM {}.ranking_results r WHERE run_id=$1 ORDER BY section,rank",
            self.schema
        ))
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        Ok(json!(rows))
    }
    pub async fn validate_manifest(&self, id: &str, manifest: &Value) -> Result<bool> {
        Ok(sqlx::query_scalar(&format!(
            "SELECT {}.validate_report_manifest($1,$2)",
            self.schema
        ))
        .bind(id)
        .bind(manifest)
        .fetch_one(&self.pool)
        .await?)
    }
}
