# chz-talk-assistant

치지직 스트리머를 위한 실시간 토크 스크립트 어시스턴트야!

## 이게 뭔데?

방송하다 보면 뭐라고 말해야 할지 막막할 때 있잖아. 이 프로그램이 도와줘:

- 치지직 채팅을 실시간으로 읽어서 지금 분위기가 어떤지 파악하고
- 네 목소리를 마이크로 듣고 Whisper로 텍스트로 바꿔서
- Claude AI한테 "지금 이런 상황인데 뭐라고 말하면 좋을까?" 물어봐서
- 터미널에 이쁘게 보여줘

## 설치하기

### 시스템 패키지 먼저 깔아야 해

마이크 입력받으려면 ALSA 관련 패키지가 필요해.

**Fedora/RHEL:**
```bash
sudo dnf install alsa-lib-devel clang llvm-devel cmake
```

**Ubuntu/Debian:**
```bash
sudo apt install libasound2-dev clang llvm cmake
```

### Whisper 모델 다운로드

음성 인식에 쓸 Whisper 모델 파일이 필요해.

1. [HuggingFace에서 다운로드](https://huggingface.co/ggerganov/whisper.cpp/tree/main)
2. `models/ggml-medium.bin` 경로에 저장해

medium 모델이 속도랑 정확도 밸런스가 좋은데, 컴퓨터 사양에 따라 small이나 large 써도 돼.

### 빌드하기

```bash
# 일반 빌드
cargo build

# 릴리즈 빌드 (더 빠름)
cargo build --release
```

## 설정하기

설정 파일은 `~/.config/chz-talk/assistant/config.toml`에 있어. 처음 실행하면 기본 설정 파일이 생겨.

설정해야 할 것들:
- 치지직 채널 ID
- Anthropic API 키
- 타겟 시청자층 (나이, 성별, 관심사)
- 스트리머 페르소나/RP 설정
- Whisper 모델 경로

## 실행하기

```bash
# 그냥 실행
cargo run

# 디버그 로그 보면서 실행
RUST_LOG=chz_talk_assistant=debug cargo run
```

## 키보드 단축키

| 키 | 기능 |
|---|---|
| `q` | 종료 |
| `1` / `2` / `3` | 탭 전환 (메인/스크립트/설정) |
| `Tab` / `Shift+Tab` | 탭 순환 |
| `j` / `k` | 스크립트 목록 위/아래 |
| `r` | 스크립트 생성 요청 |

## 화면 구성

3개 탭이 있어:

1. **메인** - 채팅이랑 네가 한 말 보여줌
2. **스크립트** - AI가 제안해준 토크 스크립트들
3. **설정** - 각종 설정값 확인

## 주의사항

- 치지직 채팅 API는 공식 API가 아니라서 언제 바뀔지 몰라
- 마이크 입력은 3초 단위로 처리돼 (25% 오버랩)
- 오디오는 Whisper용으로 16kHz 모노로 리샘플링됨

## 라이선스

MPL-2.0. 자세한 건 [LICENSE](LICENSE) 파일 참고해!
