use anyhow::{ensure, Result};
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
impl Journal {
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
        let db = self.connection()?;
        let mut value=db.query_row("SELECT id,role,created_at,seed_as_of,report_as_of,status,remote_id FROM job_runs WHERE id=?1",[id],|r|Ok(json!({"id":r.get::<_,String>(0)?,"role":r.get::<_,String>(1)?,"created_at":r.get::<_,i64>(2)?,"seed_as_of":r.get::<_,String>(3)?,"report_as_of":r.get::<_,String>(4)?,"status":r.get::<_,String>(5)?,"remote_id":r.get::<_,Option<String>>(6)?})))?;
        let session:Option<Value>=db.query_row("SELECT id,stage,status,diagnostic FROM job_sessions WHERE run_id=?1 ORDER BY started_at DESC,rowid DESC LIMIT 1",[id],|r|{let diagnostic:Option<String>=r.get(3)?;Ok(json!({"id":r.get::<_,String>(0)?,"stage":r.get::<_,String>(1)?,"status":r.get::<_,String>(2)?,"diagnostic":diagnostic.and_then(|s|serde_json::from_str::<Value>(&s).ok())}))}).optional()?;
        value["session"] = json!(session);
        Ok(value)
    }
    pub fn begin(&self, id: &str) -> Result<String> {
        self.detail(id)?;
        let session = Uuid::new_v4().to_string();
        self.connection()?.execute("INSERT INTO job_sessions(id,run_id,started_at,stage,status) VALUES(?1,?2,?3,'preflight','running')",params![session,id,crate::engine::now()]).map_err(|_|anyhow::anyhow!("execution already active or storage unavailable"))?;
        Ok(session)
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
        self.connection()?.execute("UPDATE job_runs SET remote_id=?2,seed_as_of=?3 WHERE id=?1 AND (remote_id IS NULL OR remote_id=?2)",params![id,remote,seed_date])?;
        Ok(())
    }
    pub fn save_artifact(
        &self,
        run: &str,
        input_hash: &str,
        template_hash: &str,
        html: &str,
        plain: &str,
        manifest: &Value,
        gates: &Value,
    ) -> Result<String> {
        self.detail(run)?;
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
        let actual: String =
            db.query_row("SELECT html FROM job_artifacts WHERE id=?1", [&id], |r| {
                r.get(0)
            })?;
        ensure!(actual == html, "artifact readback mismatch");
        Ok(id)
    }
    pub fn artifacts(&self, run: &str) -> Result<Vec<Value>> {
        let db = self.connection()?;
        let mut q=db.prepare("SELECT id,created_at,gates FROM job_artifacts WHERE run_id=?1 ORDER BY created_at DESC,rowid DESC")?;
        let rows=q.query_map([run],|r|{let gates:String=r.get(2)?;Ok(json!({"id":r.get::<_,String>(0)?,"created_at":r.get::<_,i64>(1)?,"gates":serde_json::from_str::<Value>(&gates).unwrap_or(Value::Null)}))})?.collect::<std::result::Result<Vec<_>,_>>()?;
        Ok(rows)
    }
    pub fn artifact(&self, id: &str) -> Result<Value> {
        Ok(self.connection()?.query_row("SELECT run_id,html,plain,input_hash,template_hash,manifest,gates FROM job_artifacts WHERE id=?1",[id],|r|{let manifest:String=r.get(5)?;let gates:String=r.get(6)?;Ok(json!({"id":id,"run_id":r.get::<_,String>(0)?,"html":r.get::<_,String>(1)?,"plain":r.get::<_,String>(2)?,"input_hash":r.get::<_,String>(3)?,"template_hash":r.get::<_,String>(4)?,"manifest":serde_json::from_str::<Value>(&manifest).unwrap_or(Value::Null),"gates":serde_json::from_str::<Value>(&gates).unwrap_or(Value::Null)}))})?)
    }
}
