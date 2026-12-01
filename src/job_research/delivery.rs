use anyhow::{ensure, Context, Result};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine as _,
};
use mailparse::MailHeaderMap;
use reqwest::{redirect::Policy, Client};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GoogleConfig {
    pub client_id: String,
    pub client_secret: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SavedGoogle {
    pub config: GoogleConfig,
    pub refresh_token: String,
    pub account: Option<String>,
}
struct Pending {
    state: String,
    verifier: String,
    redirect: String,
    created: Instant,
}
#[derive(Clone)]
struct Token {
    access: String,
    refresh: String,
    expires: Instant,
}
pub struct Gmail {
    config: GoogleConfig,
    client: Client,
    pending: Option<Pending>,
    token: Option<Token>,
    account: Option<String>,
    api_base: String,
}
impl Gmail {
    pub(crate) fn saved(&self) -> SavedGoogle {
        SavedGoogle {
            config: self.config.clone(),
            refresh_token: self
                .token
                .as_ref()
                .map(|t| t.refresh.clone())
                .unwrap_or_default(),
            account: self.account.clone(),
        }
    }
    pub(crate) fn restore(saved: SavedGoogle) -> Result<Self> {
        ensure!(
            saved.refresh_token.len() <= 10000,
            "invalid saved OAuth token"
        );
        let mut gmail = Self::new(saved.config)?;
        if !saved.refresh_token.is_empty() {
            gmail.token = Some(Token {
                access: String::new(),
                refresh: saved.refresh_token,
                expires: Instant::now(),
            });
            gmail.account = saved.account;
        }
        Ok(gmail)
    }
    pub fn new(config: GoogleConfig) -> Result<Self> {
        ensure!(
            !config.client_id.trim().is_empty()
                && config.client_id.len() <= 1000
                && config.client_secret.len() <= 1000,
            "invalid Google client"
        );
        Ok(Self {
            config,
            client: Client::builder()
                .timeout(Duration::from_secs(30))
                .connect_timeout(Duration::from_secs(10))
                .redirect(Policy::none())
                .retry(reqwest::retry::never())
                .build()?,
            pending: None,
            token: None,
            account: None,
            api_base: "https://gmail.googleapis.com/gmail/v1/users/me".into(),
        })
    }
    pub fn connected(&self) -> bool {
        self.token.as_ref().is_some_and(|t| !t.access.is_empty()) && self.account.is_some()
    }
    #[cfg(debug_assertions)]
    pub fn from_fixture(base: &str, account: &str) -> Result<Self> {
        let url = reqwest::Url::parse(base)?;
        ensure!(
            url.scheme() == "http"
                && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "::1"))
                && url.query().is_none()
                && url.fragment().is_none(),
            "loopback Gmail fixture required"
        );
        let mut gmail = Self::new(GoogleConfig {
            client_id: "fixture".into(),
            client_secret: String::new(),
        })?;
        gmail.api_base = base.trim_end_matches('/').into();
        gmail.account = Some(account.to_lowercase());
        gmail.token = Some(Token {
            access: "fixture-token".into(),
            refresh: String::new(),
            expires: Instant::now() + Duration::from_secs(3600),
        });
        Ok(gmail)
    }
    pub fn start(&mut self, redirect: String) -> Result<String> {
        let u = reqwest::Url::parse(&redirect)?;
        ensure!(
            u.scheme() == "http"
                && u.host_str() == Some("127.0.0.1")
                && u.path() == "/api/job-research/oauth/google/callback",
            "OAuth callback must use loopback"
        );
        let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = Uuid::new_v4().to_string();
        let mut url = reqwest::Url::parse("https://accounts.google.com/o/oauth2/v2/auth")?;
        url.query_pairs_mut().extend_pairs([("client_id",self.config.client_id.as_str()),("redirect_uri",redirect.as_str()),("response_type","code"),("scope","https://www.googleapis.com/auth/gmail.readonly https://www.googleapis.com/auth/gmail.send"),("code_challenge_method","S256"),("code_challenge",challenge.as_str()),("state",state.as_str()),("access_type","offline"),("prompt","consent")]);
        self.pending = Some(Pending {
            state,
            verifier,
            redirect,
            created: Instant::now(),
        });
        Ok(url.into())
    }
    pub async fn callback(&mut self, state: &str, code: &str, allowed_sender: &str) -> Result<()> {
        let p = self.pending.as_ref().context("OAuth not started")?;
        ensure!(
            p.created.elapsed() < Duration::from_secs(300) && p.state == state,
            "OAuth state invalid or expired"
        );
        let p = self.pending.take().unwrap();
        let response = self
            .client
            .post("https://oauth2.googleapis.com/token")
            .form(&[
                ("client_id", self.config.client_id.as_str()),
                ("client_secret", self.config.client_secret.as_str()),
                ("code", code),
                ("code_verifier", p.verifier.as_str()),
                ("redirect_uri", p.redirect.as_str()),
                ("grant_type", "authorization_code"),
            ])
            .timeout(super::sources::counted_timeout()?)
            .send()
            .await?;
        let text = super::sources::bounded_text(response, 100_000).await?;
        let value: Value = serde_json::from_str(&text)?;
        let access = value["access_token"]
            .as_str()
            .context("OAuth access token missing")?
            .to_string();
        let scopes = value["scope"].as_str().unwrap_or_default();
        ensure!(
            ["gmail.readonly", "gmail.send"]
                .iter()
                .all(|s| scopes.split_whitespace().any(|scope| scope.ends_with(s))),
            "required Gmail scopes not granted"
        );
        let profile = self
            .client
            .get(format!("{}/profile", self.api_base))
            .bearer_auth(&access)
            .timeout(super::sources::counted_timeout()?)
            .send()
            .await?;
        let profile: Value =
            serde_json::from_str(&super::sources::bounded_text(profile, 100_000).await?)?;
        ensure!(
            profile["emailAddress"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(allowed_sender)),
            "Google account outside allowed sender scope"
        );
        self.token = Some(Token {
            access,
            refresh: value["refresh_token"].as_str().unwrap_or_default().into(),
            expires: Instant::now()
                + Duration::from_secs(value["expires_in"].as_u64().unwrap_or(3600).min(86400)),
        });
        self.account = profile["emailAddress"].as_str().map(|s| s.to_lowercase());
        Ok(())
    }
    pub fn verify_sender(&self, sender: &str) -> Result<()> {
        ensure!(
            self.account
                .as_ref()
                .is_some_and(|s| s.eq_ignore_ascii_case(sender)),
            "authenticated Google account outside sender scope"
        );
        Ok(())
    }
    pub async fn verify_connection(&mut self, sender: &str) -> Result<()> {
        let access = self.access().await?;
        let response = self
            .client
            .get(format!("{}/profile", self.api_base))
            .bearer_auth(access)
            .timeout(super::sources::counted_timeout()?)
            .send()
            .await?;
        let profile: Value =
            serde_json::from_str(&super::sources::bounded_text(response, 100_000).await?)?;
        ensure!(
            profile["emailAddress"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(sender)),
            "Google account outside allowed sender scope"
        );
        self.account = profile["emailAddress"].as_str().map(|s| s.to_lowercase());
        Ok(())
    }
    async fn access(&mut self) -> Result<String> {
        let t = self.token.as_ref().context("Gmail not connected")?;
        if t.expires > Instant::now() + Duration::from_secs(60) {
            return Ok(t.access.clone());
        }
        ensure!(!t.refresh.is_empty(), "Google reconnection required");
        let response = self
            .client
            .post("https://oauth2.googleapis.com/token")
            .form(&[
                ("client_id", self.config.client_id.as_str()),
                ("client_secret", self.config.client_secret.as_str()),
                ("refresh_token", t.refresh.as_str()),
                ("grant_type", "refresh_token"),
            ])
            .timeout(super::sources::counted_timeout()?)
            .send()
            .await?;
        let value: Value =
            serde_json::from_str(&super::sources::bounded_text(response, 100_000).await?)?;
        let access = value["access_token"]
            .as_str()
            .context("refresh failed")?
            .to_string();
        let refresh = value["refresh_token"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(&t.refresh)
            .to_string();
        self.token = Some(Token {
            access: access.clone(),
            refresh,
            expires: Instant::now()
                + Duration::from_secs(value["expires_in"].as_u64().unwrap_or(3600).min(86400)),
        });
        Ok(access)
    }
    pub async fn sent_candidates(&mut self, subject: &str, date: &str) -> Result<Vec<String>> {
        ensure!(
            !subject.contains(['\r', '\n', '"']) && subject.len() < 500,
            "invalid subject"
        );
        let access = self.access().await?;
        let (start, end) = day_range(date)?;
        let response = self
            .client
            .get(format!("{}/messages", self.api_base))
            .bearer_auth(access)
            .query(&[
                (
                    "q",
                    format!(
                        "in:sent subject:\"{subject}\" after:{} before:{end}",
                        start - 1
                    ),
                ),
                ("maxResults", "100".into()),
            ])
            .timeout(super::sources::counted_timeout()?)
            .send()
            .await?;
        let value: Value =
            serde_json::from_str(&super::sources::bounded_text(response, 1_000_000).await?)?;
        ensure!(
            value["nextPageToken"].is_null(),
            "Sent search pagination unresolved; do not send"
        );
        Ok(value["messages"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v["id"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default())
    }
    pub async fn send(&mut self, mime: &str) -> Result<String> {
        let access = self.access().await?;
        let response = self
            .client
            .post(format!("{}/messages/send", self.api_base))
            .bearer_auth(access)
            .json(&json!({"raw":URL_SAFE_NO_PAD.encode(mime.as_bytes())}))
            .timeout(super::sources::counted_timeout()?)
            .send()
            .await?;
        let value: Value =
            serde_json::from_str(&super::sources::bounded_text(response, 100_000).await?)?;
        Ok(value["id"]
            .as_str()
            .context("send result uncertain")?
            .into())
    }
    pub async fn read_sent(&mut self, id: &str, date: &str) -> Result<Vec<u8>> {
        ensure!(
            id.bytes().all(|b| b.is_ascii_alphanumeric()),
            "invalid Gmail message ID"
        );
        let access = self.access().await?;
        let response = self
            .client
            .get(format!("{}/messages/{id}", self.api_base))
            .query(&[("format", "raw")])
            .bearer_auth(access)
            .timeout(super::sources::counted_timeout()?)
            .send()
            .await?;
        let value: Value =
            serde_json::from_str(&super::sources::bounded_text(response, 2_000_000).await?)?;
        let (start, end) = day_range(date)?;
        let internal = value["internalDate"]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .context("Sent internal date missing")?
            / 1000;
        ensure!(
            value["id"] == id && internal >= start && internal < end,
            "Sent message identity or KST date mismatch"
        );
        ensure!(
            value["labelIds"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == "SENT")),
            "message not observed in Sent"
        );
        Ok(URL_SAFE_NO_PAD.decode(value["raw"].as_str().context("raw MIME unavailable")?)?)
    }
}
fn day_range(date: &str) -> Result<(i64, i64)> {
    let date = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
    let start = date
        .and_hms_opt(0, 0, 0)
        .context("invalid report day")?
        .and_utc()
        .timestamp()
        - 9 * 3600;
    Ok((start, start + 86400))
}
fn encoded_subject(subject: &str) -> String {
    let mut parts = Vec::new();
    let mut part = String::new();
    for ch in subject.chars() {
        if part.len() + ch.len_utf8() > 42 {
            parts.push(format!("=?UTF-8?B?{}?=", STANDARD.encode(&part)));
            part.clear();
        }
        part.push(ch);
    }
    if !part.is_empty() {
        parts.push(format!("=?UTF-8?B?{}?=", STANDARD.encode(&part)));
    }
    parts.join("\r\n ")
}
fn address(s: &str) -> Result<()> {
    ensure!(
        s.len() < 254
            && !s.contains(['\r', '\n', ',', ';', '<', '>', ' '])
            && s.matches('@').count() == 1,
        "invalid allowed address"
    );
    Ok(())
}
pub fn mime(
    sender: &str,
    recipients: &[String],
    subject: &str,
    html: &str,
    plain: &str,
) -> Result<String> {
    address(sender)?;
    ensure!(
        !recipients.is_empty() && recipients.len() <= 20,
        "recipient scope invalid"
    );
    for r in recipients {
        address(r)?;
    }
    ensure!(
        !subject.is_empty() && subject.len() <= 500 && !subject.contains(['\r', '\n']),
        "invalid subject"
    );
    ensure!(
        html.len() <= 90_000 && plain.len() <= 300_000,
        "report size exceeded"
    );
    let boundary = format!("ResearchOps_{}", Uuid::new_v4().simple());
    let lines = |s: &str| {
        STANDARD
            .encode(s.as_bytes())
            .as_bytes()
            .chunks(76)
            .map(|c| std::str::from_utf8(c).unwrap().to_string())
            .collect::<Vec<_>>()
            .join("\r\n")
    };
    Ok(format!("From: {sender}\r\nTo: {}\r\nSubject: {}\r\nMIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"{boundary}\"\r\n\r\n--{boundary}\r\nContent-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--{boundary}\r\nContent-Type: text/html; charset=UTF-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--{boundary}--\r\n",recipients.join(", "),encoded_subject(subject),lines(plain),lines(html)))
}
#[derive(Debug, Serialize)]
pub struct Receipt {
    pub message_id: String,
    pub content_sha256: String,
}
pub type ArchiveFuture<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<T>> + Send + 'a>>;
pub trait DeliveryArchive: Send + Sync {
    fn profile(&self) -> &super::profile::JobProfile;
    fn preflight(&self) -> ArchiveFuture<'_, Value>;
    fn rankings<'a>(&'a self, id: &'a str) -> ArchiveFuture<'a, Value>;
    fn template(&self) -> ArchiveFuture<'_, Value>;
    fn validate_manifest<'a>(&'a self, id: &'a str, manifest: &'a Value)
        -> ArchiveFuture<'a, bool>;
    fn report_record<'a>(&'a self, payload: &'a Value) -> ArchiveFuture<'a, String>;
}
impl DeliveryArchive for super::postgres::Archive {
    fn profile(&self) -> &super::profile::JobProfile {
        &self.profile
    }
    fn preflight(&self) -> ArchiveFuture<'_, Value> {
        Box::pin(super::postgres::Archive::preflight(self))
    }
    fn rankings<'a>(&'a self, id: &'a str) -> ArchiveFuture<'a, Value> {
        Box::pin(super::postgres::Archive::rankings(self, id))
    }
    fn template(&self) -> ArchiveFuture<'_, Value> {
        Box::pin(super::postgres::Archive::template(self))
    }
    fn validate_manifest<'a>(
        &'a self,
        id: &'a str,
        manifest: &'a Value,
    ) -> ArchiveFuture<'a, bool> {
        Box::pin(super::postgres::Archive::validate_manifest(
            self, id, manifest,
        ))
    }
    fn report_record<'a>(&'a self, payload: &'a Value) -> ArchiveFuture<'a, String> {
        Box::pin(super::postgres::Archive::report_record(self, payload))
    }
}
pub fn verify_mime(
    raw: &[u8],
    sender: &str,
    recipients: &[String],
    subject: &str,
    html: &str,
    plain: &str,
) -> Result<()> {
    let mail = mailparse::parse_mail(raw)?;
    ensure!(
        mail.headers.get_first_value("Subject").as_deref() == Some(subject),
        "Sent subject mismatch"
    );
    let from = mailparse::addrparse_header(
        mail.headers
            .get_first_header("From")
            .context("From missing")?,
    )?;
    ensure!(
        from.extract_single_info()
            .is_some_and(|a| a.addr.eq_ignore_ascii_case(sender)),
        "Sent sender mismatch"
    );
    let to =
        mailparse::addrparse_header(mail.headers.get_first_header("To").context("To missing")?)?;
    let mut actual = Vec::new();
    for a in to.iter() {
        match a {
            mailparse::MailAddr::Single(s) => actual.push(s.addr.to_lowercase()),
            _ => anyhow::bail!("unexpected recipient group"),
        }
    }
    let mut expected: Vec<String> = recipients.iter().map(|s| s.to_lowercase()).collect();
    actual.sort();
    expected.sort();
    ensure!(actual == expected, "Sent recipients mismatch");
    ensure!(
        mail.headers.get_first_value("Cc").is_none()
            && mail.headers.get_first_value("Bcc").is_none(),
        "unexpected recipient header"
    );
    let mut observed_html = None;
    let mut observed_plain = None;
    for part in &mail.subparts {
        match part.ctype.mimetype.as_str() {
            "text/html" => {
                ensure!(observed_html.is_none(), "duplicate HTML body");
                observed_html = Some(part.get_body()?);
            }
            "text/plain" => {
                ensure!(observed_plain.is_none(), "duplicate plain body");
                observed_plain = Some(part.get_body()?);
            }
            _ => anyhow::bail!("unexpected MIME part"),
        }
    }
    ensure!(
        observed_html.as_deref() == Some(html) && observed_plain.as_deref() == Some(plain),
        "Sent decoded body mismatch"
    );
    Ok(())
}

/// A caller must explicitly request delivery; readiness and permissions are rechecked here.
pub async fn deliver<A: DeliveryArchive>(
    archive: &A,
    journal: &super::journal::Journal,
    gmail: &mut Gmail,
    artifact_id: &str,
) -> Result<Value> {
    use super::{
        coordinator::envelope,
        types::{Country, Operation, Role},
    };
    super::policy::authorize(archive.profile().role, Country::KR, Operation::Deliver)?;
    ensure!(
        archive.profile().role == Role::Weekly
            && archive.profile().allow_delivery
            && archive.profile().allow_operations,
        "delivery permission missing"
    );
    let a = journal.artifact(artifact_id)?;
    ensure!(a["gates"]["ready"] == true, "report is not ready");
    let run = journal.detail(a["run_id"].as_str().context("report run missing")?)?;
    let current_date = crate::execution::kst_date(crate::engine::now());
    let today = run["report_as_of"]
        .as_str()
        .context("report date missing")?
        .to_string();
    let reconciling = journal.artifact_deliveries(artifact_id)?.iter().any(|d| {
        matches!(
            d["status"].as_str(),
            Some("sending" | "sent_unconfirmed" | "verified")
        )
    });
    let remote = run["remote_id"]
        .as_str()
        .context("report preparation ID missing")?;
    if !reconciling {
        journal.verify_market_observation(
            a["run_id"].as_str().context("report run missing")?,
            &a["gates"]["market_observation"],
        )?;
        ensure!(
            super::policy::report_date_gate(
                run["seed_as_of"].as_str().unwrap_or_default(),
                run["report_as_of"].as_str().unwrap_or_default(),
                &current_date
            )
            .passed,
            "report_date_interface_unavailable"
        );
        let preflight = archive.preflight().await?;
        ensure!(
            preflight["template_sha256"] == a["template_hash"],
            "report template changed"
        );
        let rankings = archive.rankings(remote).await?;
        ensure!(
            a["gates"]["ranking_sha256"] == crate::engine::hash(&rankings.to_string()),
            "report ranking inputs changed"
        );
        ensure!(
            archive.validate_manifest(remote, &a["manifest"]).await?,
            "report manifest no longer valid"
        );
    }
    let html = a["html"].as_str().context("report body missing")?;
    let plain = a["plain"].as_str().context("plain report missing")?;
    let manifest = super::report::parse_manifest(html, plain)?;
    ensure!(manifest == a["manifest"], "artifact manifest changed");
    let sender = &archive.profile().allowed_sender;
    gmail.verify_sender(sender)?;
    let recipients = &archive.profile().allowed_recipients;
    let subject = format!("일자리 리서치 · {today}");
    let mime_data = mime(sender, recipients, &subject, html, plain)?;
    let duplicate_key = delivery_key(sender, recipients, &today, html, plain);
    let intent = journal.prepare_delivery(artifact_id, &duplicate_key)?;
    let intent_id = intent["id"].as_str().context("delivery intent missing")?;
    if intent["status"] == "verified" {
        if intent["artifact_id"] != artifact_id {
            let mut alias = envelope(
                vec![],
                json!({"stage":"verified_delivery_alias","intent_id":intent_id}),
            );
            alias["receipt_alias"] = json!({"artifact_id":artifact_id,"original_artifact_id":intent["artifact_id"],"intent_id":intent_id,"content_sha256":crate::engine::hash(html)});
            archive.report_record(&alias).await?;
        }
        journal.complete_delivered_run(artifact_id, intent_id)?;
        return Ok(intent);
    }
    let candidates = gmail.sent_candidates(&subject, &today).await?;
    let mut confirmed = None;
    for id in &candidates {
        let raw = gmail.read_sent(id, &today).await?;
        if verify_mime(&raw, sender, recipients, &subject, html, plain).is_ok() {
            confirmed = Some(id.clone());
            break;
        }
    }
    if confirmed.is_none() && !candidates.is_empty() {
        anyhow::bail!("existing report requires duplicate review");
    }
    if confirmed.is_none() {
        if intent["status"] != "prepared" {
            return Ok(
                json!({"id":intent_id,"status":"sent_unconfirmed","code":"query_sent_before_any_retry"}),
            );
        }
        let mut prepared = envelope(
            vec![],
            json!({"stage":"report_prepared","intent_id":intent_id}),
        );
        prepared["report"] = json!({"artifact_id":artifact_id,"preparation_id":remote,"report_as_of":today,"subject":subject,"sender":sender,"recipients":recipients,"html":html,"plain":plain,"manifest":manifest,"template_hash":a["template_hash"],"market_observation":a["gates"]["market_observation"]});
        archive.report_record(&prepared).await?;
        journal.delivery(intent_id)?;
        // Refresh credentials before the final proof check, not after a long Sent scan.
        gmail.access().await?;
        gmail.verify_sender(sender)?;
        let now = crate::execution::kst_date(crate::engine::now());
        ensure!(now == today, "report date changed before send");
        let pins = archive.preflight().await?;
        ensure!(
            pins["template_sha256"] == a["template_hash"],
            "template changed before send"
        );
        let latest_rankings = archive.rankings(remote).await?;
        ensure!(
            crate::engine::hash(&latest_rankings.to_string()) == a["gates"]["ranking_sha256"],
            "ranking changed before send"
        );
        let template = archive.template().await?;
        super::report::verify_rendered_cards(
            &template,
            html,
            &super::report::cards_from_rankings(&latest_rankings)?,
        )?;
        ensure!(
            archive.validate_manifest(remote, &manifest).await?,
            "manifest became stale before send"
        );
        journal.verify_market_observation(
            a["run_id"].as_str().context("report run missing")?,
            &a["gates"]["market_observation"],
        )?;
        journal.claim_delivery(intent_id)?;
        match gmail.send(&mime_data).await {
            Ok(id) => {
                journal.delivery_event(intent_id, "sent_unconfirmed", &json!({"message_id":id}))?;
                confirmed = Some(id);
            }
            Err(_) => {
                journal.delivery_event(
                    intent_id,
                    "sent_unconfirmed",
                    &json!({"code":"send_response_uncertain"}),
                )?;
                return journal.delivery(intent_id);
            }
        }
    }
    let message_id = confirmed.context("delivery response unavailable")?;
    if journal.delivery(intent_id)?["status"] == "prepared" {
        journal.delivery_event(
            intent_id,
            "sent_unconfirmed",
            &json!({"message_id":message_id,"code":"observed_existing_sent_message"}),
        )?;
    }
    let raw = match gmail.read_sent(&message_id, &today).await {
        Ok(raw) => raw,
        Err(_) => {
            return Ok(
                json!({"id":intent_id,"status":"sent_unconfirmed","code":"sent_readback_pending"}),
            )
        }
    };
    verify_mime(&raw, sender, recipients, &subject, html, plain)?;
    let receipt = json!({"artifact_id":artifact_id,"preparation_id":remote,"intent_id":intent_id,"message_id":message_id,"subject":subject,"recipients":recipients,"content_sha256":crate::engine::hash(html),"manifest":manifest,"verified_at":chrono::Utc::now().to_rfc3339()});
    let mut payload = envelope(
        vec![],
        json!({"stage":"delivery_verified","intent_id":intent_id}),
    );
    payload["receipt"] = receipt.clone();
    let batch = archive.report_record(&payload).await?;
    journal.delivery_event(intent_id,"verified",&json!({"message_id":message_id,"report_batch_id":batch,"content_sha256":crate::engine::hash(html)}))?;
    journal.complete_delivered_run(artifact_id, intent_id)?;
    journal.delivery(intent_id)
}
pub fn delivery_key(
    sender: &str,
    recipients: &[String],
    date: &str,
    html: &str,
    plain: &str,
) -> String {
    let mut recipients: Vec<_> = recipients.iter().map(|s| s.to_lowercase()).collect();
    recipients.sort();
    crate::engine::hash(&json!({"sender":sender.to_lowercase(),"recipients":recipients,"date":date,"html":crate::engine::hash(html),"plain":crate::engine::hash(plain)}).to_string())
}
