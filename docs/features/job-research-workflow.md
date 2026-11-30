> **phase:** release · owner @Moses249 · release unassigned

# 일자리 리서치 워크플로

[English](job-research-workflow.en.md) · [Project Plan](../project/Plan.md) · [Project Design](../project/Design.md)

## Plan

### 목적과 완료의 의미

사용자가 제공한 일자리 조사 계약을 Rust 앱에서 재개 가능한 실제 작업 흐름으로 연결한다. 범용 UX 개선보다 이 활용 사례를 우선한다. 수집 결과를 나열하는 데서 끝내지 않고, 최신 근거로 평가한 공고와 시장 정보를 고정 서식 보고서로 제공하고 부족한 근거를 보고서에서 보완할 수 있어야 한다.

구현과 운영 실행은 구분한다. 이 계획은 어댑터·정책·화면·검증 구현 범위이며, 기존 운영 DB의 변경·작업 claim·실제 메일 발송·예약 변경을 허가하지 않는다. 2026-11-29 유지보수자는 기존 프로젝트의 계약·템플릿·구조·함수에 한해 읽기 전용 조회를 허용했다.

### 원문 해석과 확인된 기반

- 비공개 첨부의 실행 계약, 한국 일일 통합 역할, 주간 Ranking & Report 역할을 요구사항 원장으로 삼는다. 원문·개인 프로필·프로젝트 식별자·고정 digest·수신 주소는 공개 저장소에 복사하지 않는다.
- 일일 통합 역할의 최종 override가 앞선 역할 제한보다 우선한다. 한국 Discovery·Audit·Verification·평가 준비는 처리 가능한 항목끼리 교차 실행하며 한 단계 전체의 완료를 다음 단계의 선행조건으로 만들지 않는다. 일일 작업자는 최종 주간 순위 확정이나 발송을 하지 않는다.
- 한국 원격 근무는 독립 탐색 범위다. 한국 거주 지원 가능성이 공식 근거로 확인된 후보와 미확인 후보를 구분한다.
- 주간 보고서는 한국과 캐나다를 다룬다. 캐나다 일일 수집 역할의 완전한 원문은 제공되지 않았으므로 새 일일 역할을 임의로 만들지 않는다. 기존 캐나다 근거와 주간 역할이 허용한 보충 탐색·우선 검증을 사용하고, 부족하면 미완료로 남긴다.
- 실제 읽기 전용 조회에서 실행 계약과 고정 템플릿의 pin 일치, 큐·원본·평가·순위·receipt 구조, 17개 함수 정의/시그니처를 확인했다. 검색 페이지 원자 저장, 임대 기반 검증 종료, 전체 평가/최신성/우선 검증 gate를 재사용할 수 있다. 이는 실제 수집·랭킹·발송 성공의 증거가 아니다.
- 현재 공통 실행 기능은 외부 어댑터가 없으면 주간 보고서 완료를 차단한다. 차단 조건을 삭제하는 대신 실제 어댑터와 증거를 추가한다. 공통 실행 기능 PR #3에 의존하며 병합된 것으로 가정하지 않는다.

### 사용자 흐름

1. **연결:** 설정에서 DB·검색/원문 조회·모델·메일 연결 상태와 필요한 권한을 확인한다. 비밀은 서버 측에서만 취급한다. 메일 미연결 상태에서도 조사·보고서 준비는 가능하다.
2. **시작/재개:** 일자리 리서치 하나를 선택하고 시작한다. 기본 프로필이 범위·기준·템플릿을 제공하며 고급 옵션은 접는다. 미완료가 있으면 재개를 우선 제안한다.
3. **실행:** 앱이 수집·별도 감사·검증·평가 준비를 이어 수행한다. 사용자는 현재 단계, 관측한 진행량, 차단 원인과 재개 시점을 확인한다.
4. **보고서 읽기:** 실제 생성된 보고서가 있을 때만 '보고서 열기'를 제공한다. 최초 상태에는 시작 안내, 실행 중에는 진행 상태, 부분 결과에는 작성 시각과 부족한 근거를 표시한다.
5. **보완:** 보고서의 미확인 근거·자격·원격 지역 조건에서 관련 검증 작업으로 이동한다. 새 관측은 새 기록으로 남고 영향받은 평가와 보고서를 무효화/재생성한다.
6. **전달:** 검증된 보고서를 별도로 승인된 계정·수신자에게 전달한다. 준비 완료, 전송 여부 불명, 전송함 확인 완료를 구분한다.

### 실행 및 보고서 범위

| 작업 | 포함하는 동작 | 완료 증거 |
| --- | --- | --- |
| 한국 일일 수집 | 원문 요일별 소스 순환, 기본 신규 60%/미완료 40%, 별도 원격 탐색, 페이지별 전체 반환 항목 분류 | 관측 manifest·실제 다음 cursor/종료 근거·원자 저장과 재조회 |
| 누락 감사 | 계약상 시간·임대 조건을 지키는 별도 경로의 감사, 과거 실행의 처리 가능한 감사도 선택 | 원문 근거와 연결한 누락 분류, 꾸며낸 시장 전체 누락률 금지 |
| 검증/평가 준비 | 동일 공고 원문·상태·자격·근무 지역·마감 확인, 변경된 근거의 평가/우선 검증 초기화 | 원본 batch와 연결된 검증 및 평가, 실패/미확인 사유 |
| 주간 평가 | 한국 현지/한국 원격/캐나다 Best Fit/Entry, 전체 후보 평가 및 우선 후보 재검증 | full assessment·최신 batch 일치·실제 순위 readback |
| 보고서 | 실제 시장 통계·공식 전망/뉴스·공고, pin된 원형 템플릿으로 HTML/plain text 생성 | 실제 본문에서 파싱한 manifest와 DB 검증, 크기·렌더 확인 |
| 전달 | 사전 중복 조회·발송 의도 저장·허용된 발송·응답 유실 복구 | 전송함 message ID·제목·수신자·본문 확인 및 receipt 재조회 |

고정 보고서 순서는 **1 → 2 → 6 → 6-A → 7 → 3 → 3-A → 3-B → 4 → 5 → 5-A → 8**이다. 한국 현지 최대 10개, 한국 원격 최대 10개, 캐나다 Best Fit/Entry 각각 최대 3개이며 캐나다 두 목록은 중복하지 않는다. 부족한 수를 임의 공고로 채우지 않는다. 추가/원격 미확인 목록도 원문의 위치·조건을 따른다.

### 인수 조건

| ID | 검증 가능한 조건 |
| --- | --- |
| AC-1 | 실제 계약/템플릿 body·버전·pin을 읽고 검증한다. 불일치·조회 실패·연결 누락이면 해당 작업/보고서/발송 gate가 막히며 fixture를 production 증거로 표시하지 않는다. |
| AC-2 | 역할·국가·허용 작업·KST 기준일을 서버에서 제한한다. 한국 일일 역할은 캐나다 일일 큐·최종 주간 확정·메일을 실행할 수 없다. 수동·재개 실행은 같은 정책을 사용한다. |
| AC-3 | 미완료·만료 임대·readback 미확인 작업을 우선 복구하고 처리 가능한 수집/감사/검증/준비 작업을 교차 실행한다. 감사의 6시간 및 활성 임대 조건을 지키며 claim 0건을 완료로 해석하지 않는다. |
| AC-4 | 원문 요일별 소스와 별도 한국 원격 탐색을 프로필에 반영한다. 페이지의 모든 실제 반환 항목을 후보/제외 사유로 manifest에 기록하고 실제 cursor/종료 근거를 보존한다. 한 검색 응답의 종료를 전체 시장 탐색 완료로 확대하지 않는다. |
| AC-5 | 페이지 저장은 기존 원자 함수로 원본·manifest·큐를 함께 반영한다. 부분 관측과 무관측 실패를 구분하고, stale token·만료 lease·불일치 재전송을 거절한다. 커밋 응답 유실 시 재조회로 복구한다. |
| AC-6 | 검증은 실제 동일 공고 원문/지원 경로·관측 시각에 연결된다. 접근 실패를 마감으로 단정하지 않는다. append와 검증 종료는 같은 트랜잭션이며 종료가 false이면 rollback한다. 독립 감사는 과거 발견/검증 이력에 근거해 누락 유형을 구분한다. |
| AC-7 | V1~V5 근거 등급과 S~D 적합도 등급을 구분한다. V2/V3의 14일 이내 보강 근거, 지원 상태, 필수 자격, 한국 거주 원격 가능성을 검사한다. 확정 추천은 V1과 자격 충족을 함께 요구하고 미확인 원격 공고는 대기 목록으로 보낸다. |
| AC-8 | 직무·개인 조건은 비공개 프로필에서 읽는다. 발견 단계에서 학위/직급/경력으로 미리 제거하지 않고 실제 요건을 평가한다. 한국 점수 가중치 35/25/20/10/10, 캐나다 35/30/15/5/15, 기술 20 이상·적합도 60 이상 및 원문 제외 규칙을 검증한다. 점수를 합격 확률로 표현하지 않는다. |
| AC-9 | 모든 seed 후보를 평가하거나 명시적 제외/미확인 사유로 처리한다. 최신 원본 batch가 바뀌면 관련 평가와 우선 검증을 초기화한다. 한국 현지/원격 각각 상위 30, 캐나다 두 트랙 각각 상위 12의 우선 검증과 동일 LinkedIn 공고의 표시/비공개/접근불가 및 확인 시각을 기록한다. |
| AC-10 | 전체 평가·최신성·우선 검증/LinkedIn 시도·실제 확정 순위 readback을 모두 만족해야 보고서를 확정한다. 한국 현지/원격 각 최대 10, 캐나다 각 최대 3의 중복 제거 및 부족 시 보충 탐색/한계 기록을 검증한다. |
| AC-11 | 최신 유효 미완료 준비 실행의 ID와 seed 기준일을 보존한다. 보고서 기준일과 준비 기준일 충돌 시 명시적 호환성 차단을 반환한다. 승인된 해결 없이 실행 날짜를 덮어쓰거나 새 실행으로 바꿔 검증을 우회하지 않는다. |
| AC-12 | 12개 섹션을 고정 순서로 생성한다. 시장 방향 4행, 최근 3~5개월 공식 통계(한국 신규구인인원/캐나다 계절조정 실업률), 0축·단위·최대값을 가진 inline 막대, 공식 뉴스 3~5개, 3개 도시별 지정 NOC 3행 이상 및 추가 지역×직업 2행, 가능한 실제 7일 일정, 공고 목록과 정확히 3개 행동을 검사한다. 결측을 추정 수치로 채우지 않고 통계로 채용 확률을 주장하지 않는다. |
| AC-13 | 실제 pin된 HTML 조각을 그대로 사용하고 허용된 escaped 슬롯·행 수·막대 폭만 바꾼다. HTML/plain text를 파싱해 섹션/방향/상위 공고 manifest를 추출하여 실제 DB 순위와 대조한다. HTML UTF-8 90KB 한계와 desktop/mobile 렌더를 검증하고 구조 검사만 한 경우 이를 명시한다. |
| AC-14 | 보고서 준비와 전달 완료를 분리한다. 실제 발송 전에 허용 계정/수신자·동일 보고서 중복·artifact/readback을 확인한다. 응답 유실은 전송함을 먼저 조회하며, 실제 message ID·제목·수신자·본문 일치 및 receipt 재조회 없이는 전달 완료/업무 COMPLETE를 표시하지 않는다. |
| AC-15 | 한국어/영어 앱 화면에서 동일 상태·설정·오류·재개 정보를 제공한다. 시작→진행→실제 보고서→근거 보완 흐름을 키보드로 이용할 수 있고 label/focus/status를 제공한다. 로고·'Follow the evidence.' 분위기를 유지한다. 고정 한국어 보고서는 임의 번역하지 않는다. |
| AC-16 | 유한 timeout·호출/본문 크기 한도·SQL 최대 2회 재시도·예산을 명시한다. 한도·장애·자격 증명 누락으로 중단하면 실제 전후 수량·오류·저장 여부·마지막 성공·다음 cursor/가능 시각을 남긴다. 비밀/개인정보는 로그·브라우저 응답·공개 Git에서 제외한다. |
| AC-17 | 재시작, 임대 만료, 중복 응답, 응답 유실, stale 평가, 원격 불명, 결측 통계, 템플릿 변조, manifest 불일치, 발송 미확인을 격리된 fixture/adapter 테스트로 검증한다. 기존 기능 회귀 검사와 fresh read-only QA를 통과한다. 실제 운영 검증의 수행 여부는 테스트 통과와 별도로 기록한다. |

### 구현 로드맵과 검증 경계

순서는 의존관계를 나타내며 소요 기간을 확약하지 않는다. Design 승인 후 단계별 AC 작업 체크리스트를 이슈에 작성한다.

| 단계 | 검토 가능한 결과 | 주요 AC |
| --- | --- | --- |
| 1. 실행 연결 | 비공개 연결 프로필, 계약 preflight, 역할 정책, 재개/트랜잭션 어댑터 | 1–6, 11, 16 |
| 2. 공고 평가 | 근거 등급·적격성·원격·점수·변경 무효화·우선 검증·순위 | 7–10 |
| 3. 보고서 | 공식 시장 자료 수집, 고정 HTML/plain text, 본문 manifest와 미완료 gate | 12–13 |
| 4. 사용자 흐름 | 연결 안내, 한 번의 시작/재개, 진행, 실제 보고서, 근거 보완, 한국어/영어 | 15 |
| 5. 전달/복구 검증 | 중복 방지, 전송함 조회, receipt, 장애 시나리오, 독립 QA | 14, 16–17 |

### 의존성·가정·설계에서 해결할 사항

- 공통 실행 기능 PR #3 및 기존 데이터 보존. 현재 별도 UX 목업/계획은 이 기능의 승인된 실제 화면에 필요한 부분만 후속 설계에서 채택한다.
- 앱 런타임용 DB 연결, 실제 검색/공식 원문 조회 수단, 모델, Gmail OAuth가 필요하다. 이 채팅의 도구 연결이 Rust 앱 자격 증명으로 이전된다고 가정하지 않는다. 연결되지 않은 기능은 차단 이유를 표시한다.
- **확인된 날짜 충돌:** 기존 seed 함수는 실행 기준일 변경을 거절하고 manifest 함수는 오늘 기준일만 허용한다. 준비 날짜와 보고서 날짜를 구분하는 버전된 인터페이스 등 해결안을 Design에서 비교한다. 운영 DB 변경은 별도 검토/허가 후에만 수행한다. 호환성 차단 자체를 정상 보고서 완료로 인정하지 않는다.
- SQL 점수/등급 의미, 계약 버전 호환성, 역할별 권한, 트랜잭션 가능한 연결 방식, 실제 검색 결과의 완전성 경계를 설계에서 명시한다.
- 설정/앱/문서는 한국어·영어를 유지한다. 고정 보고서의 영어 버전은 별도 승인된 템플릿이 필요하므로 이번 범위에서 자동 생성하지 않는다.
- CA 일일 역할 신설, 스케줄 설치/변경, 운영 schema migration, 공개 호스팅, 새 브랜딩, 전면 범용 UX 개편은 이번 범위 밖이다. 기존 CA 근거가 없으면 주간 완료가 차단될 수 있다.
- 릴리스/milestone 미지정. 성능은 개인 로컬 실행과 유한 예산을 대상으로 검증하며 인터넷 전체 탐색량/고정 완료 시간은 보장하지 않는다.

## Design

### 설계 결정

이 기능은 [Project Design](../project/Design.md)의 adapter·SQL 원장·readback·완료 판정 경계를 따른다. 기존 문서 입력 리서치 API와 SQLite 작업 큐는 유지하고, 채용 업무는 별도 typed domain과 외부 PostgreSQL adapter로 연결한다. 기존 `Policy`의 JSON 구조에 비공개 운영 계약 본문을 억지로 파싱하지 않는다. 외부 계약은 버전/pin과 검토된 정책 매핑으로 해석하며 임의 SQL·실행 지시로 취급하지 않는다.

| 선택 | 결정과 이유 | 배제한 대안 |
| --- | --- | --- |
| 운영 DB | `sqlx` PostgreSQL + Tokio + rustls, prepared query 및 명시적 transaction. 지원되는 안정 버전과 TLS feature를 구현 시 lock한다. pool 최대 4, 연결/statement timeout 적용 | REST 개별 호출은 append와 finish의 단일 transaction을 보장하지 못하므로 핵심 쓰기 경로로 사용하지 않음 |
| 검색 | `reqwest`로 Brave Web Search API와 공식 ATS/API/HTML source adapter를 연결. 검색 API는 발견용이며 각 반환 결과를 manifest에 분류 | 검색 snippet만으로 공고 본문/접수/원격 자격을 확정하지 않음 |
| 근거 추출/검증 | 현재 OpenAI 호환 Provider를 사용하되 연구자와 검증자에 독립 입력/응답·근거 인용을 요구. 구조·인용 위치·정책·점수는 Rust에서 검사 | 모델이 작성한 SQL·완료 선언·지원 확률은 실행/검증 증거가 아님 |
| HTML | `scraper`로 공식 본문과 생성 보고서 DOM을 파싱. pinned 문자열 조각은 renderer에서 원형 그대로 조립하고 파서로 재직렬화하지 않음 | 새 디자인이나 정규식만으로 본문 manifest를 검증하지 않음 |
| Gmail | 설치형 OAuth PKCE/state/loopback callback, `reqwest` Gmail API, `base64`/`mailparse`로 multipart MIME 생성/읽기 | SMTP 응답만으로 전송함 확인을 대체하지 않음 |
| 연결 비밀 | 서버 세션 메모리. 선택적으로 프로세스 환경에서 주입. 재시작 후 재연결 안내; UI에는 configured/tested/capability만 반환 | 비밀을 localStorage·SQLite·Git·진단 파일에 저장하지 않음 |

근거: [SQLx](https://docs.rs/sqlx/latest/sqlx/), [Brave Web Search](https://api-dashboard.search.brave.com/app/documentation/web-search/get-started), [scraper](https://docs.rs/scraper/latest/scraper/), [Google 설치형 OAuth](https://developers.google.com/identity/protocols/oauth2/native-app), [Gmail 전송](https://developers.google.com/workspace/gmail/api/guides/sending), [Gmail raw 형식](https://developers.google.com/workspace/gmail/api/reference/rest/v1/Format). 검색 API 자체가 반환한 페이지 밖의 소스 완전성을 보장하지 않는다. JavaScript 전용/로그인 차단 페이지는 공식 API/다른 공식 경로를 시도하고 실제 접근 한계를 남긴다. 이번 기능에 범용 브라우저 자동화는 추가하지 않는다.

### Impact: 구현 시 먼저 읽을 파일 집합

새 모듈은 예정 경로이며 필요한 세부 파일 분할은 이 경계 안에서 한다. 목록 밖 변경이 필요하면 먼저 영향 표를 갱신한다.

| 파일/디렉터리 | 변경 책임 |
| --- | --- |
| `src/job_research/{mod,types,profile,policy}.rs` | 도메인 타입·비공개 프로필·버전된 계약 매핑·역할 capability |
| `src/job_research/{postgres,coordinator,journal}.rs` | bound SQL·기존 함수·교차 실행·상태 snapshot·SQLite 부가 원장 |
| `src/job_research/{sources,assessment,ranking,market}.rs` | 검색/원문·독립 감사·등급/점수·우선 검증·공식 시장 자료 |
| `src/job_research/{report,delivery,api}.rs` | pinned renderer·본문 manifest·Gmail/outbox·채용 전용 handler |
| `src/{lib,web,execution,provider,main}.rs` | 모듈 등록·router/state·진단/예산 재사용·모델 입력·CLI 진입점 |
| `src/{engine,contracts,checkpoints}.rs` | 기존 스키마/판정/보존 경계 읽기; 필요한 부가 migration만 추가하고 기존 정책 의미 유지 |
| `web/{index.html,app.js,job-research.html,job-research.js,i18n.js}` | 기존 브랜드 유지, 채용 전용 진입 화면·연결·실제 보고서·번역 사전; 새 HTML/JS route 등록 |
| `tests/{job_policy,job_workflow,job_report,job_delivery,job_postgres,job_http}.rs`, `tests/fixtures/job_research/` | AC/장애/회귀 검증. fixture는 합성 개인정보와 합성 템플릿만 사용 |
| `tests/{execution_contract,http,migration}.rs` | 기존 실행·API·부가 migration 회귀 검사 |
| `Cargo.toml`, `Cargo.lock`, `.gitignore` | DB/HTML/OAuth/MIME 의존성, 비공개 프로필/임시 산출물 제외 |
| `.github/workflows/job-research.yml` | 격리 PostgreSQL service를 사용하는 integration CI |
| `README.md`, `docs/{README,architecture}.md`, `docs/integrations/job-research{,.en}.md`, `docs/features/job-research-workflow{,.en}.md`, `docs/project/Glossary{,.en}.md` | 실제 연결·권한·복구 안내, 한·영 설계·검증 기록 |

### 상태·데이터와 원장

- `JobProfile`: profile ID/version, 역할(KR daily/weekly), 허용 source 정의/요일/lane, 개인 평가 기준, 비공개 DB 연결 참조/허용 schema, 계약/template pin, 수신 허용 목록, 한도. 공개 repo에는 비밀 없는 형식 예시만 둔다. private profile은 서버에서 읽고 browser에 본문을 노출하지 않는다.
- `JobRunRef`: app run ID, remote search/preparation run ID, `seed_as_of`, `report_as_of`, 역할, contract/template SHA-256 snapshot. 날짜는 UTC 관측 시각에서 명시적으로 KST 변환한다. seed 날짜와 reporting 날짜를 같은 필드로 덮어쓰지 않는다.
- `Observation`: source/country/Req identity/직접 URL/획득 시각/raw body hash/원문 인용 위치/접근 상태/페이지 cursor. 외부 본문은 데이터다. 전체 이력은 remote archive, 임시 다운로드는 제한된 메모리, public Git에는 저장하지 않는다.
- `Assessment`: source batch와 연결한 `evidence_grade=V1..V5`, 별도 `fit_band=S..D`, 점수 구성·근거·적격성·근무 track·한국 거주 원격 근거·마감. DB `grade`가 V 등급인 사실을 명시적으로 매핑한다. generated `fit_score` 존재 여부/계산식을 metadata preflight로 확인하고 Rust 계산과 불일치하면 저장/확정을 막는다.
- 원격 큐·lease·원본·현재 평가·우선 검증·최종 순위는 기존 SQL이 원장이다. 로컬은 새로운 `job_runs`, `job_sessions`, `job_events`, `job_artifacts`, `job_delivery_intents`, `job_delivery_events` 부가 테이블로 앱 연결/진단/artifact/전달 의도를 기록한다. 원격 작업 큐를 SQLite로 복제하지 않는다. 기존 research 테이블과 published migration은 변경하지 않는다.
- `ReportArtifact`: run/date, 정렬된 입력 batch/assessment/ranking 및 market snapshot hash, template hash, HTML/plain bytes, 추출 manifest, 각 gate 결과, 생성 시각. 입력 변경 시 기존 artifact는 보존하고 stale로 판정한다. 최근 실제 보고서가 있어도 stale 표시는 숨기지 않는다.
- 상태: 업무 `IN_PROGRESS/PARTIAL/COMPLETE`, 보고서 `draft/blocked/ready/stale`, 전달 `prepared/sending/sent_unconfirmed/verified/failed`. preview 성공·모델 승인·HTTP 202·메일 API 응답만으로 COMPLETE를 만들지 않는다. 일일 완료는 계약상 당일 역할 범위에 대한 관측이고 웹 전체 완전성은 아니다. weekly COMPLETE는 보고서와 필요한 전달 증거까지 요구한다.
- 로컬/원격 DB 사이에는 분산 transaction을 가정하지 않는다. 원격 커밋 후 로컬 기록이 실패하면 원격 task/batch ID를 먼저 조회해 복구한다. 발송 전에는 로컬 outbox와 원격 REPORT 준비 기록 각각을 readback하며, 둘 중 하나라도 실패하면 발송하지 않는다.

### 실행·상호 검증·재시도

1. **Preflight:** 연결 세대와 profile/pin 확인 → read-only contract/template/함수/column capability 검사 → 역할별 허용 작업 확인 → 원격 미완료/lease/readback 누락 조회. 연결 테스트는 SELECT/HTTP read/OAuth 계정 확인만 하며 claim/send를 하지 않는다. 운영 실행 capability는 별도 명시적으로 활성화해야 한다.
2. **스케줄 선택:** 기본 오늘 60%/미완료 40%를 5회 선택마다 3:2로 배분하고 한쪽에 eligible work가 없으면 다른 쪽으로 넘긴다. lane 내부는 오래된 미완료 우선, 처리 가능한 lane은 round robin으로 굶기지 않는다. 오늘 source 등록과 회복은 역할 scope 안에서만 한다. 감사 eligibility는 DB 함수가 최종 판단하며 남은 대기 시간을 표시한다.
3. **발견/감사:** source adapter가 반환한 실제 page를 먼저 고정한다. 후보/제외·관측/분류 수를 일치시키고 기존 원자 page 함수로 저장한다. 부분 관측은 partial 함수, 관측이 없으면 fail 함수. 일일 수집 요일 프로필은 원문의 7일 순환과 별도 원격 경로를 그대로 매핑한다. 감사 worker에는 발견 worker와 다른 탐색 경로를 주며 historical timeline으로 omission 유형을 검증한다.
4. **검증:** 유효 lease로 claim → 공식 동일 Req 원문과 실제 지원 경로 수집 → 연구자가 구조화 근거 제안 → 별도 검증자가 원문 인용·누락 조건 검토 → Rust 정책 확인. 반려는 이유/근거 필드와 함께 해당 작업으로 돌아간다. 모델 수정은 최대 2회; 고갈 후 미확인/blocked로 저장한다. 원격 append와 finish는 한 transaction, false는 rollback. 외부 HTTP를 연 채 DB transaction을 유지하지 않는다.
5. **평가/주간:** 새 batch가 있으면 기존 seed 함수를 원래 ID/날짜로 호출해 stale 평가/priority를 초기화한다. 점수 상한은 KR 35/25/20/10/10, CA 35/30/15/5/15이며 항목별 근거를 검증한다. fit band는 S≥90/A≥80/B≥70/C≥60/D<60. 부적격·제외·remote unknown을 먼저 구분하고 전체 후보 처리 후 기존 priority 함수와 실제 LinkedIn 시도를 수행한다. display/private/unavailable을 저장하며 지원자 수를 실제 지원 완료 수로 해석하지 않는다. 최종 SQL 결과를 별도 SELECT로 대조한다.
6. **반복/정지:** 요청 30초/connect 10초, 원문/검색 응답 각각 최대 2MB, 모델 1MB, session 기본 900초/최대 3600초, batch 20/최대 100, network 총 200회/session, 모델 반려 수정 2회. 남은 예산/lease보다 요청 timeout을 짧게 제한하고 저장 여유 5초를 확보한다. DB 제공 lease를 임의로 늘리지 않는다. 429/일시 HTTP는 최대 2회 backoff와 Retry-After, SQL은 rollback이 확인된 transient만 최대 2회. commit 결과 불명·발송은 자동 replay하지 않는다. 긴 대기면 다른 작업을 처리하고 처리 불가 시 정확한 다음 eligible time으로 PARTIAL을 남긴다.

### 보고서와 날짜 호환성

시장 source registry는 각 section별 공식 URL/API·통계 series ID·단위·계절조정 여부·발표/기준 기간·가져온 시각을 가진다. 한국 신규구인인원과 캐나다 계절조정 실업률을 다른 지표로 대체하지 않는다. NOC 21231/21222/21211은 Calgary/Vancouver/Toronto별 3행씩과 별도 지역×직업 2행을 요구하며 전망 기간을 보존한다. 공식 접근이 실패하면 보고서 draft에 결측을 표시하고 ready gate를 막는다. 미래 일정/뉴스는 실제 확인된 수만 사용하며 횟수 부족도 사유를 기록한다.

renderer는 고정 12 section을 typed data로 받는다. private template의 실제 fragment 키/허용 placeholder를 schema로 검증하고 예상 외 슬롯은 거절한다. 본문 슬롯을 HTML escape하고 허용된 HTTPS 링크만 삽입한다. HTML fragment는 그대로 보존한다. 생성 HTML의 DOM과 생성 plain text를 각각 파싱하여 section order/방향 4행/top identity·rank·recommendation을 추출한다. expected DB 값을 manifest에 복사하지 않는다. 계약이 허용하지 않은 hidden marker를 본문에 추가하지 않는다. template 스타일/폭/폰트 규칙과 UTF-8 90KB를 검사한다. desktop 1280px/mobile 390px 실렌더는 구현 QA에서 수행하고 실제 pinned template 검증과 synthetic fixture 검증을 구분한다.

**날짜 선택:** 준비 실행을 다른 날짜로 재생성/이름 변경하거나 `ranking_runs.as_of`를 UPDATE하지 않는다. 현재 날짜와 같은 준비 실행은 기존 validator를 사용한다. 이전 날짜 실행은 동일 ID/seed 날짜로 복구·평가를 계속하고 draft 열람을 제공하되 `report_date_interface_unavailable`로 ready/발송을 막는다. 앱의 별도 `report_as_of`만으로 DB 검증이 통과했다고 주장하지 않는다.

**별도 운영 변경 제안:** 명시적 report 기준일과 immutable preparation ID를 받는 버전된 검증 인터페이스가 필요하다. 계약/template 버전·평가 최신성·실제 manifest·중복 키를 모두 검사하고 기존 함수의 다른 gate를 보존해야 한다. 이번 feature는 capability 감지와 차단을 구현하며 이 인터페이스를 운영 DB에 설치하지 않는다. 날짜가 다른 실행의 end-to-end 발송은 이 의존성 해결 전까지 미완료다. 이는 구현 결함을 완료로 바꾸기 위한 예외가 아니다.

### 전달 계약

Gmail 연결은 사용자가 설정에서 Google 연결을 선택할 때만 OAuth를 시작한다. PKCE verifier/state는 서버 메모리에 두고 짧은 TTL·단일 사용·loopback callback을 검사한다. 읽기와 발송 scope를 구분하며 `gmail.readonly`와 `gmail.send`가 필요하다. refresh/access token은 세션 메모리만 사용한다. user profile API로 허용 계정과 일치하는지 확인한다. 다른 웹 origin의 설정/실행 POST를 막기 위해 same-origin/Host 검사와 서버 발행 CSRF 토큰을 적용하고 OAuth callback만 state 검증 경로로 분리한다.

artifact hash+보고서 기준일+수신 허용 scope를 duplicate key로 삼고, 동일 scope에는 DB unique intent와 상태 전이 compare-and-set을 사용한다. 사전 전송함 조회에서 제목/날짜 후보를 찾은 뒤 실제 원문 content를 확인한다. intent와 원격 REPORT 준비 batch/readback이 모두 있어야 send한다. 보내기 직전 최신성·권한·date/manifest gate를 다시 확인한다. Gmail 메시지는 multipart/alternative HTML/plain text로 구성하고 허용되지 않은 To/Cc/Bcc를 거절한다.

send 후 실제 message ID의 Sent label·From/To/Cc/Bcc·제목·디코딩한 HTML/plain text와 F1/상위 공고를 확인한다. 반환되지 않은 Bcc 등 필수 비교 필드를 확인할 수 없으면 검증 불가로 남긴다. MIME 인코딩 차이를 제거한 실제 내용 hash와 추출 manifest를 비교한다. 응답 유실/프로세스 종료는 `sent_unconfirmed`; 먼저 Sent 조회로 복구하며 조회에서 못 찾았다는 사실만으로 즉시 재발송하지 않는다. 조회 지연/실패는 대기하고, 명시적 재시도는 중복 확인과 운영자 판단을 거친다. 확인 receipt를 원격 REPORT와 로컬 전달 event에 append하고 각각 readback해야 verified다.

### API·화면

기존 endpoint는 유지하고 `/api/job-research` namespace를 추가한다. 입력은 deny-unknown-fields, 오류는 code/message/retryable/stage, 출력은 비밀 없는 capability/상태 정보만 제공한다. 작업 실행은 202+session ID를 반환하고 GET으로 조회한다. 같은 run의 중복 시작은 409; 재시작 시 원격 lease/로컬 active session을 조회한다.

| API | 목적 |
| --- | --- |
| `GET/PUT /connections/{kind}`, `POST /connections/{kind}/test` | DB/search/model/mail 상태/연결/읽기 테스트. disconnect는 DELETE |
| `POST /oauth/google/start`, `GET /oauth/google/callback` | 사용자 시작 OAuth와 state 검증 callback |
| `GET /profiles`, `GET/POST /runs` | 비공개 상세 없는 preset/이력, preset ID로 생성 |
| `GET /runs/{id}`, `POST /runs/{id}/execute` | 단계·관측 수량·gate·재개 위치, manual/resume 실행 |
| `GET /runs/{id}/reports`, `GET /reports/{artifact}` | 보존 artifact 목록 및 실제 HTML/plain 다운로드 |
| `POST /runs/{id}/improvements` | 보고서 gap의 typed 검증 요청; 임의 SQL/URL 실행 요청은 불가 |
| `POST /reports/{artifact}/deliver`, `GET /reports/{artifact}/delivery` | 별도 허용된 전달 요청과 실제 receipt 상태 |

보고서 HTML은 script/form/navigation을 막는 CSP를 가진 별도 응답 및 sandbox iframe에서 표시한다. 일반 UI 문구/외부 데이터는 textContent로 렌더한다. 초기 화면은 일자리 리서치 설명과 '리서치 시작' 하나를 주 행동으로 표시한다. 실행 중에는 '진행 보기', 생성 후에는 '보고서 열기'로 바뀐다. 보고서는 요약·공고·출처·부족한 근거를 먼저, SQL·agent 로그는 펼침 영역에 둔다. 연결 설정은 DB/검색/모델/메일 카드로 구성하고 현재 필요한 연결만 안내한다. KO/EN 사전 key를 공유하며 상태별 번역 누락 검사, label/focus/aria-live 및 390px 접근성 점검을 수행한다. 원문 보고서는 번역 사전 대상이 아니다.

### AC → 설계 및 검증 전략

| AC | 구현 책임 | 검증 증거 |
| --- | --- | --- |
| 1 | profile/postgres preflight, report pin | mismatch/누락 adapter/지원 안 되는 함수 fixture, 실제 조회 기록 별도 |
| 2 | typed role/capability, API | KR→CA/주간 finalize/mail 거절, KST 경계 |
| 3 | coordinator recovery/round robin | fake clock, 6시간/유효 lease/claim 0, restart |
| 4 | source registry/page manifest | 7일 회전·remote query·반환 수·cursor/부분 페이지 |
| 5 | postgres atomic functions/journal | 격리 DB transaction rollback·stale lease·중복/유실 응답 |
| 6 | verification/audit, cited model review | 동일 Req 검증·인용 반려·finish false rollback·역사 기반 누락 분류 |
| 7 | policy evidence/eligibility | V1..V5·14일 경계·접근 실패·remote unknown·확정 조건 |
| 8 | deterministic scoring/private profile | 국가별 가중치/상한·threshold·부적격·발견 단계 조기 제외 방지 |
| 9 | seed/priority adapters | batch 변경 초기화·전체 평가·priority 수·LinkedIn 상태 |
| 10 | ranking readback gate | 최신성/중복·short quota·미확인 우선 검증 거절 |
| 11 | separate dates/capability | 이전 준비 ID/날짜 불변·현재 날짜 통과·호환성 차단 |
| 12 | typed market data/section builder | 단위/기간/공식 출처·결측·NOC 수·실제 일정·3개 action |
| 13 | literal renderer/DOM+text parser | 허용 슬롯·변조·manifest 불일치·90KB·desktop/mobile |
| 14 | Gmail/outbox/REPORT receipts | send 응답 유실·중복·본문/recipient 불일치·receipt readback 실패 |
| 15 | job UI/i18n | KO/EN 상태 동일·실제 artifact 링크·키보드/모바일 |
| 16 | budget/secure client/diagnostics | timeout/본문 제한·SQL retry 수·비밀 redaction·origin/CSRF·네트워크 허용 범위 |
| 17 | tests + independent QA | AC별 재현 기록·fmt/clippy/test/conventions·운영 미검증 범위 |

테스트는 합성 source/template/Gmail 서버와 격리 PostgreSQL을 사용하며 운영 프로젝트에 fixture를 넣지 않는다. 일반 CI에서 외부 자격 증명을 요구하지 않고, DB transaction 검증은 임시 PostgreSQL service를 가진 별도 CI job을 추가한다(필요 파일 `.github/workflows/job-research.yml`도 Impact에 포함). QA는 모든 AC를 독립 read-only agent가 확인한다. 운영 읽기·쓰기·발송의 실제 검증은 각각 허용된 범위에서만 실행하고 미수행 항목을 표시한다.

### 운영 위험과 대응

DB 연결은 TLS 인증서 검증과 schema allowlist를 적용한다. schema identifier는 바인딩 불가하므로 검증 후 quote하고, 값은 모두 bind한다. 외부 body/model에 SQL 권한을 주지 않는다. 연결 주체의 기존 권한을 확인하고 RLS/권한을 앱이 임의 변경하지 않는다. 수집 URL은 HTTPS·허용 host·공개 IP만 허용하고 redirect 매 hop과 실제 연결 IP를 검사하여 private/loopback/DNS rebinding을 차단한다. ATS 도메인 변경은 private source registry 갱신이 필요하다. 로그인/차단을 우회하지 않는다.

진단은 task/batch/session ID, 전후 수량, stage/gate, retry count, 지연, cursor를 남기며 SQL 값 중 비밀은 제거한다. DB 장애 시 무시되는 로컬 복구 파일을 보존한다. rollback은 새 작업/발송 중지→기존 binary 복귀이며 원격 이력을 삭제하지 않는다. 부가 local migration은 backup/재열기 검증 후 적용한다. PR #3 미병합·실제 앱 자격 증명 부재·이전 날짜 validator 충돌·공식 소스 접근 제한은 각각 독립 위험으로 표시한다.

### 제안 작업 목록

Design 승인 후 이슈의 live checkbox로 전환한다. 다음 순서는 구현 순서이며 각 항목은 review 가능한 단위다.

| 작업 | 산출물 | AC |
| --- | --- | --- |
| T1 | typed domain/private profile·role/pin/capability preflight·비밀 없는 연결 상태 | 1, 2, 16 |
| T2 | PostgreSQL 함수 adapter·transaction/readback·로컬 부가 journal·날짜 호환성 | 3, 5, 6, 11, 16 |
| T3 | Brave/공식 source·요일 registry·페이지 manifest·독립 감사·교차 실행 | 3, 4, 6 |
| T4 | 원문 기반 연구/별도 검증·반려 재시도·자격/원격/점수 정책 | 6, 7, 8 |
| T5 | stale seed/priority/LinkedIn·전체 평가·최종 순위 readback | 9, 10, 11 |
| T6 | 공식 market snapshot·12 section data contract·결측 gate | 12 |
| T7 | 실제 pinned fragment renderer·HTML/plain parser·manifest/크기/최신성 gate | 1, 10, 12, 13 |
| T8 | OAuth·Gmail·outbox·중복/응답 유실 복구·REPORT receipt | 14, 16 |
| T9 | async API/CLI·브랜드 유지 KO/EN 화면·실제 보고서·근거 보완 | 2, 15, 16 |
| T10 | 격리 DB/HTTP/Gmail 장애 테스트·회귀/CI·실렌더·독립 QA·한영 운영 안내 | 1–17 |

## Verification

2026-11-30 개발 검증: typed profile/계약 preflight, PostgreSQL transaction/readback, 교차 실행, 원문 평가·우선 검증, 보고서 renderer, Gmail outbox, 한·영 실제 화면과 연결 안내를 구현했다. 로컬 fmt/clippy 및 기존 기능을 포함한 회귀 검사를 실행했다. 로컬 PostgreSQL 환경은 없으므로 해당 transaction fixture의 실행 증거는 별도 CI를 사용한다. desktop 1280px와 mobile 390px에서 첫 화면·연결 창·언어 전환을 직접 확인했고 모바일 가로 넘침이 없음을 관측했다. 전체 고정 보고서의 별도 렌더 검증 결과는 아래에 기록한다.

후속 보강에서는 V2의 실제 동일 URL 공식 목록·V3의 보관 원문과 새 확인을 연결하고, 설정된 한국 현지/원격·캐나다 두 트랙의 보충 검색 페이지를 저장·재개하도록 했다. 평가 쓰기 직전 종료는 동일 archive lock의 영구 fence로 복구하고, 프로필 변경은 같은 준비 ID에서 평가·우선 검증을 무효화한다. 모델 인증/DB 장애는 공고 제외로 확정하지 않고 평가 대기를 유지한다. '근거 보완'은 한 번만 적용되는 명시적 V4 재평가를 요청할 수 있다. 발송은 계정·수신자·날짜·HTML/plain 해시로 중복을 구분하며 자정 이후 전송함 재확인을 지원한다. 보고서·증거 이벤트는 append-only이고 본문 해시를 재검사한다.

실제 고정 템플릿에 합성 카드 26개·시장/전망·추가 공고를 넣은 명시적 layout test를 별도로 실행했다. 약 37KB로 90KB 미만이고 desktop 및 mobile 390px에서 관측했다. 전망 표의 긴 URL로 발생한 모바일 가로 넘침을 짧은 출처 링크로 수정했으며 iframe의 clientWidth/scrollWidth가 각각 274/274임을 확인했다. 이는 서식 확인이며 합성 수치는 운영 근거가 아니다.

시장 원문·실제 조회 시각·검증한 자료를 REPORT archive에 저장하고 payload를 재조회하며, 같은 내용을 append-only 로컬 이벤트에도 보존한다. 보고서는 해당 batch/event/hash proof를 참조하고 신규 발송 전에 같은 실행의 저장 근거인지 재검사한다. 누락된 proof, 다른 실행의 proof, 잘못된 hash가 발송/검증을 통과하지 못하는 fixture를 추가했다. 평문 보고서에도 출처 URL을 보존한다.

독립 검토자 `/root/job_workflow_qa`와 새 검토자 `/root/job_workflow_final_audit`가 코드·호출 경로·음성 사례를 검토했다. 새 검토는 사용량 한도로 최종 판정 전에 중단됐다. 지적된 결함에는 수정/회귀 테스트를 추가했으나 최종 독립 PASS는 미확인이다. native claim/commit 함수의 6시간·임대 gate와 전체 ranking finalizer는 운영 메타데이터/코드 검토이며 격리 DB에서 원본 함수를 실행한 증거는 아니다. PostgreSQL CI는 클라이언트 append/finish rollback·실패 관측·최대 두 번 transient 재시도·평가 source batch 변경/CAS·policy 무효화·attempt fence를 실제 실행했다. 공식 자료의 날짜/수치는 현재 ISO 원문 인용을 요구한다. 최종 QA가 남아 있어 phase는 implement로 유지한다. 운영 DB 쓰기·큐 claim·메일 발송·스케줄 변경은 수행하지 않았다.

후속 fresh read-only 검토자 `/root/job_release_readonly_check`는 현재 코드에서 새 P1 결함을 찾지 못했다. 역할/계약·평가/CAS/fence·프로필·우선 검증·시장 원문 proof·보고서 해시·Gmail/API/UI를 검토했고 `provider/main/web/i18n` 회귀 경계도 적용했다. 발견한 보고서 전환 P2 경쟁 상태를 실제 함수의 Node VM으로 독립 재현했고 수정 후 늦은 응답이 현재 보고서의 버튼을 바꾸지 않음을 재검증했다. `delivery_status` 유지와 동일 artifact의 발송 응답 처리도 확인했다. release PASS는 native 큐/순위 통합, 운영 자료 보고서 및 전체 접근성 검증이 남아 보류했다. 주간 진단 수량은 실제 저장된 평가/우선 검증 이벤트에서 집계한다.

### 2026-11-30 후속 native 통합 검증

이 기록은 위의 로컬 PostgreSQL 부재 및 native 함수 미실행 제한을 대체한다. 운영 메타데이터에서 schema 이름을 정규화한 격리 fixture를 만들고 PostgreSQL 17.12에서 실행했다. 운영 행·계약 본문·pin은 포함하지 않으며 제외 회사 이름은 합성 값으로 치환했다. 운영 프로젝트에는 쓰지 않았다.

- 실제 claim/commit 함수: 감사 6시간 대기·활성 임대·만료 재선점·동시 claim 분리·stale token 거절·불일치 rollback·동일 페이지 재전송 readback·다음 페이지·부분 관측 보존을 확인했다.
- 실제 finish 함수에서 검증 완료 payload의 불일치를 발견해 `verification_status=verified`와 별도 `application_status=active/closed`를 사용하도록 수정했다. 실제 지원 관측 시각·본문 hash를 보존한다.
- 실제 seed/finalize/manifest 함수: 전체 30개 합성 후보 평가, 필수 원격 검색/우선 검증 누락 차단, 네 목록 10/10/3/3, 캐나다 목록 간 중복 방지, 추적 URL 중복 제거, 보고서 내용/순서 변조 거절, 새 원본에 의한 무효화, 준비 날짜 변경 거절을 확인했다.
- 검색 호스트와 공식 근거 호스트를 분리했다. `official_job_hosts`와 검색 허용 목록의 교집합으로 공식 본문·redirect를 제한하고 LinkedIn 조회는 별도 경로로 유지한다. Req 식별 query는 유지하고 알려진 추적 parameter만 제거한다.
- 전체 회귀 79 passed / 0 failed / 1 ignored, fmt 및 strict clippy 통과. ignored 항목은 별도 실행한 비공개 pinned-template layout 검사다. native PostgreSQL 테스트 4개는 모두 실제 실행했다.
- 실제 로컬 UI에서 한국어/영어 연결 창 Enter/Tab/Escape 및 초점 복귀, 저장된 합성 보고서 열기, 보완 요청→연결 누락 안내를 확인했다. 합성 보고서는 계속 미완료이며 운영 자료로 승격하지 않았다.

새 독립 QA와 후속 PR CI 판정은 별도로 기록한다. 실제 외부 계정 연결·운영 보고서 생성·메일 발송은 아직 수행하지 않았다.

### 독립 최종 검증 — 2026-11-30

- **Tester:** `/root/job_native_final_qa` (fresh read-only).
- **verdict:** PASS — software fixture scope at `6f3a1e5`; PR #6 head `4d492d6`에서 Linux/Windows 전체 회귀, native PostgreSQL 및 naming CI 모두 통과. release 단계로 전환; 병합과 운영 실행은 별도.
- 발견한 ATS 별칭 중복 P2를 수정했고, 검토자가 정책 경계 및 native weekly 순위 테스트를 독립 재실행했다. 남은 P1/P2 없음.

| AC | 결과 및 경계/음성 사례 |
| --- | --- |
| 1–2 | PASS: pin/역할 거절 회귀 유지; 새 프로필 필드의 기본값과 fingerprint 무효화 확인 |
| 3–5 | PASS: native 6시간/임대 만료/동시 claim/stale token/원자 rollback/replay/부분 페이지 실제 실행 |
| 6 | PASS: native verified/application 분리 payload 수락, 관측 시각/hash 및 기존 실패 rollback |
| 7–8 | PASS: 근거/적격성/점수 경계 회귀 유지; 공식 호스트 제한 호출 경로 확인 |
| 9 | PASS: 전체 평가/우선 검증 누락 차단, 기존 stale/CAS/fence 회귀 |
| 10 | PASS: native 10/10/3/3, CA 중복 방지, ATS 별칭 dedup, manifest 변조/새 원본 무효화 |
| 11 | PASS: 준비 날짜 변경 거절, 독립 SQL로 전날 확정 보고서 거절 |
| 12–14 | PASS (fixture): 시장/render/MIME/outbox 증거 유지; 운영 생성/전달 미실행 |
| 15 | PASS (검사한 fixture/연결 누락 UI): 한·영 키보드/초점 복귀/저장 보고서/보완 창 |
| 16 | PASS: timeout/budget/redaction/SSRF 회귀, 공식 redirect 호스트 교집합 |
| 17 | PASS (fixture): 전체 79 passed/0 failed/1 explicit ignored, native PG 4개 실제 실행; 독립 음성 사례 추가 |

독립 SQL 추가 사례: 부족한 TOP에서 한계 기록 누락 거절, 확정 실패 후 순위 0개(rollback), 보충 검색/한계 기록 후 짧은 목록 수락, 전날 보고서 거절. QA 전용 schema 삭제와 부재를 확인했다.

#### Dimensions exercised

| 차원 | 적용/근거 |
| --- | --- |
| 기능·경계·음성 | 적용: 위 AC별 결과와 기존 회귀 gate |
| 동시성·데이터 무결성 | 적용: claim/lease/원자 rollback/최신 입력/CAS/fence |
| 인터페이스·실패 복구 | 적용: 실제 native 함수/생성 score/manifest와 Gmail fixture |
| 보안·접근성 | 적용: 역할/비밀/호스트/redirect 및 검사한 키보드 흐름 |
| 회귀 | 적용: daily verify/prepare, weekly assessment/priority/corroboration, save_assessment와 profile fingerprint, report handoff, LinkedIn 별도 fetch 호출 경로 |
| 운영 부하·실계정 전달 | 미적용: 운영 실행/발송 권한 범위 밖; 성능/실계정 완료를 주장하지 않음 |

## Checkpoint record

2026-11-29: 유지보수자 @Moses249가 계획 확인 질문에 '응 진행하자'로 답해 commit `11d3cd6`의 한·영 Plan을 승인했다. phase를 design으로 전환. 위 설계와 T1–T10 작업 목록은 검토 대기이며 구현 승인으로 간주하지 않는다.

2026-11-29: Design and T1–T10 approved by @Moses249 (reply: ㄱㄱ), based on commit bc9f52f. Implementation begins; production operations remain separately controlled.
