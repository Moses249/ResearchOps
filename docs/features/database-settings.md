> **phase:** release · owner @Moses249 · release unassigned

# DB 선택과 연결 설정 영구 보관

[English](database-settings.en.md) · [Docker 실행](docker-runtime.md) · [Project Design](../project/Design.md)

## Plan

### 요청과 목적

유지보수자는 로컬 DB와 Supabase를 사용자 설정에서 모두 선택할 수 있게 하고, 자신의 현재 환경은 Supabase로 진행하도록 요청했다. 재시작마다 연결 정보를 다시 입력하지 않도록 설정을 영구 보관하며 비밀은 암호화한다. Docker 실행 기능 #9의 후속 기능 #10이다.

### 범위와 경계

- 조사 업무 DB와 연결 설정 저장 위치를 로컬 또는 Supabase로 선택한다. 현재 사용자의 기본 선택은 기존 Supabase다.
- 기존 native/Docker journal·보고서 파일은 원래 위치에 보존한다. 이 기능은 앱의 모든 SQLite 이력을 Supabase로 옮기는 migration이 아니다.
- 일반 프로필/설정은 선택한 저장소에 보존하고 비밀 키는 암호화해 복원한다. 설정 저장 성공과 실제 연결 테스트 성공을 구분한다.
- 최초 접속을 위한 bootstrap 인증은 별도 보안 저장이 필요하다. 같은 DB의 암호화된 설정을 읽기 위해 그 DB에 먼저 접속해야 하는 순환 의존을 만들지 않는다. MCP 인증을 앱의 PostgreSQL 비밀번호로 간주하지 않는다.
- DB 선택 변경과 데이터 이동은 별개다. 기존 Supabase 데이터 삭제·자동 복제·운영 스키마 변경·메일 발송을 선택 동작에 묶지 않는다.

### 사용자 흐름

설정에서 Supabase 선택 → 최초 연결 한 번 및 저장 허용 → 설정/비밀 저장과 실제 연결 확인 → 앱 재시작 → 같은 선택·연결 복원. 로컬을 선택한 사용자는 버전이 확인된 로컬 workspace 초기화 후 같은 리서치 흐름을 사용한다. 복원 실패는 원인과 재연결 동작으로 안내하며 완료로 숨기지 않는다.

### 수용 기준

| AC | 확인할 동작 |
| --- | --- |
| AC-1 | 한·영 설정에서 Local/Supabase를 선택하고 저장할 수 있다. 현재 사용자의 선택은 Supabase로 보존된다. 재시작 후 실제 선택이 복원되며, 선택 변경만으로 데이터 이전/삭제/조사를 실행하지 않는다. |
| AC-2 | 로컬 모드는 실제 초기화된 PostgreSQL workspace에서 기존 조사·평가·순위/보고서 흐름을 사용한다. Supabase 모드는 기존 프로젝트/스키마/pin/TLS 제한을 유지한다. 운영 초기화에 TEST fixture나 production 식별자를 하드코딩하지 않는다. |
| AC-3 | 일반 설정/프로필은 선택한 workspace에 영구 보관한다. API 키·DB 비밀·OAuth client/refresh 비밀은 인증된 암호화로 보관하고 응답/로그/image/Git에는 노출하지 않는다. 사용자가 저장된 연결을 명시적으로 잊게 할 수 있다. |
| AC-4 | 최초 연결 이후에는 안전하게 보관한 bootstrap 인증 수단으로 저장 설정을 복원하여 반복 수동 입력을 없앤다. 암호화 키를 DB ciphertext와 함께 보관하지 않고 image에 포함하지 않는다. 키 분실·DB 장애·변조 시 복원을 차단하고 안전한 재연결/복구 안내를 제공한다. |
| AC-5 | 실행 중인 조사·임대·준비 실행·보고서·전달 의도는 원래 workspace에 묶는다. 활성 작업/전달 불명 상태에서 저장소를 바꿔 권한·최신성·중복 방지를 우회하지 못한다. 기존 이력은 보존한다. |
| AC-6 | 한 번 저장한 합성 연결의 재시작 복원, 양 backend의 실제 adapter 동작, 키 오류/변조/접근 불가/잊기/전환의 음성 사례를 격리 검사한다. 비밀 canary가 DB 평문·로그·API·image에 없음을 확인하고 fresh read-only QA 및 CI를 통과한다. |
| AC-7 | 한·영 화면과 안내에서 저장됨/연결 확인됨/복원 실패/재연결 필요를 구분한다. 로컬 초기화·백업/키 보존·현재 Supabase 유지·복구 절차를 설명하고 실제 운영 미검증은 별도로 표시한다. |

### 의존성과 운영 경계

Docker 실행 #9 및 기존 SQL archive 계약을 재사용한다. 최초 DB 인증과 외부 검색/모델 키 자체는 사용자가 제공해야 하며 이 기능은 제공자의 자격 증명을 새로 발급하지 않는다. 저장소의 새 schema/권한 변경과 암호화 bootstrap 방식은 Design에서 구체화해 확인받는다. 운영 적용은 그 결과를 검토할 수 있게 준비한 뒤 승인된 범위에서 실행한다. 실제 비밀은 공개 계획에 넣지 않는다.

릴리스/milestone은 미지정, 기본 PR 대상은 `dev`다. Docker의 기존 메모리 연결 정책은 이 기능이 구현·검증되기 전까지 유지되며 새 기능 완료로 표시하지 않는다.

## Design

### 구조와 저장 경계

[Project Design](../project/Design.md)의 제안 ADR [0001](../project/ADR/0001-persistent-connections.md)을 함께 확인한다. 기본 업무 DB 선택은 Supabase다. `DatabaseBackend`(supabase/local)와 UUID `workspace_id`를 새 저장 설정에 추가하며 기존 JSON에서 backend를 생략하면 Supabase로 해석한다. 이력 파일의 기본 위치나 기존 source/contract를 바꾸지 않는다.

`src/settings/`를 새 서비스로 두고 backend 선택/암호화/envelope 저장/bootstrap/복원을 분리한다. 기존 `job_research` PostgreSQL 질의를 공유하되 연결 생성과 preflight에서 backend별 정책을 명시적으로 나눈다. Local을 선택한다고 Supabase URL에 TLS 검증을 끌 수 없게 한다.

### 일반 설정과 비밀의 보관

선택한 PostgreSQL의 비공개 `researchops_settings` schema에 version marker, workspace metadata, encrypted connection envelopes를 둔다. 프로필/모델/검색/Google 설정 payload 전체를 인증 암호화하고 DB에는 envelope version·key ID·nonce·ciphertext와 비밀 없는 참조 metadata만 남긴다. 비밀은 browser 응답·SQLite 진단·로그·image에 저장하지 않는다. 런타임 복호화 값은 연결 사용 중 메모리에만 존재한다.

RustCrypto `chacha20poly1305`의 XChaCha20-Poly1305와 OS CSPRNG를 사용하고 버전은 lockfile에 고정한다. 매 쓰기 새 24-byte nonce, 32-byte key를 사용한다. AAD에 format version, backend, workspace ID, 설정 종류를 묶어 다른 workspace의 ciphertext 교환을 거절한다. 알고리즘을 직접 구현하지 않는다. 새 crypto 타입은 Debug/공개 Serialize로 비밀을 노출하지 않게 한다.

### 최초 연결과 재시작 복원

Supabase 최초 연결 주소는 한 번 입력해야 한다. 이후에는 같은 key로 암호화한 최소 bootstrap(DB 연결·workspace 참조)을 로컬 journal 옆 원자 파일로 보관한다. 이것이 먼저 DB에 접속해 원격 envelope를 읽는 경로다. API 키/프로필 전체의 별도 평문 로컬 복사본은 만들지 않는다. DB row readback 후에만 bootstrap pointer를 원자 교체하며 실패하면 이전 workspace를 유지한다. 동시 저장/응답 유실에는 revision CAS와 idempotent attempt ID를 사용한다. 저장/readback 전에는 활성 연결을 교체하지 않으며 core/job 활성 작업 guard를 함께 확인한다.

Docker에서는 비root one-shot `key-init` 서비스가 별도 key volume에 키를 한 번 생성하고 앱은 그 volume을 read-only로 mount한다. key volume과 앱 데이터/DB volume을 분리하고 image/환경 변수에는 키를 넣지 않는다. 기존 key를 재시작마다 바꾸지 않으며 복호화 자료가 있는데 key가 없거나 손상됐으면 새 key로 덮어쓰지 않고 복구를 요구한다. 사용자 명령은 `docker compose up` 한 번으로 초기화와 실행을 순서대로 처리한다. Docker socket/privileged/host networking은 계속 금지한다.

Native Windows는 사용자 범위 Windows Credential Manager로 master key를 보호한다. headless Linux는 명시적으로 초기화한 owner-only key file을 지원한다. 키가 없으면 저장 기능을 준비되지 않은 상태로 표시하며 평문 저장으로 대체하지 않는다. 백업은 DB/앱 데이터와 key 보존을 구분한다. 이 암호화는 DB 덤프 노출을 보호하며, 신뢰한 PC/Docker 관리자 전체 권한 탈취까지 방어한다고 주장하지 않는다.

부팅 복원은 유한 timeout으로 실행하고 원격 DB가 불가해도 설정 화면과 로컬 이력을 열 수 있게 한다. 저장됨/복원됨/연결 검증됨은 별도 상태다. 실행 전에 기존 contract/pin/역할 preflight를 다시 수행한다. MCP 세션이나 token을 추출하지 않는다.

### 로컬 DB와 Supabase

로컬 PostgreSQL은 선택 가능한 Compose profile과 초기화 helper로 준비한다. 비밀번호는 자동 생성해 역할별 secret에 분리하고 DB 포트는 기본적으로 호스트에 공개하지 않는다. 앱용 비superuser 역할·로컬 archive schema·local contract/template를 버전된 실제 migration으로 초기화한다. TEST fixture SQL을 운영 초기화로 재사용하지 않는다. local identity/pin/proof group은 Supabase와 다르게 생성하고 로컬의 합성 테스트 결과를 운영 결과로 옮기지 않는다.

Native Local 연결은 loopback으로 제한한다. Docker Local 연결은 명시적으로 구성한 내부 서비스에만 허용한다. Supabase는 기존 project/schema/TLS 검증을 유지한다. 기존 Supabase profile과 계약을 새 local identity로 조용히 바꾸지 않는다. Local service가 준비되지 않았으면 활성 선택을 바꾸지 않고 Compose local profile 초기화 방법을 안내한다. 웹 앱에 Docker daemon 제어 권한을 주지 않는다.

Supabase 설정 schema 초기화는 공개 검토 가능한 migration SQL을 준비하고 앱의 명시적 저장소 초기화 동작에서만 적용한다. 자동 부팅/GET에서 운영 DDL을 실행하지 않는다. 이미 존재하는 schema의 version/owner가 맞지 않으면 차단한다. anon/authenticated/PUBLIC에 권한을 부여하지 않고 RLS를 방어 계층으로 켠다. 원래 조사 schema/data는 변경하지 않는다.

### API·UI·전환

저장된 작업 공간은 비활성 상태에서도 암호화한 최소 연결 포인터로 기억한다. 저장 시도 전에 비활성 복구 포인터를 준비하며 활성 bootstrap은 원격 readback 후에만 교체한다. 최초 저장 응답 유실 뒤에도 목록에서 해당 공간의 실제 DB 행을 확인해 복원할 수 있다. 새 대상의 프로필·DB는 원자적 연결 경로에서 함께 검증하고, 기존 공간은 선택 API로 복원한다. 미확인 업무가 있더라도 원래 fingerprint와 일치하는 재연결은 허용해 복구 경로를 막지 않는다. 기존 문서 리서치 화면의 연결 폼도 동일 CSRF 경계를 사용한다.

`/api/settings/storage`는 redacted 상태 조회와 저장소 선택/저장을 담당하고, 초기화·복원·잊기는 CSRF/Host/Origin으로 보호한 별도 POST 동작으로 둔다. 기존 연결 handler와 모델 설정 handler는 검증된 설정을 공통 저장 서비스에 전달한다. secret 입력란이 비어 있다고 기존 키를 지우지 않으며 명시적 잊기를 제공한다. 저장소를 초기화하지 않았거나 키가 없으면 저장 실패를 알리고 성공으로 표시하지 않는다.

연결 창에는 Local/Supabase 선택, 현재 workspace, 저장/연결/복원 상태와 오류만 보여준다. 비밀 값은 GET으로 돌려주지 않는다. 현재 사용자는 Supabase를 선택한 채로 연결 한 번 후 복원되는 흐름을 우선 검증한다.

새 fingerprint와 archive proof에 backend/workspace를 포함한다. 활성 세션이나 전달 불명 상태에서는 전환을 거절하며, 과거 미완료 실행·보고서/receipt는 원래 workspace에 묶어 보존한다. 새 선택으로 기존 run ID를 재해석하지 않는다. 기존 workspace 태그가 없는 이력은 legacy Supabase 이력으로 읽을 수 있게 보존하며, 원래 profile fingerprint의 실제 일치 확인 없이는 자동 재개/재발송하지 않는다. append-only 이벤트나 receipt를 덮어쓰지 않는다. 잊기는 해당 설정/비밀과 bootstrap 참조를 지우며 조사·보고서 이력은 지우지 않는다. OAuth refresh/client 비밀도 같은 envelope 정책을 따르고 발송을 자동 실행하지 않는다.

### Impact

| 파일/영역 | 책임 |
| --- | --- |
| `src/settings/{mod,types,crypto,keys,bootstrap,postgres,service,api}.rs` | backend/workspace/envelope·키 보관·저장/복원/잊기·redacted API |
| `src/{lib,main,web,provider}.rs` | 서비스 등록, key-init/local-init CLI, 모델 설정 저장·부팅 복원 |
| `src/job_research/{api,profile,postgres,journal,delivery}.rs` | backend 연결·preflight·workspace fencing·OAuth 비밀 저장 연동 |
| `web/{job-research.html,job-research.js,i18n.js,app.js}` | DB 선택/저장 상태/잊기/오류의 한·영 UI |
| `migrations/`, `supabase/migrations/`, `db/local/` | additive journal metadata 및 버전된 설정/local archive 초기화; Supabase 파일은 CLI로 생성 |
| `Cargo.toml`, `Cargo.lock` | 검증한 crypto/OS key store 의존성 |
| `Dockerfile`, `compose.yaml`, `.dockerignore`, `scripts/check-docker.ps1` | 분리 key volume/init, optional local DB, 비밀 제외 및 검사 |
| `tests/{settings,settings_postgres,http,job_workflow,job_postgres,job_delivery}.rs`, `tests/fixtures/settings/` | 저장/복원/전환·암호화·회귀/adapter fixture |
| `.github/workflows/{docker,job-research}.yml` | 실제 격리 양 backend 검증 |
| `README.md`, `docs/integrations/{settings,settings.en,docker,docker.en}.md` | 초기화·연결·키/백업/복구·기존 설정 호환 안내 |
| `docs/project/{Design.md,ADR/0001-persistent-connections.md}`, `docs/features/database-settings{,.en}.md` | 새 공통 저장 정책과 검증 근거 |

### AC 매핑·검증·작업

| 작업 | 설계/검증 책임 | AC |
| --- | --- | --- |
| T1 | typed backend/workspace, identity backward compatibility, redacted status | 1, 5, 7 |
| T2 | AEAD/key providers/bootstrap atomic readback; nonce/AAD·변조/잘못된 key·key loss·DB 장애 | 3, 4, 6 |
| T3 | private settings schema/store 및 실제 local init/연결; cloud TLS/namespace 거절·data 보존 | 2, 3, 6 |
| T4 | API/UI 저장·복원·잊기·연결 검증 구분 및 현재 Supabase 재시작 복원 | 1, 3, 4, 7 |
| T5 | active/uncertain 전환 거절, 원래 run/report/receipt fencing 및 OAuth 회귀 | 5, 6 |
| T6 | 실제 Docker/PG 재시작·양 backend·canary 및 fresh QA/CI/한영 복구 문서 | 1–7 |

실제 운영 비밀/운영 DB를 테스트에 사용하지 않는다. Supabase 연결 정책은 격리 TLS/metadata adapter fixture로 검사하고 실제 운영 저장소 초기화는 준비한 SQL과 필요 권한을 별도로 검토한 뒤 승인 범위에서만 적용한다. 자동 backend migration, SaaS 다중 사용자, 공개 배포, key rotation UI는 이번 범위 밖이다. 향후 key rotation은 기존 encrypted records의 원자 재암호화 없이는 제공하지 않는다.

## Verification

- **verdict:** PASS (AC-1–7), 2026-12-01
- **Tester:** fresh read-only `/root/database_settings_final_qa`; no tracked files edited by the tester.
- **Verified code:** `0bd42a0`; documentation HEAD `217d4b9`. [Rust CI](https://github.com/Moses249/ResearchOps/actions/runs/46629508511), [PostgreSQL](https://github.com/Moses249/ResearchOps/actions/runs/46629508581), [Docker](https://github.com/Moses249/ResearchOps/actions/runs/46629508544), [naming](https://github.com/Moses249/ResearchOps/actions/runs/46629508690) passed. Windows and Linux checks passed.

| AC / case | Expected, including boundary/negative cases | Observed | Result |
| --- | --- | --- | --- |
| AC-1 / C1 | Supabase 기본값, 양 backend 저장·복원·재선택; 선택만으로 업무 실행/삭제 금지 | 독립 native 기본값·이력 검사 및 실제 Docker 재생성 후 Supabase 복원/양 작업 공간 재선택 | PASS |
| AC-2 / C2 | 실제 Local 업무 스키마·조사·평가·랭킹·보고서, cloud TLS/project/schema/pin 검증 유지 | 일반 DB 역할로 운영용 `db/local/archive-v1.sql`을 초기화해 생성/claim/임대 fencing/append/평가/랭킹/manifest를 독립 실행. 잘못된 lease·미평가 finalize·미확인 priority·변조 manifest 거절. 실제 Local 템플릿을 `report::draft`로 렌더링. 실제 VerifyFull cloud fixture 및 TLS 실패 시 기존 공간 보존 | PASS |
| AC-3 / C3 | AEAD·nonce/AAD, 비밀 비반환, 빈 동일 연결 키 유지, 명시적 잊기와 이력 보존 | 암호화/변조·다른 key/context 거절, DB/log/app-data/image canary 검사, 별도 read-only key volume 통과. 독립 localhost 모델이 빈 키 제출 후 원래 Authorization을 관측했고 GET은 비밀을 반환하지 않음. 검색·동일 OAuth client 보존 경로 검토 | PASS |
| AC-4 / C4 | 최소 bootstrap 복원, 잘못된/누락 key·손상·DB 장애 실패 처리, 최초 저장 응답 유실 복구·원자 전환 | 손상 bootstrap에서도 health/jobs 열림과 restore_failed 확인. 원래 key 없이 재생성 거절. active pointer 삭제 후 실제 DB 행 선택 복원, CAS/멱등 stale 응답 거절, DB 중단 중 저장 실패 후 기존 모델 유지 | PASS |
| AC-5 / C5 | 활성/불확실 업무 전환 차단, 원래 범위 재연결 허용, 기존 run/report/receipt 재해석 금지 | 독립 omitted/null legacy·비밀번호만 복구, UUID 채택/초기화·legacy downgrade 거절, 활성 실행 중 잊기 차단. 실제 HTTP/PG에서 보완 작업의 부모 fingerprint 상속·다른 프로필 거절. 실행/보고서/전달/proof group caller 검토 | PASS |
| AC-6 / C6 | 의미 있는 실제 어댑터/재시작/음성 검사·독립 QA·CI | 전체 89 passed, 기존 private-template 1 ignored; fmt/clippy/naming 통과. 독립 13개 native 음성/회귀 검사, 실제 Local SQL 업무·템플릿, Docker 양 backend TLS/재시작/장애·canary 및 Linux/Windows CI 통과 | PASS |
| AC-7 / C7 | 한·영 저장/복원/검증/실패 구분과 초기화·키/백업/복구·운영 한계 안내 | 양 언어의 HTML 문구 58개를 독립 실행 검증. 복구 문서 검토. 구현 담당자의 보조 browser 관측: 양 언어 dialog, Supabase 기본값, Local 안내, 접힌 보관 설정 및 사용 불가 동작 비활성 | PASS |

### Dimensions exercised

| Dimension | Disposition |
| --- | --- |
| Functional / boundary / negative | Applied: 양 backend·초기화·저장·복원·전환·잊기 및 잘못된 입력 |
| State / integrity | Applied: CAS/readback, recovery pointer, 이력, workspace, lease, uncertainty, manifest |
| Interface / compatibility | Applied: omitted/null legacy, 명시적 UUID, 빈 비밀, redacted GET |
| Security / failure | Applied: CSRF/Host/Origin, AEAD, key loss/corruption, TLS/project, canary, Docker 분리, DB outage |
| Regression | **Applied**: `web/app.js`, `web/job-research.js`, `src/web.rs`, 연결/OAuth·execute/improve/report/delivery·fingerprint/proof-group caller |
| Localization / usability | Applied: 양 언어 문구·문서; browser 관측은 구현 담당자의 보조 증거이며 최종 주관적 UX 평가는 유지보수자에게 남김 |
| Performance/load | Skipped: 처리량 AC 없음. 유한 시작/연결 timeout 검토 |
| SaaS/multi-user | Skipped: 승인된 개인 로컬 기능 범위 밖 |

독립 증거는 ignored `.tools/qa-settings-{independent,operational-local,template,locale}.log`, 구현 게이트는 `.tools/settings-gate-{tests,clippy,docker}.log`에 보존한다. 운영 Supabase·실제 조사 완료·외부 모델 서비스·메일 전달은 실행하지 않았고 완료로 주장하지 않는다. 합성 데이터는 테스트이며 실제 근거가 없는 보고서는 미완료로 표시한다. 기존 private pinned-template 테스트 1개는 private input이 없어 제외했다.

## Checkpoint record

2026-11-30: 유지보수자가 사용자 설정으로 양 DB를 지원하고 자신의 환경은 Supabase로 진행할 것을 요청했다. 이 Plan의 확인은 별도로 기록한다.

2026-11-30: Plan 73434f8 approved by @Moses249 (계획대로 진행). Current user remains on Supabase. Design confirmation follows before implementation.

2026-12-01: Design fbd4f41, ADR0001 and T1–T6 approved by @Moses249 (ㅇㅇ ㄱㄱ). Current user remains on Supabase. Implementation begins.
