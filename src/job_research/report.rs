use super::{market::MarketData, policy::SECTION_ORDER};
use anyhow::{ensure, Context, Result};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn plain_with_sources(doc: &Html) -> String {
    let mut plain = doc
        .root_element()
        .text()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let mut sources = std::collections::BTreeSet::new();
    for a in doc.select(&Selector::parse("a[href]").unwrap()) {
        if let Some(url) = a.value().attr("href") {
            sources.insert(format!("{}: {}", a.text().collect::<String>(), url));
        }
    }
    if !sources.is_empty() {
        plain.push_str("\n\n출처 / Sources\n");
        plain.push_str(&sources.into_iter().collect::<Vec<_>>().join("\n"));
    }
    plain
}
pub fn requirements_text(raw: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return raw.into();
    };
    if v["schema_version"] != "job-assessment-v1" {
        return raw.into();
    }
    let mut parts: Vec<String> = v["requirements"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    for field in ["salary_quote", "deadline_quote"] {
        if let Some(s) = v[field].as_str() {
            parts.push(s.into());
        }
    }
    if !v["personal_condition_note"].is_null() {
        parts.push("캐나다 취업 허가 여부는 프로필에서 확인되지 않았습니다.".into());
    }
    parts.join(" · ")
}
pub fn fragment(template: &Value, key: &str, slots: &[(&str, String)]) -> Result<String> {
    let mut text = template[key]
        .as_str()
        .context("pinned fragment missing")?
        .to_string();
    // Replace each placeholder in a single pass, so inserted content cannot introduce new slots.
    let mut out = String::new();
    while let Some(start) = text.find("{{") {
        out.push_str(&text[..start]);
        let end = text[start + 2..]
            .find("}}")
            .context("unterminated template slot")?
            + start
            + 2;
        let name = &text[start + 2..end];
        let value = slots
            .iter()
            .find(|(k, _)| k == &name)
            .context("unsupported pinned template slot")?;
        out.push_str(&value.1);
        text = text[end + 2..].to_string();
    }
    out.push_str(&text);
    Ok(out)
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TopCard {
    pub section: String,
    pub rank: u32,
    pub job_key: String,
    pub fit_score: u16,
    pub grade: String,
    pub recommendation: String,
    pub company: String,
    pub title: String,
    pub region: String,
    pub requirements: String,
    pub fit_and_barriers: String,
    pub linkedin_display: String,
    pub linkedin_checked_at: String,
    pub official_url: String,
    pub linkedin_url: Option<String>,
}
impl TopCard {
    pub fn manifest(&self) -> Value {
        json!({"section":self.section,"rank":self.rank,"job_key":self.job_key,"fit_score":self.fit_score,"grade":self.grade,"recommendation":self.recommendation})
    }
}
pub fn cards_from_rankings(rankings: &Value) -> Result<Vec<TopCard>> {
    let mut cards = Vec::new();
    for r in rankings.as_array().context("ranking readback missing")? {
        let s = &r["snapshot"];
        let field = |key: &str| s[key].as_str().unwrap_or("미확인").to_string();
        cards.push(TopCard {
            section: r["section"].as_str().context("section missing")?.into(),
            rank: r["rank"].as_u64().context("rank missing")? as u32,
            job_key: r["job_key"].as_str().context("job key missing")?.into(),
            fit_score: r["fit_score"].as_u64().context("score missing")? as u16,
            grade: r["grade"].as_str().context("grade missing")?.into(),
            recommendation: r["recommendation"]
                .as_str()
                .context("recommendation missing")?
                .into(),
            company: field("company"),
            title: field("title"),
            region: field("location"),
            requirements: requirements_text(&field("requirements_detail")),
            fit_and_barriers: field("evidence_detail"),
            linkedin_display: field("linkedin_display"),
            linkedin_checked_at: field("linkedin_checked_at"),
            official_url: field("posting_url"),
            linkedin_url: s["linkedin_url"].as_str().map(str::to_string),
        });
    }
    Ok(cards)
}
/// Compare visible identities, links, content, style, and section placement to actual readback.
pub fn verify_rendered_cards(template: &Value, html: &str, cards: &[TopCard]) -> Result<()> {
    let doc = Html::parse_document(html);
    let mut current = String::new();
    let mut count = 0;
    for element in doc.select(&Selector::parse("h2,table[data-top]").unwrap()) {
        if element.value().name() == "h2" {
            current = element
                .text()
                .collect::<String>()
                .split('.')
                .next()
                .unwrap_or_default()
                .into();
            continue;
        }
        let observed: Value = serde_json::from_str(
            element
                .value()
                .attr("data-top")
                .context("top metadata missing")?,
        )?;
        let expected = cards
            .iter()
            .find(|c| c.manifest() == observed)
            .context("unexpected or modified card identity")?;
        let section = match expected.section.as_str() {
            "KR_TOP" => "3",
            "KR_REMOTE" => "3-B",
            "CA_BEST" => "4",
            "CA_ENTRY" => "5",
            _ => anyhow::bail!("unknown ranked section"),
        };
        ensure!(
            current == section,
            "ranked card placed in wrong report section"
        );
        let expected_html = card(template, expected)?;
        let expected_dom = Html::parse_fragment(&expected_html);
        let expected_element = expected_dom
            .select(&Selector::parse("table[data-top]").unwrap())
            .next()
            .context("pinned card missing")?;
        ensure!(
            element.html() == expected_element.html(),
            "visible ranked card differs from actual database snapshot"
        );
        count += 1;
    }
    ensure!(count == cards.len(), "ranked card count mismatch");
    Ok(())
}
pub struct Artifact {
    pub html: String,
    pub plain: String,
    pub manifest: Value,
}
/// A real, explicitly incomplete artifact. Missing data is text, never invented metrics.
pub fn draft(template: &Value, date: &str, cards: &[TopCard]) -> Result<Artifact> {
    ensure!(
        template["section_order"] == json!(SECTION_ORDER),
        "unsupported section order"
    );
    let mut content = fragment(
        template,
        "h1",
        &[(
            "TITLE",
            escape(&format!("일자리 리서치 · {date} · 미완료 초안")),
        )],
    )?;
    let names = [
        "시장 방향",
        "최근 시장 지표",
        "캐나다 시장과 IT 뉴스",
        "지역·직업별 전망",
        "다음 7일",
        "서울 TOP",
        "한국 추가 공고",
        "한국 거주 원격 TOP",
        "캐나다 Best Fit",
        "캐나다 Entry",
        "캐나다 추가 공고",
        "다음 행동",
    ];
    for (id, name) in SECTION_ORDER.iter().zip(names) {
        content.push_str(&fragment(
            template,
            "h2",
            &[("HEADING", escape(&format!("{id}. {name}")))],
        )?);
        if *id == "1" {
            content.push_str(&table(
                template,
                &["한국 전체", "한국 IT", "캐나다 전체", "캐나다 IT"]
                    .map(|label| vec![label.into(), "❔ 공식 자료 확인 필요".into()]),
            )?);
            continue;
        }
        let section = match *id {
            "3" => "KR_TOP",
            "3-B" => "KR_REMOTE",
            "4" => "CA_BEST",
            "5" => "CA_ENTRY",
            _ => "",
        };
        for c in cards.iter().filter(|c| c.section == section) {
            content.push_str(&card(template, c)?);
        }
        content.push_str(&p(template,"필요한 최신 근거와 완료 검증이 아직 충족되지 않았습니다. 이 초안은 확정 보고서가 아니며 발송할 수 없습니다.")?);
    }
    let html = fragment(template, "frame", &[("CONTENT", content)])?;
    ensure!(
        html.len() <= 90_000,
        "HTML clipping risk: 90KB limit exceeded"
    );
    let dom = Html::parse_document(&html);
    let plain = plain_with_sources(&dom);
    let manifest = parse_manifest(&html, &plain)?;
    Ok(Artifact {
        html,
        plain,
        manifest,
    })
}
fn p(t: &Value, text: &str) -> Result<String> {
    fragment(t, "paragraph", &[("CONTENT", escape(text))])
}
fn link(url: &str, label: &str) -> Result<String> {
    let u = reqwest::Url::parse(url)?;
    ensure!(
        u.scheme() == "https"
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none(),
        "unsafe report link"
    );
    Ok(format!("<a href=\"{}\">{}</a>", escape(url), escape(label)))
}
fn table(t: &Value, rows: &[Vec<String>]) -> Result<String> {
    table_markup(
        t,
        &rows
            .iter()
            .map(|row| row.iter().map(|cell| escape(cell)).collect())
            .collect::<Vec<_>>(),
    )
}
/// Cells are escaped text or links assembled by this renderer, never raw source/model HTML.
fn table_markup(t: &Value, rows: &[Vec<String>]) -> Result<String> {
    let mut html = String::new();
    for row in rows {
        html.push_str("<tr>");
        for cell in row {
            html.push_str(&fragment(t, "normal_td", &[("CONTENT", cell.clone())])?);
        }
        html.push_str("</tr>");
    }
    fragment(t, "normal_table", &[("ROWS", html)])
}
fn card(t: &Value, c: &TopCard) -> Result<String> {
    ensure!(
        c.fit_score >= 60 && !c.job_key.is_empty(),
        "invalid top card"
    );
    let mut links = link(&c.official_url, "Official posting")?;
    if let Some(url) = &c.linkedin_url {
        links.push_str(" · ");
        links.push_str(&link(url, "LinkedIn")?);
    }
    let band = match c.fit_score {
        90.. => "S",
        80..=89 => "A",
        70..=79 => "B",
        60..=69 => "C",
        _ => "D",
    };
    let recommendation = match c.recommendation.as_str() {
        "confirmed" => "확정",
        "conditional" => "조건부",
        "challenge" => "도전",
        _ => anyhow::bail!("invalid top recommendation"),
    };
    fragment(
        t,
        "card",
        &[
            ("ESCAPED_MANIFEST_JSON", escape(&c.manifest().to_string())),
            (
                "RANK_COMPANY_TITLE",
                escape(&format!("{}. {} · {}", c.rank, c.company, c.title)),
            ),
            (
                "REGION_WORK_TYPE_SCORE_GRADE_RECOMMENDATION",
                escape(&format!(
                    "{} · 적합도 {} · {} · 근거 {} · {}",
                    c.region, band, c.fit_score, c.grade, recommendation
                )),
            ),
            ("TECH_REQUIREMENTS_SALARY_IF_KNOWN", escape(&c.requirements)),
            ("FIT_AND_BARRIERS", escape(&c.fit_and_barriers)),
            (
                "LINKEDIN_DISPLAY_AND_DATE",
                escape(&format!(
                    "LinkedIn: {} ({})",
                    c.linkedin_display, c.linkedin_checked_at
                )),
            ),
            ("OFFICIAL_AND_LINKEDIN_LINKS", links),
        ],
    )
}
pub fn render(
    template: &Value,
    title: &str,
    market: &MarketData,
    cards: &[TopCard],
    additional: &BTreeMap<String, Vec<[String; 4]>>,
) -> Result<Artifact> {
    ensure!(
        template["section_order"] == json!(SECTION_ORDER),
        "unsupported section order"
    );
    let mut content = fragment(template, "h1", &[("TITLE", escape(title))])?;
    let names = [
        "시장 방향",
        "최근 시장 지표",
        "캐나다 시장과 IT 뉴스",
        "지역·직업별 전망",
        "다음 7일",
        "서울 TOP",
        "한국 추가 공고",
        "한국 거주 원격 TOP",
        "캐나다 Best Fit",
        "캐나다 Entry",
        "캐나다 추가 공고",
        "다음 행동",
    ];
    for (id, name) in SECTION_ORDER.iter().zip(names) {
        content.push_str(&fragment(
            template,
            "h2",
            &[("HEADING", escape(&format!("{id}. {name}")))],
        )?);
        match *id {
            "1" => {
                content.push_str(&table(
                    template,
                    &market
                        .directions
                        .iter()
                        .zip(["한국 전체", "한국 IT", "캐나다 전체", "캐나다 IT"])
                        .map(|(d, label)| vec![label.into(), d.text.clone()])
                        .collect::<Vec<_>>(),
                )?);
                let links = market
                    .directions
                    .iter()
                    .zip(["한국 전체", "한국 IT", "캐나다 전체", "캐나다 IT"])
                    .map(|(d, label)| link(&d.url, label))
                    .collect::<Result<Vec<_>>>()?
                    .join(" · ");
                content.push_str(&fragment(
                    template,
                    "sources",
                    &[("LINKS_JOINED_WITH_MIDDLE_DOT", links)],
                )?);
            }
            "2" => {
                for series in &market.series {
                    series.validate()?;
                    content.push_str(&fragment(
                        template,
                        "h3",
                        &[
                            (
                                "COUNTRY_FLAG",
                                if series.country == "KR" {
                                    "🇰🇷".into()
                                } else {
                                    "🇨🇦".into()
                                },
                            ),
                            (
                                "CHART_TITLE",
                                if series.country == "KR" {
                                    "신규 구인인원".into()
                                } else {
                                    "계절조정 실업률".into()
                                },
                            ),
                        ],
                    )?);
                    let maximum = series
                        .points
                        .iter()
                        .map(|p| p.value)
                        .fold(0.0, f64::max)
                        .max(1.0);
                    content.push_str(&fragment(
                        template,
                        "chart_axis",
                        &[("AXIS", escape(&format!("0–{maximum} {}", series.unit)))],
                    )?);
                    let mut rows = String::new();
                    for point in &series.points {
                        let month = &point.month;
                        let value = point.value;
                        rows.push_str(&fragment(
                            template,
                            "chart_row",
                            &[
                                ("MONTH", escape(month)),
                                (
                                    "COUNTRY_COLOR",
                                    template["chart_colors"][&series.country]
                                        .as_str()
                                        .context("country chart color missing")?
                                        .into(),
                                ),
                                ("PCT", format!("{:.2}", value / maximum * 100.0)),
                                ("VALUE", escape(&format!("{value} {}", series.unit))),
                            ],
                        )?);
                    }
                    content.push_str(&fragment(template, "chart_table", &[("ROWS", rows)])?);
                    for text in &series.interpretation {
                        content.push_str(&p(template, text)?);
                    }
                    content.push_str(&p(
                        template,
                        &format!("{} · {}", series.source.text, series.source.url),
                    )?);
                }
            }
            "6" => {
                for news in &market.news {
                    let judgment = news.judgment.as_ref().context("news judgment missing")?;
                    content.push_str(&fragment(
                        template,
                        "paragraph",
                        &[(
                            "CONTENT",
                            format!(
                                "<strong>{}</strong> {} · {}",
                                escape(judgment),
                                escape(&news.source.text),
                                link(&news.source.url, "출처")?
                            ),
                        )],
                    )?);
                }
            }
            "6-A" => {
                let mut previous = String::new();
                let mut outlooks = market.outlooks.iter().collect::<Vec<_>>();
                outlooks.sort_by(|a, b| (&a.city, &a.noc).cmp(&(&b.city, &b.noc)));
                content.push_str(&table_markup(
                    template,
                    &outlooks
                        .into_iter()
                        .map(|o| {
                            let label = if previous == o.city {
                                String::new()
                            } else {
                                previous = o.city.clone();
                                o.city.clone()
                            };
                            Ok(vec![
                                escape(&label),
                                escape(&o.noc),
                                escape(&o.period),
                                format!(
                                    "{} · {}",
                                    escape(&o.source.text),
                                    link(&o.source.url, "출처")?
                                ),
                            ])
                        })
                        .collect::<Result<Vec<_>>>()?,
                )?);
            }
            "7" => {
                for event in &market.events {
                    content.push_str(&p(
                        template,
                        &format!(
                            "{} · {} · {}",
                            event.date, event.source.text, event.source.url
                        ),
                    )?);
                }
                if let Some(reason) = &market.event_limitations {
                    content.push_str(&p(template, reason)?);
                }
            }
            "8" => {
                for (n, action) in market.actions.iter().enumerate() {
                    content.push_str(&p(template, &format!("{}. {action}", n + 1))?);
                }
            }
            section => {
                let key = match section {
                    "3" => "KR_TOP",
                    "3-B" => "KR_REMOTE",
                    "4" => "CA_BEST",
                    "5" => "CA_ENTRY",
                    _ => "",
                };
                for c in cards.iter().filter(|c| c.section == key) {
                    content.push_str(&card(template, c)?);
                }
                if let Some(rows) = additional.get(section) {
                    let mut body = String::new();
                    body.push_str("<tr>");
                    for (index, label) in ["기업·직무", "연결 경험", "확인 조건", "지원"]
                        .iter()
                        .enumerate()
                    {
                        body.push_str(&fragment(
                            template,
                            "extra_th",
                            &[
                                ("WIDTH", [36, 29, 21, 14][index].to_string()),
                                (
                                    "WRAP",
                                    template[if index == 3 {
                                        "extra_link_wrap"
                                    } else {
                                        "extra_wrap"
                                    }]
                                    .as_str()
                                    .context("extra wrap missing")?
                                    .into(),
                                ),
                                ("TEXT", escape(label)),
                            ],
                        )?);
                    }
                    body.push_str("</tr>");
                    for row in rows {
                        body.push_str("<tr>");
                        for (index, cell) in row.iter().enumerate() {
                            let cell_content = if index == 3 {
                                link(cell, "공고")?;
                                fragment(template, "extra_link", &[("URL", escape(cell))])?
                            } else {
                                escape(cell)
                            };
                            body.push_str(&fragment(
                                template,
                                "extra_td",
                                &[
                                    ("WIDTH", [36, 29, 21, 14][index].to_string()),
                                    (
                                        "WRAP",
                                        template[if index == 3 {
                                            "extra_link_wrap"
                                        } else {
                                            "extra_wrap"
                                        }]
                                        .as_str()
                                        .context("extra wrap missing")?
                                        .into(),
                                    ),
                                    ("CONTENT", cell_content),
                                ],
                            )?);
                        }
                        body.push_str("</tr>");
                    }
                    content.push_str(&fragment(template, "extra_table", &[("ROWS", body)])?);
                }
            }
        }
    }
    let html = fragment(template, "frame", &[("CONTENT", content)])?;
    ensure!(
        html.len() <= 90_000,
        "HTML clipping risk: 90KB limit exceeded"
    );
    let doc = Html::parse_document(&html);
    let plain = plain_with_sources(&doc);
    let manifest = parse_manifest(&html, &plain)?;
    Ok(Artifact {
        html,
        plain,
        manifest,
    })
}
pub fn parse_manifest(html: &str, plain: &str) -> Result<Value> {
    let doc = Html::parse_document(html);
    let mut sections = Vec::new();
    for h in doc.select(&Selector::parse("h2").unwrap()) {
        let heading = h.text().collect::<String>();
        ensure!(plain.contains(&heading), "plain text heading missing");
        sections.push(heading.split('.').next().unwrap_or_default().to_string());
    }
    ensure!(
        sections == SECTION_ORDER,
        "actual rendered section order mismatch"
    );
    let first = doc
        .select(&Selector::parse("table").unwrap())
        .next()
        .context("direction table missing")?;
    let mut directions = Vec::new();
    for tr in first.select(&Selector::parse("tr").unwrap()) {
        let cells: Vec<String> = tr
            .select(&Selector::parse("td").unwrap())
            .map(|c| c.text().collect::<String>())
            .collect();
        if cells.len() == 2 {
            let d = cells[1].trim().to_string();
            ensure!(
                ["📈 ", "📉 ", "➡️ ", "❔ "]
                    .iter()
                    .any(|p| d.starts_with(p))
                    && plain.contains(&d),
                "actual direction or plain text mismatch"
            );
            directions.push(d);
        }
    }
    ensure!(
        directions.len() == 4,
        "actual four direction cells required"
    );
    let mut tops = Vec::new();
    for c in doc.select(&Selector::parse("table[data-top]").unwrap()) {
        let value: Value = serde_json::from_str(
            c.value()
                .attr("data-top")
                .context("card manifest missing")?,
        )?;
        let visible_rank = c
            .select(&Selector::parse("strong").unwrap())
            .next()
            .context("visible top rank missing")?
            .text()
            .collect::<String>()
            .split('.')
            .next()
            .unwrap_or_default()
            .trim()
            .parse::<u64>()?;
        let visible = c
            .select(&Selector::parse("td > div").unwrap())
            .next()
            .context("visible top score missing")?
            .text()
            .collect::<String>();
        let parts: Vec<&str> = visible.rsplit('·').take(3).map(str::trim).collect();
        ensure!(
            parts.len() == 3,
            "visible score, grade and recommendation missing"
        );
        let recommendation = match parts[0] {
            "확정" => "confirmed",
            "조건부" => "conditional",
            "도전" => "challenge",
            other => other,
        };
        let actual = json!({"section":value["section"],"rank":visible_rank,"job_key":value["job_key"],"fit_score":parts[2].parse::<u64>()?,"grade":parts[1].strip_prefix("근거 ").unwrap_or(parts[1]),"recommendation":recommendation});
        ensure!(actual == value, "visible top content differs from metadata");
        for text in c.text().map(str::trim).filter(|s| !s.is_empty()) {
            ensure!(plain.contains(text), "plain text top card content missing");
        }
        tops.push(actual);
    }
    tops.sort_by(|a, b| {
        a["section"]
            .as_str()
            .cmp(&b["section"].as_str())
            .then(a["rank"].as_u64().cmp(&b["rank"].as_u64()))
    });
    Ok(json!({"section_order":sections,"directions":directions,"top_cards":tops}))
}
