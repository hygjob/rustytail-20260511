# OpenCode용 프로젝트 지시서: RustyTail

## 1. 프로젝트 개요 (Context)

- **목표:** Windows용 'Baretail'의 기능을 벤치마킹한 고성능 로그 뷰어를 Rust로 작성.
- **핵심 철학:** 저지연(Low Latency), 낮은 메모리 사용량, 단일 실행 파일 배포.
- **기술 스택:**
  - **Language:** Rust (Edition 2024)
  - **GUI:** `egui` & `eframe` (Immediate Mode GUI)
  - **Async:** `tokio` (Edition 2024의 `static async traits` 활용)
  - **File I/O:** `notify` (Watcher) & `tokio-util` (FramedRead)

------

## 2. 단계별 구현 계획 (Phases for OpenCode)

OpenCode에게 아래 내용을 순차적으로 입력하여 작업을 수행하세요.

### **Phase 1: 프로젝트 기초 및 데이터 구조 정의**

> **Prompt:** "Rust Edition 2024 기반의 GUI 프로젝트 `rusty-tail`을 생성해줘. `egui`, `tokio`, `regex`, `serde`를 의존성에 추가해. 로그 한 줄의 정보를 담는 `LogLine` 구조체(내용, 타임스탬프, 적용된 색상 정보 포함)와 사용자가 설정한 하이라이트 규칙을 담는 `HighlightRule` 구조체를 설계해줘. 모든 코드에서 Edition 2024의 최신 관용구(Idioms)를 사용해."

### **Phase 2: 고성능 비동기 테일링 엔진**

> **Prompt:** "Edition 2024의 `async fn in trait` 기능을 사용하여 `LogScanner` 트레이트를 정의하고 구현해줘. 지정된 파일 경로에서 실시간으로 추가되는 데이터를 감시하다가, 새로운 라인이 생기면 `tokio::sync::mpsc` 채널을 통해 UI 스레드로 전송해야 해. 파일이 Truncate(초기화)되거나 교체되는 경우도 처리할 수 있는 견고한 핸들링 코드를 작성해."

### **Phase 3: 하이라이팅 및 필터링 로직**

> **Prompt:** "사용자가 입력한 여러 개의 정규식 패턴을 관리하는 `HighlightEngine`을 작성해. 각 라인이 들어올 때마다 모든 규칙과 대조하여 가장 우선순위가 높은 색상을 결정해야 해. 성능을 위해 매번 정규식을 컴파일하지 말고 `OnceLock`이나 캐싱을 활용해줘."

### **Phase 4: egui 기반 가상 스크롤 UI**

> **Prompt:** "`egui`를 사용하여 로그 출력 인터페이스를 만들어줘. 로그가 수십만 줄이 되어도 UI가 끊기지 않도록 `egui::ScrollArea`의 'Virtual Scrolling'을 적용해야 해. 상단에는 파일 열기 버튼과 하이라이트 규칙 설정 버튼(모달 창)을 배치해줘."

------

## 3. OpenCode를 위한 기술적 제약 사항 (Constraints)

- **Memory Limit:** 로그 데이터가 무한히 늘어나지 않도록 최대 50,000줄까지만 메모리에 보유하고, 초과 시 가장 오래된 줄을 제거(`VecDeque` 사용).
- **Async Interface:** UI 스레드와 로그 수집 스레드 간의 통신은 `Arc<RwLock<AppState>>`와 채널을 적절히 혼합하여 데이터 경합(Race Condition)을 방지할 것.
- **Edition 2024 Specific:** `impl Trait`을 반환값이나 인자에서 적극 활용하고, 비동기 클로저가 필요한 경우 Edition 2024의 개선된 기능을 활용할 것.

------

## 4. 최종 결과물 요구 사항

1. 파일을 드래그 앤 드롭하거나 경로를 지정하여 즉시 테일링 시작.
2. 에러 로그(Error, Fail 등)는 빨간색 배경, 경고(Warn)는 노란색 배경으로 즉시 강조.
3. `.exe` 단일 파일로 빌드 가능해야 함.