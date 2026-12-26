# 업데이트 배포와 되돌리기 (v0.4.0부터)

배포하는 사람(OLKIV LABS)을 위한 절차입니다. 앱 사용자는 QUICKSTART 8-2절을 보세요.

## 서명 키
- 개인 키: `~/.tauri/olkiv-trace-updater.key` (저장소 밖, 권한 600). 공개 키는 `src-tauri/tauri.conf.json`의 `plugins.updater.pubkey`에 있습니다.
- 키 암호: macOS 키체인 항목 `olkiv-trace-updater`. 키 파일만으로는 서명할 수 없습니다.
- **백업 필수.** 이 키를 잃으면 이미 설치된 앱에 더는 업데이트를 보낼 수 없습니다(사용자가 새 DMG를 직접 받아야 함). 키 파일과 키체인 암호를 함께, 이 Mac 밖의 안전한 곳(예: 암호 관리자, 암호화한 외장 디스크)에 보관하세요. 키 암호는 키체인 접근에서 `olkiv-trace-updater` 항목을 열어 볼 수 있습니다.
- 키가 유출됐다고 의심되면 새 키를 만들고, 새 공개 키를 넣은 버전을 DMG로 다시 배포해야 합니다.

## 배포
1. 버전을 올리고 시험을 모두 통과시킨 뒤 릴리스 빌드: `npm ci && npx --no-install tauri build --bundles app -- --locked`
2. 서명·공증·업데이트 파일:
   `DEVELOPER_ID_APP="Developer ID Application: …" NOTARY_PROFILE=olkiv-notary UPDATER_KEY=~/.tauri/olkiv-trace-updater.key UPDATE_NOTES=notes.txt bash scripts/package.sh`
   → `installer/`에 DMG, `OLKIV-TRACE-<버전>-arm64.app.tar.gz`, `.sig`, `latest.json`
3. GitHub 릴리스 `v<버전>`을 만들고 DMG와 `.app.tar.gz`를 올립니다. `latest.json`의 `url`이 이 파일을 가리킵니다.
4. 릴리스 파일이 내려받아지는지 확인한 뒤, `latest.json`을 사이트 폴더 `updates/latest.json`에 넣고 사이트를 배포합니다. **이 순서를 지키세요.** 파일보다 `latest.json`이 먼저 올라가면 앱이 없는 파일을 받으려 합니다.
   사이트의 `python3 build.py`는 `updates/latest.json`의 버전으로 다운로드 버튼(DMG 직접 링크)과 버전 표기를 만듭니다. 그래서 `latest.json`을 바꾸고 다시 빌드·배포하면 앱 업데이트와 사이트 버튼이 함께 새 버전으로 바뀝니다.

## 문제가 생긴 버전 멈추기
- 사이트의 `updates/latest.json`을 직전 버전의 것으로 되돌리고 `python3 build.py`로 다시 빌드해 배포합니다. 다운로드 버튼도 직전 버전 DMG로 돌아갑니다. 아직 업데이트하지 않은 사용자에게는 더 퍼지지 않습니다(캐시 때문에 최대 5분 걸릴 수 있습니다).
- 이미 업데이트한 사용자를 되돌리는 자동 방법은 없습니다. 고친 버전을 더 높은 번호로 내면 앱이 그 버전을 알려 줍니다.
- 직전 `latest.json`은 해당 GitHub 릴리스와 사이트 저장 기록에 남겨 두세요.
