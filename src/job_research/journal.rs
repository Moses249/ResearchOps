use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

#[derive(Clone)]
pub struct Journal {
    path: PathBuf,
}
pub struct ArtifactRecord<'a> {
    pub run: &'a str,
    pub input_hash: &'a str,
    pub template_hash: &'a str,
    pub html: &'a str,
    pub plain: &'a str,
    pub manifest: &'a Value,
    pub gates: &'a Value,
}
impl Journal {
    pub fn begin_readback(
        &self,
        run: &str,
        session: &str,
        profile: &str,
        reference: &Value,
        expected: &Value,
    ) -> Result<i64> {
        let db = self.connection()?;
        db.execute("INSERT INTO job_events(run_id,session_id,created_at,kind,payload) VALUES(?1,?2,?3,'readback_pending',?4)",params![run,session,crate::engine::now(),json!({"profile_fingerprint":profile,"reference":reference,"expected_sha256":crate::engine::hash(&expected.to_string()),"recovery_payload":expected}).to_string()])?;
        Ok(db.last_insert_rowid())
    }
    pub fn pending_readbacks(&self, profile: &str) -> Result<Vec<Value>> {
        let db = self.connection()?;
        let mut q=db.prepare("SELECT p.id,p.run_id,json_remove(p.payload,'$.recovery_payload') FROM job_events p WHERE p.kind='readback_pending' AND json_extract(p.payload,'$.profile_fingerprint')=?1 AND NOT EXISTS(SELECT 1 FROM job_events r WHERE r.kind IN ('readback_verified','readback_aborted') AND json_extract(r.payload,'$.proof_id')=p.id) ORDER BY p.id")?;
        let rows=q.query_map([profile],|r|{let payload:String=r.get(2)?;Ok(json!({"id":r.get::<_,i64>(0)?,"run_id":r.get::<_,String>(1)?,"payload":serde_json::from_str::<Value>(&payload).unwrap_or(Value::Null)}))})?.collect::<std::result::Result<Vec<_>,_>>()?;
        Ok(rows)
    }
    pub fn resolve_readback(&self, proof: i64, actual: &Value) -> Result<()> {
        let db = self.connection()?;
        let (run, payload): (String, String) = db.query_row(
            "SELECT run_id,payload FROM job_events WHERE id=?1 AND kind='readback_pending'",
            [proof],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let expected: Value = serde_json::from_str(&payload)?;
        ensure!(
            expected["expected_sha256"] == crate::engine::hash(&actual.to_string()),
            "readback_hash_mismatch"
        );
        db.execute("INSERT INTO job_events(run_id,created_at,kind,payload) VALUES(?1,?2,'readback_verified',?3)",params![run,crate::engine::now(),json!({"proof_id":proof,"actual_sha256":crate::engine::hash(&actual.to_string())}).to_string()])?;
        Ok(())
    }
    pub fn abort_readback(&self, proof: i64, reason: &str) -> Result<()> {
        let db = self.connection()?;
        let run: String = db.query_row(
            "SELECT run_id FROM job_events WHERE id=?1 AND kind='readback_pending'",
            [proof],
            |r| r.get(0),
        )?;
        ensure!(
            matches!(
                reason,
                "transaction_rolled_back" | "older_lease_fenced" | "assessment_attempt_fenced"
            ),
            "unproven abort reason"
        );
        db.execute("INSERT INTO job_events(run_id,created_at,kind,payload) VALUES(?1,?2,'readback_aborted',?3)",params![run,crate::engine::now(),json!({"proof_id":proof,"reason":reason}).to_string()])?;
        Ok(())
    }
    pub fn open(path: &Path) -> Result<Self> {
        let journal = Self { path: path.into() };
        let db = journal.connection()?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS job_runs(id TEXT PRIMARY KEY,role TEXT NOT NULL,created_at INTEGER NOT NULL,seed_as_of TEXT NOT NULL,report_as_of TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'IN_PROGRESS',remote_id TEXT);
        CREATE TABLE IF NOT EXISTS job_sessions(id TEXT PRIMARY KEY,run_id TEXT NOT NULL,started_at INTEGER NOT NULL,ended_at INTEGER,stage TEXT NOT NULL,status TEXT NOT NULL,diagnostic TEXT);
        CREATE UNIQUE INDEX IF NOT EXISTS job_one_active ON job_sessions(run_id) WHERE status='running';
        CREATE TABLE IF NOT EXISTS job_events(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL,session_id TEXT,created_at INTEGER NOT NULL,kind TEXT NOT NULL,payload TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS job_artifacts(id TEXT PRIMARY KEY,run_id TEXT NOT NULL,created_at INTEGER NOT NULL,input_hash TEXT NOT NULL,template_hash TEXT NOT NULL,html TEXT NOT NULL,plain TEXT NOT NULL,manifest TEXT NOT NULL,gates TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS job_delivery_intents(id TEXT PRIMARY KEY,artifact_id TEXT NOT NULL,duplicate_key TEXT NOT NULL UNIQUE,status TEXT NOT NULL,created_at INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS job_delivery_events(id INTEGER PRIMARY KEY,intent_id TEXT NOT NULL,created_at INTEGER NOT NULL,state TEXT NOT NULL,payload TEXT NOT NULL);")?;
        for table in ["job_events", "job_artifacts", "job_delivery_events"] {
            for action in ["UPDATE", "DELETE"] {
                db.execute_batch(&format!("CREATE TRIGGER IF NOT EXISTS {table}_no_{action} BEFORE {action} ON {table} BEGIN SELECT RAISE(ABORT,'append-only job ledger'); END;"))?;
            }
        }
        Ok(journal)
    }
    fn connection(&self) -> Result<Connection> {
        let c = Connection::open(&self.path)?;
        c.busy_timeout(Duration::from_secs(3))?;
        Ok(c)
    }
    pub fn create(&self, role: &str, date: &str) -> Result<Value> {
        ensure!(matches!(role, "kr_daily" | "weekly"), "invalid role");
        let id = Uuid::new_v4().to_string();
        self.connection()?.execute("INSERT INTO job_runs(id,role,created_at,seed_as_of,report_as_of) VALUES(?1,?2,?3,?4,?4)",params![id,role,crate::engine::now(),date])?;
        self.detail(&id)
    }
    pub fn runs(&self) -> Result<Vec<Value>> {
        let db = self.connection()?;
        let mut q =
            db.prepare("SELECT id FROM job_runs ORDER BY created_at DESC,rowid DESC LIMIT 100")?;
        let ids = q
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ids.iter().map(|id| self.detail(id)).collect()
    }
    pub fn detail(&self, id: &str) -> Result<Value> {
        let mut connection = self.connection()?;
        // Run and latest session must describe the same committed snapshot.
        let db = connection.transaction()?;
        let mut value=db.query_row("SELECT id,role,created_at,seed_as_of,report_as_of,status,remote_id FROM job_runs WHERE id=?1",[id],|r|Ok(json!({"id":r.get::<_,String>(0)?,"role":r.get::<_,String>(1)?,"created_at":r.get::<_,i64>(2)?,"seed_as_of":r.get::<_,String>(3)?,"report_as_of":r.get::<_,String>(4)?,"status":r.get::<_,String>(5)?,"remote_id":r.get::<_,Option<String>>(6)?})))?;
        let session:Option<Value>=db.query_row("SELECT id,stage,status,diagnostic FROM job_sessions WHERE run_id=?1 ORDER BY started_at DESC,rowid DESC LIMIT 1",[id],|r|{let diagnostic:Option<String>=r.get(3)?;Ok(json!({"id":r.get::<_,String>(0)?,"stage":r.get::<_,String>(1)?,"status":r.get::<_,String>(2)?,"diagnostic":diagnostic.and_then(|s|serde_json::from_str::<Value>(&s).ok())}))}).optional()?;
        value["session"] = json!(session);
        db.commit()?;
        Ok(value)
    }
    pub fn begin(&self, id: &str) -> Result<String> {
        ensure!(
            self.detail(id)?["status"] != "COMPLETE",
            "completed run requires a new research run"
        );
        let session = Uuid::new_v4().to_string();
        self.connection()?.execute("INSERT INTO job_sessions(id,run_id,started_at,stage,status) VALUES(?1,?2,?3,'preflight','running')",params![session,id,crate::engine::now()]).map_err(|_|anyhow::anyhow!("execution already active or storage unavailable"))?;
        Ok(session)
    }
    pub fn has_active(&self) -> Result<bool> {
        Ok(self.connection()?.query_row(
            "SELECT EXISTS(SELECT 1 FROM job_sessions WHERE status='running')",
            [],
            |r| r.get(0),
        )?)
    }
    pub fn has_uncertain(&self) -> Result<bool> {
        Ok(self.connection()?.query_row("SELECT EXISTS(SELECT 1 FROM job_delivery_intents WHERE status IN ('sending','sent_unconfirmed')) OR EXISTS(SELECT 1 FROM job_events p WHERE p.kind='readback_pending' AND NOT EXISTS(SELECT 1 FROM job_events r WHERE r.kind IN ('readback_verified','readback_aborted') AND json_extract(r.payload,'$.proof_id')=p.id))",[],|r|r.get(0))?)
    }
    pub fn has_legacy_scope(
        &self,
        profile: &super::profile::JobProfile,
        database: &super::profile::DatabaseConfig,
    ) -> Result<bool> {
        if database.backend != crate::settings::types::DatabaseBackend::Supabase
            || database.workspace_id.is_some()
        {
            return Ok(false);
        }
        let base = profile.fingerprint(database)?;
        let daily = super::postgres::effective_fingerprint(&base, super::types::Role::KrDaily);
        let weekly = super::postgres::effective_fingerprint(&base, super::types::Role::Weekly);
        Ok(self.connection()?.query_row("SELECT EXISTS(SELECT 1 FROM job_events WHERE kind='profile_binding' AND json_extract(payload,'$.fingerprint') IN (?1,?2))",params![daily,weekly],|r|r.get(0))?)
    }
    pub fn ensure_reconnect(
        &self,
        profile: &super::profile::JobProfile,
        database: &super::profile::DatabaseConfig,
    ) -> Result<()> {
        let db = self.connection()?;
        let mut query=db.prepare("SELECT r.role,(SELECT json_extract(b.payload,'$.fingerprint') FROM job_events b WHERE b.run_id=r.id AND b.kind='profile_binding' ORDER BY b.id LIMIT 1) FROM job_runs r WHERE r.id IN (SELECT a.run_id FROM job_delivery_intents d JOIN job_artifacts a ON a.id=d.artifact_id WHERE d.status IN ('sending','sent_unconfirmed') UNION SELECT p.run_id FROM job_events p WHERE p.kind='readback_pending' AND NOT EXISTS(SELECT 1 FROM job_events v WHERE v.kind IN ('readback_verified','readback_aborted') AND json_extract(v.payload,'$.proof_id')=p.id))")?;
        let rows = query.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })?;
        for row in rows {
            let (role, binding) = row?;
            let role = serde_json::from_value(json!(role))?;
            let fingerprint =
                super::postgres::effective_fingerprint(&profile.fingerprint(database)?, role);
            ensure!(
                binding.as_deref() == Some(&fingerprint),
                "resolve uncertain work in its original workspace before switching"
            );
        }
        Ok(())
    }
    pub fn bind_profile(&self, run: &str, fingerprint: &str) -> Result<()> {
        self.detail(run)?;
        let mut db = self.connection()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing:Option<String>=tx.query_row("SELECT json_extract(payload,'$.fingerprint') FROM job_events WHERE run_id=?1 AND kind='profile_binding' ORDER BY id LIMIT 1",[run],|r|r.get(0)).optional()?;
        if let Some(existing) = existing {
            ensure!(
                existing == fingerprint,
                "run profile scope changed; create a new run"
            );
        } else {
            tx.execute("INSERT INTO job_events(run_id,created_at,kind,payload) VALUES(?1,?2,'profile_binding',?3)",params![run,crate::engine::now(),json!({"fingerprint":fingerprint}).to_string()])?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn matches_profile(&self, run: &str, fingerprint: &str) -> Result<bool> {
        Ok(self.connection()?.query_row("SELECT EXISTS(SELECT 1 FROM job_events WHERE run_id=?1 AND kind='profile_binding' AND json_extract(payload,'$.fingerprint')=?2)",params![run,fingerprint],|r|r.get(0))?)
    }
    pub fn pending_improvement(&self, run: &str) -> Result<Option<Value>> {
        let raw:Option<String>=self.connection()?.query_row("SELECT payload FROM job_events e WHERE run_id=?1 AND kind='improvement_requested' AND NOT EXISTS(SELECT 1 FROM job_events WHERE run_id=?1 AND kind='improvement_applied') ORDER BY id LIMIT 1",[run],|r|r.get(0)).optional()?;
        raw.map(|s| Ok(serde_json::from_str(&s)?)).transpose()
    }
    pub fn session_counts(&self, session: &str) -> Result<Value> {
        let db = self.connection()?;
        let mut q =
            db.prepare("SELECT kind,count(*) FROM job_events WHERE session_id=?1 GROUP BY kind")?;
        let counts = q
            .query_map([session], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut value = json!({});
        for (kind, count) in counts {
            value[kind] = json!(count);
        }
        Ok(value)
    }
    pub fn record_market_observation(
        &self,
        run: &str,
        session: &str,
        payload: &Value,
    ) -> Result<Value> {
        self.event(run, session, "market_observation", payload)?;
        let (id,actual):(i64,String)=self.connection()?.query_row("SELECT id,payload FROM job_events WHERE run_id=?1 AND session_id=?2 AND kind='market_observation' ORDER BY id DESC LIMIT 1",params![run,session],|r|Ok((r.get(0)?,r.get(1)?)))?;
        ensure!(
            serde_json::from_str::<Value>(&actual)? == *payload,
            "market observation local readback mismatch"
        );
        Ok(
            json!({"event_id":id,"sha256":crate::engine::hash(&actual),"remote_batch_id":payload["remote_batch_id"]}),
        )
    }
    pub fn verify_market_observation(&self, run: &str, proof: &Value) -> Result<()> {
        let id = proof["event_id"]
            .as_i64()
            .context("market observation proof missing")?;
        let actual:String=self.connection()?.query_row("SELECT payload FROM job_events WHERE id=?1 AND run_id=?2 AND kind='market_observation'",params![id,run],|r|r.get(0))?;
        ensure!(
            proof["sha256"] == crate::engine::hash(&actual),
            "market observation proof mismatch"
        );
        ensure!(
            proof["remote_batch_id"] == serde_json::from_str::<Value>(&actual)?["remote_batch_id"],
            "market archive reference mismatch"
        );
        Ok(())
    }
    pub fn event(&self, run: &str, session: &str, kind: &str, payload: &Value) -> Result<()> {
        let mut db = self.connection()?;
        let tx = db.transaction()?;
        tx.execute("INSERT INTO job_events(run_id,session_id,created_at,kind,payload) VALUES(?1,?2,?3,?4,?5)",params![run,session,crate::engine::now(),kind,payload.to_string()])?;
        tx.execute(
            "UPDATE job_sessions SET stage=?2 WHERE id=?1 AND status='running'",
            params![session, kind],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn finish(
        &self,
        run: &str,
        session: &str,
        diagnostic: &Value,
        complete: bool,
    ) -> Result<()> {
        let mut db = self.connection()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure!(tx.execute("UPDATE job_sessions SET status='completed',ended_at=?2,diagnostic=?3 WHERE id=?1 AND run_id=?4 AND status='running'",params![session,crate::engine::now(),diagnostic.to_string(),run])?==1,"session not active");
        tx.execute(
            "UPDATE job_runs SET status=?2 WHERE id=?1",
            params![run, if complete { "COMPLETE" } else { "PARTIAL" }],
        )?;
        tx.commit()?;
        Ok(())
    }
    /// Called only on process startup, before any new job worker exists.
    pub fn recover(&self) -> Result<usize> {
        let mut db = self.connection()?;
        let tx = db.transaction()?;
        tx.execute("UPDATE job_runs SET status='PARTIAL' WHERE id IN(SELECT run_id FROM job_sessions WHERE status='running')",[])?;
        let n=tx.execute("UPDATE job_sessions SET status='interrupted',ended_at=?1,diagnostic=?2 WHERE status='running'",params![crate::engine::now(),json!({"code":"process_restarted","resume":"inspect_remote_leases_and_readbacks"}).to_string()])?;
        tx.execute(
            "UPDATE job_delivery_intents SET status='sent_unconfirmed' WHERE status='sending'",
            [],
        )?;
        tx.commit()?;
        Ok(n)
    }
    pub fn bind_preparation(&self, id: &str, remote: &str, seed_date: &str) -> Result<()> {
        ensure!(self.connection()?.execute("UPDATE job_runs SET remote_id=?2,seed_as_of=?3 WHERE id=?1 AND (remote_id IS NULL OR (remote_id=?2 AND seed_as_of=?3))",params![id,remote,seed_date])?==1,"preparation identity/date cannot change");
        Ok(())
    }
    pub fn prepare_delivery(&self, artifact: &str, key: &str) -> Result<Value> {
        ensure!(
            self.artifact(artifact)?["gates"]["ready"] == true,
            "report is not ready for delivery"
        );
        let db = self.connection()?;
        let id = Uuid::new_v4().to_string();
        db.execute("INSERT INTO job_delivery_intents(id,artifact_id,duplicate_key,status,created_at) VALUES(?1,?2,?3,'prepared',?4) ON CONFLICT(duplicate_key) DO NOTHING",params![id,artifact,key,crate::engine::now()])?;
        let actual: String = db.query_row(
            "SELECT id FROM job_delivery_intents WHERE duplicate_key=?1",
            [key],
            |r| r.get(0),
        )?;
        let intent = self.delivery(&actual)?;
        if intent["artifact_id"] != artifact {
            let previous = self.artifact(
                intent["artifact_id"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("original artifact missing"))?,
            )?;
            let current = self.artifact(artifact)?;
            ensure!(
                previous["html"] == current["html"] && previous["plain"] == current["plain"],
                "duplicate artifact content differs"
            );
            db.execute("INSERT INTO job_events(run_id,created_at,kind,payload) VALUES(?1,?2,'delivery_alias',?3)",params![current["run_id"].as_str(),crate::engine::now(),json!({"artifact_id":artifact,"intent_id":actual,"original_artifact_id":intent["artifact_id"]}).to_string()])?;
        }
        Ok(intent)
    }
    pub fn delivery(&self, id: &str) -> Result<Value> {
        Ok(self.connection()?.query_row("SELECT artifact_id,status,created_at FROM job_delivery_intents WHERE id=?1",[id],|r|Ok(json!({"id":id,"artifact_id":r.get::<_,String>(0)?,"status":r.get::<_,String>(1)?,"created_at":r.get::<_,i64>(2)?})))?)
    }
    pub fn artifact_deliveries(&self, artifact: &str) -> Result<Vec<Value>> {
        let db = self.connection()?;
        let mut q = db.prepare(
            "SELECT id FROM job_delivery_intents WHERE artifact_id=?1 OR id IN(SELECT json_extract(payload,'$.intent_id') FROM job_events WHERE kind='delivery_alias' AND json_extract(payload,'$.artifact_id')=?1) ORDER BY created_at DESC",
        )?;
        let ids = q
            .query_map([artifact], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ids.iter().map(|id| self.delivery(id)).collect()
    }
    pub fn claim_delivery(&self, id: &str) -> Result<()> {
        ensure!(self.connection()?.execute("UPDATE job_delivery_intents SET status='sending' WHERE id=?1 AND status='prepared'",[id])?==1,"delivery is already in progress or uncertain");
        Ok(())
    }
    pub fn delivery_event(&self, id: &str, state: &str, payload: &Value) -> Result<()> {
        ensure!(
            matches!(state, "sent_unconfirmed" | "verified" | "failed"),
            "invalid delivery outcome"
        );
        let mut db = self.connection()?;
        let tx = db.transaction()?;
        ensure!(
            tx.execute(
                "UPDATE job_delivery_intents SET status=?2 WHERE id=?1 AND status<>'verified'",
                params![id, state]
            )? == 1,
            "delivery missing or already verified"
        );
        tx.execute("INSERT INTO job_delivery_events(intent_id,created_at,state,payload) VALUES(?1,?2,?3,?4)",params![id,crate::engine::now(),state,payload.to_string()])?;
        tx.commit()?;
        ensure!(
            self.delivery(id)?["status"] == state,
            "delivery readback failed"
        );
        Ok(())
    }
    pub fn complete_delivered_run(&self, artifact: &str, intent: &str) -> Result<()> {
        let receipt = self.delivery(intent)?;
        let alias:bool=self.connection()?.query_row("SELECT EXISTS(SELECT 1 FROM job_events WHERE kind='delivery_alias' AND json_extract(payload,'$.artifact_id')=?1 AND json_extract(payload,'$.intent_id')=?2)",params![artifact,intent],|r|r.get(0))?;
        ensure!(
            (receipt["artifact_id"] == artifact || alias) && receipt["status"] == "verified",
            "verified delivery receipt required"
        );
        self.connection()?.execute("UPDATE job_runs SET status='COMPLETE' WHERE id=(SELECT run_id FROM job_artifacts WHERE id=?1)",[artifact])?;
        Ok(())
    }
    pub fn save_artifact(&self, record: ArtifactRecord<'_>) -> Result<String> {
        let ArtifactRecord {
            run,
            input_hash,
            template_hash,
            html,
            plain,
            manifest,
            gates,
        } = record;
        self.detail(run)?;
        let mut gates = gates.clone();
        gates["html_sha256"] = json!(crate::engine::hash(html));
        gates["plain_sha256"] = json!(crate::engine::hash(plain));
        let id = Uuid::new_v4().to_string();
        let db = self.connection()?;
        db.execute(
            "INSERT INTO job_artifacts VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                id,
                run,
                crate::engine::now(),
                input_hash,
                template_hash,
                html,
                plain,
                manifest.to_string(),
                gates.to_string()
            ],
        )?;
        let actual = self.artifact(&id)?;
        ensure!(
            actual["html"] == html
                && actual["plain"] == plain
                && actual["manifest"] == *manifest
                && actual["gates"] == gates,
            "artifact readback mismatch"
        );
        Ok(id)
    }
    pub fn artifacts(&self, run: &str) -> Result<Vec<Value>> {
        let db = self.connection()?;
        let mut q=db.prepare("SELECT id,created_at,gates FROM job_artifacts WHERE run_id=?1 ORDER BY created_at DESC,rowid DESC")?;
        let mut rows=q.query_map([run],|r|{let gates:String=r.get(2)?;Ok(json!({"id":r.get::<_,String>(0)?,"created_at":r.get::<_,i64>(1)?,"gates":serde_json::from_str::<Value>(&gates).unwrap_or(Value::Null)}))})?.collect::<std::result::Result<Vec<_>,_>>()?;
        for row in &mut rows {
            row["gates"] = self.artifact(row["id"].as_str().unwrap_or_default())?["gates"].clone();
        }
        Ok(rows)
    }
    pub fn artifact(&self, id: &str) -> Result<Value> {
        let mut artifact=self.connection()?.query_row("SELECT run_id,html,plain,input_hash,template_hash,manifest,gates FROM job_artifacts WHERE id=?1",[id],|r|{let manifest:String=r.get(5)?;let gates:String=r.get(6)?;Ok(json!({"id":id,"run_id":r.get::<_,String>(0)?,"html":r.get::<_,String>(1)?,"plain":r.get::<_,String>(2)?,"input_hash":r.get::<_,String>(3)?,"template_hash":r.get::<_,String>(4)?,"manifest":serde_json::from_str::<Value>(&manifest).unwrap_or(Value::Null),"gates":serde_json::from_str::<Value>(&gates).unwrap_or(Value::Null)}))})?;
        if artifact["gates"]["html_sha256"].is_string()
            && artifact["gates"]["plain_sha256"].is_string()
        {
            ensure!(
                artifact["gates"]["html_sha256"]
                    == crate::engine::hash(artifact["html"].as_str().unwrap_or_default())
                    && artifact["gates"]["plain_sha256"]
                        == crate::engine::hash(artifact["plain"].as_str().unwrap_or_default()),
                "artifact body integrity mismatch"
            );
        } else {
            artifact["gates"]["ready"] = json!(false);
            artifact["gates"]["integrity"] = json!("legacy_unverified");
        }
        Ok(artifact)
    }
}
