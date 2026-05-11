use std::path::PathBuf;

use crate::log_line::HighlightRule;

const CONFIG_FILE: &str = "config.json";

/// 설정 파일이 저장될 디렉토리 경로를 반환한다.
/// Windows: %APPDATA%/RustyTail
fn config_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(|p| PathBuf::from(p).join("RustyTail"))
}

/// 설정 파일의 전체 경로를 반환한다.
fn config_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join(CONFIG_FILE))
}

/// 저장된 하이라이트 규칙을 JSON 파일에서 불러온다.
/// 파일이 없거나 읽기에 실패하면 빈 Vec를 반환한다.
pub fn load_rules() -> Vec<HighlightRule> {
    let path = match config_path() {
        Some(p) => p,
        None => return vec![],
    };
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return vec![],
    };
    serde_json::from_str(&content).unwrap_or_default()
}

/// 하이라이트 규칙을 JSON 파일로 저장한다.
/// 저장 전에 디렉토리가 없으면 생성한다.
pub fn save_rules(rules: &[HighlightRule]) {
    let dir = match config_dir() {
        Some(d) => d,
        None => return,
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join(CONFIG_FILE);
    if let Ok(content) = serde_json::to_string_pretty(rules) {
        let _ = std::fs::write(&path, content);
    }
}
