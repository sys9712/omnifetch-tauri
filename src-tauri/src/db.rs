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
                let mut parsed: AppSettings = serde_json::from_str(&json).map_err(|e| e.to_string())?;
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

    pub fn clear_completed_history(&self, ids: &[String]) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        for id in ids {
            conn.execute("DELETE FROM download_tasks WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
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
        AudioFormat, AudioStrategy, DownloadMode, DownloadRequest, DownloadStatus,
        FilenameTemplate, FolderOrgMode, VideoContainer,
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
}
