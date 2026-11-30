use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Country {
    KR,
    CA,
}
impl Country {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::KR => "KR",
            Self::CA => "CA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    KrDaily,
    Weekly,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Discover,
    Audit,
    Verify,
    Prepare,
    Finalize,
    Deliver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvidenceGrade {
    V1,
    V2,
    V3,
    V4,
    V5,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Eligibility {
    Meets,
    Challenge,
    Ineligible,
    Unknown,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkTrack {
    Local,
    Remote,
    Unknown,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteStatus {
    Confirmed,
    Unconfirmed,
    Ineligible,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assessment {
    pub country: Country,
    pub company: String,
    pub title: String,
    pub location: String,
    pub location_quote: String,
    pub supplemental_eligible: bool,
    pub known_deadline: Option<String>,
    pub deadline_quote: Option<String>,
    pub salary_quote: Option<String>,
    #[serde(default)]
    pub keywords: [String; 2],
    #[serde(default)]
    pub decisive_requirement: String,
    pub scope_eligible: bool,
    pub entry_eligible: bool,
    pub remote_scope: Option<String>,
    pub evidence_grade: EvidenceGrade,
    pub eligibility: Eligibility,
    pub work_track: WorkTrack,
    pub remote_status: RemoteStatus,
    pub remote_evidence: String,
    pub scores: [u8; 5],
    pub score_reasons: [String; 5],
    pub official_body_observed: bool,
    pub application_verified: bool,
    pub corroborated_at: Option<i64>,
    pub evidence_url: String,
    pub quote: String,
    pub exclusion_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Verdict {
    pub fit_score: u16,
    pub fit_band: String,
    pub recommendation: String,
    pub waiting: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Gate {
    pub code: String,
    pub passed: bool,
}
impl Gate {
    pub fn new(code: &str, passed: bool) -> Self {
        Self {
            code: code.into(),
            passed,
        }
    }
}
