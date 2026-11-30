use researchops::job_research::{
    market::Series,
    policy::SECTION_ORDER,
    report::{draft, parse_manifest},
};
use serde_json::json;
#[test]
fn actual_draft_uses_literal_fragments_and_exposes_missing_evidence() {
    let t = json!({"section_order":SECTION_ORDER,"frame":"<main>{{CONTENT}}</main>","h1":"<h1>{{TITLE}}</h1>","h2":"<h2>{{HEADING}}</h2>","paragraph":"<p>{{CONTENT}}</p>","normal_table":"<table>{{ROWS}}</table>","normal_td":"<td>{{CONTENT}}</td>"});
    let a = draft(&t, "2026-11-29", &[]).unwrap();
    assert!(a.html.starts_with("<main>"));
    assert!(a.plain.contains("미완료 초안"));
    assert_eq!(a.manifest["section_order"], json!(SECTION_ORDER));
    assert_eq!(a.manifest["directions"].as_array().unwrap().len(), 4);
    assert!(parse_manifest(
        &a.html,
        &a.plain.replace("❔ 공식 자료 확인 필요", "fabricated")
    )
    .is_err());
    assert!(parse_manifest(&a.html.replacen("3-B. ", "9. ", 1), &a.plain).is_err());
}

#[test]
#[ignore = "requires a private pinned template; synthetic content tests layout only"]
fn private_template_full_layout_preview() {
    use researchops::job_research::{
        journal::{ArtifactRecord, Journal},
        market::MarketData,
        report::{render, TopCard},
    };
    let path = std::env::var("JOB_RESEARCH_TEST_TEMPLATE").expect("private template path required");
    let output =
        std::env::var("JOB_RESEARCH_TEST_OUTPUT_DB").expect("isolated preview DB required");
    assert!(
        output.contains(".tools"),
        "layout preview must use an isolated .tools database"
    );
    let template: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let now = researchops::engine::now();
    let date = researchops::execution::kst_date(now);
    let cited = json!({"text":"합성 서식 검증 자료","url":"https://example.org/layout","quote":"Synthetic layout only","fetched_at":now});
    let mut outlooks = Vec::new();
    for city in ["Calgary", "Vancouver", "Toronto", "Ottawa", "Halifax"] {
        for noc in if ["Ottawa", "Halifax"].contains(&city) {
            vec!["21231"]
        } else {
            vec!["21231", "21222", "21211"]
        } {
            outlooks.push(json!({"city":city,"noc":noc,"period":"2025–2027","source":cited}));
        }
    }
    let series = |country: &str, metric: &str, unit: &str| json!({"country":country,"metric":metric,"unit":unit,"seasonally_adjusted":country=="CA","points":[{"month":"2026-08","value":3.0,"quote":"synthetic"},{"month":"2026-09","value":4.0,"quote":"synthetic"},{"month":"2026-10","value":5.0,"quote":"synthetic"}],"source":cited,"interpretation":["합성 수치입니다. 운영 리서치 근거가 아닙니다.","자료의 폭과 줄바꿈만 확인합니다."]});
    let market:MarketData=serde_json::from_value(json!({"directions":[{"text":"❔ 한국 전체 합성","url":"https://example.org","quote":"synthetic","fetched_at":now},{"text":"❔ 한국 IT 합성","url":"https://example.org","quote":"synthetic","fetched_at":now},{"text":"❔ 캐나다 전체 합성","url":"https://example.org","quote":"synthetic","fetched_at":now},{"text":"❔ 캐나다 IT 합성","url":"https://example.org","quote":"synthetic","fetched_at":now}],"series":[series("KR","new_job_openings","명"),series("CA","unemployment_rate","%")],"news":[{"date":date,"judgment":"서식 검증용 합성 뉴스입니다.","source":cited},{"date":date,"judgment":"실제 시장 판단에 사용하지 않습니다.","source":cited},{"date":date,"judgment":"출처 링크의 표시를 확인합니다.","source":cited}],"outlooks":outlooks,"events":[],"event_limitations":"서식 검증에는 실제 일정을 넣지 않았습니다.","actions":["합성 공고의 요건 줄바꿈을 확인하세요.","합성 공고의 출처 링크를 확인하세요.","운영 보고서와 구분해 주세요."]})).unwrap();
    let mut cards = Vec::new();
    for (section, count) in [
        ("KR_TOP", 10),
        ("KR_REMOTE", 10),
        ("CA_BEST", 3),
        ("CA_ENTRY", 3),
    ] {
        for rank in 1..=count {
            cards.push(TopCard{section:section.into(),rank,job_key:format!("synthetic-{section}-{rank}"),fit_score:80,grade:"V1".into(),recommendation:"conditional".into(),company:"합성 기업 / Synthetic employer".into(),title:"플랫폼 엔지니어 / Platform engineer".into(),region:"합성 지역 / Synthetic region".into(),requirements:"Rust · SQL · 공개 요건의 긴 문장이 모바일에서 어떻게 줄바꿈되는지 확인하기 위한 합성 설명입니다.".into(),fit_and_barriers:"서식 검증용 예시이며 실제 지원 적합도를 뜻하지 않습니다.".into(),linkedin_display:"비공개 (합성)".into(),linkedin_checked_at:date.clone(),official_url:"https://example.org/layout".into(),linkedin_url:None});
        }
    }
    let extra = std::collections::BTreeMap::from([(
        "3-A".into(),
        vec![[
            "합성 기업 · 기술직".into(),
            "Rust · SQL".into(),
            "실제 요건 아님".into(),
            "https://example.org/layout".into(),
        ]],
    )]);
    let report = render(
        &template,
        "서식 검증 · 합성 데이터 / Layout fixture",
        &market,
        &cards,
        &extra,
    )
    .unwrap();
    researchops::job_research::report::verify_rendered_cards(&template, &report.html, &cards)
        .unwrap();
    let journal = Journal::open(std::path::Path::new(&output)).unwrap();
    let run = journal.create("weekly", &date).unwrap();
    let id=journal.save_artifact(ArtifactRecord{run:run["id"].as_str().unwrap(),input_hash:"synthetic-layout-only",template_hash:&researchops::engine::hash(&template.to_string()),html:&report.html,plain:&report.plain,manifest:&report.manifest,gates:&json!({"ready":false,"layout_fixture":true,"missing":["official_market_sources"]})}).unwrap();
    println!(
        "Layout fixture report: {id}; HTML bytes: {}",
        report.html.len()
    );
}
#[test]
fn market_series_cannot_substitute_metrics_or_invent_values() {
    let data = json!({"country":"CA","metric":"unemployment_rate","unit":"%","seasonally_adjusted":true,"points":[{"month":"2026-08","value":6.1,"quote":"2026-08 6.1"},{"month":"2026-09","value":6.2,"quote":"2026-09 6.2"},{"month":"2026-10","value":6.3,"quote":"2026-10 6.3"}],"source":{"text":"Official publication","url":"https://statcan.gc.ca/example","quote":"observed","fetched_at":1},"interpretation":["Comparison from the source.","Regional scope differs."]});
    let mut s: Series = serde_json::from_value(data).unwrap();
    assert!(s.validate().is_ok());
    s.seasonally_adjusted = false;
    assert!(s.validate().is_err());
    s.country = "KR".into();
    assert!(s.validate().is_err());
    s.metric = "new_job_openings".into();
    s.points[0].value = -1.0;
    assert!(s.validate().is_err());
}
#[test]
fn actual_card_content_and_links_cannot_hide_behind_metadata() {
    use researchops::job_research::report::{verify_rendered_cards, TopCard};
    let t = json!({"section_order":SECTION_ORDER,"frame":"<main>{{CONTENT}}</main>","h1":"<h1>{{TITLE}}</h1>","h2":"<h2>{{HEADING}}</h2>","paragraph":"<p>{{CONTENT}}</p>","normal_table":"<table>{{ROWS}}</table>","normal_td":"<td>{{CONTENT}}</td>","card":"<table data-top=\"{{ESCAPED_MANIFEST_JSON}}\"><tr><td><strong>{{RANK_COMPANY_TITLE}}</strong><div>{{REGION_WORK_TYPE_SCORE_GRADE_RECOMMENDATION}}</div><p>{{TECH_REQUIREMENTS_SALARY_IF_KNOWN}}</p><p>{{FIT_AND_BARRIERS}}</p><p>{{LINKEDIN_DISPLAY_AND_DATE}}</p><p>{{OFFICIAL_AND_LINKEDIN_LINKS}}</p></td></tr></table>"});
    let cards = vec![TopCard {
        section: "KR_TOP".into(),
        rank: 1,
        job_key: "synthetic-req".into(),
        fit_score: 80,
        grade: "V1".into(),
        recommendation: "confirmed".into(),
        company: "Synthetic employer".into(),
        title: "Platform engineer".into(),
        region: "Seoul".into(),
        requirements: "Observed requirements".into(),
        fit_and_barriers: "Known gaps".into(),
        linkedin_display: "private".into(),
        linkedin_checked_at: "2026-11-30".into(),
        official_url: "https://careers.example.org/req/1".into(),
        linkedin_url: None,
    }];
    let a = draft(&t, "2026-11-30", &cards).unwrap();
    assert!(a.plain.contains("https://careers.example.org/req/1"));
    verify_rendered_cards(&t, &a.html, &cards).unwrap();
    let changed = a.html.replace(
        "Seoul · 적합도 A · 80 · 근거 V1 · 확정",
        "Seoul · 적합도 A · 99 · 근거 V1 · 확정",
    );
    let doc = scraper::Html::parse_document(&changed);
    let plain = doc
        .root_element()
        .text()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(parse_manifest(&changed, &plain).is_err());
    assert!(verify_rendered_cards(
        &t,
        &a.html.replace(
            "https://careers.example.org/req/1",
            "https://attacker.example/req/1"
        ),
        &cards
    )
    .is_err());
}
#[test]
fn exact_numeric_citations_and_recent_periods_are_required() {
    use researchops::job_research::market::ObservedSource;
    let now = chrono::DateTime::parse_from_rfc3339("2026-11-30T12:00:00+09:00")
        .unwrap()
        .timestamp();
    let quote = "Seasonally adjusted unemployment % 2026-08 6.1; 2026-09 6.2; 2026-10 6.3";
    let raw = ObservedSource {
        url: "https://statcan.gc.ca/example".into(),
        body: quote.into(),
        fetched_at: now,
    };
    let data = json!({"country":"CA","metric":"unemployment_rate","unit":"%","seasonally_adjusted":true,"points":[{"month":"2026-08","value":6.1,"quote":"2026-08 6.1"},{"month":"2026-09","value":6.2,"quote":"2026-09 6.2"},{"month":"2026-10","value":6.3,"quote":"2026-10 6.3"}],"source":{"text":"Official release","url":raw.url,"quote":quote,"fetched_at":now},"interpretation":["Scope applies to overall unemployment.","Job-specific evidence is separate."]});
    let mut series: Series = serde_json::from_value(data).unwrap();
    series.verify(&[raw], now).unwrap();
    let sources = [ObservedSource {
        url: series.source.url.clone(),
        body: quote.into(),
        fetched_at: now,
    }];
    series.points[0].value = 9.9;
    assert!(series.verify(&sources, now).is_err());
    series.points[0].value = 6.1;
    series.source.fetched_at -= 1;
    assert!(series.verify(&sources, now).is_err());
    series.source.fetched_at = now;
    let stale_quote = quote.replace("2026-", "2010-");
    for point in &mut series.points {
        point.month = point.month.replace("2026-", "2010-");
        point.quote = point.quote.replace("2026-", "2010-");
    }
    series.source.quote = stale_quote.clone();
    let old = [ObservedSource {
        url: series.source.url.clone(),
        body: stale_quote,
        fetched_at: now,
    }];
    assert!(series.verify(&old, now).is_err());
}
