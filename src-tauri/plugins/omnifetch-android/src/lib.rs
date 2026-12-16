use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

pub mod models;

#[cfg(desktop)]
use desktop::OmnifetchAndroid;
#[cfg(mobile)]
use mobile::OmnifetchAndroid;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[cfg(mobile)]
    #[error(transparent)]
    PluginInvoke(#[from] tauri::plugin::mobile::PluginInvokeError),
    #[error("Only supported on Android")]
    UnsupportedPlatform,
}

pub type Result<T> = std::result::Result<T, Error>;

pub trait OmnifetchAndroidExt<R: Runtime> {
    fn omnifetch_android(&self) -> &OmnifetchAndroid<R>;
}

impl<R: Runtime, T: Manager<R>> OmnifetchAndroidExt<R> for T {
    fn omnifetch_android(&self) -> &OmnifetchAndroid<R> {
        self.state::<OmnifetchAndroid<R>>().inner()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("omnifetch-android")
        .setup(|app, api| {
            #[cfg(mobile)]
            let handle = mobile::init(app, api)?;
            #[cfg(desktop)]
            let handle = desktop::init(app, api)?;
            app.manage(handle);
            Ok(())
        })
        .build()
}
