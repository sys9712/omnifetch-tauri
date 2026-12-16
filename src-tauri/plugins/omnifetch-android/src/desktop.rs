use serde::de::DeserializeOwned;
use tauri::{plugin::PluginApi, AppHandle, Runtime};

use crate::models::*;
use crate::Result;

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> Result<OmnifetchAndroid<R>> {
    Ok(OmnifetchAndroid(app.clone()))
}

/// Desktop placeholder handle; desktop builds invoke local yt-dlp directly.
#[allow(dead_code)]
pub struct OmnifetchAndroid<R: Runtime>(AppHandle<R>);

impl<R: Runtime> OmnifetchAndroid<R> {
    pub fn initialize(&self) -> Result<()> {
        Ok(())
    }

    pub fn fetch_metadata(&self, _args: FetchMetadataArgs) -> Result<FetchMetadataResponse> {
        Err(crate::Error::UnsupportedPlatform)
    }

    pub fn start_download(&self, _args: StartDownloadArgs) -> Result<()> {
        Err(crate::Error::UnsupportedPlatform)
    }

    pub fn cancel_download(&self, _args: CancelDownloadArgs) -> Result<()> {
        Ok(())
    }

    pub fn get_version(&self) -> Result<VersionResponse> {
        Err(crate::Error::UnsupportedPlatform)
    }

    pub fn update_engine(&self) -> Result<UpdateEngineResponse> {
        Err(crate::Error::UnsupportedPlatform)
    }

    pub fn open_login_webview(&self, _args: OpenLoginWebViewArgs) -> Result<OpenLoginWebViewResponse> {
        Err(crate::Error::UnsupportedPlatform)
    }

    pub fn clear_webview_cookies(&self) -> Result<()> {
        Ok(())
    }

    pub fn show_status_notification(&self, _args: ShowNotificationArgs) -> Result<()> {
        Ok(())
    }

    pub fn consume_shared_url(&self) -> Result<Option<String>> {
        Ok(None)
    }
}
