use serde::de::DeserializeOwned;
use tauri::{
    plugin::{PluginApi, PluginHandle},
    AppHandle, Runtime,
};

use crate::models::*;
use crate::Result;

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> Result<OmnifetchAndroid<R>> {
    let handle = api.register_android_plugin("com.omnifetch.android", "OmniFetchAndroidPlugin")?;
    Ok(OmnifetchAndroid(handle))
}

pub struct OmnifetchAndroid<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> OmnifetchAndroid<R> {
    pub fn initialize(&self) -> Result<()> {
        self.0
            .run_mobile_plugin::<serde_json::Value>("initialize", serde_json::json!({}))
            .map(|_| ())
            .map_err(Into::into)
    }

    pub fn fetch_metadata(&self, args: FetchMetadataArgs) -> Result<FetchMetadataResponse> {
        self.0
            .run_mobile_plugin("fetchMetadata", args)
            .map_err(Into::into)
    }

    pub fn start_download(&self, args: StartDownloadArgs) -> Result<()> {
        self.0
            .run_mobile_plugin::<serde_json::Value>("startDownload", args)
            .map(|_| ())
            .map_err(Into::into)
    }

    pub fn cancel_download(&self, args: CancelDownloadArgs) -> Result<()> {
        self.0
            .run_mobile_plugin::<serde_json::Value>("cancelDownload", args)
            .map(|_| ())
            .map_err(Into::into)
    }

    pub fn get_version(&self) -> Result<VersionResponse> {
        self.0
            .run_mobile_plugin("getVersion", serde_json::json!({}))
            .map_err(Into::into)
    }

    pub fn update_engine(&self) -> Result<UpdateEngineResponse> {
        self.0
            .run_mobile_plugin("updateEngine", serde_json::json!({}))
            .map_err(Into::into)
    }

    pub fn show_status_notification(&self, args: ShowNotificationArgs) -> Result<()> {
        self.0
            .run_mobile_plugin::<serde_json::Value>("showStatusNotification", args)
            .map(|_| ())
            .map_err(Into::into)
    }

    pub fn consume_shared_url(&self) -> Result<Option<String>> {
        #[derive(serde::Deserialize)]
        struct SharedUrlResp {
            url: Option<String>,
        }
        let resp: SharedUrlResp = self.0.run_mobile_plugin("consumeSharedUrl", ())?;
        Ok(resp.url)
    }

    pub fn open_local_path(&self, args: OpenLocalPathArgs) -> Result<()> {
        self.0
            .run_mobile_plugin::<serde_json::Value>("openLocalPath", args)
            .map(|_| ())
            .map_err(Into::into)
    }
}
