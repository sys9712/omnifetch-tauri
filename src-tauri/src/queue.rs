use chrono::Utc;
#[cfg(desktop)]
use std::collections::HashMap;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Runtime};

#[cfg(desktop)]
use tauri_plugin_notification::NotificationExt;
#[cfg(mobile)]
use tauri_plugin_omnifetch_android::OmnifetchAndroidExt;

#[cfg(desktop)]
use crate::binary_manager;
use crate::db::AppDatabase;
use crate::debug_log::DebugLogService;
use crate::engine::ytdlp_archive_path;
use crate::error_mapper::{classify_error, AppErrorCode};
use crate::models::{DownloadRequest, DownloadStatus, DownloadTask};
use crate::threads_extractor::{extract_threads_media, is_threads_url};
#[cfg(desktop)]
use crate::ytdlp_args::{build_download_args, parse_output_line, ParsedOutputEvent};
#[cfg(mobile)]
use crate::ytdlp_args::build_download_args;

const MAX_TASK_LOG_LINES: usize = 120;

pub struct QueueState {
    pub tasks: Vec<DownloadTask>,
    pub max_concurrent: usize,
    pub notifications_enabled: bool,
    pub running_ids: HashSet<String>,
    pub pausing_ids: HashSet<String>,
    pub canceled_ids: HashSet<String>,
    #[cfg(desktop)]
    pub active_pids: HashMap<String, u32>,
}

#[derive(Clone)]
pub struct DownloadQueueManager {
    pub state: Arc<Mutex<QueueState>>,
    pub db: Arc<AppDatabase>,
    pub logger: DebugLogService,
    pub app_data_dir: PathBuf,
}

impl DownloadQueueManager {
    pub fn new(db: Arc<AppDatabase>, logger: DebugLogService, app_data_dir: PathBuf) -> Self {
        let initial_tasks = db
            .load_tasks()
            .unwrap_or_default()
            .into_iter()
            .map(|mut t| {
                if matches!(
                    t.status,
                    DownloadStatus::Fetching
                        | DownloadStatus::Downloading
                        | DownloadStatus::PostProcessing
                ) {
                    t.status = DownloadStatus::Paused;
                }
                t
            })
            .collect();

        Self {
            state: Arc::new(Mutex::new(QueueState {
                tasks: initial_tasks,
                max_concurrent: 2,
                notifications_enabled: true,
                running_ids: HashSet::new(),
                pausing_ids: HashSet::new(),
                canceled_ids: HashSet::new(),
                #[cfg(desktop)]
                active_pids: HashMap::new(),
            })),
            db,
            logger,
            app_data_dir,
        }
    }

    pub fn update_preferences(&self, max_concurrent: u8, notifications_enabled: bool) {
        if let Ok(mut g) = self.state.lock() {
            g.max_concurrent = (max_concurrent as usize).clamp(1, 5);
            g.notifications_enabled = notifications_enabled;
        }
    }

    pub fn list_tasks(&self) -> Vec<DownloadTask> {
        self.state
            .lock()
            .map(|g| g.tasks.clone())
            .unwrap_or_default()
    }

    pub fn enqueue_many<R: Runtime>(&self, app: &AppHandle<R>, requests: Vec<DownloadRequest>) -> Vec<DownloadTask> {
        let now = Utc::now().timestamp_millis();
        let mut created = Vec::new();
        if let Ok(mut g) = self.state.lock() {
            for (idx, req) in requests.into_iter().enumerate() {
                let task = DownloadTask {
                    id: uuid::Uuid::new_v4().to_string(),
                    request: req,
                    status: DownloadStatus::Queued,
                    progress: 0.0,
                    downloaded_bytes: None,
                    total_bytes: None,
                    speed_text: None,
                    eta_text: None,
                    output_path: None,
                    error_code: None,
                    error_detail: None,
                    logs: vec![],
                    created_at: now + idx as i64,
                    updated_at: now + idx as i64,
                };
                let _ = self.db.upsert_task(&task);
                g.tasks.insert(0, task.clone());
                created.push(task);
            }
        }
        self.emit_tasks(app);
        self.schedule_next(app);
        created
    }

    pub fn pause_task<R: Runtime>(&self, app: &AppHandle<R>, task_id: &str) {
        #[cfg(desktop)]
        let pid_to_kill: Option<u32>;
        #[cfg(not(desktop))]
        let pid_to_kill: Option<u32> = None;

        if let Ok(mut g) = self.state.lock() {
            g.pausing_ids.insert(task_id.to_string());
            g.running_ids.remove(task_id);
            #[cfg(desktop)]
            {
                pid_to_kill = g.active_pids.remove(task_id);
            }
            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                t.status = DownloadStatus::Paused;
                t.speed_text = None;
                t.eta_text = None;
                t.updated_at = Utc::now().timestamp_millis();
                let _ = self.db.upsert_task(t);
            }
        } else {
            #[cfg(desktop)]
            {
                pid_to_kill = None;
            }
        }

        self.terminate_backend_process(app, task_id, pid_to_kill);
        self.emit_tasks(app);
        self.schedule_next(app);
    }

    #[cfg(desktop)]
    pub fn pause_all<R: Runtime>(&self, app: &AppHandle<R>) {
        let active_ids: Vec<String> = self
            .state
            .lock()
            .map(|g| {
                g.tasks
                    .iter()
                    .filter(|t| {
                        matches!(
                            t.status,
                            DownloadStatus::Queued
                                | DownloadStatus::Fetching
                                | DownloadStatus::Downloading
                        )
                    })
                    .map(|t| t.id.clone())
                    .collect()
            })
            .unwrap_or_default();

        for id in active_ids {
            self.pause_task(app, &id);
        }
    }

    pub fn resume_task<R: Runtime>(&self, app: &AppHandle<R>, task_id: &str) {
        if let Ok(mut g) = self.state.lock() {
            g.pausing_ids.remove(task_id);
            g.canceled_ids.remove(task_id);
            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                t.status = DownloadStatus::Queued;
                t.error_code = None;
                t.error_detail = None;
                t.updated_at = Utc::now().timestamp_millis();
                let _ = self.db.upsert_task(t);
            }
        }
        self.emit_tasks(app);
        self.schedule_next(app);
    }

    pub fn cancel_task<R: Runtime>(&self, app: &AppHandle<R>, task_id: &str) {
        #[cfg(desktop)]
        let pid_to_kill: Option<u32>;
        #[cfg(not(desktop))]
        let pid_to_kill: Option<u32> = None;

        if let Ok(mut g) = self.state.lock() {
            g.canceled_ids.insert(task_id.to_string());
            g.running_ids.remove(task_id);
            #[cfg(desktop)]
            {
                pid_to_kill = g.active_pids.remove(task_id);
            }
            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                t.status = DownloadStatus::Canceled;
                t.speed_text = None;
                t.eta_text = None;
                t.updated_at = Utc::now().timestamp_millis();
                let _ = self.db.upsert_task(t);
            }
        } else {
            #[cfg(desktop)]
            {
                pid_to_kill = None;
            }
        }

        self.terminate_backend_process(app, task_id, pid_to_kill);
        self.emit_tasks(app);
        self.schedule_next(app);
    }

    pub fn remove_task<R: Runtime>(&self, app: &AppHandle<R>, task_id: &str) {
        self.cancel_task(app, task_id);
        if let Ok(mut g) = self.state.lock() {
            g.tasks.retain(|t| t.id != task_id);
        }
        let _ = self.db.delete_task(task_id);
        self.emit_tasks(app);
    }

    pub fn clear_history<R: Runtime>(&self, app: &AppHandle<R>) {
        let mut removed_ids = Vec::new();
        if let Ok(mut g) = self.state.lock() {
            g.tasks.retain(|t| {
                let remove = matches!(t.status, DownloadStatus::Completed | DownloadStatus::Canceled);
                if remove {
                    removed_ids.push(t.id.clone());
                }
                !remove
            });
        }
        let _ = self.db.clear_completed_history(&removed_ids);
        self.emit_tasks(app);
    }

    /// 清除佇列分頁中已失敗或已取消的任務項目，同時保留所有已完成歷史紀錄。
    ///
    /// 用途說明：由於 QueuePage 僅呈現非 `Completed` 的任務，此功能讓使用者可一鍵清掉錯誤殘留項目。
    /// 設計思路：僅篩選 `Failed` 與 `Canceled` 狀態刪除，絕不影響 HistoryPage 所顯示的完成紀錄。
    /// 使用方式：由 `clear_finished_queue` Tauri 指令呼叫並自動廣播更新至前端。
    pub fn clear_finished_queue<R: Runtime>(&self, app: &AppHandle<R>) {
        let mut removed_ids = Vec::new();
        if let Ok(mut g) = self.state.lock() {
            g.tasks.retain(|t| {
                let remove = matches!(t.status, DownloadStatus::Failed | DownloadStatus::Canceled);
                if remove {
                    removed_ids.push(t.id.clone());
                }
                !remove
            });
        }
        if !removed_ids.is_empty() {
            let _ = self.db.delete_tasks_by_ids(&removed_ids);
            self.emit_tasks(app);
        }
    }

    pub fn schedule_next<R: Runtime>(&self, app: &AppHandle<R>) {
        let to_start: Vec<DownloadTask> = {
            let Ok(mut g) = self.state.lock() else {
                return;
            };
            let mut picked = Vec::new();
            while g.running_ids.len() < g.max_concurrent {
                // FIFO from queued tasks (tasks are stored newest-first)
                let next_idx = g
                    .tasks
                    .iter()
                    .rposition(|t| t.status == DownloadStatus::Queued);
                let Some(idx) = next_idx else {
                    break;
                };
                let task_id = g.tasks[idx].id.clone();
                // Explicitly clear pause/cancel flags before launching so resumed tasks receive progress
                g.pausing_ids.remove(&task_id);
                g.canceled_ids.remove(&task_id);
                g.running_ids.insert(task_id.clone());
                g.tasks[idx].status = DownloadStatus::Fetching;
                g.tasks[idx].error_code = None;
                g.tasks[idx].error_detail = None;
                g.tasks[idx].updated_at = Utc::now().timestamp_millis();
                let task_clone = g.tasks[idx].clone();
                let _ = self.db.upsert_task(&task_clone);
                picked.push(task_clone);
            }
            picked
        };

        if !to_start.is_empty() {
            self.emit_tasks(app);
        }

        for task in to_start {
            let mgr = self.clone();
            let app_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                mgr.execute_task(&app_handle, task).await;
            });
        }
    }

    async fn execute_task<R: Runtime>(&self, app: &AppHandle<R>, mut task: DownloadTask) {
        let task_id = task.id.clone();

        // Resolve Threads direct CDN URL if needed before calling yt-dlp
        if is_threads_url(&task.request.url) {
            self.append_log(app, &task_id, "[Threads] Resolving media URL...");
            match extract_threads_media(
                &task.request.url,
                task.request.cookies_file.as_deref(),
                task.request.proxy_url.as_deref(),
                &self.logger,
            )
            .await
            {
                Ok(info) => {
                    let resolved_url = if info.is_playlist && !info.entries.is_empty() {
                        info.entries[0].url.clone()
                    } else {
                        info.url.clone()
                    };
                    task.request.url = resolved_url;
                    if task.request.title == info.url || task.request.title.starts_with("http") {
                        task.request.title = info.title.clone();
                        self.update_task_fields(app, &task_id, |t| {
                            t.request.title = info.title.clone();
                            t.request.thumbnail_url = t.request.thumbnail_url.clone().or(info.thumbnail_url.clone());
                        });
                    }
                    task.request.format_id = None;
                    task.request.audio_format_id = None;
                }
                Err(e) => {
                    if e.code == AppErrorCode::RateLimited && task.request.cookies_from_browser.is_none() {
                        self.finish_failed(app, &task_id, e.code, e.raw_message);
                        return;
                    }
                    self.append_log(
                        app,
                        &task_id,
                        &format!("[Threads] Fallback to yt-dlp ({})", e.raw_message),
                    );
                }
            }
        }

        #[cfg(desktop)]
        self.execute_desktop(app, task).await;

        #[cfg(mobile)]
        self.execute_mobile(app, task).await;
    }

    #[cfg(desktop)]
    async fn execute_desktop<R: Runtime>(&self, app: &AppHandle<R>, task: DownloadTask) {
        use tokio::io::{AsyncBufReadExt, BufReader};

        let task_id = task.id.clone();
        let Some(ytdlp_path) = binary_manager::resolve_ytdlp_path(&self.app_data_dir) else {
            self.finish_failed(
                app,
                &task_id,
                AppErrorCode::BinaryMissing,
                "yt-dlp binary not found".into(),
            );
            return;
        };

        let _ = fs::create_dir_all(&task.request.output_dir);
        let ffmpeg_loc = binary_manager::resolve_ffmpeg_location(&self.app_data_dir)
            .map(|p| p.to_string_lossy().into_owned());
        let archive = ytdlp_archive_path(&self.app_data_dir);
        let args = build_download_args(&task.request, ffmpeg_loc.as_deref(), Some(&archive));

        let mut cmd = tokio::process::Command::new(ytdlp_path);
        cmd.args(&args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            cmd.creation_flags(0x08000000);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.finish_failed(app, &task_id, AppErrorCode::BinaryMissing, e.to_string());
                return;
            }
        };

        if let Some(pid) = child.id() {
            if let Ok(mut g) = self.state.lock() {
                g.active_pids.insert(task_id.clone(), pid);
            }
        }

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let stderr_buf = Arc::new(Mutex::new(Vec::<String>::new()));

        let stderr_handle = stderr.map(|err| {
            let mgr = self.clone();
            let app_c = app.clone();
            let tid = task_id.clone();
            let buf = stderr_buf.clone();
            tauri::async_runtime::spawn(async move {
                let mut reader = BufReader::new(err).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() {
                        if let Ok(mut b) = buf.lock() {
                            b.push(trimmed.clone());
                        }
                        mgr.append_log(&app_c, &tid, &trimmed);
                    }
                }
            })
        });

        let mut completed_path: Option<String> = None;
        if let Some(out) = stdout {
            let mut reader = BufReader::new(out).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if self.is_paused_or_canceled(&task_id) {
                    continue;
                }
                if let Some(ev) = parse_output_line(&line) {
                    match ev {
                        ParsedOutputEvent::Progress {
                            progress,
                            downloaded_bytes,
                            total_bytes,
                            speed_text,
                            eta_text,
                        } => {
                            self.update_task_fields(app, &task_id, |t| {
                                t.status = DownloadStatus::Downloading;
                                t.progress = progress;
                                t.downloaded_bytes = downloaded_bytes;
                                t.total_bytes = total_bytes;
                                t.speed_text = speed_text.clone();
                                t.eta_text = eta_text.clone();
                            });
                        }
                        ParsedOutputEvent::PostProcessing { raw_log_line } => {
                            self.update_task_fields(app, &task_id, |t| {
                                t.status = DownloadStatus::PostProcessing;
                                t.progress = 0.99;
                                if let Some(l) = &raw_log_line {
                                    Self::push_log_line(&mut t.logs, l);
                                }
                            });
                        }
                        ParsedOutputEvent::Completed { output_path } => {
                            completed_path = Some(output_path);
                        }
                        ParsedOutputEvent::Log { raw_log_line } => {
                            self.append_log(app, &task_id, &raw_log_line);
                        }
                    }
                }
            }
        }

        let status = child.wait().await;
        if let Some(h) = stderr_handle {
            let _ = h.await;
        }
        if let Ok(mut g) = self.state.lock() {
            g.active_pids.remove(&task_id);
        }

        if self.is_paused_or_canceled(&task_id) {
            if let Ok(mut g) = self.state.lock() {
                g.running_ids.remove(&task_id);
                g.pausing_ids.remove(&task_id);
                g.canceled_ids.remove(&task_id);
            }
            self.emit_tasks(app);
            self.schedule_next(app);
            return;
        }

        match status {
            Ok(s) if s.success() => {
                self.finish_completed(app, &task_id, completed_path);
            }
            Ok(s) => {
                let detail = stderr_buf
                    .lock()
                    .map(|b| b.join("\n"))
                    .unwrap_or_default();
                let msg = if detail.is_empty() {
                    format!("yt-dlp exited with code {:?}", s.code())
                } else {
                    detail
                };
                self.finish_failed(app, &task_id, classify_error(&msg), msg);
            }
            Err(e) => {
                self.finish_failed(app, &task_id, AppErrorCode::Unknown, e.to_string());
            }
        }
    }

    #[cfg(mobile)]
    async fn execute_mobile<R: Runtime>(&self, app: &AppHandle<R>, task: DownloadTask) {
        let task_id = task.id.clone();
        let _ = fs::create_dir_all(&task.request.output_dir);
        let archive = ytdlp_archive_path(&self.app_data_dir);
        let args = build_download_args(&task.request, None, Some(&archive));
        let res = app.omnifetch_android().start_download(
            tauri_plugin_omnifetch_android::models::StartDownloadArgs {
                task_id: task_id.clone(),
                title: task.request.title.clone(),
                url: task.request.url.clone(),
                args,
            },
        );
        if let Err(e) = res {
            let msg = e.to_string();
            self.finish_failed(app, &task_id, classify_error(&msg), msg);
        }
    }

    pub fn handle_mobile_progress_event<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        payload: serde_json::Value,
    ) {
        let Some(task_id) = payload.get("taskId").and_then(|v| v.as_str()) else {
            return;
        };
        let event_type = payload
            .get("eventType")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        match event_type {
            "progress" => {
                let progress = payload
                    .get("progress")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let eta = payload
                    .get("eta")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let line = payload
                    .get("line")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                self.update_task_fields(app, task_id, |t| {
                    t.status = DownloadStatus::Downloading;
                    t.progress = progress;
                    t.eta_text = eta.clone();
                    if let Some(l) = &line {
                        Self::push_log_line(&mut t.logs, l);
                    }
                });
            }
            "completed" => {
                let path = payload
                    .get("outputPath")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                self.finish_completed(app, task_id, path);
            }
            "canceled" => {
                if let Ok(mut g) = self.state.lock() {
                    g.running_ids.remove(task_id);
                    g.pausing_ids.remove(task_id);
                    g.canceled_ids.remove(task_id);
                }
                self.emit_tasks(app);
                self.schedule_next(app);
            }
            "failed" => {
                let err = payload
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Download failed")
                    .to_string();
                self.finish_failed(app, task_id, classify_error(&err), err);
            }
            _ => {}
        }
    }

    fn finish_completed<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        task_id: &str,
        output_path: Option<String>,
    ) {
        let mut title = String::new();
        let mut notify = false;

        if let Ok(mut g) = self.state.lock() {
            g.running_ids.remove(task_id);
            g.pausing_ids.remove(task_id);
            g.canceled_ids.remove(task_id);
            notify = g.notifications_enabled;

            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                t.status = DownloadStatus::Completed;
                t.progress = 1.0;
                t.speed_text = None;
                t.eta_text = None;
                // 下載成功時務必清除先前重試留下的錯誤狀態，避免完成項目仍顯示錯誤訊息
                t.error_code = None;
                t.error_detail = None;
                t.output_path = output_path;
                t.updated_at = Utc::now().timestamp_millis();
                title = t.request.title.clone();
                let _ = self.db.upsert_task(t);
                let _ = self.db.record_archive(&t.request.url, &title, t.updated_at);
            }
        }

        if notify && !title.is_empty() {
            self.send_notification(app, "萬象流影", &format!("下載完成：{title}"));
        }
        self.emit_tasks(app);
        self.schedule_next(app);

        // 若排程下一批後已無任何進行中或排隊中的任務，發送全域事件供自動開啟下載資料夾使用
        let all_idle = self
            .state
            .lock()
            .map(|g| {
                g.running_ids.is_empty()
                    && !g.tasks.iter().any(|t| {
                        matches!(
                            t.status,
                            DownloadStatus::Queued
                                | DownloadStatus::Fetching
                                | DownloadStatus::Downloading
                                | DownloadStatus::PostProcessing
                        )
                    })
            })
            .unwrap_or(false);
        if all_idle {
            let _ = app.emit("all-downloads-completed", ());
        }
    }

    fn finish_failed<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        task_id: &str,
        code: AppErrorCode,
        detail: String,
    ) {
        let mut title = String::new();
        let mut notify = false;

        if let Ok(mut g) = self.state.lock() {
            g.running_ids.remove(task_id);
            g.pausing_ids.remove(task_id);
            g.canceled_ids.remove(task_id);
            notify = g.notifications_enabled;

            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                t.status = DownloadStatus::Failed;
                t.speed_text = None;
                t.eta_text = None;
                t.error_code = Some(code);
                t.error_detail = Some(detail);
                t.updated_at = Utc::now().timestamp_millis();
                title = t.request.title.clone();
                let _ = self.db.upsert_task(t);
            }
        }

        if notify && !title.is_empty() {
            self.send_notification(app, "萬象流影", &format!("下載失敗：{title}"));
        }
        self.emit_tasks(app);
        self.schedule_next(app);
    }

    #[cfg(desktop)]
    fn is_paused_or_canceled(&self, task_id: &str) -> bool {
        self.state
            .lock()
            .map(|g| g.pausing_ids.contains(task_id) || g.canceled_ids.contains(task_id))
            .unwrap_or(false)
    }

    fn update_task_fields<R: Runtime, F: FnOnce(&mut DownloadTask)>(
        &self,
        app: &AppHandle<R>,
        task_id: &str,
        mutate: F,
    ) {
        if let Ok(mut g) = self.state.lock() {
            if let Some(t) = g.tasks.iter_mut().find(|t| t.id == task_id) {
                mutate(t);
                t.updated_at = Utc::now().timestamp_millis();
            }
        }
        self.emit_tasks(app);
    }

    fn append_log<R: Runtime>(&self, app: &AppHandle<R>, task_id: &str, line: &str) {
        self.update_task_fields(app, task_id, |t| {
            Self::push_log_line(&mut t.logs, line);
        });
    }

    fn push_log_line(logs: &mut Vec<String>, line: &str) {
        if logs.len() >= MAX_TASK_LOG_LINES {
            logs.remove(0);
        }
        logs.push(line.to_string());
    }

    fn terminate_backend_process<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        task_id: &str,
        pid: Option<u32>,
    ) {
        #[cfg(desktop)]
        {
            let _ = (app, task_id);
            if let Some(pid_val) = pid {
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("taskkill")
                        .args(["/PID", &pid_val.to_string(), "/T", "/F"])
                        .creation_flags(0x08000000)
                        .spawn();
                }
                #[cfg(not(target_os = "windows"))]
                {
                    let _ = std::process::Command::new("kill")
                        .args(["-TERM", &pid_val.to_string()])
                        .spawn();
                }
            }
        }
        #[cfg(mobile)]
        {
            let _ = pid;
            let _ = app.omnifetch_android().cancel_download(
                tauri_plugin_omnifetch_android::models::CancelDownloadArgs {
                    task_id: task_id.to_string(),
                },
            );
        }
    }

    fn send_notification<R: Runtime>(&self, app: &AppHandle<R>, title: &str, body: &str) {
        #[cfg(desktop)]
        {
            let _ = app.notification().builder().title(title).body(body).show();
        }
        #[cfg(mobile)]
        {
            let _ = app.omnifetch_android().show_status_notification(
                tauri_plugin_omnifetch_android::models::ShowNotificationArgs {
                    title: title.to_string(),
                    body: body.to_string(),
                },
            );
        }
    }

    fn emit_tasks<R: Runtime>(&self, app: &AppHandle<R>) {
        let snapshot = self.list_tasks();
        let _ = app.emit("tasks-updated", snapshot);
    }
}
