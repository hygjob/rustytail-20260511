use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::log_line::LogLine;

pub const MAX_LINES: usize = 50_000;

// Edition 2024: async fn in trait via stable RPITIT
pub trait LogScanner {
    async fn watch(&mut self, path: PathBuf) -> UnboundedReceiver<LogLine>;
    async fn stop(&mut self);
}

pub struct FileScanner {
    running: Arc<AtomicBool>,
}

impl FileScanner {
    pub fn new() -> Self {
        Self { running: Arc::new(AtomicBool::new(false)) }
    }

    pub fn stop_sync(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

/// 파일의 현재 위치(file_pos) 이후의 새 데이터를 읽어 채널로 전송한다.
/// 읽기에 성공하면 file_pos와 line_counter가 갱신된다.
fn read_new_data(
    watch_path: &PathBuf,
    file_pos: &mut u64,
    line_counter: &mut u64,
    file_tx: &tokio::sync::mpsc::UnboundedSender<LogLine>,
) -> Result<(), ()> {
    let mut file = std::fs::File::open(watch_path).map_err(|_| ())?;
    file.seek(SeekFrom::Start(*file_pos)).map_err(|_| ())?;
    let mut buf = String::new();
    file.read_to_string(&mut buf).map_err(|_| ())?;
    for line in buf.lines() {
        *line_counter += 1;
        file_tx
            .send(LogLine::new(*line_counter, line.to_string()))
            .map_err(|_| ())?;
    }
    if let Ok(meta) = std::fs::metadata(watch_path) {
        *file_pos = meta.len();
    }
    Ok(())
}

impl LogScanner for FileScanner {
    async fn watch(&mut self, path: PathBuf) -> UnboundedReceiver<LogLine> {
        let (tx, rx) = mpsc::unbounded_channel();
        self.running.store(true, Ordering::Relaxed);
        let running = self.running.clone();
        let file_tx = tx.clone();
        let watch_path = path.clone();

        tokio::task::spawn_blocking(move || {
            let mut file_pos =
                std::fs::metadata(&watch_path).map(|m| m.len()).unwrap_or(0);

            let mut line_counter: u64 = 0;

            if let Ok(content) = std::fs::read_to_string(&watch_path) {
                for line in content.lines() {
                    line_counter += 1;
                    if file_tx.send(LogLine::new(line_counter, line.to_string())).is_err() {
                        return;
                    }
                }
            }

            let (notify_tx, notify_rx) = std::sync::mpsc::channel::<notify::Result<notify::Event>>();
            let mut watcher = match RecommendedWatcher::new(notify_tx, Config::default()) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("[rustytail] failed to create watcher: {e}");
                    return;
                }
            };

            if let Err(e) = watcher.watch(&watch_path, RecursiveMode::NonRecursive) {
                eprintln!("[rustytail] failed to start watching: {e}");
                return;
            }

            // Re-read to catch any data written between initial read and watcher start
            if let Ok(meta) = std::fs::metadata(&watch_path) {
                let after_watch_len = meta.len();
                if after_watch_len > file_pos {
                    if let Ok(mut file) = std::fs::File::open(&watch_path) {
                        if file.seek(SeekFrom::Start(file_pos)).is_ok() {
                            let mut buf = String::new();
                            if file.read_to_string(&mut buf).is_ok() {
                                for line in buf.lines() {
                                    line_counter += 1;
                                    if file_tx
                                        .send(LogLine::new(line_counter, line.to_string()))
                                        .is_err()
                                    {
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    file_pos = after_watch_len;
                }
            }

            // Polling fallback: 버퍼링된 로그(write 후 flush되지 않은 상태)는
            // notify 이벤트가 발생하지 않으므로 주기적으로 파일 크기를 직접 확인한다.
            let poll_interval = std::time::Duration::from_millis(1000);
            let mut last_poll = std::time::Instant::now();

            while running.load(Ordering::Relaxed) {
                match notify_rx.recv_timeout(std::time::Duration::from_millis(250)) {
                    Ok(Ok(event)) => match event.kind {
                        EventKind::Modify(_) | EventKind::Create(_) => {
                            let meta = match std::fs::metadata(&watch_path) {
                                Ok(m) => m,
                                Err(_) => continue,
                            };
                            let new_len = meta.len();

                            if new_len < file_pos {
                                // File was truncated – reset
                                line_counter = 0;
                                file_pos = 0;
                            }

                            if new_len > file_pos {
                                if let Err(()) = read_new_data(
                                    &watch_path,
                                    &mut file_pos,
                                    &mut line_counter,
                                    &file_tx,
                                ) {
                                    return;
                                }
                            }
                        }
                        EventKind::Remove(_) => {
                            // File rotated/deleted – wait for a new file to appear
                            line_counter = 0;
                            file_pos = 0;
                        }
                        _ => {}
                    },
                    Ok(Err(_)) => continue,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        // notify 이벤트 없이도 주기적으로 파일을 확인하여
                        // 버퍼링된 상태에서 쌓인 로그를 읽어온다.
                        if last_poll.elapsed() >= poll_interval {
                            last_poll = std::time::Instant::now();
                            if let Ok(meta) = std::fs::metadata(&watch_path) {
                                let new_len = meta.len();
                                if new_len > file_pos {
                                    if read_new_data(
                                        &watch_path,
                                        &mut file_pos,
                                        &mut line_counter,
                                        &file_tx,
                                    )
                                    .is_err()
                                    {
                                        return;
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }

            let _ = watcher.unwatch(&watch_path);
        });

        rx
    }

    async fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}
