use rusqlite::{params, Connection, OptionalExtension};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use crate::models::{AppSettings, DownloadTask};

pub struct AppDatabase {
    conn: Mutex<Connection>,
}

impl AppDatabase {
    pub fn open(app_data_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(app_data_dir).map_err(|e| e.to_string())?;
        let db_path = app_data_dir.join("omnifetch.db");
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS download_tasks (
                id TEXT PRIMARY KEY,
                payload_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS download_archive (
                media_key TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                downloaded_at INTEGER NOT NULL
            );
            "#,
        )
        .map_err(|e| e.to_string())
    }

/// 將舊版設定 JSON 中的 `inAppWebView` 認證模式平滑遷移至對應平台預設值。
///
/// 用途說明：移除內建登入視窗功能後，確保既有使用者升級時不會因反序列化失敗而遺失設定。
/// 設計思路：桌面端自動切換為 `browserSync` 以便改用本機瀏覽器 Cookie；行動端則退回 `none`。
/// 使用方式：於 `load_settings` 反序列化 `AppSettings` 前先行呼叫轉換。
fn migrate_legacy_settings_json(raw_json: &str) -> String {
    let replacement = if cfg!(desktop) {
        "\"browserSync\""
    } else {
        "\"none\""
    };
    raw_json.replace("\"inAppWebView\"", replacement)
}

    pub fn load_settings(&self, default_download_dir: &str) -> Result<Option<AppSettings>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings_v2'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        match raw {
            Some(json) => {
                // 步驟 1：遷移舊版已移除的認證列舉值，避免新版 serde 解析失敗
                let migrated_json = Self::migrate_legacy_settings_json(&json);
                // 步驟 2：反序列化並補齊空下載資料夾預設路徑
                let mut parsed: AppSettings =
                    serde_json::from_str(&migrated_json).map_err(|e| e.to_string())?;
                if parsed.download_dir.trim().is_empty() {
                    parsed.download_dir = default_download_dir.to_string();
                }
                Ok(Some(parsed))
            }
            None => Ok(None),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings_v2', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn upsert_task(&self, task: &DownloadTask) -> Result<(), String> {
        let json = serde_json::to_string(task).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO download_tasks (id, payload_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET payload_json = excluded.payload_json, updated_at = excluded.updated_at",
            params![task.id, json, task.updated_at],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_tasks(&self) -> Result<Vec<DownloadTask>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT payload_json FROM download_tasks ORDER BY updated_at DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;

        let mut tasks = Vec::new();
        for raw in rows.flatten() {
            if let Ok(task) = serde_json::from_str::<DownloadTask>(&raw) {
                tasks.push(task);
            }
        }
        Ok(tasks)
    }

    pub fn delete_task(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM download_tasks WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 依任務 ID 清單批次自 SQLite 移除紀錄（同時支援歷史清除與佇列異常項目清理）。
    ///
    /// 用途說明：供 `clear_completed_history` 與佇列異常項目清除共用。
    /// 設計思路：逐筆刪除指定主鍵，避免超出 SQLite 單次參數數量上限。
    /// 使用方式：傳入經佇列鎖篩選後的任務 ID 陣列，失敗時回傳錯誤字串。
    pub fn delete_tasks_by_ids(&self, ids: &[String]) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        for id in ids {
            conn.execute("DELETE FROM download_tasks WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn clear_completed_history(&self, ids: &[String]) -> Result<(), String> {
        self.delete_tasks_by_ids(ids)
    }

    pub fn record_archive(&self, media_key: &str, title: &str, ts: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO download_archive (media_key, title, downloaded_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(media_key) DO UPDATE SET downloaded_at = excluded.downloaded_at",
            params![media_key, title, ts],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    #[cfg(test)]
    pub fn has_archive(&self, media_key: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM download_archive WHERE media_key = ?1",
                params![media_key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(exists.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        AudioFormat, AudioStrategy, AuthCookieMode, DownloadMode, DownloadRequest,
        DownloadStatus, FilenameTemplate, FolderOrgMode, VideoContainer,
    };

    #[test]
    fn persists_settings_tasks_and_archive() {
        let db = AppDatabase::in_memory().unwrap();
        assert!(!db.has_archive("yt:abc").unwrap());
        db.record_archive("yt:abc", "Sample", 123).unwrap();
        assert!(db.has_archive("yt:abc").unwrap());

        let req = DownloadRequest {
            url: "https://example.com".into(),
            title: "Test".into(),
            thumbnail_url: None,
            mode: DownloadMode::Video,
            output_dir: "/tmp".into(),
            format_id: None,
            audio_format_id: None,
            audio_strategy: AudioStrategy::Transcode,
            audio_bitrate_kbps: 192,
            video_container: VideoContainer::Mp4,
            audio_format: AudioFormat::Mp3,
            embed_thumbnail: true,
            embed_metadata: true,
            subtitle_langs: vec![],
            embed_subtitles: false,
            clip_start: None,
            clip_end: None,
            filename_template: FilenameTemplate::Title,
            folder_org_mode: FolderOrgMode::Flat,
            concurrent_fragments: 4,
            rate_limit: None,
            skip_duplicates: true,
            sponsor_block_categories: vec![],
            split_chapters: false,
            cookies_file: None,
            cookies_from_browser: None,
            proxy_url: None,
        };
        let task = DownloadTask {
            id: "t1".into(),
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
            created_at: 100,
            updated_at: 100,
        };
        db.upsert_task(&task).unwrap();
        let loaded = db.load_tasks().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "t1");
    }

    #[test]
    fn migrates_legacy_in_app_webview_settings() {
        let db = AppDatabase::in_memory().unwrap();
        let legacy_json = serde_json::json!({
            "downloadDir": "",
            "maxConcurrentDownloads": 2,
            "concurrentFragments": 4,
            "rateLimit": "",
            "defaultVideoContainer": "mp4",
            "defaultAudioFormat": "mp3",
            "filenameTemplate": "title",
            "folderOrgMode": "flat",
            "skipDuplicates": false,
            "authCookieMode": "inAppWebView",
            "browserSource": "chrome",
            "cookiesFilePath": "",
            "sessionCookiesCount": 12,
            "proxyUrl": "",
            "guiStyle": "proBlue",
            "themeMode": "system",
            "localeCode": null,
            "enableNotifications": true,
            "minimizeToTray": true,
            "clipboardAutoDetect": true,
            "autoCheckEngineUpdate": true,
            "debugMode": false
        })
        .to_string();

        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO settings (key, value) VALUES ('app_settings_v2', ?1)",
                params![legacy_json],
            )
            .unwrap();
        }

        let loaded = db.load_settings("/tmp/OmniFetch").unwrap().unwrap();
        assert_eq!(loaded.download_dir, "/tmp/OmniFetch");
        if cfg!(desktop) {
            assert_eq!(loaded.auth_cookie_mode, AuthCookieMode::BrowserSync);
        } else {
            assert_eq!(loaded.auth_cookie_mode, AuthCookieMode::None);
        }
        assert!(loaded.auto_sync_browser_cookies);
        assert!(!loaded.auto_open_folder_on_complete);
        assert_eq!(loaded.preferred_audio_bitrate_kbps, 192);
    }
}
