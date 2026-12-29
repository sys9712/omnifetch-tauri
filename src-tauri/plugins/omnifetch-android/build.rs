const COMMANDS: &[&str] = &[
    "initialize",
    "fetch_metadata",
    "start_download",
    "cancel_download",
    "get_version",
    "update_engine",
    "show_status_notification",
    "consume_shared_url",
    "open_local_path",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
