use super::types::*;
use anyhow::{ensure, Result};

pub fn authorize(role: Role, country: Country, operation: Operation) -> Result<()> {
    ensure!(
        role == Role::Weekly
            || country == Country::KR
                && !matches!(operation, Operation::Finalize | Operation::Deliver),
        "operation outside role scope"
    );
    Ok(())
}

pub fn assess(a: &Assessment, body: &str, now: i64) -> Result<Verdict> {
    let caps = match a.country {
        Country::KR => [35, 25, 20, 10, 10],
        Country::CA => [35, 30, 15, 5, 15],
    };
    ensure!(
        a.scores.iter().zip(caps).all(|(s, c)| *s <= c),
        "score component exceeds country maximum"
    );
    ensure!(
        a.score_reasons.iter().all(|s| !s.trim().is_empty()),
        "score reasons required"
    );
    ensure!(
        a.score_reasons
            .iter()
            .all(|s| s.len() <= 2000 && body.contains(s)),
        "score reasons must cite observed public requirements"
    );
    if let Some(reason) = &a.exclusion_reason {
        ensure!(
            body.contains(reason),
            "exclusion reason must cite an observed requirement"
        );
    }
    ensure!(
        !a.quote.trim().is_empty() && body.contains(&a.quote),
        "assessment quote is not in observed body"
    );
    let url = reqwest::Url::parse(&a.evidence_url)?;
    ensure!(
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none(),
        "official evidence URL required"
    );
    if a.evidence_grade == EvidenceGrade::V1 {
        ensure!(
            a.official_body_observed && a.application_verified,
            "V1 requires observed body and application verification"
        );
    }
    if a.evidence_grade == EvidenceGrade::V5 {
        ensure!(
            [
                "no longer accepting",
                "position has been filled",
                "job is closed",
                "채용이 마감",
                "모집이 마감",
                "공고가 마감",
                "더 이상 지원"
            ]
            .iter()
            .any(|s| a.quote.to_lowercase().contains(s)),
            "V5 requires explicit observed closure wording"
        );
    }
    for quote in [&a.deadline_quote, &a.salary_quote].into_iter().flatten() {
        ensure!(
            body.contains(quote),
            "optional salary/deadline quote is not observed"
        );
    }
    let expired = if let Some(deadline) = &a.known_deadline {
        ensure!(
            a.deadline_quote
                .as_ref()
                .is_some_and(|q| q.contains(deadline)),
            "machine-readable deadline requires exact source timestamp"
        );
        chrono::DateTime::parse_from_rfc3339(deadline)?.timestamp() < now
    } else {
        false
    };
    if matches!(a.evidence_grade, EvidenceGrade::V2 | EvidenceGrade::V3) {
        ensure!(
            a.corroborated_at
                .is_some_and(|t| t <= now && now - t <= 14 * 86400),
            "V2/V3 corroboration must be within 14 days"
        );
    }
    if a.work_track == WorkTrack::Remote && a.remote_status != RemoteStatus::Unconfirmed {
        ensure!(
            !a.remote_evidence.trim().is_empty() && body.contains(&a.remote_evidence),
            "remote residence decision requires observed proof"
        );
    }
    if a.work_track == WorkTrack::Remote && a.remote_status == RemoteStatus::Confirmed {
        ensure!(
            matches!(
                a.remote_scope.as_deref(),
                Some("Korea" | "APAC" | "Worldwide")
            ),
            "confirmed remote scope required"
        );
        ensure!(
            !a.remote_evidence.trim().is_empty() && body.contains(&a.remote_evidence),
            "remote residence proof required"
        );
    }
    let fit_score = a.scores.iter().map(|s| *s as u16).sum();
    let fit_band = match fit_score {
        90.. => "S",
        80..=89 => "A",
        70..=79 => "B",
        60..=69 => "C",
        _ => "D",
    }
    .into();
    let waiting = a.country == Country::KR
        && (a.work_track == WorkTrack::Unknown
            || a.work_track == WorkTrack::Remote && a.remote_status == RemoteStatus::Unconfirmed);
    let excluded = expired
        || a.work_track == WorkTrack::Remote && a.remote_status == RemoteStatus::Ineligible
        || !a.scope_eligible
        || a.exclusion_reason.is_some()
        || a.eligibility == Eligibility::Ineligible
        || a.evidence_grade == EvidenceGrade::V5
        || fit_score < 60
        || a.scores[0] < 20;
    let recommendation = if excluded {
        "excluded"
    } else if waiting {
        "waiting"
    } else if a.eligibility == Eligibility::Challenge || fit_score < 70 {
        "challenge"
    } else if a.evidence_grade == EvidenceGrade::V1 && a.eligibility == Eligibility::Meets {
        "confirmed"
    } else {
        "conditional"
    }
    .into();
    Ok(Verdict {
        fit_score,
        fit_band,
        recommendation,
        waiting,
    })
}
pub fn apply_employer_exclusions(a: &mut Assessment, v: &mut Verdict, names: &[String]) {
    if names
        .iter()
        .any(|name| a.company.eq_ignore_ascii_case(name))
    {
        a.scope_eligible = false;
        a.supplemental_eligible = false;
        a.exclusion_reason = Some("configured employer exclusion".into());
        v.recommendation = "excluded".into();
    }
}
pub fn apply_profile_conditions(
    a: &mut Assessment,
    v: &mut Verdict,
    profile: &super::profile::JobProfile,
) {
    apply_employer_exclusions(a, v, &profile.excluded_employers);
    if a.work_track == WorkTrack::Remote && a.remote_status == RemoteStatus::Ineligible {
        a.scope_eligible = false;
        a.supplemental_eligible = false;
        v.recommendation = "excluded".into();
    }
    if a.country == Country::CA
        && !profile.canada_work_authorization_confirmed
        && a.eligibility == Eligibility::Meets
    {
        a.eligibility = Eligibility::Unknown;
        if v.recommendation == "confirmed" {
            v.recommendation = "conditional".into();
        }
    }
    if a.country == Country::KR
        && a.work_track == WorkTrack::Local
        && !a.location.to_lowercase().contains("seoul")
        && !a.location.contains("서울")
    {
        a.scope_eligible = false;
        v.recommendation = "excluded".into();
    }
}

pub fn report_date_gate(seed: &str, report: &str, today: &str) -> Gate {
    Gate::new(
        "report_date_interface_unavailable",
        seed == report && report == today,
    )
}

/// Three today slots and two unfinished slots; caller falls back if one is empty.
pub fn prefer_today(turn: usize) -> bool {
    matches!(turn % 5, 0 | 2 | 4)
}
pub fn audit_classification(history: &serde_json::Value) -> &'static str {
    if history["discovery_complete"] != true {
        return "unknown";
    }
    if history["prior_manifest"]["disposition"] == "candidate"
        && history["verification"]["state"]
            .as_str()
            .is_some_and(|s| s != "verified")
    {
        return "discovered_not_verified";
    }
    if history["prior_manifest"]["disposition"] == "candidate"
        && history["verification"]["state"] == "verified"
    {
        return "not_discovered";
    }
    // Publication timing, scope expansion and an incorrect exclusion need positive evidence.
    "unknown"
}

pub const SECTION_ORDER: [&str; 12] = [
    "1", "2", "6", "6-A", "7", "3", "3-A", "3-B", "4", "5", "5-A", "8",
];
#[derive(Default)]
pub struct LaneRotation {
    empty: [bool; 4],
}
impl LaneRotation {
    pub fn observe(&mut self, lane: usize, worked: bool) -> bool {
        if worked {
            self.empty = [false; 4];
        } else {
            self.empty[lane % 4] = true;
        }
        self.empty.iter().all(|v| *v)
    }
}
