use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Child, ChildStdout, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[tokio::test]
async fn native_server_rejects_non_loopback_before_creating_data() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("must-not-exist.db");
    let result = researchops::web::serve(db.clone(), "0.0.0.0:0".parse().unwrap()).await;
    assert!(result.unwrap_err().to_string().contains("loopback"));
    assert!(!db.exists());
}

struct Server {
    child: Child,
    port: u16,
    _stdout: BufReader<ChildStdout>,
    _dir: tempfile::TempDir,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Server {
    fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_researchops"))
            .arg("--db")
            .arg(dir.path().join("http.db"))
            .args(["serve", "--port", "0"])
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        // Let the child retain the OS-assigned port. Releasing a reservation
        // before spawn lets parallel tests mistake another server for their own.
        let mut startup = String::new();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        stdout.read_line(&mut startup).unwrap();
        let port = startup
            .trim()
            .rsplit(':')
            .next()
            .expect("server startup address")
            .parse()
            .expect("server must announce its bound port");
        let mut server = Self {
            child,
            port,
            _stdout: stdout,
            _dir: dir,
        };
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                break;
            }
            assert!(
                server.child.try_wait().unwrap().is_none(),
                "server exited before becoming ready"
            );
            assert!(Instant::now() < deadline, "server readiness timed out");
            thread::sleep(Duration::from_millis(25));
        }
        server
    }

    fn request(&self, method: &str, path: &str, content_type: &str, body: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        write!(stream,"{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",self.port,body.len()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
        // Axum emits Content-Length for these buffered JSON/HTML/text responses.
        assert!(!headers
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked"));
        (status, body.to_string())
    }

    fn json(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let (status, content) = self.request(method, path, "application/json", &body.to_string());
        (status, serde_json::from_str(&content).unwrap())
    }
}

#[test]
fn job_api_preserves_partial_runs_and_protects_session_connections() {
    let server = Server::start();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap();
        let base = format!("http://127.0.0.1:{}", server.port);
        let cfg: Value = client
            .get(format!("{base}/api/job-research/connections"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(cfg["database"]["configured"], false);
        let csrf = cfg["csrf"].as_str().unwrap();
        let path = format!("{base}/api/job-research/runs");
        assert_eq!(
            client
                .post(&path)
                .json(&json!({"role":"kr_daily"}))
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
        assert_eq!(
            client
                .post(&path)
                .header("X-ResearchOps-CSRF", csrf)
                .header("Origin", "https://untrusted.example")
                .json(&json!({"role":"kr_daily"}))
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
        assert_eq!(
            client
                .post(&path)
                .header("X-ResearchOps-CSRF", csrf)
                .json(&json!({"role":"kr_daily","unknown":true}))
                .send()
                .await
                .unwrap()
                .status(),
            422
        );
        let run: Value = client
            .post(&path)
            .header("X-ResearchOps-CSRF", csrf)
            .json(&json!({"role":"kr_daily"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let id = run["id"].as_str().unwrap();
        let response = client
            .post(format!("{base}/api/job-research/runs/{id}/execute"))
            .header("X-ResearchOps-CSRF", csrf)
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 202);
        let mut observed = Value::Null;
        for _ in 0..40 {
            observed = client
                .get(format!("{base}/api/job-research/runs/{id}"))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            if observed["session"]["status"] != "running" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(observed["status"], "PARTIAL");
        assert_eq!(
            observed["session"]["diagnostic"]["error"],
            "database_connection_missing"
        );
        let canary = "private-search-token-canary";
        assert!(client
            .put(format!("{base}/api/job-research/connections/search"))
            .header("X-ResearchOps-CSRF", csrf)
            .json(&json!({"key":canary}))
            .send()
            .await
            .unwrap()
            .status()
            .is_success());
        let body = client
            .get(format!("{base}/api/job-research/connections"))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert!(!body.contains(canary));
        assert!(
            client
                .get(format!("{base}/jobs"))
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap()
                .contains("Follow the evidence.")
                || client
                    .get(format!("{base}/jobs"))
                    .send()
                    .await
                    .unwrap()
                    .text()
                    .await
                    .unwrap()
                    .contains("FOLLOW THE EVIDENCE.")
        );
    });
}

#[test]
fn legacy_supabase_reconnection_preserves_original_scope_for_omitted_and_null_ids() {
    use researchops::job_research::{
        journal::Journal,
        postgres::effective_fingerprint,
        profile::{DatabaseConfig, JobProfile},
        types::Role,
    };
    let server = Server::start();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let client=reqwest::Client::builder().timeout(Duration::from_secs(10)).build().unwrap();
        let base=format!("http://127.0.0.1:{}",server.port);
        let state:Value=client.get(format!("{base}/api/job-research/connections")).send().await.unwrap().json().await.unwrap();let csrf=state["csrf"].as_str().unwrap();
        let mut profile:JobProfile=serde_json::from_str(include_str!("../docs/integrations/job-profile.example.json")).unwrap();profile.project_ref="xxxxxxxxxxxxxxxxxxxx".into();
        assert!(client.put(format!("{base}/api/job-research/connections/profile")).header("X-ResearchOps-CSRF",csrf).json(&profile).send().await.unwrap().status().is_success());
        let journal=Journal::open(&server._dir.path().join("http.db")).unwrap();let run=journal.create("kr_daily","2026-12-01").unwrap();let id=run["id"].as_str().unwrap();
        let mut input=json!({"backend":"supabase","url":"postgres://user:fixture-only@db.xxxxxxxxxxxxxxxxxxxx.supabase.co/postgres","schema":"private_jobs"});
        let config:DatabaseConfig=serde_json::from_value(input.clone()).unwrap();let fingerprint=effective_fingerprint(&profile.fingerprint(&config).unwrap(),Role::KrDaily);journal.bind_profile(id,&fingerprint).unwrap();
        let proof=journal.begin_readback(id,"session","legacy-proof-group",&json!({}),&json!({"pending":true})).unwrap();
        for null in [false,true] {
            if null {input["workspace_id"]=Value::Null;input["url"]=json!("postgres://user:repaired-fixture@db.xxxxxxxxxxxxxxxxxxxx.supabase.co/postgres");}
            let response=client.put(format!("{base}/api/job-research/connections/database")).header("X-ResearchOps-CSRF",csrf).json(&input).send().await.unwrap();assert_eq!(response.status(),200);
            let storage:Value=client.get(format!("{base}/api/settings/storage")).send().await.unwrap().json().await.unwrap();assert!(storage["selected_workspace"].is_null());
        }
        let initialized=client.post(format!("{base}/api/settings/storage/initialize")).header("X-ResearchOps-CSRF",csrf).json(&json!({})).send().await.unwrap();assert_eq!(initialized.status(),409);
        let mut switched=input.clone();switched["workspace_id"]=json!(uuid::Uuid::new_v4());
        assert_eq!(client.put(format!("{base}/api/job-research/connections/database")).header("X-ResearchOps-CSRF",csrf).json(&switched).send().await.unwrap().status(),409);
        let mut changed=profile.clone();changed.version="changed".into();
        assert_eq!(client.put(format!("{base}/api/job-research/connections/profile")).header("X-ResearchOps-CSRF",csrf).json(&changed).send().await.unwrap().status(),409);
        switched=input.clone();switched["schema"]=json!("different_schema");
        assert_eq!(client.put(format!("{base}/api/job-research/connections/database")).header("X-ResearchOps-CSRF",csrf).json(&switched).send().await.unwrap().status(),409);
        journal.abort_readback(proof,"transaction_rolled_back").unwrap();
        assert!(journal.matches_profile(id,&fingerprint).unwrap());
    });
}

#[test]
fn dashboard_api_runs_research_and_exports_the_gap() {
    let server = Server::start();
    let (status, page) = server.request("GET", "/", "text/plain", "");
    assert_eq!(status, 200);
    assert!(page.contains("Follow the evidence."));
    let spec: Value = serde_json::from_str(include_str!("../examples/research.json")).unwrap();
    let (status, created) = server.json("POST", "/api/runs", spec);
    assert_eq!(status, 201);
    let id = created["id"].as_str().unwrap();
    let (status, result) = server.json("POST", &format!("/api/runs/{id}/work"), json!({}));
    assert_eq!(status, 200);
    assert_eq!(result["processed"], 3);
    assert_eq!(result["run"]["status"], "partial");
    assert_eq!(result["run"]["covered_questions"], 2);
    let (_, replayed) = server.json("POST", &format!("/api/runs/{id}/work"), json!({}));
    assert_eq!(replayed["processed"], 0);
    let (status, report) =
        server.request("GET", &format!("/api/runs/{id}/report"), "text/plain", "");
    assert_eq!(status, 200);
    assert!(report.contains("**Gap:**"));
    assert!(report.contains("fixture://researchops/recovery"));
}

#[test]
fn api_rejects_invalid_specs_and_non_json_mutations() {
    let server = Server::start();
    let (status, err) = server.json(
        "POST",
        "/api/runs",
        json!({"objective":"x","questions":[],"sources":[]}),
    );
    assert_eq!(status, 400);
    assert!(err["error"].as_str().unwrap().contains("questions"));
    let (status, _) = server.request("POST", "/api/runs", "text/plain", "{}");
    assert_eq!(status, 415);
    let (status, _) = server.json("POST", "/api/runs/nonexistent/work", json!({"limit":0}));
    assert_eq!(status, 400);
    let (status, runs) = server.json("GET", "/api/runs", json!(null));
    assert_eq!(status, 200);
    assert_eq!(runs.as_array().unwrap().len(), 0);
}

#[test]
fn api_connection_is_session_only_and_redacts_credentials() {
    let server = Server::start();
    let (status, initial) = server.json("GET", "/api/connection", json!(null));
    assert_eq!(status, 200);
    assert_eq!(initial["configured"], false);
    let (status,saved)=server.json("POST","/api/connection",json!({"base_url":"https://example.com/v1","researcher_model":"r","verifier_model":"v","api_key":"never-return-this-key"}));
    assert_eq!(status, 200);
    assert_eq!(saved["has_key"], true);
    assert_eq!(saved["tested"], false);
    assert!(!saved.to_string().contains("never-return-this-key"));
    let (_, view) = server.json("GET", "/api/connection", json!(null));
    assert!(!view.to_string().contains("never-return-this-key"));
    let (status, _) = server.json("POST", "/api/runs/missing/agents", json!({}));
    assert_eq!(status, 400);
    let (_, cleared) = server.json("DELETE", "/api/connection", json!({}));
    assert_eq!(cleared["configured"], false);
}

#[test]
fn shared_execution_api_reports_system_completion_separately_from_business_partial() {
    let server = Server::start();
    let (status, contracts) = server.json("GET", "/api/contracts", json!(null));
    assert_eq!(status, 200);
    assert!(!contracts.as_array().unwrap().is_empty());
    // Exercise the completion boundary repeatedly while polling concurrently
    // with the background worker. Inactive must never accompany a stale running
    // snapshot from that same worker.
    for _ in 0..8 {
        let spec: Value = serde_json::from_str(include_str!("../examples/research.json")).unwrap();
        let (_, created) = server.json("POST", "/api/runs", spec);
        let id = created["id"].as_str().unwrap();
        let (status, _) = server.json(
            "POST",
            &format!("/api/runs/{id}/execute"),
            json!({"mode":"local","trigger":"scheduled"}),
        );
        assert_eq!(status, 202);
        let mut finished = None;
        for _ in 0..100 {
            let (_, run) = server.json("GET", &format!("/api/runs/{id}"), json!(null));
            if run["agent_active"] == false {
                finished = Some(run);
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let run = finished.expect("background execution did not finish");
        assert_eq!(run["execution"]["latest"]["system_status"], "completed");
        assert_eq!(run["execution"]["business_status"], "PARTIAL");
        assert_eq!(run["execution"]["latest"]["trigger"], "scheduled");
        assert_eq!(run["execution"]["counts"]["readback_verified"], 3);
        let (status, recovery) =
            server.json("GET", &format!("/api/runs/{id}/recovery"), json!(null));
        assert_eq!(status, 200);
        assert!(recovery["execution"]["resume"]["sql"]
            .as_str()
            .unwrap()
            .contains("?1"));
    }
}

#[test]
fn cli_execute_and_recovery_use_the_shared_runner() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("cli.db");
    let created = Command::new(env!("CARGO_BIN_EXE_researchops"))
        .arg("--db")
        .arg(&db)
        .args(["create", "--spec"])
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/research.json"))
        .output()
        .unwrap();
    assert!(created.status.success());
    let id = String::from_utf8(created.stdout)
        .unwrap()
        .trim()
        .to_string();
    let executed = Command::new(env!("CARGO_BIN_EXE_researchops"))
        .arg("--db")
        .arg(&db)
        .args(["execute", "--run", &id, "--trigger", "recovery"])
        .output()
        .unwrap();
    assert!(
        executed.status.success(),
        "{}",
        String::from_utf8_lossy(&executed.stderr)
    );
    let result: Value = serde_json::from_slice(&executed.stdout).unwrap();
    assert_eq!(result["business_status"], "PARTIAL");
    assert_eq!(result["after"]["readback_verified"], 3);
    let recovery = Command::new(env!("CARGO_BIN_EXE_researchops"))
        .arg("--db")
        .arg(&db)
        .args(["recovery", "--run", &id])
        .output()
        .unwrap();
    assert!(recovery.status.success());
    let value: Value = serde_json::from_slice(&recovery.stdout).unwrap();
    assert_eq!(value["runs"][0]["run_id"], id);
}
