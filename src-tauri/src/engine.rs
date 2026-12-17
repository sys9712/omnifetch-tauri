use std::path::Path;
use tauri::{AppHandle, Runtime};

#[cfg(mobile)]
use tauri_plugin_omnifetch_android::OmnifetchAndroidExt;

#[cfg(desktop)]
use crate::binary_manager;
use crate::debug_log::DebugLogService;
use crate::error_mapper::{classify_error, AppErrorCode, EngineError};
use crate::models::{EngineStatus, EngineUpdateResult, MediaInfo};
use crate::threads_extractor::{extract_threads_media, is_threads_url};
use crate::ytdlp_args::{build_metadata_args, parse_media_info_json};

pub fn ytdlp_archive_path(app_data_dir: &Path) -> String {
    app_data_dir
        .join("ytdlp_archive.txt")
        .to_string_lossy()
        .into_owned()
}

pub async fn get_engine_status<R: Runtime>(
    app: &AppHandle<R>,
    app_data_dir: &Path,
) -> EngineStatus {
    #[cfg(desktop)]
    {
        let _ = app;
        let dir = app_data_dir.to_path_buf();
        tokio::task::spawn_blocking(move || binary_manager::check_status_blocking(&dir))
            .await
            .unwrap_or_else(|e| EngineStatus {
                ready: false,
                version: "Error".into(),
                has_ffmpeg: false,
                error: Some(e.to_string()),
            })
    }
    #[cfg(mobile)]
    {
        let _ = app_data_dir;
        let plugin = app.omnifetch_android();
        match plugin.get_version() {
            Ok(v) => EngineStatus {
                ready: v.version != "Unknown",
                version: v.version,
                has_ffmpeg: true,
                error: None,
            },
            Err(e) => EngineStatus {
                ready: false,
                version: "Error".into(),
                has_ffmpeg: false,
                error: Some(e.to_string()),
            },
        }
    }
}

pub async fn setup_engine<R: Runtime>(
    app: &AppHandle<R>,
    app_data_dir: &Path,
) -> Result<EngineStatus, EngineError> {
    #[cfg(desktop)]
    {
        let _ = app;
        binary_manager::ensure_binaries_installed(app_data_dir).await
    }
    #[cfg(mobile)]
    {
        let _ = app_data_dir;
        let plugin = app.omnifetch_android();
        plugin
            .initialize()
            .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;
        let ver = plugin
            .get_version()
            .map(|r| r.version)
            .unwrap_or_else(|_| "Android".into());
        Ok(EngineStatus {
            ready: true,
            version: ver,
            has_ffmpeg: true,
            error: None,
        })
    }
}

pub async fn update_engine<R: Runtime>(
    app: &AppHandle<R>,
    app_data_dir: &Path,
    current_version: Option<&str>,
) -> Result<EngineUpdateResult, EngineError> {
    #[cfg(desktop)]
    {
        let _ = app;
        binary_manager::update_ytdlp(app_data_dir, current_version).await
    }
    #[cfg(mobile)]
    {
        let _ = (app_data_dir, current_version);
        let res = app
            .omnifetch_android()
            .update_engine()
            .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?;
        Ok(EngineUpdateResult {
            updated: res.updated,
            version: res.version,
            message: res.message,
        })
    }
}

pub async fn fetch_metadata<R: Runtime>(
    app: &AppHandle<R>,
    app_data_dir: &Path,
    url: &str,
    cookies_file: Option<&str>,
    cookies_from_browser: Option<&str>,
    proxy_url: Option<&str>,
    logger: &DebugLogService,
) -> Result<MediaInfo, EngineError> {
    let mut threads_err: Option<EngineError> = None;

    if is_threads_url(url) {
        match extract_threads_media(url, cookies_file, proxy_url, logger).await {
            Ok(info) => return Ok(info),
            Err(e) => {
                if e.code == AppErrorCode::RateLimited && cookies_from_browser.is_none() {
                    return Err(e);
                }
                logger.log_diagnostic(
                    "ENGINE",
                    &format!(
                        "ThreadsExtractor failed ({:?}): {}; trying yt-dlp fallback",
                        e.code, e.raw_message
                    ),
                );
                threads_err = Some(e);
            }
        }
    }

    let ytdlp_res =
        fetch_ytdlp_metadata(app, app_data_dir, url, cookies_file, cookies_from_browser, proxy_url, logger)
            .await;

    match ytdlp_res {
        Ok(info) => Ok(info),
        Err(e) => {
            logger.log_diagnostic("ENGINE", &format!("yt-dlp fetchMetadata failed: {}", e.raw_message));
            if let Some(te) = threads_err {
                return Err(te);
            }
            Err(e)
        }
    }
}

async fn fetch_ytdlp_metadata<R: Runtime>(
    app: &AppHandle<R>,
    app_data_dir: &Path,
    url: &str,
    cookies_file: Option<&str>,
    cookies_from_browser: Option<&str>,
    proxy_url: Option<&str>,
    logger: &DebugLogService,
) -> Result<MediaInfo, EngineError> {
    #[cfg(desktop)]
    {
        let _ = app;
        let ytdlp_path = binary_manager::resolve_ytdlp_path(app_data_dir)
            .ok_or_else(|| EngineError::new(AppErrorCode::BinaryMissing, "yt-dlp binary not found"))?;
        let args = build_metadata_args(url, cookies_file, cookies_from_browser, proxy_url);
        logger.log("YTDLP", &format!("fetchMetadata url={url}"));

        let mut cmd = tokio::process::Command::new(ytdlp_path);
        cmd.args(&args);
        #[cfg(target_os = "windows")]
        {
            cmd.creation_flags(0x08000000);
        }
        let output = cmd
            .output()
            .await
            .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            logger.log_diagnostic(
                "YTDLP",
                &format!("fetchMetadata exit={:?} stderr={stderr}", output.status.code()),
            );
            return Err(EngineError::new(classify_error(&stderr), stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if stdout.is_empty() {
            logger.log_diagnostic("YTDLP", "fetchMetadata empty stdout");
            return Err(EngineError::new(
                AppErrorCode::Unavailable,
                "Empty metadata response from yt-dlp",
            ));
        }

        parse_media_info_json(&stdout, url)
            .map_err(|e| EngineError::new(AppErrorCode::Unknown, format!("JSON parse error: {e}")))
    }

    #[cfg(mobile)]
    {
        let _ = (app_data_dir, cookies_from_browser, build_metadata_args);
        logger.log("YTDLP", &format!("android fetchMetadata url={url}"));
        let resp = app
            .omnifetch_android()
            .fetch_metadata(tauri_plugin_omnifetch_android::models::FetchMetadataArgs {
                url: url.to_string(),
                cookies_file: cookies_file.map(str::to_string),
                proxy_url: proxy_url.map(str::to_string),
            })
            .map_err(|e| {
                let raw = e.to_string();
                EngineError::new(classify_error(&raw), raw)
            })?;

        parse_media_info_json(&resp.json, url)
            .map_err(|e| EngineError::new(AppErrorCode::Unknown, format!("JSON parse error: {e}")))
    }
}
