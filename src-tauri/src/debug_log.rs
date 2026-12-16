use chrono::Local;
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MAX_MEMORY_LINES: usize = 600;
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024; // 2 MB
const KEEP_ON_TRUNCATE: usize = 512 * 1024; // 512 KB

#[derive(Clone)]
pub struct DebugLogService {
    inner: Arc<Mutex<DebugLogInner>>,
}

struct DebugLogInner {
    enabled: bool,
    log_path: PathBuf,
    memory_lines: VecDeque<String>,
}

impl DebugLogService {
    pub fn new(app_data_dir: &Path) -> Self {
        let log_path = app_data_dir.join("logs").join("omnifetch_debug.log");
        Self {
            inner: Arc::new(Mutex::new(DebugLogInner {
                enabled: false,
                log_path,
                memory_lines: VecDeque::with_capacity(MAX_MEMORY_LINES),
            })),
        }
    }

    pub fn set_enabled(&self, value: bool) {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let changed = guard.enabled != value;
        guard.enabled = value;
        drop(guard);

        if changed && value {
            self.log(
                "DEBUG",
                &format!(
                    "Debug mode enabled (os={}, arch={})",
                    std::env::consts::OS,
                    std::env::consts::ARCH
                ),
            );
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.enabled)
            .unwrap_or(false)
    }

    pub fn get_log_path(&self) -> String {
        self.inner
            .lock()
            .map(|g| g.log_path.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "omnifetch_debug.log".to_string())
    }

    pub fn log(&self, tag: &str, message: &str) {
        if !self.is_enabled() {
            return;
        }
        self.log_diagnostic(tag, message);
    }

    pub fn log_diagnostic(&self, tag: &str, message: &str) {
        let line = Self::format_line(tag, message);
        let (should_write, log_path) = {
            let mut guard = match self.inner.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if guard.memory_lines.len() >= MAX_MEMORY_LINES {
                guard.memory_lines.pop_front();
            }
            guard.memory_lines.push_back(line.clone());
            (guard.enabled, guard.log_path.clone())
        };

        if should_write {
            Self::append_to_file(&log_path, &line);
        }
    }

    pub fn read_recent_logs(&self, max_chars: usize) -> String {
        let (log_path, memory_snapshot) = {
            let guard = match self.inner.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let joined = guard
                .memory_lines
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
            (guard.log_path.clone(), joined)
        };

        if let Ok(content) = fs::read_to_string(&log_path) {
            if !content.trim().is_empty() {
                if content.chars().count() <= max_chars {
                    return content;
                }
                let truncated: String = content
                    .chars()
                    .rev()
                    .take(max_chars)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                return format!("... (truncated) ...\n{truncated}");
            }
        }
        memory_snapshot
    }

    pub fn clear_logs(&self) -> Result<(), String> {
        let log_path = {
            let mut guard = self.inner.lock().map_err(|e| e.to_string())?;
            guard.memory_lines.clear();
            guard.log_path.clone()
        };
        if log_path.exists() {
            fs::write(&log_path, "").map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn export_to_dir(&self, target_dir: &str) -> Result<Option<String>, String> {
        if target_dir.trim().is_empty() {
            return Ok(None);
        }
        let content = self.read_recent_logs(200_000);
        if content.trim().is_empty() {
            return Ok(None);
        }
        let dir = Path::new(target_dir);
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let stamp = Local::now().format("%Y%m%d_%H%M%S");
        let out_path = dir.join(format!("omnifetch_debug_{stamp}.log"));
        fs::write(&out_path, content).map_err(|e| e.to_string())?;
        Ok(Some(out_path.to_string_lossy().into_owned()))
    }

    fn format_line(tag: &str, message: &str) -> String {
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let clean = message.replace("\r\n", "\n").trim_end().to_string();
        format!("[{ts}] [{tag}] {clean}")
    }

    fn append_to_file(path: &Path, line: &str) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(meta) = fs::metadata(path) {
            if meta.len() > MAX_FILE_BYTES {
                if let Ok(existing) = fs::read(path) {
                    let keep_from = existing.len().saturating_sub(KEEP_ON_TRUNCATE);
                    let tail = String::from_utf8_lossy(&existing[keep_from..]);
                    let _ = fs::write(path, format!("--- Log truncated ---\n{tail}"));
                }
            }
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_diagnostics_when_enabled_and_exports_cleanly() {
        let tmp = std::env::temp_dir().join(format!("omnifetch_log_test_{}", uuid::Uuid::new_v4()));
        let svc = DebugLogService::new(&tmp);
        svc.set_enabled(true);
        svc.log_diagnostic("THREADS", "dio RATE_LIMITED status=429");
        let content = svc.read_recent_logs(10_000);
        assert!(content.contains("dio RATE_LIMITED status=429"));
        let exported = svc.export_to_dir(tmp.to_string_lossy().as_ref()).unwrap();
        assert!(exported.is_some());
        let _ = fs::remove_dir_all(&tmp);
    }
}
