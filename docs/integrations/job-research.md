# 일자리 리서치 연결

[English](job-research.en.md) · [기능 계약](../features/job-research-workflow.md)

`cargo run --locked -- serve` 또는 Windows의 `scripts/dev.ps1`로 서버를 실행하고 `http://127.0.0.1:8787`을 연다. 첫 화면은 일자리 리서치이며, 기존 문서 입력 리서치는 `/evidence`에 있다. 설정에서 비공개 프로필, PostgreSQL, 검색, 모델을 연결한 뒤 시작한다. Google 연결은 전달할 때 필요하다.

## 비공개 프로필

[합성 형식 예시](job-profile.example.json)를 `private/`에 복사해 실제 값으로 채운다. 예시의 프로젝트·MD5·주소는 운영 값이 아니며 연결 테스트를 통과하지 않는다. 프로필에는 개인 기준이 있으므로 Git에 추가하지 않는다. 설정의 프로필 파일 선택으로 읽는다. 연결 비밀과 프로필은 서버 메모리에만 유지되므로 재시작 후 다시 연결한다. 브라우저 저장소에 보관하지 않는다.

- `project_ref`와 `schema`는 허용된 프로젝트/스키마를 지정한다. 계약은 `v2.0`, 템플릿은 `report-template-v2`이며 MD5는 정확한 원문 body의 값이어야 한다. 앱은 SHA-256 snapshot도 저장한다. 임의 계약 버전이나 모델이 생성한 SQL은 실행하지 않는다.
- `role: weekly`는 주간 작업과 한국 일일 작업의 최대 범위다. 일일 실행에는 한국 소스만 전달하고 발송 권한을 제거한다. `kr_daily` 프로필로 주간 권한을 얻을 수 없다.
- `sources[].id`는 기존 DB 소스 레지스트리의 ID와 같아야 한다. `weekday`는 월요일 1~일요일 7, 0은 매일이다. `lane`은 `discovery` 또는 `audit`다. 비어 있는 운영 레지스트리를 자동으로 설치하지 않는다.
- 수집의 `entry_kind`는 `brave_query`, `lever_api`, `greenhouse_api`, `html`을 사용한다. `entry_point`는 검색어 또는 실제 공식 목록 URL이다. `allowed_hosts`는 원문·지원 경로·LinkedIn을 읽을 정확한 호스트 목록이다. 하위 도메인을 자동 허용하지 않는다. 한국 독립 원격 검색에는 `scope: KR_REMOTE`인 `brave_query`가 필요하다.
- `official_job_hosts`에는 별도로 확인한 고용주의 공식 채용 호스트만 넣는다. 알려진 Lever/Greenhouse 호스트 외에는 이 목록과 `allowed_hosts` 양쪽에 있어야 공식 근거로 평가한다. 검색 허용만으로 LinkedIn·일반 게시판을 공식 공고로 승격하지 않는다. 공식 호스트로 확인되지 않은 후보는 제한/재검증 상태로 남는다.
- `market_sources`는 공식 통계·전망·뉴스·일정 URL의 레지스트리다. 원문에서 실제 최근 월별 수치, 발표일, NOC/지역/전망 기간을 읽을 수 있어야 한다. 자바스크립트 전용/로그인/날짜가 확인되지 않는 자료는 완료 근거가 되지 않는다. 최대 15개 URL이다.
- `canada_work_authorization_confirmed` 기본값은 false다. 확인되지 않은 취업 허가를 충족으로 평가하지 않는다.
- `allow_operations`와 `allow_delivery` 기본값은 false다. 연결 테스트는 읽기 전용이다. 실제 큐 claim·archive/평가 쓰기는 전자를, 실제 Gmail 발송은 둘 다 필요로 한다. 기존 채팅의 메타데이터 조회 허가는 이 동작들을 허용하지 않는다.

## 연결 설정

1. PostgreSQL: 지정 프로젝트의 direct 또는 session pooler 연결 URL, 동일한 schema, 필요하면 루트 인증서 파일 경로를 입력한다. TLS 인증서와 호스트를 검증한다. DB 비밀번호를 프로필 JSON이나 Git에 넣지 않는다.
2. Brave: 검색 API 키를 입력한다. 검색 결과는 발견 근거이며 공고 본문이나 접수 확인을 대신하지 않는다.
3. 모델: OpenAI 호환 Chat Completions URL, Researcher/Verifier 모델 ID, API 키를 입력한다. JSON object 응답이 필요하다. 비공개 평가 기준과 관측한 공개 본문이 지정한 제공자에게 전달된다. 연구자 → 인용/정책 검사 → 검증자 → 최대 두 차례 수정으로 처리한다.
4. Google: 설치형 OAuth client ID/secret을 입력하고 표시된 Google 링크에서 연결한다. `gmail.readonly`와 `gmail.send`를 사용하며 인증 계정은 프로필의 발신 허용 주소와 같아야 한다. OAuth redirect는 실행 포트의 `http://127.0.0.1:PORT/api/job-research/oauth/google/callback`이다. 주소/본문을 확인하는 별도 전달 동작 전에는 발송하지 않는다.

채팅의 Supabase/Gmail 연결은 앱 런타임 자격 증명이 아니다. 앱에서 직접 연결해야 한다. 연결되지 않은 상태에는 이유와 미완료 초안을 표시한다.

## 실행·보고서·복구

시작하면 비동기 실행으로 전환하며 실제 원장으로 진행을 표시한다. 실행당 900초/HTTP·모델 요청 200회 한도와 저장 시간을 둔다. SQL은 명확히 rollback된 transient 오류만 최대 두 번 재시도한다. 응답이 유실된 쓰기를 무조건 다시 실행하지 않는다. 로컬 SQLite에는 관측 readback, 보고서, 발송 의도가 남는다. `<db>.jobs.lock`으로 같은 DB에 대한 중복 서버 실행을 막는다.

보고서는 실제 생성된 경우에만 열린다. 미완료 초안에는 누락된 근거와 보완 동작이 있다. 최신성 확인이 실패하거나 원본·템플릿·기준일이 바뀌면 전달을 허용하지 않는다. 준비 완료와 전달 완료는 별개이며 Gmail 전송함과 REPORT receipt를 실제로 재조회해야 업무 완료다. 발송 응답 유실 시에는 전송함을 먼저 확인하며 재발송하지 않는다.

미완료 준비 실행의 ID와 seed 날짜를 보존한다. 기존 DB 인터페이스가 과거 seed 날짜와 오늘 보고서 날짜를 함께 허용하지 않으면 `report_date_interface_unavailable`로 차단한다. 날짜를 바꾸거나 새 실행으로 우회하지 않는다. 운영 함수 변경은 별도 검토 대상이다.

`researchops --db PATH jobs --run RUN_ID`는 로컬 상태를 조회한다. `--execute --port 8787`은 이미 실행 중인 로컬 앱의 연결을 사용해 재개한다. 키나 DB URL을 CLI 인수로 넘기지 않는다. 스케줄을 설치하지 않는다.

## 검증의 한계

격리 PostgreSQL/Gmail fixture는 클라이언트의 트랜잭션·복구 동작을 검증한다. 운영 수집·보고서·발송 완료의 증거가 아니다. 제공된 비공개 원문/템플릿은 저장소에 포함하지 않으며, 실제 공식 자료가 부족하면 목록 수를 꾸며 채우지 않는다. 현재 개발 단계의 독립 QA 결과와 남은 항목은 기능 이슈/PR에서 관리한다.
