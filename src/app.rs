use std::collections::VecDeque;

use eframe::egui::{self, Color32, ScrollArea, Ui, Vec2};
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::config;
use crate::highlight::HighlightEngine;
use crate::log_line::{LogLine, RgbaColor};
use crate::scanner::{FileScanner, LogScanner, MAX_LINES};

// 한 줄의 높이 (픽셀)
const LINE_HEIGHT: f32 = 18.0;
// 줄 번호 영역의 너비 (픽셀)
const LINE_NUMBER_WIDTH: f32 = 60.0;

// 로그 테일 애플리케이션의 메인 상태 구조체
pub struct TailApp {
    // Tokio 런타임 핸들 - 비동기 작업 실행에 사용
    handle: Handle,
    // 현재 열린 파일 경로
    file_path: String,
    // 표시할 로그 라인들 (최대 MAX_LINES 개)
    lines: VecDeque<LogLine>,
    // 파일 감시 스캐너 (파일이 열릴 때 Some)
    scanner: Option<FileScanner>,
    // 스캐너로부터 라인을 수신하는 채널
    line_rx: Option<UnboundedReceiver<LogLine>>,
    // 하이라이트 규칙 엔진
    highlight_engine: HighlightEngine,
    // 일시 정지 상태 플래그
    paused: bool,
    // 자동 스크롤 활성화 여부
    auto_scroll: bool,
    // 설정 창 표시 여부
    show_settings: bool,
    // 선택된 로그 라인의 인덱스 목록 (정렬된 상태 유지)
    selected_lines: Vec<usize>,
    // Shift+click 범위 선택을 위한 앵커 인덱스
    selection_anchor: Option<usize>,
}

impl TailApp {
    // 새로운 TailApp 인스턴스 생성
    pub fn new(handle: Handle) -> Self {
        // 저장된 설정이 있으면 불러오고, 없으면 기본 규칙 사용
        let saved = config::load_rules();
        let highlight_engine = if saved.is_empty() {
            HighlightEngine::with_defaults()
        } else {
            HighlightEngine::new(saved)
        };

        Self {
            handle,
            file_path: String::new(),
            lines: VecDeque::with_capacity(MAX_LINES),
            scanner: None,
            line_rx: None,
            highlight_engine,
            paused: false,
            auto_scroll: true,
            show_settings: false,
            selected_lines: Vec::new(),
            selection_anchor: None,
        }
    }

    // 지정된 경로의 파일을 열고 감시 시작
    fn open_file(&mut self, path: &str) {
        if path.is_empty() {
            return;
        }

        // 기존 스캐너가 있으면 중지
        if let Some(mut old) = self.scanner.take() {
            old.stop_sync();
        }

        // 상태 초기화 후 새 파일 열기
        self.lines.clear();
        self.selected_lines.clear();
        self.selection_anchor = None;
        self.file_path = path.to_string();

        // 새 스캐너 생성 및 파일 감시 시작
        let mut scanner = FileScanner::new();
        let rx = self.handle.block_on(scanner.watch(path.into()));
        self.scanner = Some(scanner);
        self.line_rx = Some(rx);
    }

    // 스캐너로부터 새 로그 라인 수신 및 처리
    fn process_incoming(&mut self) {
        let Some(rx) = &mut self.line_rx else { return };
        if self.paused {
            return;
        }

        // 수신 가능한 모든 라인을 처리
        while let Ok(line) = rx.try_recv() {
            let mut line = line;
            self.highlight_engine.apply(&mut line);
            self.lines.push_back(line);

            // 최대 라인 수 제한 - 오래된 라인 제거
            if self.lines.len() > MAX_LINES {
                self.lines.pop_front();
            }
        }
    }

    // 상단 툴바 UI 렌더링
    fn draw_toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let mut open_path = self.file_path.clone();
            ui.label("File:");
            // 버튼들이 항상 보이도록 TextEdit 너비를 제한
            let avail = ui.available_width();
            let edit_width = (avail - 320.0).max(120.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut open_path)
                    .hint_text("Enter log file path...")
                    .desired_width(edit_width),
            );

            if resp.changed() {
                self.file_path = open_path;
            }

            // 파일 열기 버튼
            if ui.button("Open").clicked() {
                let path = self.file_path.clone();
                self.open_file(&path);
            }

            ui.separator();

            // 일시정지/재개 버튼
            let pause_label = if self.paused { "Resume" } else { "Pause" };
            if ui.button(pause_label).clicked() {
                self.paused = !self.paused;
            }

            // 로그 지우기 버튼
            if ui.button("Clear").clicked() {
                self.lines.clear();
            }

            // 선택된 로그 복사 버튼
            if !self.selected_lines.is_empty() {
                if ui.button(format!("Copy ({})", self.selected_lines.len())).clicked() {
                    let text = self.copy_selected_text();
                    ui.output_mut(|o| {
                        o.commands.push(egui::output::OutputCommand::CopyText(text));
                    });
                }
            }

            // 설정 창 토글 버튼
            let settings_btn = egui::Button::new("Settings")
                .fill(if self.show_settings {
                    ui.style().visuals.selection.bg_fill
                } else {
                    ui.style().visuals.widgets.inactive.bg_fill
                });
            if ui.add(settings_btn).clicked() {
                self.show_settings = !self.show_settings;
            }
        });
    }

    // 중앙 로그 뷰어 UI 렌더링
    fn draw_log_view(&mut self, ui: &mut Ui) {
        let total_lines = self.lines.len();
        if total_lines == 0 {
            ui.centered_and_justified(|ui| {
                ui.label("Drop a log file here or enter a path above.");
            });
            return;
        }

        let id = ui.next_auto_id();
        let sel_color = ui.style().visuals.selection.bg_fill;

        // 스크롤 영역 생성
        ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink(false)
            .stick_to_bottom(self.auto_scroll)
            .show_rows(ui, LINE_HEIGHT, total_lines, |ui, range| {
                let available_width = ui.available_width();

                // 현재 화면에 보이는 라인들만 렌더링 (가상화)
                for idx in range.clone() {
                    let row_y = (idx - range.start) as f32 * LINE_HEIGHT;
                    let row_rect = egui::Rect::from_min_size(
                        egui::pos2(0.0, row_y),
                        Vec2::new(available_width, LINE_HEIGHT),
                    );

                    // 행 클릭 감지를 위한 인터랙션 영역 할당
                    let response = ui.allocate_rect(row_rect, egui::Sense::click());

                    // 우클릭 → 컨텍스트 메뉴 (선택된 행 복사)
                    response.context_menu(|ui| {
                        if ui.button("Copy").clicked() {
                            let text = self.copy_selected_text();
                            ui.output_mut(|o| {
                                o.commands.push(egui::output::OutputCommand::CopyText(text));
                            });
                            ui.close_menu();
                        }
                    });

                    // Shift+click / Ctrl+click / 일반 클릭 처리
                    if response.clicked() {
                        let modifiers = ui.ctx().input(|i| i.modifiers);
                        if modifiers.shift {
                            // 범위 선택: anchor부터 clicked까지
                            if let Some(anchor) = self.selection_anchor {
                                let (start, end) = if anchor <= idx {
                                    (anchor, idx)
                                } else {
                                    (idx, anchor)
                                };
                                if modifiers.ctrl || modifiers.command {
                                    // Ctrl+Shift+click: 기존 선택 유지하며 범위 추가
                                    for i in start..=end {
                                        if !self.selected_lines.contains(&i) {
                                            self.selected_lines.push(i);
                                        }
                                    }
                                } else {
                                    // Shift+click: 해당 범위만 선택
                                    self.selected_lines = (start..=end).collect();
                                }
                                self.selected_lines.sort();
                            } else {
                                // anchor가 없으면 단일 선택
                                self.selected_lines = vec![idx];
                                self.selection_anchor = Some(idx);
                            }
                        } else if modifiers.ctrl || modifiers.command {
                            // Ctrl+click: 토글 선택
                            if let Some(pos) = self.selected_lines.iter().position(|&x| x == idx) {
                                self.selected_lines.remove(pos);
                            } else {
                                self.selected_lines.push(idx);
                                self.selected_lines.sort();
                            }
                            self.selection_anchor = Some(idx);
                        } else {
                            // 일반 클릭: 단일 선택
                            self.selected_lines = vec![idx];
                            self.selection_anchor = Some(idx);
                        }
                    }

                    if let Some(line) = self.lines.get(idx) {
                        // 선택된 행 하이라이트 (가장 아래 레이어)
                        if self.selected_lines.contains(&idx) {
                            ui.painter().rect_filled(row_rect, 0.0, sel_color);
                        }

                        // 하이라이트 규칙 배경 그리기
                        if let Some(bg) = line.highlight {
                            ui.painter().rect_filled(row_rect, 0.0, bg);
                        }

                        // 줄 번호 그리기
                        ui.painter().text(
                            egui::pos2(4.0, row_y + 1.0),
                            egui::Align2::LEFT_TOP,
                            format!("{:>5}", line.line_number),
                            egui::FontId::monospace(14.0),
                            Color32::GRAY,
                        );

                        // 로그 내용 그리기
                        ui.painter().text(
                            egui::pos2(LINE_NUMBER_WIDTH + 4.0, row_y + 1.0),
                            egui::Align2::LEFT_TOP,
                            &line.content,
                            egui::FontId::monospace(14.0),
                            Color32::WHITE,
                        );
                    }
                }
            });
    }

    // 선택된 로그 라인의 내용을 줄바꿈으로 연결하여 반환한다.
    fn copy_selected_text(&self) -> String {
        self.selected_lines
            .iter()
            .filter_map(|&idx| self.lines.get(idx))
            .map(|line| line.content.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    // 하이라이트 규칙 설정 창 렌더링
    fn draw_settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }

        egui::Window::new("Highlight Rules")
            .open(&mut self.show_settings)
            .resizable(true)
            .default_size([500.0, 400.0])
            .show(ctx, |ui| {
                ui.label("Configure regex-based highlight rules:");
                ui.separator();

                let rules = self.highlight_engine.rules_mut();
                let mut remove_idx: Option<usize> = None;
                let mut needs_save = false;

                // 각 규칙 편집 UI
                for (i, rule) in rules.iter_mut().enumerate() {
                    let mut changed = false;
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut rule.enabled, "");
                            ui.add(
                                egui::TextEdit::singleline(&mut rule.name)
                                    .desired_width(150.0),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("X").clicked() {
                                    remove_idx = Some(i);
                                }
                            });
                        });

                        // 정규식 패턴 입력
                        ui.horizontal(|ui| {
                            ui.label("Pattern:");
                            ui.add(
                                egui::TextEdit::singleline(&mut rule.pattern)
                                    .desired_width(f32::INFINITY),
                            );
                        });

                        ui.horizontal(|ui| {
                            ui.label("Bg:");
                            let mut r = rule.background.map_or(0, |c| c.r);
                            let mut g = rule.background.map_or(0, |c| c.g);
                            let mut b = rule.background.map_or(0, |c| c.b);
                            ui.label("R");
                            changed |= ui
                                .add(egui::Slider::new(&mut r, 0..=255))
                                .changed();
                            ui.label("G");
                            changed |= ui
                                .add(egui::Slider::new(&mut g, 0..=255))
                                .changed();
                            ui.label("B");
                            changed |= ui
                                .add(egui::Slider::new(&mut b, 0..=255))
                                .changed();
                            if changed {
                                rule.background = Some(RgbaColor::with_alpha(r, g, b, 0.25));
                            }
                            if let Some(c) = rule.background {
                                let preview_color = egui::Color32::from_rgba_premultiplied(
                                    c.r, c.g, c.b, (c.a * 255.0) as u8,
                                );
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(24.0, 20.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(rect, 3.0, preview_color);
                                ui.painter().rect_stroke(rect, 3.0, egui::Stroke::new(1.0, egui::Color32::GRAY), egui::StrokeKind::Middle);
                            } else {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(24.0, 20.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_stroke(rect, 3.0, egui::Stroke::new(1.0, egui::Color32::DARK_GRAY), egui::StrokeKind::Middle);
                            }
                            ui.label("Priority:");
                            ui.add(egui::Slider::new(&mut rule.priority, 0..=255));
                        });
                    });
                    if changed {
                        needs_save = true;
                    }
                }

                // 규칙 삭제
                if let Some(idx) = remove_idx {
                    rules.remove(idx);
                    needs_save = true;
                }

                ui.separator();

                // 새 규칙 추가 버튼
                if ui.button("+ Add Rule").clicked() {
                    rules.push(crate::log_line::HighlightRule::new(
                        format!("Rule {}", rules.len() + 1),
                        String::new(),
                    ));
                    needs_save = true;
                }

                if needs_save {
                    config::save_rules(rules);
                }
            });
    }
}

// 앱 종료 시 스캐너 정리 및 설정 저장
impl Drop for TailApp {
    fn drop(&mut self) {
        config::save_rules(self.highlight_engine.rules());
        if let Some(mut scanner) = self.scanner.take() {
            scanner.stop_sync();
        }
    }
}

// eframe 앱 트레잇 구현
impl eframe::App for TailApp {
    // 매 프레임마다 호출되는 업데이트 함수
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 새 로그 라인 수신
        self.process_incoming();

        // 파일 드롭 처리
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(file) = dropped.first() {
            if let Some(path) = &file.path {
                self.open_file(path.to_str().unwrap_or(""));
            }
        }

        // Alt+C: 선택된 로그 라인을 클립보드로 복사
        // (Ctrl+C는 Windows 시스템이 가로채서 egui에 전달되지 않음)
        let alt_c = ctx.input(|i| {
            i.key_down(egui::Key::C) && i.modifiers.alt
        });
        if alt_c && !self.selected_lines.is_empty() {
            let text = self.copy_selected_text();
            ctx.output_mut(|o| {
                o.commands.push(egui::output::OutputCommand::CopyText(text));
            });
        }

        // 파일이 열려 있으면 다음 프레임 요청 (약 60fps)
        if self.line_rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }

        // 상단 툴바 패널
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            self.draw_toolbar(ui);
        });

        // 중앙 로그 뷰어 패널
        egui::CentralPanel::default()
            .frame(egui::Frame::dark_canvas(&ctx.style()))
            .show(ctx, |ui| {
                self.draw_log_view(ui);
            });

        // 하단 상태 표시줄 패널
        egui::TopBottomPanel::bottom("status_bar")
            .min_height(20.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("{} lines", self.lines.len()));
                    if self.paused {
                        ui.label(egui::RichText::new("[PAUSED]").color(Color32::RED));
                    }
                    // 복사 단축키 안내
                    if !self.selected_lines.is_empty() {
                        let hint = format!("[Alt+C to copy]");
                        ui.label(egui::RichText::new(hint).color(Color32::DARK_GRAY));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.file_path.is_empty() {
                            ui.label("No file open");
                        } else {
                            ui.label(&self.file_path);
                        }
                    });
                });
            });

        // 설정 창 (조건부 렌더링)
        self.draw_settings_window(ctx);
    }
}
