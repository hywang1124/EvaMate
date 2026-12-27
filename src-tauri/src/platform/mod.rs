#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::{reduce_memory, shape, verify, visible, watch_display};

#[cfg(not(target_os = "windows"))]
pub fn visible(window: &tauri::WebviewWindow, show: bool) -> tauri::Result<()> {
    if show {
        window.show()
    } else {
        window.hide()
    }
}

#[cfg(not(target_os = "windows"))]
pub fn shape(_: &tauri::WebviewWindow, _: &crate::character::Mask) -> Result<(), String> {
    Err("此平台暂不支持逐像素窗口穿透".into())
}
