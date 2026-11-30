use anyhow::{ensure, Result};
use reqwest::{redirect::Policy, Client, Url};
use scraper::{Html, Selector};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};
pub struct RequestBudget {
    started: std::time::Instant,
    duration: Duration,
    maximum: usize,
    used: AtomicUsize,
}
impl RequestBudget {
    pub fn new(duration: Duration, maximum: usize) -> Self {
        Self {
            started: std::time::Instant::now(),
            duration,
            maximum,
            used: AtomicUsize::new(0),
        }
    }
    pub fn used(&self) -> usize {
        self.used.load(Ordering::SeqCst)
    }
    pub fn remaining(&self) -> usize {
        self.maximum.saturating_sub(self.used())
    }
}
tokio::task_local! {pub static REQUEST_BUDGET:Arc<RequestBudget>;}
pub fn request_timeout() -> Result<Duration> {
    REQUEST_BUDGET
        .try_with(|budget| {
            let left = budget.duration.saturating_sub(budget.started.elapsed());
            ensure!(left > Duration::from_secs(20), "execution_budget_exhausted");
            Ok(Duration::from_secs(30).min(left - Duration::from_secs(20)))
        })
        .unwrap_or(Ok(Duration::from_secs(30)))
}
pub fn request_permit() -> Result<()> {
    request_timeout()?;
    REQUEST_BUDGET
        .try_with(|budget| {
            let mut used = budget.used();
            loop {
                ensure!(used < budget.maximum, "request_budget_exhausted");
                match budget.used.compare_exchange_weak(
                    used,
                    used + 1,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                ) {
                    Ok(_) => return Ok(()),
                    Err(actual) => used = actual,
                }
            }
        })
        .unwrap_or(Ok(()))
}
pub fn counted_timeout() -> Result<Duration> {
    request_permit()?;
    request_timeout()
}
pub fn budget_exhausted() -> bool {
    request_timeout().is_err()
        || REQUEST_BUDGET
            .try_with(|b| b.remaining() == 0)
            .unwrap_or(false)
}

pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(a == 0
                || a == 10
                || a == 127
                || a >= 224
                || a == 169 && b == 254
                || a == 172 && (16..=31).contains(&b)
                || a == 192 && (b == 168 || b == 0 || b == 2)
                || a == 100 && (64..=127).contains(&b)
                || a == 198 && (b == 18 || b == 19 || b == 51 && c == 100)
                || a == 203 && b == 0 && c == 113)
        }
        IpAddr::V6(ip) => {
            let s = ip.segments();
            (s[0] & 0xe000) == 0x2000
                && !(s[0] == 0x2001 && (s[1] < 0x200 || s[1] == 0xdb8))
                && !ip.is_loopback()
        }
    }
}
pub fn approved_url(raw: &str, hosts: &[String]) -> Result<Url> {
    let u = Url::parse(raw)?;
    ensure!(
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.fragment().is_none()
            && u.port_or_known_default() == Some(443),
        "source requires an HTTPS URL without credentials or fragment"
    );
    let h = u
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("source host missing"))?;
    ensure!(
        !u.query_pairs().any(|(key, _)| matches!(
            key.to_ascii_lowercase().as_str(),
            "token"
                | "access_token"
                | "api_key"
                | "apikey"
                | "key"
                | "password"
                | "secret"
                | "authorization"
                | "signature"
                | "sig"
        )),
        "source URL contains credential-like query parameters"
    );
    ensure!(
        hosts.iter().any(|a| a.eq_ignore_ascii_case(h)),
        "source host outside profile scope"
    );
    if let Ok(ip) = h.parse::<IpAddr>() {
        ensure!(public_ip(ip), "source IP is not public");
    }
    Ok(u)
}
pub async fn bounded_text(mut response: reqwest::Response, max: usize) -> Result<String> {
    ensure!(
        response.status().is_success(),
        "source HTTP {}",
        response.status().as_u16()
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= max,
            "source response size limit exceeded"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8(bytes)?)
}
/// Resolve once, validate all addresses, and pin them into the actual TLS connection.
pub async fn fetch(raw: &str, hosts: &[String]) -> Result<String> {
    let mut u = approved_url(raw, hosts)?;
    for _ in 0..=3 {
        let host = u.host_str().unwrap().to_string();
        let addresses: Vec<SocketAddr> = tokio::time::timeout(
            request_timeout()?,
            tokio::net::lookup_host((host.as_str(), 443)),
        )
        .await??
        .collect();
        ensure!(
            !addresses.is_empty() && addresses.iter().all(|a| public_ip(a.ip())),
            "source resolved outside public network"
        );
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .resolve_to_addrs(&host, &addresses)
            .build()?;
        request_permit()?;
        let response = client
            .get(u.clone())
            .timeout(request_timeout()?)
            .header("User-Agent", "ResearchOps/0.1 (personal research)")
            .send()
            .await?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get("location")
                .ok_or_else(|| anyhow::anyhow!("redirect target missing"))?
                .to_str()?;
            u = approved_url(u.join(location)?.as_str(), hosts)?;
            continue;
        }
        return bounded_text(response, 2_000_000).await;
    }
    anyhow::bail!("source redirect limit exceeded")
}
pub fn body_text(html: &str) -> String {
    let dom = Html::parse_document(html);
    let selector = Selector::parse("body").unwrap();
    dom.select(&selector)
        .next()
        .map(|n| n.text().collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| dom.root_element().text().collect::<Vec<_>>().join(" "))
}
pub struct ApplicationObservation {
    url: String,
    html: String,
    observed_at: i64,
}
impl ApplicationObservation {
    pub fn evidence(&self) -> Value {
        json!({"url":self.url,"body":body_text(&self.html),"sha256":crate::engine::hash(&self.html),"observed_at":self.observed_at,"observed_application_form":true})
    }
}
fn application_form(html: &str) -> bool {
    let dom = Html::parse_document(html);
    dom.select(&Selector::parse("form").unwrap()).any(|form| {
        let text = form.text().collect::<String>().to_lowercase();
        let named = ["apply", "application", "지원", "応募"]
            .iter()
            .any(|s| text.contains(s));
        named
            && form
                .select(
                    &Selector::parse("input[type='email'],input[type='file'],textarea").unwrap(),
                )
                .next()
                .is_some()
    })
}
pub async fn observe_application(
    html: &str,
    url: &str,
    hosts: &[String],
) -> Result<Option<ApplicationObservation>> {
    if application_form(html) {
        return Ok(Some(ApplicationObservation {
            url: url.into(),
            html: html.into(),
            observed_at: crate::engine::now(),
        }));
    }
    let target = {
        let dom = Html::parse_document(html);
        let base = Url::parse(url)?;
        dom.select(&Selector::parse("a[href]").unwrap())
            .find_map(|a| {
                let text = a.text().collect::<String>().to_lowercase();
                if ["apply", "지원", "応募"].iter().any(|s| text.contains(s)) {
                    let target = base.join(a.value().attr("href")?).ok()?;
                    approved_url(target.as_str(), hosts)
                        .ok()
                        .map(|u| u.to_string())
                } else {
                    None
                }
            })
    };
    if let Some(target) = target {
        let html = fetch(&target, hosts).await?;
        if application_form(&html) {
            return Ok(Some(ApplicationObservation {
                url: target,
                html,
                observed_at: crate::engine::now(),
            }));
        }
    }
    Ok(None)
}

pub async fn search(key: &str, query: &str, offset: u16) -> Result<Value> {
    ensure!(
        !key.trim().is_empty() && !key.contains(['\r', '\n']) && key.len() <= 4096,
        "search connection missing or invalid"
    );
    ensure!(
        query.len() <= 1000 && offset <= 9,
        "search query/page limit exceeded"
    );
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .redirect(Policy::none())
        .retry(reqwest::retry::never())
        .build()?;
    request_permit()?;
    let body = bounded_text(
        client
            .get("https://api.search.brave.com/res/v1/web/search")
            .timeout(request_timeout()?)
            .header("X-Subscription-Token", key)
            .query(&[
                ("q", query.to_string()),
                ("count", "20".into()),
                ("offset", offset.to_string()),
            ])
            .send()
            .await?,
        2_000_000,
    )
    .await?;
    let data: Value = serde_json::from_str(&body)?;
    let items = data["web"]["results"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let more = data["query"]["more_results_available"].as_bool();
    Ok(
        json!({"items":items,"observed_count":items.len(),"next_offset":if more==Some(true) && offset<9 {Some(offset+1)}else{None},"terminal_evidence":if more==Some(false) {Some("search API returned more_results_available=false; query scope only")}else{None},"fetched_at":crate::engine::now()}),
    )
}
/// Decode documented ATS lists or observed HTML links without qualification filtering.
pub fn decode_page(kind: &str, url: &str, raw: &str) -> Result<Value> {
    let base = Url::parse(url)?;
    let mut items = Vec::new();
    let mut next = None;
    let mut terminal = None;
    match kind {
        "lever_api" => {
            ensure!(
                matches!(base.host_str(), Some("api.lever.co" | "api.eu.lever.co"))
                    && base.path().starts_with("/v0/postings/"),
                "Lever API endpoint outside documented scope"
            );
            let jobs: Vec<Value> = serde_json::from_str(raw)?;
            let query: std::collections::HashMap<_, _> = base.query_pairs().into_owned().collect();
            let limit = query
                .get("limit")
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|n| *n > 0 && *n <= 1000)
                .ok_or_else(|| anyhow::anyhow!("explicit Lever page limit required"))?;
            let skip = query
                .get("skip")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            for job in jobs {
                items.push(json!({"id":job["id"],"url":job["hostedUrl"],"title":job["text"],"official_ats_record":true,"record":job}));
            }
            if items.len() < limit {
                terminal=Some("Lever returned fewer rows than the explicit page limit; this company query only".to_string());
            } else if items.len() == limit {
                let mut u = base.clone();
                let pairs: Vec<(String, String)> = u
                    .query_pairs()
                    .filter(|(k, _)| k != "skip")
                    .map(|(k, v)| (k.into_owned(), v.into_owned()))
                    .collect();
                u.set_query(None);
                u.query_pairs_mut()
                    .extend_pairs(pairs)
                    .append_pair("skip", &(skip + limit).to_string());
                next = Some(u.to_string());
            }
        }
        "greenhouse_api" => {
            ensure!(
                base.host_str() == Some("boards-api.greenhouse.io")
                    && base.path().starts_with("/v1/boards/")
                    && base.path().ends_with("/jobs"),
                "Greenhouse list endpoint outside documented scope"
            );
            let value: Value = serde_json::from_str(raw)?;
            let jobs = value["jobs"]
                .as_array()
                .ok_or_else(|| anyhow::anyhow!("Greenhouse jobs array missing"))?;
            for job in jobs {
                items.push(json!({"id":job["id"],"url":job["absolute_url"],"title":job["title"],"official_ats_record":true,"record":job}));
            }
            if value["meta"]["total"].as_u64() == Some(items.len() as u64) {
                terminal = Some(
                    "Greenhouse returned rows equal to observed meta.total; this board only".into(),
                );
            }
        }
        "html" | "url" => {
            let dom = Html::parse_document(raw);
            for (index, a) in dom.select(&Selector::parse("a[href]").unwrap()).enumerate() {
                if let Some(href) = a.value().attr("href") {
                    if let Ok(mut target) = base.join(href) {
                        if target.scheme() == "https" {
                            target.set_fragment(None);
                            items.push(json!({"id":index,"url":target.as_str(),"title":a.text().collect::<String>(),"official_ats_record":false}));
                        }
                    }
                }
            }
            if let Some(a) = dom
                .select(&Selector::parse("a[rel='next'],link[rel='next']").unwrap())
                .next()
            {
                next = Some(
                    base.join(
                        a.value()
                            .attr("href")
                            .ok_or_else(|| anyhow::anyhow!("next href missing"))?,
                    )?
                    .to_string(),
                );
            }
            let text = body_text(raw).to_lowercase();
            if next.is_none()
                && [
                    "no more jobs",
                    "no jobs found",
                    "검색 결과가 없습니다",
                    "채용 중인 공고가 없습니다",
                ]
                .iter()
                .any(|s| text.contains(s))
            {
                terminal = Some(
                    "Explicit terminal wording observed in official HTML; exact source page only"
                        .into(),
                );
            }
        }
        _ => anyhow::bail!("source adapter capability unavailable"),
    }
    Ok(
        json!({"items":items,"next_cursor":next,"terminal_evidence":terminal,"fetched_at":crate::engine::now(),"request_url":url}),
    )
}
