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
    pub fingerprint: String,
    pub proof_group: String,
    pub policy_fingerprint: String,
}
#[derive(Clone)]
pub struct PageCommit<'a> {
    pub country: Country,
    pub task: i64,
    pub token: Uuid,
    pub items: Value,
    pub observed: i32,
    pub next: Option<&'a str>,
    pub terminal: Option<&'a str>,
    pub payload: Value,
}
#[derive(Clone, Copy)]
pub struct AssessmentWrite<'a> {
    pub run: &'a str,
    pub key: &'a str,
    pub source_batch: &'a str,
    pub assessment: &'a Assessment,
    pub verdict: &'a Verdict,
    pub observation: &'a Value,
    pub refresh: bool,
}
#[derive(Clone, Copy)]
pub enum RetrySafety {
    ReadOnly,
    RollbackOnly,
}
pub fn confirmed_rollback(error: &anyhow::Error) -> bool {
    error.chain().any(|e| {
        e.downcast_ref::<sqlx::Error>()
            .is_some_and(|e| matches!(e, sqlx::Error::Database(_)))
    }) || error.downcast_ref::<LeaseRejected>().is_some()
}
#[derive(Debug)]
pub struct LeaseRejected;
impl std::fmt::Display for LeaseRejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "verification lease rejected; transaction rolled back")
    }
}
impl std::error::Error for LeaseRejected {}
pub async fn retry_sql<T, F, Fut>(safety: RetrySafety, mut operation: F) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    for attempt in 0..=2 {
        match operation().await {
            Ok(value) => return Ok(value),
            Err(error) => {
                let transient = error
                    .chain()
                    .find_map(|e| e.downcast_ref::<sqlx::Error>())
                    .is_some_and(|e| {
                        e.as_database_error()
                            .and_then(|e| e.code())
                            .is_some_and(|c| matches!(c.as_ref(), "40001" | "40P01" | "55P03"))
                            || matches!(safety, RetrySafety::ReadOnly)
                                && matches!(e, sqlx::Error::Io(_) | sqlx::Error::PoolTimedOut)
                    });
                if !transient || attempt == 2 {
                    return Err(error);
                }
                super::sources::request_timeout()?;
                tokio::time::sleep(Duration::from_millis(100 * (attempt + 1))).await;
            }
        }
    }
    unreachable!()
}
pub struct PriorityObservation<'a> {
    pub evidence: &'a str,
    pub linkedin_state: &'a str,
    pub linkedin_url: Option<&'a str>,
    pub display: Option<&'a str>,
}
impl Archive {
    pub fn for_role(&self, role: Role) -> Result<Self> {
        ensure!(
            self.profile.role == Role::Weekly || role == Role::KrDaily,
            "profile does not authorize weekly work"
        );
        let mut archive = self.clone();
        archive.fingerprint = effective_fingerprint(&self.fingerprint, role);
        archive.profile.role = role;
        if role == Role::KrDaily {
            archive.profile.sources.retain(|s| s.country == Country::KR);
            archive.profile.market_sources.clear();
            archive.profile.allow_delivery = false;
        }
        Ok(archive)
    }
    /// Debug-only seam for isolated loopback integration fixtures, never a runtime connection option.
    #[cfg(debug_assertions)]
    pub fn from_fixture(pool: PgPool, schema: &str, profile: JobProfile) -> Result<Self> {
        ensure!(
            schema.starts_with("fixture_")
                && matches!(
                    pool.connect_options().get_host(),
                    "localhost" | "127.0.0.1" | "::1"
                ),
            "isolated loopback fixture required"
        );
        Ok(Self {
            pool,
            schema: quoted_schema(schema)?,
            fingerprint: crate::engine::hash(&serde_json::to_string(&profile)?),
            policy_fingerprint: crate::engine::hash(&serde_json::to_string(&profile)?),
            proof_group: crate::engine::hash(&format!("fixture:{schema}")),
            profile,
        })
    }
    pub async fn mark_unverified(
        &self,
        id: &str,
        country: Country,
        key: &str,
        batch: &str,
        reason: &str,
    ) -> Result<()> {
        self.permit(country, Operation::Prepare)?;
        ensure!(!reason.is_empty(), "unverified reason required");
        let n=sqlx::query(&format!("UPDATE {}.candidate_scores SET assessed_at=now(),scope_eligible=false,entry_eligible=false,eligibility='uncertain',grade='V4',application_status='unconfirmed',technical=0,qualification=0,career=0,brand_or_region=0,conditions=0,evidence_detail=$5,requirements_detail=$5,exclusion_reason=$5,kr_work_track=CASE WHEN country='KR' THEN 'unknown' ELSE NULL END WHERE run_id=$1 AND country=$2 AND job_key=$3 AND source_batch_id=$4 AND assessed_at IS NULL",self.schema)).bind(id).bind(country.as_str()).bind(key).bind(batch).bind(reason).execute(&self.pool).await?.rows_affected();
        ensure!(n == 1, "unverified candidate input changed");
        Ok(())
    }
    pub async fn report_record(&self, payload: &Value) -> Result<String> {
        self.permit(Country::KR, Operation::Deliver)?;
        ensure!(
            self.profile.allow_delivery,
            "delivery is disabled in this profile"
        );
        let batch: String =
            sqlx::query_scalar(&format!("SELECT {}.append_batch('REPORT',$1)", self.schema))
                .bind(payload)
                .fetch_one(&self.pool)
                .await?;
        ensure!(
            self.batch_readback(&batch).await? == *payload,
            "REPORT record readback mismatch"
        );
        Ok(batch)
    }
    pub async fn market_record(&self, payload: &Value) -> Result<String> {
        self.permit(Country::KR, Operation::Finalize)?;
        let batch: String =
            sqlx::query_scalar(&format!("SELECT {}.append_batch('REPORT',$1)", self.schema))
                .bind(payload)
                .fetch_one(&self.pool)
                .await?;
        ensure!(
            self.batch_readback(&batch).await? == *payload,
            "market observation readback mismatch"
        );
        Ok(batch)
    }
    /// An unsuccessful fresh check cannot retain an earlier active recommendation.
    pub async fn invalidate_priority_assessment(
        &self,
        id: &str,
        country: Country,
        key: &str,
        batch: &str,
    ) -> Result<()> {
        self.permit(country, Operation::Prepare)?;
        let n=sqlx::query(&format!("UPDATE {}.candidate_scores SET grade='V4',application_status='unconfirmed',scope_eligible=false,entry_eligible=false,evidence_detail='Fresh priority check could not verify the official posting; no closure inferred',assessed_at=now() WHERE run_id=$1 AND country=$2 AND job_key=$3 AND source_batch_id=$4",self.schema)).bind(id).bind(country.as_str()).bind(key).bind(batch).execute(&self.pool).await?.rows_affected();
        ensure!(n == 1, "priority assessment input changed");
        Ok(())
    }
    pub async fn supplement(
        &self,
        country: Country,
        id: &str,
        payload: &Value,
        attempt: &Value,
    ) -> Result<String> {
        self.permit(country, Operation::Finalize)?;
        let mut tx = self.pool.begin().await?;
        let batch: String =
            sqlx::query_scalar(&format!("SELECT {}.append_batch($1,$2)", self.schema))
                .bind(country.as_str())
                .bind(payload)
                .fetch_one(&mut *tx)
                .await?;
        let mut attempt = attempt.clone();
        attempt["batch_id"] = json!(batch);
        attempt["payload_sha256"] = json!(crate::engine::hash(&payload.to_string()));
        let n=sqlx::query(&format!("UPDATE {}.ranking_runs SET search_attempts=search_attempts||jsonb_build_array($2::jsonb) WHERE run_id=$1 AND finalized_at IS NULL",self.schema)).bind(id).bind(attempt).execute(&mut *tx).await?.rows_affected();
        ensure!(n == 1, "weekly preparation changed");
        tx.commit().await?;
        ensure!(
            self.batch_readback(&batch).await? == *payload,
            "supplement archive readback mismatch"
        );
        Ok(batch)
    }
    pub async fn record_weekly_search(&self, id: &str, attempt: &Value) -> Result<()> {
        self.permit(Country::KR, Operation::Finalize)?;
        ensure!(
            attempt["scope"].as_str().is_some()
                && attempt["method"].as_str().is_some()
                && attempt["result"].as_str().is_some(),
            "invalid observed search attempt"
        );
        let n=sqlx::query(&format!("UPDATE {}.ranking_runs SET search_attempts=search_attempts||jsonb_build_array($2::jsonb) WHERE run_id=$1 AND finalized_at IS NULL",self.schema)).bind(id).bind(attempt).execute(&self.pool).await?.rows_affected();
        ensure!(n == 1, "weekly run not active");
        Ok(())
    }
    pub async fn record_priority(
        &self,
        id: &str,
        country: Country,
        key: &str,
        observation: PriorityObservation<'_>,
    ) -> Result<()> {
        let PriorityObservation {
            evidence,
            linkedin_state,
            linkedin_url,
            display,
        } = observation;
        self.permit(country, Operation::Finalize)?;
        ensure!(
            matches!(linkedin_state, "visible" | "private" | "unavailable"),
            "invalid LinkedIn observation"
        );
        let n=sqlx::query(&format!("UPDATE {}.priority_verification_queue SET state='attempted',attempted_at=now(),evidence=$4,linkedin_state=$5,linkedin_url=$6,linkedin_display=$7,linkedin_checked_at=now() WHERE run_id=$1 AND country=$2 AND job_key=$3",self.schema)).bind(id).bind(country.as_str()).bind(key).bind(evidence).bind(linkedin_state).bind(linkedin_url).bind(display).execute(&self.pool).await?.rows_affected();
        ensure!(n == 1, "priority row missing");
        Ok(())
    }
    pub async fn record_limits(&self, id: &str, limitations: &str) -> Result<()> {
        self.permit(Country::KR, Operation::Finalize)?;
        sqlx::query(&format!(
            "UPDATE {}.ranking_runs SET limitations=$2 WHERE run_id=$1 AND finalized_at IS NULL",
            self.schema
        ))
        .bind(id)
        .bind(limitations)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    pub async fn candidates(&self, id: &str) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar(&format!("SELECT to_jsonb(s) FROM {}.candidate_scores s WHERE run_id=$1 AND assessed_at IS NULL AND (country='KR' OR $2) ORDER BY country,job_key LIMIT 20",self.schema)).bind(id).bind(self.profile.role==Role::Weekly).fetch_all(&self.pool).await?)
    }
    pub async fn save_assessment(&self, write: AssessmentWrite<'_>) -> Result<Option<String>> {
        retry_sql(RetrySafety::RollbackOnly, || {
            self.save_assessment_once(write)
        })
        .await
    }
    async fn save_assessment_once(&self, write: AssessmentWrite<'_>) -> Result<Option<String>> {
        let AssessmentWrite {
            run: id,
            key,
            source_batch: batch,
            assessment: a,
            verdict: v,
            observation,
            refresh,
        } = write;
        self.permit(a.country, Operation::Prepare)?;
        let grade = format!("{:?}", a.evidence_grade);
        let eligibility = match a.eligibility {
            Eligibility::Meets => "meets",
            Eligibility::Challenge => "challenge",
            Eligibility::Ineligible => "ineligible",
            Eligibility::Unknown => "uncertain",
        };
        let track = match a.work_track {
            WorkTrack::Local => "local",
            WorkTrack::Remote => "remote",
            WorkTrack::Unknown => "unknown",
        };
        let remote = match a.remote_status {
            RemoteStatus::Confirmed => "confirmed",
            RemoteStatus::Unconfirmed => "unconfirmed",
            RemoteStatus::Ineligible => "excluded",
        };
        let status = match a.evidence_grade {
            EvidenceGrade::V1 => "active",
            EvidenceGrade::V5 => "closed",
            _ => "unconfirmed",
        };
        let mut tx = self.pool.begin().await?;
        let lock = format!(
            "{}.batches.{}",
            self.schema.trim_matches('"'),
            a.country.as_str()
        );
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(lock)
            .execute(&mut *tx)
            .await?;
        let cancelled:bool=sqlx::query_scalar(&format!("SELECT EXISTS(SELECT 1 FROM {}.batches WHERE country=$1 AND payload->>'cancelled_assessment_attempt'=$2)",self.schema)).bind(a.country.as_str()).bind(observation["client_attempt_id"].as_str()).fetch_one(&mut *tx).await?;
        if cancelled {
            tx.rollback().await?;
            return Ok(None);
        }
        let version: String = sqlx::query_scalar(&format!(
            "SELECT model_version FROM {}.ranking_runs WHERE run_id=$1 FOR SHARE",
            self.schema
        ))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        let versions: Value = serde_json::from_str(&version).unwrap_or(Value::Null);
        ensure!(
            versions[a.country.as_str()] == self.policy_fingerprint,
            "assessment private criteria binding changed"
        );
        let row:Option<String>=sqlx::query_scalar(&format!("SELECT job_key FROM {}.candidate_scores WHERE run_id=$1 AND country=$2 AND job_key=$3 AND source_batch_id=$4 AND ($5 OR assessed_at IS NULL) FOR UPDATE",self.schema)).bind(id).bind(a.country.as_str()).bind(key).bind(batch).bind(refresh).fetch_optional(&mut *tx).await?;
        if row.is_none() {
            tx.rollback().await?;
            return Ok(None);
        }
        let latest: Option<String> = sqlx::query_scalar(&format!(
            "SELECT batch_id FROM {}.latest_candidate_observations WHERE country=$1 AND job_key=$2",
            self.schema
        ))
        .bind(a.country.as_str())
        .bind(key)
        .fetch_optional(&mut *tx)
        .await?;
        if latest.as_deref() != Some(batch) {
            tx.rollback().await?;
            return Ok(None);
        }
        ensure!(
            observation["candidates"][0]["job_key"] == key,
            "assessment observation identity mismatch"
        );
        let new_batch: String =
            sqlx::query_scalar(&format!("SELECT {}.append_batch($1,$2)", self.schema))
                .bind(a.country.as_str())
                .bind(observation)
                .fetch_one(&mut *tx)
                .await?;

        let count=sqlx::query(&format!("UPDATE {}.candidate_scores SET assessed_at=now(),scope_eligible=$5,entry_eligible=$6,eligibility=$7,grade=$8,application_status=$9,evidence_date=(now() at time zone 'Asia/Seoul')::date,evidence_urls=$10,evidence_detail=$11,requirements_detail=$12,exclusion_reason=$13,technical=$14,qualification=$15,career=$16,brand_or_region=$17,conditions=$18,kr_work_track=$19,remote_scope=$20,remote_korea_status=$21,remote_evidence=$22,company=$23,title=$24,location=$25,known_deadline=$26::timestamptz,source_batch_id=$27,canonical_identity=$28 WHERE run_id=$1 AND country=$2 AND job_key=$3 AND source_batch_id=$4",self.schema))
            .bind(id).bind(a.country.as_str()).bind(key).bind(batch).bind(a.scope_eligible).bind(a.entry_eligible).bind(eligibility).bind(&grade).bind(status).bind(json!([a.evidence_url])).bind(&a.quote).bind(json!({"schema_version":"job-assessment-v1","requirements":a.score_reasons,"keywords":a.keywords,"decisive_requirement":a.decisive_requirement,"location_quote":a.location_quote,"supplemental_eligible":a.supplemental_eligible,"salary_quote":a.salary_quote,"deadline_quote":a.deadline_quote,"personal_condition_note":if a.country==Country::CA && !self.profile.canada_work_authorization_confirmed {Some("Canada work authorization is not confirmed by the private profile")}else{None}}).to_string()).bind(&a.exclusion_reason)
            .bind(a.scores[0] as i32).bind(a.scores[1] as i32).bind(a.scores[2] as i32).bind(a.scores[3] as i32).bind(a.scores[4] as i32).bind(if a.country==Country::KR {Some(track)}else{None}).bind(&a.remote_scope).bind(if a.country==Country::KR {Some(remote)}else{None}).bind(&a.remote_evidence).bind(&a.company).bind(&a.title).bind(&a.location).bind(&a.known_deadline).bind(&new_batch).bind(super::policy::canonical_job_identity(&a.evidence_url)?).execute(&mut *tx).await?.rows_affected();
        ensure!(count == 1, "assessment input changed or already assessed");
        let score:i32=sqlx::query_scalar(&format!("SELECT fit_score FROM {}.candidate_scores WHERE run_id=$1 AND country=$2 AND job_key=$3",self.schema)).bind(id).bind(a.country.as_str()).bind(key).fetch_one(&mut *tx).await?;
        ensure!(
            score == v.fit_score as i32,
            "database score disagrees with policy"
        );
        sqlx::query(&format!("UPDATE {}.priority_verification_queue SET state='pending',attempted_at=NULL,evidence=NULL,linkedin_state='pending',linkedin_display=NULL,linkedin_url=NULL,linkedin_checked_at=NULL WHERE run_id=$1 AND country=$2 AND job_key=$3",self.schema)).bind(id).bind(a.country.as_str()).bind(key).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(Some(new_batch))
    }
    pub async fn priorities(&self, id: &str) -> Result<Vec<Value>> {
        self.permit(Country::KR, Operation::Prepare)?;
        let _: i32 = sqlx::query_scalar(&format!(
            "SELECT {}.enqueue_ranking_priority($1)",
            self.schema
        ))
        .bind(id)
        .fetch_one(&self.pool)
        .await?;
        Ok(sqlx::query_scalar(&format!("SELECT to_jsonb(q)||jsonb_build_object('candidate',to_jsonb(s)) FROM {}.priority_verification_queue q JOIN {}.ranking_eligible s USING(run_id,country,job_key) WHERE q.run_id=$1 AND (q.state='pending' OR q.linkedin_state='pending') ORDER BY q.priority,q.country,q.job_key",self.schema,self.schema)).bind(id).fetch_all(&self.pool).await?)
    }
    pub async fn ranking_status(&self, id: &str) -> Result<Value> {
        Ok(sqlx::query_scalar(&format!(
            "SELECT to_jsonb(s) FROM {}.ranking_release_status s WHERE run_id=$1",
            self.schema
        ))
        .bind(id)
        .fetch_one(&self.pool)
        .await?)
    }
    pub async fn connect(config: &DatabaseConfig, profile: JobProfile) -> Result<Self> {
        profile.validate()?;
        ensure!(
            config.schema == profile.schema,
            "database schema outside private profile scope"
        );
        let schema = quoted_schema(&config.schema)?;
        let mut options = PgConnectOptions::from_str(&config.url)
            .map_err(|_| anyhow::anyhow!("invalid PostgreSQL connection"))?
            .ssl_mode(PgSslMode::VerifyFull)
            .options([("statement_timeout", "10000"), ("lock_timeout", "3000")])
            .disable_statement_logging();
        if let Some(cert) = &config.root_certificate {
            options = options.ssl_root_cert(cert);
        }
        let direct = options.get_host() == format!("db.{}.supabase.co", profile.project_ref);
        let pooled = options.get_host().ends_with(".pooler.supabase.com")
            && options
                .get_username()
                .ends_with(&format!(".{}", profile.project_ref));
        ensure!(
            (direct || pooled) && options.get_database() == Some("postgres"),
            "connection outside pinned Supabase project scope"
        );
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
        let fingerprint = profile.fingerprint(config)?;
        let proof_group=crate::engine::hash(&json!({"project":profile.project_ref,"schema":profile.schema,"contract":profile.contract,"template":profile.template}).to_string());
        Ok(Self {
            pool,
            schema,
            policy_fingerprint: crate::engine::hash(&serde_json::to_string(&profile)?),
            profile,
            fingerprint,
            proof_group,
        })
    }
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
    pub async fn batch_readback(&self, id: &str) -> Result<Value> {
        retry_sql(RetrySafety::ReadOnly, || self.batch_readback_once(id)).await
    }
    async fn batch_readback_once(&self, id: &str) -> Result<Value> {
        Ok(sqlx::query_scalar(&format!(
            "SELECT payload FROM {}.batches WHERE batch_id=$1",
            self.schema
        ))
        .bind(id)
        .fetch_one(&self.pool)
        .await?)
    }
    pub async fn find_attempt(&self, country: Country, attempt: &str) -> Result<Option<Value>> {
        super::policy::authorize(self.profile.role, country, Operation::Prepare)?;
        retry_sql(RetrySafety::ReadOnly,||async{Ok(sqlx::query_scalar(&format!("SELECT payload FROM {}.batches WHERE country=$1 AND payload->>'client_attempt_id'=$2 ORDER BY checked_at DESC,batch_id DESC LIMIT 1",self.schema)).bind(country.as_str()).bind(attempt).fetch_optional(&self.pool).await?)}).await
    }
    /// Fence an absent assessment attempt under the same archive lock as the writer.
    /// The durable marker prevents a delayed transaction from writing after absence was proved.
    pub async fn recover_assessment_attempt(
        &self,
        country: Country,
        attempt: &str,
    ) -> Result<Option<Value>> {
        self.permit(country, Operation::Prepare)?;
        Uuid::parse_str(attempt)?;
        let mut tx = self.pool.begin().await?;
        let lock = format!(
            "{}.batches.{}",
            self.schema.trim_matches('"'),
            country.as_str()
        );
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(lock)
            .execute(&mut *tx)
            .await?;
        let actual:Option<Value>=sqlx::query_scalar(&format!("SELECT payload FROM {}.batches WHERE country=$1 AND payload->>'client_attempt_id'=$2 ORDER BY checked_at DESC,batch_id DESC LIMIT 1",self.schema)).bind(country.as_str()).bind(attempt).fetch_optional(&mut *tx).await?;
        if actual.is_some() {
            tx.commit().await?;
            return Ok(actual);
        }
        let mut marker = super::coordinator::envelope(
            Vec::new(),
            json!({"method":"assessment_attempt_fence","reason":"no committed assessment observed under archive lock"}),
        );
        marker["cancelled_assessment_attempt"] = json!(attempt);
        let batch: String =
            sqlx::query_scalar(&format!("SELECT {}.append_batch($1,$2)", self.schema))
                .bind(country.as_str())
                .bind(&marker)
                .fetch_one(&mut *tx)
                .await?;
        tx.commit().await?;
        ensure!(
            self.batch_readback(&batch).await? == marker,
            "assessment fence readback mismatch"
        );
        Ok(None)
    }
    pub async fn source(&self, id: &str) -> Result<Value> {
        Ok(sqlx::query_scalar(&format!(
            "SELECT to_jsonb(s) FROM {}.search_sources s WHERE source_id=$1",
            self.schema
        ))
        .bind(id)
        .fetch_one(&self.pool)
        .await?)
    }
    pub async fn fail_search(&self, task: i64, token: Uuid, reason: &str) -> Result<bool> {
        self.permit(Country::KR, Operation::Discover)?;
        Ok(
            sqlx::query_scalar(&format!("SELECT {}.fail_search($1,$2,$3)", self.schema))
                .bind(task)
                .bind(token)
                .bind(reason)
                .fetch_one(&self.pool)
                .await?,
        )
    }
    pub async fn partial_search(
        &self,
        task: i64,
        token: Uuid,
        items: &Value,
        reason: &str,
        payload: &Value,
    ) -> Result<String> {
        self.permit(Country::KR, Operation::Discover)?;
        Ok(sqlx::query_scalar(&format!(
            "SELECT {}.record_partial_search($1,$2,$3,$4,$5)",
            self.schema
        ))
        .bind(task)
        .bind(token)
        .bind(items)
        .bind(reason)
        .bind(payload)
        .fetch_one(&self.pool)
        .await?)
    }
    pub async fn start_daily(&self, id: &str, date: &str, weekday: i16) -> Result<()> {
        self.permit(Country::KR, Operation::Discover)?;
        let _: i32 = sqlx::query_scalar(&format!(
            "SELECT {}.start_search_run($1,'KR',$2::date,$3,'shadow')",
            self.schema
        ))
        .bind(id)
        .bind(date)
        .bind(weekday)
        .fetch_one(&self.pool)
        .await?;
        for source in &self.profile.sources {
            if source.country == Country::KR
                && (source.weekday == 0 || source.weekday == weekday as u8)
            {
                let _: bool = sqlx::query_scalar(&format!(
                    "SELECT {}.register_run_source($1,$2,$3,$4,$5,$6)",
                    self.schema
                ))
                .bind(id)
                .bind(&source.id)
                .bind(&source.label)
                .bind(&source.entry_point)
                .bind(source.registry_kind()?)
                .bind(&source.lane)
                .fetch_one(&self.pool)
                .await?;
            }
        }
        Ok(())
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
            if pin.version == self.profile.contract.version {
                ensure!(
                    body.contains(&self.profile.project_ref)
                        && body.contains(self.schema.trim_matches('"')),
                    "contract project/schema scope mismatch"
                );
            }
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
            generated.as_ref().is_some_and(|s| s
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '(' && *c != ')')
                .collect::<String>()
                == "technical+qualification+career+brand_or_region+conditions"),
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
        let queues=sqlx::query(&format!("SELECT country,state,count(*)::bigint AS count FROM {}.verification_queue WHERE country='KR' OR $1 GROUP BY country,state",self.schema)).bind(self.profile.role==Role::Weekly).fetch_all(&self.pool).await?;
        let counts:Vec<Value>=queues.into_iter().filter(|r|self.profile.role==Role::Weekly || r.get::<String,_>("country")=="KR").map(|r|json!({"country":r.get::<String,_>("country"),"state":r.get::<String,_>("state"),"count":r.get::<i64,_>("count")})).collect();
        let search:Vec<Value>=sqlx::query_scalar(&format!("SELECT jsonb_build_object('country',country,'state',state,'count',count(*),'next_retry',min(retry_after),'lease_until',min(lease_until)) FROM {}.search_queue WHERE country='KR' OR $1 GROUP BY country,state",self.schema)).bind(self.profile.role==Role::Weekly).fetch_all(&self.pool).await?;
        let resume:Vec<Value>=sqlx::query_scalar(&format!("SELECT jsonb_build_object('task_id',q.task_id,'source_id',q.source_id,'lane',s.lane,'cursor',q.cursor,'state',q.state,'next_eligible_at',CASE WHEN s.lane='audit' AND g.blocked THEN NULL WHEN q.state='leased' THEN q.lease_until ELSE q.retry_after END,'eligibility_reason',CASE WHEN s.lane='audit' AND g.blocked THEN 'blocked_by_discovery_or_six_hour_delay' ELSE 'queue_time_subject_to_claim' END,'retry_not_before',q.retry_after,'discovery_delay_until',CASE WHEN s.lane='audit' AND g.blocked THEN r.opened_at+interval '6 hours' END) FROM {s}.search_queue q JOIN {s}.search_sources s USING(source_id) JOIN {s}.search_runs r ON r.run_id=q.run_id LEFT JOIN LATERAL(SELECT coalesce(bool_or((d.attempts=0 AND now()<r.opened_at+interval '6 hours') OR(d.state='leased' AND d.lease_until>now())),false) AS blocked FROM {s}.search_queue d JOIN {s}.search_sources ds USING(source_id) WHERE d.run_id=q.run_id AND ds.lane='discovery') g ON true WHERE q.state<>'done' AND (q.country='KR' OR $1) ORDER BY q.retry_after,q.task_id LIMIT 20",s=self.schema)).bind(self.profile.role==Role::Weekly).fetch_all(&self.pool).await?;
        let audit:Vec<Value>=sqlx::query_scalar(&format!("SELECT jsonb_build_object('country',country,'classification',classification,'count',count(*)) FROM {}.omission_audit WHERE country='KR' OR $1 GROUP BY country,classification",self.schema)).bind(self.profile.role==Role::Weekly).fetch_all(&self.pool).await?;
        Ok(json!({"verification":counts,"search":search,"audit":audit,"resume":resume}))
    }
    pub async fn daily_complete(&self) -> Result<bool> {
        let clear:bool=sqlx::query_scalar(&format!("SELECT NOT EXISTS(SELECT 1 FROM {s}.search_queue WHERE country='KR' AND state<>'done') AND NOT EXISTS(SELECT 1 FROM {s}.verification_queue WHERE country='KR' AND state<>'verified') AND NOT EXISTS(SELECT 1 FROM {s}.omission_audit WHERE country='KR' AND classification='unknown')",s=self.schema)).fetch_one(&self.pool).await?;
        let Some(preparation) = self.preparation().await? else {
            return Ok(false);
        };
        let pending:bool=sqlx::query_scalar(&format!("SELECT EXISTS(SELECT 1 FROM {}.candidate_scores WHERE run_id=$1 AND country='KR' AND assessed_at IS NULL)",self.schema)).bind(preparation["run_id"].as_str()).fetch_one(&self.pool).await?;
        Ok(clear && !pending)
    }
    /// Snapshot history before the audit checkpoint can enqueue/reset verification work.
    pub async fn audit_history(&self, run: &str, key: &str) -> Result<Value> {
        Ok(sqlx::query_scalar(&format!("SELECT jsonb_build_object('discovery_complete',EXISTS(SELECT 1 FROM {s}.search_queue q JOIN {s}.search_sources s USING(source_id) WHERE q.run_id=$1 AND s.lane='discovery') AND NOT EXISTS(SELECT 1 FROM {s}.search_queue q JOIN {s}.search_sources s USING(source_id) WHERE q.run_id=$1 AND s.lane='discovery' AND q.state<>'done'),'prior_manifest',(SELECT to_jsonb(m) FROM {s}.discovery_manifest m WHERE m.country='KR' AND m.job_key=$2 AND m.run_id<>$1 ORDER BY m.task_id DESC LIMIT 1),'verification',(SELECT jsonb_build_object('state',v.state,'evidence_batch_id',v.evidence_batch_id) FROM {s}.verification_queue v WHERE v.country='KR' AND v.job_key=$2))",s=self.schema)).bind(run).bind(key).fetch_one(&self.pool).await?)
    }
    /// Rebuild only the derived audit projection from immutable, read-back archive observations.
    pub async fn reconcile_audits(&self) -> Result<()> {
        self.permit(Country::KR, Operation::Audit)?;
        let rows:Vec<Value>=sqlx::query_scalar(&format!("SELECT DISTINCT ON(a.run_id,a.job_key) jsonb_build_object('run_id',a.run_id,'job_key',a.job_key,'finding',f) FROM {s}.omission_audit a JOIN {s}.batches b ON b.country='KR' AND b.payload->>'work_task_id'=a.audit_task_id::text CROSS JOIN LATERAL jsonb_array_elements(coalesce(b.payload->'audit_findings','[]')) f WHERE a.country='KR' AND a.classification='unknown' AND f->>'job_key'=a.job_key AND f->>'classification'<>'unknown' ORDER BY a.run_id,a.job_key,b.checked_at DESC LIMIT 20",s=self.schema)).fetch_all(&self.pool).await?;
        for row in rows {
            let finding = &row["finding"];
            let class = finding["classification"].as_str().unwrap_or("unknown");
            ensure!(
                matches!(
                    class,
                    "unknown" | "not_discovered" | "discovered_not_verified"
                ),
                "unsupported historical audit classification"
            );
            let prior = finding["history"]["prior_manifest"]["run_id"].as_str();
            let evidence = finding.to_string();
            let actual:Option<String>=sqlx::query_scalar(&format!("UPDATE {}.omission_audit SET classification=$3,prior_run_id=$4,evidence=$5 WHERE run_id=$1 AND country='KR' AND job_key=$2 AND classification='unknown' RETURNING evidence",self.schema)).bind(row["run_id"].as_str()).bind(row["job_key"].as_str()).bind(class).bind(prior).bind(&evidence).fetch_optional(&self.pool).await?;
            if let Some(actual) = actual {
                ensure!(actual == evidence, "audit projection readback mismatch");
            }
        }
        Ok(())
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
        retry_sql(RetrySafety::RollbackOnly, || {
            self.finish_verification_once(country, key, token, payload.clone(), reason)
        })
        .await
    }
    async fn finish_verification_once(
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
        .bind(if reason.is_some() {
            None
        } else {
            batch.as_deref()
        })
        .bind(reason)
        .fetch_one(&mut *tx)
        .await?;
        if !ok {
            tx.rollback().await?;
            return Err(LeaseRejected.into());
        }
        tx.commit().await?;
        Ok(batch)
    }
    pub async fn commit_page(&self, page: PageCommit<'_>) -> Result<String> {
        retry_sql(RetrySafety::RollbackOnly, || {
            self.commit_page_once(page.clone())
        })
        .await
    }
    async fn commit_page_once(&self, page: PageCommit<'_>) -> Result<String> {
        let PageCommit {
            country,
            task,
            token,
            items,
            observed,
            next,
            terminal,
            payload,
        } = page;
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
    pub async fn preparation_by_id(&self, id: &str) -> Result<Option<Value>> {
        Ok(sqlx::query_scalar(&format!(
            "SELECT to_jsonb(r) FROM {}.ranking_runs r WHERE run_id=$1",
            self.schema
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }
    /// Preserve preparation identity while invalidating scores derived from older private criteria.
    pub async fn ensure_preparation_policy(&self, id: &str) -> Result<()> {
        self.permit(Country::KR, Operation::Prepare)?;
        let mut tx = self.pool.begin().await?;
        let row:(String,bool)=sqlx::query_as(&format!("SELECT model_version,finalized_at IS NOT NULL FROM {}.ranking_runs WHERE run_id=$1 FOR UPDATE",self.schema)).bind(id).fetch_one(&mut *tx).await?;
        let mut versions: Value = serde_json::from_str(&row.0).unwrap_or(json!({}));
        if !versions.is_object() {
            versions = json!({});
        }
        let mut changed = false;
        for country in [Country::KR, Country::CA] {
            if country == Country::CA && self.profile.role == Role::KrDaily {
                continue;
            }
            if versions[country.as_str()] == self.policy_fingerprint {
                continue;
            }
            ensure!(
                !row.1,
                "finalized preparation private criteria changed; reassessment required"
            );
            changed = true;
            sqlx::query(&format!(
                "UPDATE {}.candidate_scores SET assessed_at=NULL WHERE run_id=$1 AND country=$2",
                self.schema
            ))
            .bind(id)
            .bind(country.as_str())
            .execute(&mut *tx)
            .await?;
            sqlx::query(&format!("UPDATE {}.priority_verification_queue SET state='pending',attempted_at=NULL,evidence=NULL,linkedin_state='pending',linkedin_display=NULL,linkedin_url=NULL,linkedin_checked_at=NULL WHERE run_id=$1 AND country=$2",self.schema)).bind(id).bind(country.as_str()).execute(&mut *tx).await?;
            versions[country.as_str()] = json!(self.policy_fingerprint);
        }
        if !changed {
            tx.rollback().await?;
            return Ok(());
        }
        sqlx::query(&format!(
            "UPDATE {}.ranking_runs SET model_version=$2 WHERE run_id=$1",
            self.schema
        ))
        .bind(id)
        .bind(versions.to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn retry_limited_assessments(&self, id: &str) -> Result<u64> {
        self.permit(Country::KR, Operation::Prepare)?;
        let n=sqlx::query(&format!("UPDATE {s}.candidate_scores SET assessed_at=NULL WHERE run_id=$1 AND grade='V4' AND (country='KR' OR $2) AND EXISTS(SELECT 1 FROM {s}.ranking_runs WHERE run_id=$1 AND finalized_at IS NULL)",s=self.schema)).bind(id).bind(self.profile.role==Role::Weekly).execute(&self.pool).await?.rows_affected();
        Ok(n)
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
    pub async fn additional_candidates(&self, id: &str) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar(&format!("SELECT DISTINCT ON(s.country,s.canonical_identity) to_jsonb(s) FROM {s}.candidate_scores s WHERE s.run_id=$1 AND s.assessed_at IS NOT NULL AND s.fit_score>=60 AND s.technical>=20 AND s.eligibility<>'ineligible' AND s.grade<>'V5' AND s.exclusion_reason IS NULL AND s.posting_url LIKE 'https://%' AND NOT EXISTS(SELECT 1 FROM {s}.ranking_results r JOIN {s}.candidate_scores t ON t.run_id=r.run_id AND t.country=r.country AND t.job_key=r.job_key WHERE r.run_id=s.run_id AND t.country=s.country AND t.canonical_identity=s.canonical_identity) ORDER BY s.country,s.canonical_identity,s.fit_score DESC,s.job_key",s=self.schema)).bind(id).fetch_all(&self.pool).await?)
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
pub fn effective_fingerprint(base: &str, role: Role) -> String {
    crate::engine::hash(&json!({"base":base,"role":role}).to_string())
}
