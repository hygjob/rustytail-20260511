// ---------------------------------------------------------------------------
// RustyTail - 고성능 로그 뷰어 (Windows)
//
// 이 파일은 애플리케이션의 진입점(entry point)을 정의한다.
// Tokio 비동기 런타임을 초기화하고 eframe/egui 기반의 GUI를 실행한다.
// ---------------------------------------------------------------------------

// 릴리스 빌드 시 Windows 콘솔 창을 표시하지 않도록 설정한다.
// 디버그 빌드에서는 콘솔 창이 유지되어 로그 출력을 확인할 수 있다.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// ─── 내부 모듈 선언 ────────────────────────────────────────────────────────
mod app;        // 애플리케이션의 메인 상태와 UI 로직 (TailApp 구조체)
mod config;     // 설정 파일 저장/불러오기
mod highlight;  // 정규식 기반 로그 하이라이트 엔진
mod log_line;   // 로그 라인 데이터 구조 및 하이라이트 규칙 정의
mod scanner;    // 파일 시스템 감시 및 비동기 로그 스캐너

use eframe::egui;

/// 프로그램의 진입점.
///
/// 1. Tokio 멀티스레드 런타임을 생성한다.
/// 2. egui 윈도우 옵션(크기, 제목)을 설정한다.
/// 3. `TailApp`을 eframe 네이티브 앱으로 실행한다.
///
/// # Returns
/// - `eframe::Result` — GUI가 종료될 때까지 실행되며, 오류 발생 시 `Err`를 반환한다.
fn main() -> eframe::Result {
    // Tokio 비동기 런타임 생성
    // - 파일 감시(scanner)가 비동기적으로 실행되므로 필요하다.
    // - 내부적으로 스레드 풀을 사용하여 파일 I/O를 블로킹하지 않는다.
    let rt = tokio::runtime::Runtime::new().expect("failed to create Tokio runtime");
    let handle = rt.handle().clone();

    // eframe 네이티브 윈도우 옵션 설정
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0]) // 초기 윈도우 크기 (가로 1280px × 세로 800px)
            .with_title("RustyTail"),          // 윈도우 제목 표시줄에 표시될 이름
        ..Default::default()
    };

    // eframe GUI 애플리케이션 실행
    // - "RustyTail": egui 컨텍스트에 등록될 앱 이름
    // - options: 위에서 설정한 네이티브 윈도우 옵션
    // - 클로저: TailApp 인스턴스를 생성하여 eframe에 전달한다.
    eframe::run_native(
        "RustyTail",
        options,
        Box::new(|_cc| Ok(Box::new(app::TailApp::new(handle)))),
    )
}
