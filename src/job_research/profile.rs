use super::types::{Country, Role};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DatabaseConfig {
    pub url: String,
    pub schema: String,
    #[serde(default)]
    pub root_certificate: Option<String>,
    #[serde(default)]
    pub backend: crate::settings::types::DatabaseBackend,
    #[serde(default)]
    pub workspace_id: Option<uuid::Uuid>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub version: String,
    pub md5: String,
}
impl Pin {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.version.trim().is_empty() && self.version.len() <= 100,
            "invalid contract version"
        );
        ensure!(
            self.md5.len() == 32 && self.md5.bytes().all(|c| c.is_ascii_hexdigit()),
            "invalid contract pin"
        );
        Ok(())
    }
    pub fn verify(&self, body: &str) -> Result<()> {
        ensure!(
            format!("{:x}", md5::compute(body.as_bytes())).eq_ignore_ascii_case(&self.md5),
            "contract pin mismatch"
        );
        Ok(())
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceDefinition {
    pub id: String,
    pub country: Country,
    pub weekday: u8,
    pub lane: String,
    pub label: String,
    pub entry_point: String,
    pub entry_kind: String,
    pub allowed_hosts: Vec<String>,
    #[serde(default)]
    pub scope: Option<String>,
}
impl SourceDefinition {
    pub fn registry_kind(&self) -> Result<&'static str> {
        match self.entry_kind.as_str() {
            "brave_query" => Ok("query"),
            "lever_api" | "greenhouse_api" | "html" | "url" => Ok("list"),
            _ => anyhow::bail!("unsupported source adapter"),
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JobProfile {
    pub id: String,
    pub version: String,
    pub role: Role,
    pub project_ref: String,
    pub schema: String,
    pub contract: Pin,
    pub template: Pin,
    pub sources: Vec<SourceDefinition>,
    /// Exact employer career hosts, independently trusted beyond discovery hosts.
    #[serde(default)]
    pub official_job_hosts: Vec<String>,
    #[serde(default)]
    pub market_sources: Vec<SourceDefinition>,
    pub target_roles: Vec<String>,
    pub excluded_employers: Vec<String>,
    pub personal_context: String,
    #[serde(default)]
    pub canada_work_authorization_confirmed: bool,
    pub allowed_sender: String,
    pub allowed_recipients: Vec<String>,
    #[serde(default)]
    pub allow_operations: bool,
    #[serde(default)]
    pub allow_delivery: bool,
}
impl JobProfile {
    pub fn is_official_job_host(&self, host: &str) -> bool {
        self.official_job_hosts
            .iter()
            .any(|h| h.eq_ignore_ascii_case(host))
            || matches!(
                host,
                "jobs.lever.co"
                    | "api.lever.co"
                    | "boards.greenhouse.io"
                    | "job-boards.greenhouse.io"
                    | "boards-api.greenhouse.io"
            )
    }
    pub fn fingerprint(&self, config: &DatabaseConfig) -> Result<String> {
        let u = reqwest::Url::parse(&config.url)?;
        let mut value = serde_json::json!({"profile":self,"database":{"host":u.host_str(),"port":u.port_or_known_default(),"database":u.path(),"schema":config.schema}});
        if config.workspace_id.is_some()
            || config.backend != crate::settings::types::DatabaseBackend::Supabase
        {
            value["backend"] = serde_json::json!(config.backend);
            value["workspace_id"] = serde_json::json!(config.workspace_id);
        }
        Ok(crate::engine::hash(&value.to_string()))
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.project_ref.len() == 20
                && self
                    .project_ref
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
            "private project scope required"
        );
        quoted_schema(&self.schema)?;
        ensure!(
            self.personal_context.len() <= 20_000
                && self.target_roles.len() <= 100
                && self.excluded_employers.len() <= 200
                && self.market_sources.len() <= 15,
            "profile size limit exceeded"
        );
        ensure!(
            self.official_job_hosts.len() <= 200
                && self.official_job_hosts.iter().all(|h| {
                    !h.is_empty()
                        && h.len() <= 253
                        && h.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
                }),
            "invalid official job hosts"
        );
        ensure!(
            !self.id.is_empty() && self.id.len() <= 100 && !self.version.is_empty(),
            "invalid profile identity"
        );
        self.contract.validate()?;
        self.template.validate()?;
        ensure!(
            (self.contract.version == "v2.0" && self.template.version == "report-template-v2")
                || (self.contract.version == "local-job-v1"
                    && self.template.version == "local-report-v1"),
            "unsupported policy mapping"
        );
        ensure!(
            !self.target_roles.is_empty() && self.sources.len() <= 200,
            "invalid profile scope"
        );
        for s in &self.sources {
            s.registry_kind()?;
            ensure!(
                s.scope.as_deref().is_none_or(|scope| match scope {
                    "KR_TOP" | "KR_REMOTE" => s.country == Country::KR,
                    "CA_BEST" | "CA_ENTRY" => s.country == Country::CA,
                    _ => false,
                }),
                "source scope and country disagree"
            );
            ensure!(
                (0..=7).contains(&s.weekday) && matches!(s.lane.as_str(), "discovery" | "audit"),
                "invalid source schedule"
            );
            ensure!(
                !s.id.is_empty() && !s.allowed_hosts.is_empty(),
                "invalid source definition"
            );
            ensure!(
                s.country == Country::KR || self.role == Role::Weekly,
                "daily profile cannot contain CA sources"
            );
        }
        ensure!(
            !self.allow_delivery || self.allow_operations && self.role == Role::Weekly,
            "delivery requires weekly operational permission"
        );
        if self.allow_delivery {
            ensure!(
                !self.allowed_recipients.is_empty() && !self.allowed_sender.is_empty(),
                "delivery allowlist missing"
            );
        }
        Ok(())
    }
}

pub fn quoted_schema(schema: &str) -> Result<String> {
    ensure!(
        !schema.is_empty()
            && schema.len() <= 63
            && schema
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            && schema.as_bytes()[0].is_ascii_lowercase(),
        "invalid database schema"
    );
    ensure!(
        !matches!(schema, "public" | "pg_catalog" | "information_schema"),
        "private schema required"
    );
    Ok(format!("\"{schema}\""))
}
