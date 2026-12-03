# Codex account / Codex 계정 연결

Windows의 공식 Codex CLI에 ChatGPT로 로그인한 계정을 사용합니다. 모델 API 키는 필요 없고 Brave 검색 키는 별도입니다. Windows Native 앱과 Docker Desktop을 지원합니다. 검증한 CLI는 `0.171.0-alpha.13.2`이며, 다른 버전에서 필수 옵션·프로토콜을 지원하지 않으면 연결을 거절합니다.

Use the official Windows Codex CLI signed in with ChatGPT. No model API key is required; Brave search remains separate. Supports Native Windows and Docker Desktop. Verified CLI: `0.171.0-alpha.13.2`; incompatible flags/protocols fail closed.

```powershell
# 필요하면 공식 로그인 / Official sign-in if needed
codex login
./scripts/dev.ps1 build

# Docker 앱 localhost:8790 / Docker dashboard
./scripts/codex-bridge.ps1 -TestModels

# Native 앱 localhost:8787 / Native dashboard
./scripts/codex-bridge.ps1 -Native -AppPort 8787 -TestModels

# 빌드 업데이트·계정 변경 후 유휴 상태에서 재연결
# After an update/account change, restart only when idle
./scripts/codex-bridge.ps1 -Restart -TestModels
```

스크립트는 `127.0.0.1:8791`에 숨김 호스트 브리지를 실행하고 계정 목록에 `gpt-6-luna`가 있을 때 선택합니다. 공식 Codex가 OAuth를 관리합니다. 앱에는 무작위 로컬 연결 코드만 등록합니다. 코드는 Git 제외 경로 `.tools/codex-bridge/token`의 사용자 전용 Windows ACL로 보호합니다. PC 재시작 후 스크립트를 다시 실행하세요. 기본 재실행은 기존 브리지를 재사용합니다. `-Restart`는 작업 진행 중이면 거절하며 강제 종료하지 않습니다.

The helper starts a hidden host bridge on `127.0.0.1:8791` and selects `gpt-6-luna` only when listed for the account. Codex owns OAuth; the app receives only a random local bridge secret. The secret is protected by a user-only Windows ACL under ignored `.tools/codex-bridge/token`. Rerun after PC restart. Normal invocation reuses the bridge; `-Restart` refuses active work and never force-kills it.

연결 설정 → 분석·검증 모델 → **Codex 계정**에서 확인합니다. 저장과 실제 검증은 구별합니다. 변경을 저장한 뒤 **모델 연결 확인**을 누르세요. 스크립트가 연결 코드를 등록하므로 직접 복사할 필요가 없습니다. 수동 주소는 Docker의 경우 `http://host.docker.internal:8791/v1`, Native는 `http://127.0.0.1:8791/v1`입니다. 저장은 활성 모델 설정을 교체하므로 이전 API 키는 다시 입력해야 할 수 있습니다. 앱 설정의 재시작 복원에는 기존 암호화 저장 설정이 필요합니다.

Connections → Model → **Codex account**. Save changes before **Test model connection**. The script registers the local secret without manual copying. Manual URLs: Docker `http://host.docker.internal:8791/v1`, Native `http://127.0.0.1:8791/v1`. Saving replaces active model settings; switching back may require the former API key again. App restart restoration requires existing encrypted settings persistence.

매 호출 전 개인 ChatGPT 플랜·포함 사용 허용·추가 크레딧 없음·관측된 기본 한도 창 95% 미만을 확인합니다. 불명/추가 크레딧/사용량 과금 workspace는 차단합니다. 크레딧 구매·자동 충전·리셋 사용·유료 API 전환은 하지 않습니다. 계정 전체 동시 사용이나 서비스 과금 정책까지 제어하지 못하므로 요청별 비용 0원을 보장하지 않습니다.

Each call checks a personal ChatGPT plan, explicit included permission, no additional credits and observed base windows below 95%. Unknown/additional-credit/usage-based workspace states fail closed. No purchases, top-ups, reset redemption or paid API fallback. Account-wide concurrent usage and billing policies prevent an unconditional per-request zero-cost guarantee.

한도·로그인·timeout·출력 오류 시 미완료 위치와 이력을 유지합니다. 재연결·재검증 후 이력에서 재개하세요. 역할별 대화는 분리되지만 같은 모델의 판단이 독립적이라는 보장은 없습니다. 운영 DB·실제 보고서·메일 완료는 별도 어댑터의 관측이 필요합니다.

Limits/login/timeouts/output errors leave work unfinished with existing history and checkpoints. Reconnect/retest and resume. Separate conversations do not guarantee independent model judgment. Production DB/report/email completion requires separate adapter observation.
