use std::collections::HashMap;

use regex::Regex;

use crate::log_line::{HighlightRule, LogLine, RgbaColor};

/// 로그 라인에 하이라이트 규칙을 적용하는 엔진.
///
/// 여러 `HighlightRule`을 보유하며 각 라인에 가장 우선순위가 높은 규칙의 배경색을 적용한다.
/// 내부적으로 정규식을 캐싱하여 반복 컴파일 비용을 줄인다.
pub struct HighlightEngine {
    rules: Vec<HighlightRule>,
    cache: HashMap<String, Regex>,
}

impl HighlightEngine {
    /// 주어진 규칙 목록으로 엔진을 생성한다.
    pub fn new(rules: Vec<HighlightRule>) -> Self {
        Self { rules, cache: HashMap::new() }
    }

    pub fn with_defaults() -> Self {
        let rules = vec![
            HighlightRule {
                name: "Error".into(),
                // 대소문자 무시(?i)로 error/fail/fatal/critical/exception/panic 매칭
                pattern: r"(?i)\b(error|fail|fatal|critical|exception|panic)\b".into(),
                background: Some(RgbaColor::ERROR_BG),
                foreground: None,
                priority: 100,
                enabled: true,
            },
            HighlightRule {
                name: "Warning".into(),
                pattern: r"(?i)\b(warn|warning)\b".into(),
                background: Some(RgbaColor::WARN_BG),
                foreground: None,
                priority: 80,
                enabled: true,
            },
            HighlightRule {
                name: "Info".into(),
                pattern: r"(?i)\b(info|information|notice)\b".into(),
                background: Some(RgbaColor::INFO_BG),
                foreground: None,
                priority: 60,
                enabled: true,
            },
            HighlightRule {
                name: "Debug".into(),
                pattern: r"(?i)\b(debug|trace|verbose)\b".into(),
                background: Some(RgbaColor::DEBUG_BG),
                foreground: None,
                priority: 40,
                enabled: true,
            },
        ];

        Self { rules, cache: HashMap::new() }
    }

    pub fn rules(&self) -> &[HighlightRule] {
        &self.rules
    }

    /// 규칙 목록에 대한 가변 참조를 반환한다.
    /// 규칙이 변경되면 기존 정규식 캐시가 무효화되므로 캐시를 비운다.
    pub fn rules_mut(&mut self) -> &mut Vec<HighlightRule> {
        self.cache.clear();
        &mut self.rules
    }

    /// 활성 규칙 중 가장 우선순위가 높은 매칭 결과의 배경색을 로그 라인에 적용한다.
    pub fn apply(&mut self, line: &mut LogLine) {
        if self.rules.iter().all(|r| !r.enabled) {
            return;
        }

        // (priority, color) — 현재까지 찾은 최고 우선순위 매칭 결과
        let mut best: Option<(u32, RgbaColor)> = None;

        for rule in &self.rules {
            if !rule.enabled {
                continue;
            }

            // 빈 패턴은 Regex::new("")가 panic을 일으키므로 건너뜀
            if rule.pattern.is_empty() {
                continue;
            }

            let re = self
                .cache
                .entry(rule.pattern.clone())
                .or_insert_with(|| {
                    Regex::new(&rule.pattern).expect("invalid regex pattern")
                });

            if re.is_match(&line.content) {
                if let Some(bg) = rule.background {
                    let current = best.map_or(0, |(p, _)| p);
                    if rule.priority > current {
                        best = Some((rule.priority, bg));
                    }
                }
            }
        }

        if let Some((_, color)) = best {
            line.highlight = Some(color);
        }
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }
}
