const COMMANDS: &[&str] = &[
    "initialize",
    "fetch_metadata",
    "start_download",
    "cancel_download",
    "get_version",
    "update_engine",
    "open_login_webview",
    "clear_webview_cookies",
    "show_status_notification",
    "consume_shared_url",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
