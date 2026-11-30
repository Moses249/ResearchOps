> **phase:** planning · owner @Moses249 · release unassigned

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

Plan 확인 후 작성한다.

## Verification

Docker 설치 및 hello-world 실행만 확인했다. ResearchOps 이미지/Compose/컨테이너 운영은 아직 구현·검증하지 않았다.

## Checkpoint record

2026-11-30: 유지보수자가 Docker 설치/설정을 요청하고 재부팅을 완료했으며 DB 범위는 '기존 Supabase DB 유지'로 확인했다. 위 신규 실행 지원 Plan의 승인 기록은 별도로 남긴다.
