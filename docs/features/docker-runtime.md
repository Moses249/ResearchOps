> **phase:** release · owner @Moses249 · release unassigned

# Docker 실행 환경

[English](docker-runtime.en.md) · [Project Plan](../project/Plan.md) · [Project Design](../project/Design.md)

## Plan

### 목적과 배경

Docker Desktop 설치·재부팅 후 실제 Linux 엔진과 공식 hello-world 컨테이너 실행을 확인했다. 유지보수자는 기존 Supabase DB 유지를 선택했다. ResearchOps를 Docker Compose로 실행하되 기존 운영 DB·조사 이력과 로컬 작업 공간을 보존한다.

현재 서버는 loopback 리스닝만 허용하여 컨테이너의 일반 포트 매핑으로 접속할 수 없다. 명시적인 컨테이너 실행 설정을 추가하면서 일반 로컬 실행의 보호와 Supabase 프로젝트/pin/TLS 검증을 유지해야 한다.

### 범위

- 재현 가능한 Rust 앱 이미지, Compose 실행/중지, 상태 확인 및 데이터 영속화.
- 호스트에서는 localhost로만 포트를 공개하고, 컨테이너 내부 통신에 필요한 리스닝만 명시적으로 허용.
- 기존 Supabase DB 연결 및 앱의 프로필·검색·모델·Google 연결 화면 유지.
- 처음 실행한 컨테이너는 별도 로컬 journal을 사용하며 기존 PC의 SQLite 파일을 덮어쓰거나 자동 이동하지 않음.
- 한국어/영어 설치·시작·재시작·연결·복구 안내와 격리 검증.

새 로컬 PostgreSQL, Supabase 데이터 이동/스키마 변경, 공개 호스팅, 자동 이메일 발송, 스케줄 설치는 제외한다. 운영 보고서 완료는 실제 조사/전달 증거로만 판정한다.

### 사용자 흐름

Compose 실행 → localhost에서 앱 열기 → 기존 비공개 프로필과 Supabase/검색/모델 연결 → 실제 조사. Google 연결과 전달은 보고서 검토 후 별도 동작이다. 재시작 후 이력은 유지되고 세션 연결 정보는 다시 입력한다.

### 수용 기준

| AC | 확인할 동작 |
| --- | --- |
| AC-1 | 문서의 Compose 명령으로 이미지 빌드·앱 실행 및 실제 `/health`와 첫 화면 접속이 성공한다. 포트 공개는 `127.0.0.1`로 제한하고 기본 로컬 실행은 계속 loopback만 허용한다. |
| AC-2 | 컨테이너 재생성 후 named volume의 실제 실행·보고서 이력이 보존된다. 기존 PC SQLite 및 Supabase 데이터는 자동 수정·이동하지 않는다. 파괴적인 volume 삭제를 기본 중지 명령으로 안내하지 않는다. |
| AC-3 | 기존 Supabase 프로젝트/스키마/pin/TLS, Host/Origin/CSRF 보호를 유지한다. 잘못된 Origin과 토큰 없는 변경 요청은 거절된다. 새 로컬 DB 연결로 우회하지 않는다. |
| AC-4 | 이미지/build context에 private 프로필·원문·자격 증명·DB·복구 파일·`.tools`가 들어가지 않는다. 런타임은 비root 사용자로 실행하고 Docker socket/privileged/host network를 사용하지 않는다. |
| AC-5 | 검색·모델·DB·Google 연결은 앱의 세션 메모리 정책을 유지한다. 재시작하면 연결 재입력이 필요함을 명시한다. 설정한 localhost 공개 포트와 Google callback 안내가 일치한다. 미연결/fixture 성공을 운영 완료로 표시하지 않는다. |
| AC-6 | 빌드·HTTP·재시작/영속화·보안 음성 사례를 실제 Docker에서 검사하고 기존 기능 회귀 및 fresh read-only QA를 통과한다. 한·영 안내에 실행·중지·재개 및 검증 한계를 적는다. |

### 의존성과 가정

Docker Desktop/Compose와 Linux 엔진은 이 PC에서 실제 검증했다. 검색/모델 API 키와 Supabase 연결 주소는 Docker가 생성하지 않으며 사용자가 연결해야 한다. Gmail OAuth 역시 별도 연결이다. 실제 운영 DB 변경이나 메일 발송은 컨테이너 검증 범위가 아니다. 기존 API와 데이터 형식의 변경은 목표가 아니다.

릴리스 버전/milestone은 미지정이며 PR 대상은 `dev`다. 기본 공개 포트는 기존 앱과 충돌하지 않는 localhost 8790을 제안한다.

## Design

### 실행 방식과 인터페이스

[Project Design](../project/Design.md)의 기존 큐·journal·복구·자격 증명 정책을 유지한다. Compose에는 앱 서비스 하나만 둔다. DB는 기존 Supabase이며 로컬 PostgreSQL 서비스나 운영 migration을 추가하지 않는다.

- `serve --container`를 명시적으로 선택한 경우에만 컨테이너 내부 `0.0.0.0` 리스닝을 허용한다. 기존 `web::serve(db, addr)`와 기본 CLI는 loopback 검사를 그대로 유지하고, 별도 컨테이너 진입점에서 공통 router를 재사용한다. 기존 호출자의 API를 깨지 않는다.
- Compose는 `127.0.0.1:8790:8790`을 고정 공개한다. `Host`/`Origin`/CSRF 규칙과 Supabase 연결 검증은 변경하지 않는다. 브라우저와 Google OAuth callback 모두 `http://127.0.0.1:8790`을 기준으로 안내한다.
- Dockerfile의 기본 명령은 `/var/lib/researchops/researchops.db`를 사용해 `serve --container --port 8790`을 실행한다. CLI의 다른 기존 명령은 계속 사용할 수 있다. 보안 검사를 끄는 환경 변수는 추가하지 않는다.

### 이미지·저장·프로세스

Rust builder와 Debian slim runtime의 multi-stage build를 사용한다. 구현 때 확인한 공식 이미지 버전/digest와 `Cargo.lock`, `cargo build --locked --release`를 고정한다. 새 Rust 라이브러리는 필요하지 않다. runtime에는 실행 파일·CA 인증서·healthcheck에 필요한 curl만 둔다.

`.dockerignore`는 기본 제외 후 Cargo manifest/lock, `src`, `web`, `migrations`, 포함되는 합성 example, Dockerfile만 허용하는 목록으로 작성한다. `COPY . .`로 전체 작업 공간을 복사하지 않는다. `.git`, `.tools`, `private`, `data`, 첨부·복구·DB·환경 파일은 builder에도 전송하지 않는다.

runtime UID/GID는 고정 비root 사용자다. `/var/lib/researchops`를 해당 사용자 소유로 만들어 named volume이 초기화될 때 쓰기 권한을 유지한다. Compose는 read-only root filesystem, 쓰기 가능한 데이터 volume, 제한된 `/tmp` tmpfs, `cap_drop: ALL`, `no-new-privileges`, `init: true`를 사용한다. Docker socket/privileged/host network는 사용하지 않는다.

중지는 `SIGINT`와 30초 유예를 사용하여 기존 Axum Ctrl+C graceful shutdown 경로를 따른다. 중간 조사 중 프로세스가 종료되면 기존 journal startup recovery가 미완료로 복구한다. 자동으로 업무 완료 처리하지 않는다. `docker compose down`은 named volume을 유지한다. rollback은 새 컨테이너 중지 후 기존 native 앱을 계속 사용하는 방식이며 기존 DB를 교체하지 않는다.

### 설정과 사용자 흐름

실제 비공개 프로필은 호스트에서 파일을 선택해 앱 메모리에 불러온다. image/volume/Compose 환경에 프로필·DB URL·API 키·OAuth 토큰을 자동 저장하거나 주입하지 않는다. 공개 Compose에는 비밀이나 production 식별자를 넣지 않는다. 세션 재시작 후 연결 재입력이 필요하며 미연결 이유는 기존 UI가 표시한다. 컨테이너용 인증서가 필요하면 비밀이 아닌 인증서만 별도로 read-only mount하는 방법을 문서에 적고 호스트 경로를 image에 넣지 않는다.

### Impact

| 파일 | 책임 |
| --- | --- |
| `Dockerfile`, `.dockerignore` | 고정한 builder/runtime, 최소 context, 비root 및 data 경로 |
| `compose.yaml` | localhost 포트, named volume, healthcheck, 프로세스/권한 설정 |
| `src/main.rs`, `src/web.rs` | 명시적 container 리스닝 옵션과 공통 router 재사용; native 기본 보호 |
| `tests/http.rs` | native 비loopback 거절/기본 동작/기존 API 회귀 |
| `scripts/check-docker.ps1` | 고유한 격리 Compose 프로젝트의 실제 health/API/권한/재생성 검사 |
| `.github/workflows/docker.yml` | Docker 이미지 빌드와 격리 smoke 검증 |
| `README.md`, `docs/integrations/docker.md`, `docs/integrations/docker.en.md` | 한·영 실행/연결/중지/재시작/복구 안내 |
| `docs/features/docker-runtime.md`, `docs/features/docker-runtime.en.md` | 설계 및 관측한 검증 기록 |

`job_research` SQL/OAuth/평가/보고서 로직, DB schema와 Cargo 의존성은 읽기 대상이며 이번 변경 대상이 아니다. 새로운 영향이 발견되면 먼저 표를 갱신한다.

### AC 매핑과 검증 전략

| AC | 설계와 수행할 검증 |
| --- | --- |
| 1 | 기본 native loopback 거절 테스트, 실제 image 빌드, Compose health와 home 응답, publish address inspect |
| 2 | 격리 volume에서 실제 합성 조사 실행/보고서 생성 → 컨테이너 재생성 → 동일 ID·내용 재조회. native PC DB는 mount하지 않음 |
| 3 | 올바른 localhost 요청과 잘못된 Host/Origin/누락 CSRF 요청 비교. Supabase adapter는 변경하지 않고 기존 회귀 유지 |
| 4 | build context export 및 image 파일 목록에 canary 비밀이 없음을 확인; 실제 UID, rootfs 읽기전용/data 쓰기, capability/security inspect |
| 5 | 합성 canary 연결을 세션에 설정하고 재생성 후 configured=false 및 이력 보존 확인; Google start의 callback 포트를 격리 fake OAuth 설정으로 확인하고 실제 인증/발송하지 않음 |
| 6 | fmt/strict clippy/회귀와 Docker smoke CI, fresh read-only QA 및 한·영 문서 점검. fixture 성공과 운영 조사/발송은 구분 |

Docker smoke는 고유 Compose 프로젝트/포트/volume을 사용하고 검사로 만든 자원만 정리한다. 사용자의 runtime volume은 삭제하지 않는다. 운영 부하/SaaS 인증/공개 배포는 이번 검증 대상이 아니다.

### 대안과 선택

호스트 네트워크 공유나 privileged container는 필요하지 않아 사용하지 않는다. 원격 DB를 로컬 DB로 복제하면 이력·정책·권한 경계가 달라지므로 선택한 범위에서 제외한다. 별도 reverse proxy/port-forward 프로세스 대신 명시적인 container 리스닝 옵션을 두어 단일 Rust 프로세스와 기존 router를 유지한다.

### 제안 작업 분해

Design 확인 후 이슈에 AC가 붙은 live 체크리스트로 반영한다.

| 작업 | 산출물 | AC |
| --- | --- | --- |
| T1 | container 진입점과 native 보호/회귀 | 1, 3, 5 |
| T2 | 최소 build context와 비root 이미지 | 1, 2, 4 |
| T3 | localhost Compose·named volume·health/중지 | 1, 2, 5 |
| T4 | 실제 Docker 격리 smoke·CI·독립 QA | 1–6 |
| T5 | 한·영 실행/연결/복구 안내와 검증 기록 | 1–6 |

## Verification

- **Tester:** fresh read-only `/root/docker_runtime_qa`.
- **verdict:** PASS for Docker implementation at `d512721`; latest-head CI is rechecked after documentation changes.

| AC | 실제 결과 |
| --- | --- |
| 1 | PASS: Linux 이미지 빌드, `/health`/첫 화면, localhost publish 확인. native 비loopback 거절 및 CLI 옵션 검사 |
| 2 | PASS: 격리 합성 조사 실행·보고서 생성 후 컨테이너 재생성에서 같은 ID/본문 재조회. 사용자 native DB mount 없음 |
| 3 | PASS: 잘못된 Host/Origin·누락 CSRF 거절. 기존 Supabase/TLS/pin 경로 무변경 및 회귀 통과 |
| 4 | PASS: context export에서 private/data/.tools/.env canary 제외. 실제 UID10001, read-only rootfs/data 쓰기, caps 제거, privileged/host network/socket 없음 |
| 5 | PASS: fake OAuth의 공개 포트 callback 일치, 재생성 후 세션 연결 초기화 및 이력 보존. 신규 영구 설정은 후속 #10으로 명시 |
| 6 | PASS: fmt/strict clippy, 전체 81 passed/0 failed/1 inherited ignored, 실제 native PostgreSQL 4개 실행. Docker/Linux/Windows/PostgreSQL/naming CI 모두 통과 |

독립 QA는 rootfs 쓰기 거절·data 쓰기 허용, 같은 DB의 두 번째 서버 lock 거절, 연결 없는 실행의 `202 → PARTIAL / database_connection_missing`, 알 수 없는 CLI 옵션 거절, SIGINT 정상 종료(exit0)를 별도 재현했다. 본인이 만든 QA 컨테이너/volume만 정리했다.

Linux CI에서 모든 기능 검사가 통과한 뒤 dotfile canary 정리가 실패한 점을 `-Force`로 수정했다. 검토자는 실제 Linux PowerShell 7.5.13에서 원래 실패를 재현하고 수정 후 자신의 숨김/일반 canary만 삭제되며 무관한 sentinel은 남는 것을 독립 검증했다. 수정 head의 전체 CI도 통과했다.

### Dimensions exercised

기능·경계/음성·데이터 영속성·보안·인터페이스/실패 복구를 적용했다. 회귀는 CLI dispatch, 기존 `web::serve` main/agents/HTTP 호출자, 공통 router·shutdown, job 연결 보호·startup recovery, context 포함 파일 및 한·영 안내에 적용했다. 운영 DB 쓰기·실제 자격 증명/Gmail·SaaS 인증/운영 부하 검사는 Docker 패키징 범위 밖이므로 수행하지 않았다. 컨테이너/fixture 성공을 운영 리서치 완료로 표시하지 않는다.

사용자용 별도 volume의 Docker 앱은 localhost:8790에서 실제 healthy 상태로 실행했다. Supabase 데이터나 기존 native 작업 공간은 이동·변경하지 않았다. DB 선택·암호화 설정 영구 보관은 별도 계획 #10으로 진행한다.

## Checkpoint record

2026-11-30: 유지보수자가 Docker 설치/설정을 요청하고 재부팅을 완료했으며 DB 범위는 '기존 Supabase DB 유지'로 확인했다. 위 신규 실행 지원 Plan의 승인 기록은 별도로 남긴다.


2026-11-30: 유지보수자가 이전 제안을 철회하고 기존 계획 진행 및 ㄱ으로 commit 36ea38e의 Plan을 승인했다. phase를 design으로 전환한다. 위 Design/T1–T5는 새 확인 대상이며 구현 승인을 추정하지 않는다.

2026-11-30: Design and T1–T5 at 2b85f86 approved by @Moses249 in chat (응 그렇게 해줘). Implementation starts; Supabase/archive and credential-memory boundaries remain unchanged.

2026-11-30: implement→test gate passed (full regression and CI); test→release gate passed with fresh independent QA including the Linux cleanup correction. No version/milestone release is implied.
