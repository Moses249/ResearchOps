> **phase:** implement · owner @Moses249 · release unassigned

# Codex 계정으로 모델 연결

[English](codex-provider.en.md) · [설정 방법](../codex-connection.md) · [Project Design](../project/Design.md)

## Plan

PC의 ChatGPT 인증 Codex로 ResearchOps 분석·검증을 실행한다. 별도 모델 API 키는 필요 없으며 기존 API 방식과 Brave 검색은 유지한다. 결제·크레딧 구매·자동 메일·운영 DB 변경은 제외한다.

2026-12-03 유지보수자가 이번 기능은 스킬 승인 절차 없이 바로 구현하도록 요청했다. 아래는 축소한 실제 범위이며 별도 Plan/Design 확인 대기는 생략한다. 독립 QA는 AGENTS.md에 따라 유지한다.

| AC | 완료 기준 |
| --- | --- |
| AC-1 | 한·영 API/Codex 선택, 저장 전 변경·연결됨·검증됨 구분. 선택/GET으로 추론하지 않는다. 기존 API·이력을 유지한다. 저장은 기존처럼 활성 모델 연결을 교체하며 이전 공급자 비밀을 자동 보관하지 않는다. |
| AC-2 | 공식 App Server로 ChatGPT 인증·한도·허용 모델을 확인하고 공식 CLI로 두 역할의 합성 JSON 호출에 성공한다. OAuth는 호스트에 유지한다. |
| AC-3 | Native Windows/Docker Desktop에서 loopback 브리지, 연결 코드, Host/Origin/CSRF, 256KB 요청·동시 1건·27초 작업·1MB 출력 상한을 적용한다. 익명/잘못된 Origin 요청은 사용량을 소비하지 못한다. |
| AC-4 | 포함 사용 허용이 불명확하거나 추가/무제한 크레딧이 있으면 차단한다. 관측된 기본 한도 창 95%부터 중단한다. API fallback·구매·충전·한도 리셋 사용은 없으며 요청별 비용 0원을 보장하지 않는다. |
| AC-5 | 역할별 임시 대화, 기존 JSON 검증·피드백·재시도를 재사용한다. 사용자 설정·프로젝트 문서·셸·Code Mode·앱·브라우저·위임 도구를 끄고 read-only sandbox로 실행한다. 도구 이벤트·예상 밖 오류·잘린 응답·중복 최종 메시지는 실패한다. |
| AC-6 | 기존 설정 암호화·활성 작업 guard·복원 후 재검증·체크포인트 복구를 유지한다. 계정 변경은 재연결을 요구한다. 진행 중 브리지를 강제 재시작하지 않는다. 모델 성공만으로 업무 COMPLETE를 부여하지 않는다. |
| AC-7 | fmt/clippy/naming·기존 테스트·오류 음성 검사·실제 Native/Docker 두 역할 시험·독립 read-only QA를 수행하고 미검증 범위를 명시한다. |

## Design

`ConnectionConfig.provider`는 `api`/`codex`이며 기존 자료의 기본값은 `api`다. Codex URL은 localhost 또는 Docker Desktop의 `host.docker.internal:8791/v1`로 제한한다. 기존 원격 API의 HTTPS 조건은 유지한다.

Rust `codex-bridge`는 `127.0.0.1:8791`에만 bind한다. Windows 스크립트가 사용자 전용 ACL에 무작위 연결 코드를 생성하고 앱에 등록한다. 코드는 기존 모델 비밀 저장 정책을 따르며 OAuth는 추출·복사하지 않는다. 브라우저 Origin은 모두 거절한다.

매 추론 전 App Server stdio에서 개인 ChatGPT 플랜·`ordinaryUsageAllowed=true`·`codex` 버킷·추가 크레딧 없음·관측 가능한 95% 미만 창을 요구한다. API-key/사용량 과금 workspace/불명 상태는 차단한다. 메모리 계정 해시로 변경을 감지하며 공개 응답에 계정 ID·이메일을 넣지 않는다.

추론은 빈 디렉터리에서 공식 `codex exec --ignore-user-config --ignore-rules --ephemeral`로 수행한다. API 환경 변수 제거·ChatGPT 인증 강제·도구 비활성화·read-only/승인 불가 정책을 적용한다. JSON 최종 메시지 1개·완료 이벤트·정상 종료가 모두 필요하다. 정확히 일치하는 Code Mode 비활성화 진단만 무해한 진단으로 허용한다. timeout/취소 시 소유한 자식 프로세스를 종료한다.

활성 Codex의 변경 요청 전체와 실제 모델 소비 지점에 CSRF 보호를 적용한다. 연결 시험도 활성 작업 lease를 가진다. 브리지 재실행은 기본 재사용이며 `-Restart`는 유휴 상태의 인증된 graceful shutdown만 허용한다. 실행 엔진·근거·DB 스키마는 변경하지 않는다.

## Verification

최종 검증 후 실제 결과를 기록한다. 합성 시험도 포함 사용량을 소비한다. 운영 DB·보고서·메일 완료는 별도 어댑터 관측이 필요하다.

[Official App Server](https://learn.chatgpt.com/docs/app-server) · [Non-interactive execution](https://learn.chatgpt.com/docs/non-interactive-mode) · [Authentication](https://learn.chatgpt.com/docs/auth)
