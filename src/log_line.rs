use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// RGBA 색상 값을 표현하는 구조체
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl RgbaColor {
    // 새 RGBA 색상 생성 (불투명)
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    // 투명도 지정하여 생성
    pub const fn with_alpha(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

// 로그 레벨별 기본 배경색 상수
impl RgbaColor {
    pub const ERROR_BG: Self = Self::with_alpha(220, 50, 50, 0.25);  // 빨강 (에러)
    pub const WARN_BG: Self = Self::with_alpha(240, 180, 40, 0.25);  // 노랑 (경고)
    pub const INFO_BG: Self = Self::with_alpha(60, 180, 60, 0.15);   // 초록 (정보)
    pub const DEBUG_BG: Self = Self::with_alpha(120, 120, 180, 0.15); // 파랑 (디버그)
}

// egui Color32로 변환
impl From<RgbaColor> for egui::Color32 {
    fn from(c: RgbaColor) -> Self {
        egui::Color32::from_rgba_premultiplied(c.r, c.g, c.b, (c.a * 255.0) as u8)
    }
}

// 단일 로그 라인을 표현하는 구조체
#[derive(Debug, Clone)]
pub struct LogLine {
    pub line_number: u64,                    // 파일 내 줄 번호
    pub content: String,                     // 로그 내용
    pub timestamp: Option<DateTime<Utc>>,    // 파싱된 타임스탬프
    pub highlight: Option<RgbaColor>,        // 하이라이트 색상
}

impl LogLine {
    // 새 로그 라인 생성
    pub fn new(line_number: u64, content: String) -> Self {
        Self { line_number, content, timestamp: None, highlight: None }
    }
}

// 정규식 기반 하이라이트 규칙
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighlightRule {
    pub name: String,                   // 규칙 이름
    pub pattern: String,                // 정규식 패턴
    pub background: Option<RgbaColor>,  // 배경색
    pub foreground: Option<RgbaColor>,  // 전경색 (미사용)
    pub priority: u32,                  // 우선순위
    pub enabled: bool,                  // 활성화 여부
}

impl HighlightRule {
    // 새 하이라이트 규칙 생성
    pub fn new(name: impl Into<String>, pattern: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            pattern: pattern.into(),
            background: None,
            foreground: None,
            priority: 0,
            enabled: true,
        }
    }
}
