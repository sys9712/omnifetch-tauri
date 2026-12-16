#[cfg(desktop)]
use crate::error_mapper::{AppErrorCode, EngineError};
#[cfg(desktop)]
use crate::models::{EngineStatus, EngineUpdateResult};
#[cfg(desktop)]
use std::fs;
#[cfg(desktop)]
use std::path::{Path, PathBuf};
#[cfg(desktop)]
use std::process::Command;

#[cfg(desktop)]
const YTDLP_RELEASES_API: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";

#[cfg(desktop)]
pub fn bin_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("bin")
}

#[cfg(desktop)]
pub fn ytdlp_filename() -> &'static str {
    if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

#[cfg(desktop)]
pub fn ffmpeg_filename() -> &'static str {
    if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

#[cfg(desktop)]
pub fn ffprobe_filename() -> &'static str {
    if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    }
}

#[cfg(desktop)]
pub fn resolve_ytdlp_path(app_data_dir: &Path) -> Option<PathBuf> {
    let local = bin_dir(app_data_dir).join(ytdlp_filename());
    if local.exists() {
        return Some(local);
    }
    which(ytdlp_filename())
}

#[cfg(desktop)]
pub fn resolve_ffmpeg_location(app_data_dir: &Path) -> Option<PathBuf> {
    let dir = bin_dir(app_data_dir);
    if dir.join(ffmpeg_filename()).exists() && dir.join(ffprobe_filename()).exists() {
        return Some(dir);
    }
    None
}

#[cfg(desktop)]
pub fn has_ffmpeg_and_ffprobe(app_data_dir: &Path) -> bool {
    if resolve_ffmpeg_location(app_data_dir).is_some() {
        return true;
    }
    which(ffmpeg_filename()).is_some() && which(ffprobe_filename()).is_some()
}

#[cfg(desktop)]
pub fn check_status_blocking(app_data_dir: &Path) -> EngineStatus {
    let Some(ytdlp) = resolve_ytdlp_path(app_data_dir) else {
        return EngineStatus {
            ready: false,
            version: "Not installed".into(),
            has_ffmpeg: has_ffmpeg_and_ffprobe(app_data_dir),
            error: Some("yt-dlp binary not found".into()),
        };
    };

    let mut cmd = Command::new(&ytdlp);
    cmd.arg("--version");
    hide_console_window(&mut cmd);

    match cmd.output() {
        Ok(out) if out.status.success() => {
            let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let has_ff = has_ffmpeg_and_ffprobe(app_data_dir);
            EngineStatus {
                ready: !ver.is_empty() && has_ff,
                version: if ver.is_empty() {
                    "Unknown".into()
                } else {
                    ver
                },
                has_ffmpeg: has_ff,
                error: if has_ff {
                    None
                } else {
                    Some("FFmpeg/FFprobe missing".into())
                },
            }
        }
        Ok(out) => EngineStatus {
            ready: false,
            version: "Invalid".into(),
            has_ffmpeg: has_ffmpeg_and_ffprobe(app_data_dir),
            error: Some(String::from_utf8_lossy(&out.stderr).trim().to_string()),
        },
        Err(e) => EngineStatus {
            ready: false,
            version: "Error".into(),
            has_ffmpeg: has_ffmpeg_and_ffprobe(app_data_dir),
            error: Some(e.to_string()),
        },
    }
}

#[cfg(desktop)]
pub async fn ensure_binaries_installed(app_data_dir: &Path) -> Result<EngineStatus, EngineError> {
    let status = check_status_blocking(app_data_dir);
    if status.ready {
        return Ok(status);
    }

    if resolve_ytdlp_path(app_data_dir).is_none() {
        update_ytdlp(app_data_dir, None).await?;
    }
    if !has_ffmpeg_and_ffprobe(app_data_dir) {
        install_ffmpeg(app_data_dir).await?;
    }

    let verified = check_status_blocking(app_data_dir);
    if !verified.ready {
        return Err(EngineError::new(
            AppErrorCode::BinaryMissing,
            verified
                .error
                .unwrap_or_else(|| "Engine verification failed after download".into()),
        ));
    }
    Ok(verified)
}

#[cfg(desktop)]
pub async fn update_ytdlp(
    app_data_dir: &Path,
    current_version: Option<&str>,
) -> Result<EngineUpdateResult, EngineError> {
    let client = reqwest::Client::builder()
        .user_agent("OmniFetch/2.0")
        .build()
        .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?;

    let json: serde_json::Value = client
        .get(YTDLP_RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?
        .json()
        .await
        .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?;

    let latest_tag = json["tag_name"].as_str().unwrap_or("").trim().to_string();
    if let Some(cur) = current_version {
        if !latest_tag.is_empty() && cur.trim() == latest_tag {
            return Ok(EngineUpdateResult {
                updated: false,
                version: latest_tag,
                message: "Already up to date".into(),
            });
        }
    }

    let asset_name = ytdlp_asset_name();
    let download_url = json["assets"]
        .as_array()
        .and_then(|arr| {
            arr.iter().find_map(|item| {
                if item["name"].as_str() == Some(asset_name) {
                    item["browser_download_url"].as_str().map(str::to_string)
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| {
            EngineError::new(
                AppErrorCode::Network,
                format!("No matching yt-dlp release asset ({asset_name}) found"),
            )
        })?;

    let dir = bin_dir(app_data_dir);
    fs::create_dir_all(&dir).map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;

    let bytes = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?
        .bytes()
        .await
        .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?;

    let target_path = dir.join(ytdlp_filename());
    let temp_path = dir.join(format!("{}.download", ytdlp_filename()));
    fs::write(&temp_path, &bytes)
        .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;
    make_executable(&temp_path);

    if target_path.exists() {
        let _ = fs::remove_file(&target_path);
    }
    fs::rename(&temp_path, &target_path)
        .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;

    Ok(EngineUpdateResult {
        updated: true,
        version: if latest_tag.is_empty() {
            "latest".into()
        } else {
            latest_tag.clone()
        },
        message: format!("Updated yt-dlp to {latest_tag}"),
    })
}

#[cfg(desktop)]
async fn install_ffmpeg(app_data_dir: &Path) -> Result<(), EngineError> {
    let dir = bin_dir(app_data_dir);
    fs::create_dir_all(&dir).map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;

    let tmp_dir = std::env::temp_dir().join(format!("omnifetch_ffmpeg_{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;

    let client = reqwest::Client::builder()
        .user_agent("OmniFetch/2.0")
        .build()
        .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?;

    let result: Result<(), EngineError> = async {
        if cfg!(target_os = "windows") {
            let zip_path = tmp_dir.join("ffmpeg.zip");
            let extract_dir = tmp_dir.join("out");
            fs::create_dir_all(&extract_dir)
                .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;
            let bytes = client
                .get("https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip")
                .send()
                .await
                .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?
                .bytes()
                .await
                .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?;
            fs::write(&zip_path, &bytes)
                .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;

            let mut cmd = Command::new("powershell");
            cmd.args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                    zip_path.display(),
                    extract_dir.display()
                ),
            ]);
            hide_console_window(&mut cmd);
            let out = cmd
                .output()
                .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;
            if !out.status.success() {
                return Err(EngineError::new(
                    AppErrorCode::BinaryMissing,
                    String::from_utf8_lossy(&out.stderr).to_string(),
                ));
            }
            copy_binary_from_tree(&extract_dir, ffmpeg_filename(), &dir)?;
            copy_binary_from_tree(&extract_dir, ffprobe_filename(), &dir)?;
        } else if cfg!(target_os = "macos") {
            let arch = if std::env::consts::ARCH == "aarch64" {
                "arm64"
            } else {
                "amd64"
            };
            for tool in ["ffmpeg", "ffprobe"] {
                let zip_path = tmp_dir.join(format!("{tool}.zip"));
                let extract_dir = tmp_dir.join(tool);
                fs::create_dir_all(&extract_dir)
                    .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;
                let bytes = client
                    .get(format!(
                        "https://ffmpeg.martin-riedl.de/redirect/latest/macos/{arch}/release/{tool}.zip"
                    ))
                    .send()
                    .await
                    .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?
                    .bytes()
                    .await
                    .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?;
                fs::write(&zip_path, &bytes)
                    .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;

                let out = Command::new("unzip")
                    .args([
                        "-o",
                        &zip_path.to_string_lossy(),
                        "-d",
                        &extract_dir.to_string_lossy(),
                    ])
                    .output()
                    .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;
                if !out.status.success() {
                    return Err(EngineError::new(
                        AppErrorCode::BinaryMissing,
                        String::from_utf8_lossy(&out.stderr).to_string(),
                    ));
                }
                copy_binary_from_tree(&extract_dir, tool, &dir)?;
            }
        } else {
            let tar_path = tmp_dir.join("ffmpeg.tar.xz");
            let extract_dir = tmp_dir.join("out");
            fs::create_dir_all(&extract_dir)
                .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;
            let url = if std::env::consts::ARCH == "aarch64" {
                "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz"
            } else {
                "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz"
            };
            let bytes = client
                .get(url)
                .send()
                .await
                .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?
                .bytes()
                .await
                .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?;
            fs::write(&tar_path, &bytes)
                .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;

            let out = Command::new("tar")
                .args([
                    "-xf",
                    &tar_path.to_string_lossy(),
                    "-C",
                    &extract_dir.to_string_lossy(),
                ])
                .output()
                .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;
            if !out.status.success() {
                return Err(EngineError::new(
                    AppErrorCode::BinaryMissing,
                    String::from_utf8_lossy(&out.stderr).to_string(),
                ));
            }
            copy_binary_from_tree(&extract_dir, ffmpeg_filename(), &dir)?;
            copy_binary_from_tree(&extract_dir, ffprobe_filename(), &dir)?;
        }
        Ok(())
    }
    .await;

    let _ = fs::remove_dir_all(&tmp_dir);
    result
}

#[cfg(desktop)]
fn copy_binary_from_tree(root: &Path, target_name: &str, dest_dir: &Path) -> Result<(), EngineError> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().and_then(|n| n.to_str()) == Some(target_name) {
                let dest = dest_dir.join(target_name);
                fs::copy(&path, &dest)
                    .map_err(|e| EngineError::new(AppErrorCode::BinaryMissing, e.to_string()))?;
                make_executable(&dest);
                return Ok(());
            }
        }
    }
    Err(EngineError::new(
        AppErrorCode::BinaryMissing,
        format!("Could not locate {target_name} inside downloaded archive"),
    ))
}

#[cfg(desktop)]
fn ytdlp_asset_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else if std::env::consts::ARCH == "aarch64" {
        "yt-dlp_linux_aarch64"
    } else {
        "yt-dlp_linux"
    }
}

#[cfg(desktop)]
fn which(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(desktop)]
fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = path;
}

#[cfg(desktop)]
pub fn hide_console_window(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = cmd;
}
