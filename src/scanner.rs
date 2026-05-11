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
                                let mut file = match std::fs::File::open(&watch_path) {
                                    Ok(f) => f,
                                    Err(_) => continue,
                                };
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
                                file_pos = new_len;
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
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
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
