# 🦀 RustyTail

**고성능 Windows용 로그 뷰어 (Tail Utility)** — Baretail을 벤치마킹한 Rust 기반 실시간 로그 모니터링 도구입니다.

![Rust](https://img.shields.io/badge/Rust-1.85+-orange?logo=rust)
![Edition](https://img.shields.io/badge/edition-2024-blue)
![GUI](https://img.shields.io/badge/GUI-egui%2Feframe-green)
![License](https://img.shields.io/badge/license-MIT-lightgrey)

---

## ✨ 주요 기능

- **실시간 파일 테일링** — `notify` watcher를 사용하여 파일 변경을 실시간으로 감지하고 새 로그 라인을 즉시 표시합니다.
- **정규식 하이라이트** — Error(빨강), Warning(노랑), Info(초록), Debug(파랑) 등 로그 레벨별로 자동 색상 강조를 지원합니다.
- **사용자 정의 하이라이트 규칙** — 설정 창에서 정규식 패턴과 배경색을 자유롭게 추가/수정/삭제할 수 있습니다.
- **가상 스크롤 (Virtual Scrolling)** — 수십만 줄의 로그도 UI 끊김 없이 스크롤할 수 있습니다.
- **드래그 앤 드롭** — 로그 파일을 창에 끌어다 놓아 즉시 열 수 있습니다.
- **일시정지 / 재개** — 실시간 업데이트를 일시정지하여 특정 시점의 로그를 분석할 수 있습니다.
- **자동 스크롤** — 새 로그가 추가될 때 자동으로 최신 위치로 스크롤됩니다.
- **저메모리** — 최대 50,000줄까지만 메모리에 유지하며, 초과 시 가장 오래된 줄부터 자동 제거합니다.

---

## 📦 설치

### 사전 요구 사항

- **Rust 1.85+** (Edition 2024 지원)
- Windows 10/11

### 빌드 및 실행

```powershell
git clone https://github.com/your-username/rusty-tail.git
cd rusty-tail

# 디버그 모드 실행
cargo run

# 릴리스 모드 실행 (단일 .exe 생성)
cargo build --release
```

릴리스 빌드 결과물은 `target/release/rusty-tail.exe`에 생성됩니다.  
단일 실행 파일이므로 별도의 런타임 설치 없이 바로 실행 가능합니다.

---

## 🚀 사용법

1. **RustyTail**을 실행합니다.
2. 상단 툴바의 입력창에 로그 파일 경로를 입력하고 **Open** 버튼을 클릭하거나, 로그 파일을 창에 드래그 앤 드롭합니다.
3. 파일의 내용이 실시간으로 표시됩니다.
4. 필요에 따라 **Pause** 버튼으로 업데이트를 일시정지하고, **Clear** 버튼으로 화면을 초기화할 수 있습니다.
5. **Settings** 버튼을 클릭하여 하이라이트 규칙을 추가/수정/삭제합니다.

### 하이라이트 규칙 기본값

| 로그 레벨 | 패턴 | 배경색 | 우선순위 |
|-----------|------|--------|----------|
| Error     | `(?i)\b(error\|fail\|fatal\|critical\|exception\|panic)\b` | 빨강 | 100 |
| Warning   | `(?i)\b(warn\|warning)\b` | 노랑 | 80 |
| Info      | `(?i)\b(info\|information\|notice)\b` | 초록 | 60 |
| Debug     | `(?i)\b(debug\|trace\|verbose)\b` | 파랑 | 40 |

---

## 🏗️ 프로젝트 구조

```
rusty-tail/
├── Cargo.toml          # 패키지 설정 및 의존성
├── spec.md             # 프로젝트 명세서 (OpenCode)
├── src/
│   ├── main.rs         # 진입점 — Tokio 런타임 초기화 및 eframe 실행
│   ├── app.rs          # TailApp — 메인 UI 상태 및 렌더링 로직
│   ├── scanner.rs      # FileScanner — 파일 시스템 감시 및 비동기 로그 수집
│   ├── log_line.rs     # LogLine / HighlightRule — 데이터 구조 정의
│   └── highlight.rs    # HighlightEngine — 정규식 기반 하이라이트 엔진
└── target/             # 빌드 결과물
```

### 모듈 설명

| 모듈 | 파일 | 역할 |
|------|------|------|
| `main.rs` | 진입점 | Tokio 런타임 생성, eframe 윈도우 실행 |
| `app.rs` | 애플리케이션 | TailApp 구조체, UI 렌더링 (툴바, 로그 뷰어, 설정 창) |
| `scanner.rs` | 파일 스캐너 | notify watcher로 파일 변경 감지, 채널로 라인 전송 |
| `log_line.rs` | 데이터 모델 | LogLine, RgbaColor, HighlightRule 구조체 정의 |
| `highlight.rs` | 하이라이트 엔진 | 정규식 캐싱, 우선순위 기반 배경색 적용 |

---

## 🧩 기술 스택

| 구성 요소 | 기술 |
|-----------|------|
| **언어** | Rust (Edition 2024) |
| **GUI 프레임워크** | [egui](https://github.com/emilk/egui) 0.31 + [eframe](https://github.com/emilk/egui/tree/master/crates/eframe) |
| **비동기 런타임** | [Tokio](https://tokio.rs) 1.x (rt-multi-thread) |
| **파일 감시** | [notify](https://github.com/notify-rs/notify) 8.x |
| **정규식** | [regex](https://github.com/rust-lang/regex) 1.x |
| **직렬화** | [serde](https://serde.rs) (설정 저장용) |
| **시간 파싱** | [chrono](https://github.com/chronotope/chrono) 0.4 |

---

## ⚙️ 빌드 옵션

### 프로필 최적화 (`release`)

릴리스 빌드는 다음과 같은 최적화 옵션이 적용됩니다:

- **opt-level = 3** — 최대 속도 최적화
- **LTO (Link-Time Optimization)** — 전체 프로그램 최적화
- **codegen-units = 1** — 단일 코드 생성 유닛으로 추가 최적화
- **strip = true** — 실행 파일에서 디버그 심볼 제거 (파일 크기 감소)

---

## 🧪 개발 참고사항

- **디버그 빌드**에서는 Windows 콘솔 창이 표시되어 `eprintln!()` 등의 디버그 출력을 확인할 수 있습니다.
- **릴리스 빌드**에서는 콘솔 창이 표시되지 않아 백그라운드에서 조용히 실행됩니다.
- 파일이 Truncate(초기화)되거나 로그 로테이션으로 교체되어도 자동으로 감지하고 처음부터 다시 읽습니다.
- `Edition 2024`의 `async fn in trait`(RPITIT) 기능을 활용하여 `LogScanner` 트레이트를 정의합니다.

---

## 📄 라이선스

MIT
