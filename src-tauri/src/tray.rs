#[cfg(desktop)]
use crate::queue::DownloadQueueManager;
#[cfg(desktop)]
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Runtime,
};

/// 建立桌面端系統匣圖示與右鍵快捷選單。
///
/// 用途說明：提供主視窗喚醒、剪貼簿連結一鍵快速下載、全部暫停與結束程式控制。
/// 設計思路：點擊「貼上連結並立即下載」時透過 `tray-quick-download` 事件交由前端讀取剪貼簿並直接加入佇列，無須強制展開主視窗。
/// 使用方式：於 `lib.rs` 的桌面端 `setup` 階段呼叫。
#[cfg(desktop)]
pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "顯示萬象流影", true, None::<&str>)?;
    let quick_paste_item =
        MenuItem::with_id(app, "quick_paste", "貼上連結並立即下載", true, None::<&str>)?;
    let pause_item = MenuItem::with_id(app, "pause_all", "暫停全部任務", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "結束應用程式", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_item, &quick_paste_item, &pause_item, &quit_item])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("萬象流影 (OmniFetch)")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            "quick_paste" => {
                // 通知前端讀取系統剪貼簿並直接排入快速下載任務
                let _ = app.emit("tray-quick-download", ());
            }
            "pause_all" => {
                if let Some(q) = app.try_state::<DownloadQueueManager>() {
                    q.pause_all(app);
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // 支援單擊或雙擊工具列圖示時，還原、顯示並聚焦主視窗
            let should_show = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            );
            if should_show {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}
