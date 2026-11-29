use anyhow::{ensure, Result};
use reqwest::{redirect::Policy, Client, Url};
use scraper::{Html, Selector};
use serde_json::{json, Value};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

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
        let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 443))
            .await?
            .collect();
        ensure!(
            !addresses.is_empty() && addresses.iter().all(|a| public_ip(a.ip())),
            "source resolved outside public network"
        );
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .redirect(Policy::none())
            .resolve_to_addrs(&host, &addresses)
            .build()?;
        let response = client
            .get(u.clone())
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
        .build()?;
    let body = bounded_text(
        client
            .get("https://api.search.brave.com/res/v1/web/search")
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
    let more = data["query"]["more_results_available"]
        .as_bool()
        .unwrap_or(false);
    Ok(
        json!({"items":items,"observed_count":items.len(),"next_offset":if more && offset<9 {Some(offset+1)}else{None},"terminal_evidence":if !more {Some("search API returned more_results_available=false; query scope only")}else{None}}),
    )
}
