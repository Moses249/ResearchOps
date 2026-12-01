# Docker로 실행

[English](docker.en.md) · [연결 안내](job-research.md)

Docker Desktop의 Linux 엔진과 Compose가 실행 중인 상태에서 저장소 루트에서 실행한다.

```powershell
docker compose -p researchops up --build -d --wait
```

앱은 <http://127.0.0.1:8790>에 열린다. 조사 DB는 기존 Supabase이며 새 PostgreSQL이나 데이터 이전을 실행하지 않는다. 기존 native 앱의 SQLite를 덮어쓰지 않는다. 처음 시작한 컨테이너의 이력 목록은 비어 있다.

연결 설정에서 기존 비공개 프로필을 선택하고 Supabase direct/session 연결 주소, 검색 키, 모델을 연결한다. 이 채팅의 MCP 인증은 앱의 PostgreSQL 연결 정보가 아니다. 키를 채팅·Git·Dockerfile·Compose에 넣지 않는다. Google OAuth는 전달 시에만 필요하며 callback은 `http://127.0.0.1:8790/api/job-research/oauth/google/callback`이다. 운영 조사와 이메일은 사용자가 요청한 범위에서만 실행한다.

초기 연결은 세션에서만 사용한다. **설정 저장소 준비·암호화 저장**을 명시적으로 켜면 선택한 Supabase/Local PostgreSQL에 설정을 암호화하고 재시작 시 복원한다. 키는 별도 `researchops-key` 볼륨에서 보관하며 앱은 read-only로 사용한다. Local은 `docker compose --profile local up -d --build --wait`로 준비한다. [설정·키 백업·복구 안내](settings.md)를 확인한다. 프로필 원본은 기존 호스트의 `private/`에서 보관하며 image에 들어가지 않는다.

이력·보고서는 Compose 프로젝트의 `researchops-data` named volume에 보존된다. 정상 중지는 다음과 같다.

```powershell
docker compose -p researchops down
docker compose -p researchops up -d --wait
```

`down`에 `--volumes`를 붙이면 이력이 삭제되므로 일상적인 중지에 사용하지 않는다. 업데이트는 `up --build -d --wait`로 한다. 장애 복구 전에는 해당 volume을 백업하고, 기존 native 작업 공간은 별도로 보존한다. 기존 native 앱으로 돌아갈 때는 컨테이너만 중지하고 원래 DB 경로로 실행한다. 자동 데이터 복사나 Supabase 스키마 변경은 없다.

```powershell
docker compose -p researchops ps
docker compose -p researchops logs --tail 100 app
```

시작 실패 시 Docker Linux 엔진·포트 8790 충돌·volume 쓰기 권한을 확인한다. DB 인증/네트워크 오류는 연결 설정에서 확인한다. 프로젝트를 바꾸면 다른 volume을 사용하므로 같은 `-p researchops` 이름을 유지한다.

특수 CA 인증서가 필요한 경우 별도 Compose override로 인증서 파일 하나만 `/run/certs/database.pem`에 read-only mount하고 앱에서 해당 컨테이너 경로를 입력한다. 전체 private 폴더나 Docker socket을 mount하지 않는다.

개발 검증은 PowerShell 7.2 이상에서 `pwsh ./scripts/check-docker.ps1`로 실행한다. 이 스크립트는 고유한 격리 프로젝트/volume과 합성 입력을 쓰고 자신이 만든 자원만 정리한다. 실제 Supabase DB와 Gmail은 사용하지 않는다. 기존 native 검증은 `scripts/dev.ps1`을 사용한다. `serve --container`는 Docker 내부 리스닝에 필요한 명시적 옵션이며 기본 native 실행은 loopback만 허용한다.
