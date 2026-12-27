#[cfg(target_os = "windows")]
mod voice;
#[cfg(target_os = "windows")]
pub use voice::LocalSpeech;

#[cfg(not(target_os = "windows"))]
pub struct LocalSpeech;

#[cfg(not(target_os = "windows"))]
impl crate::speech::TtsProvider for LocalSpeech {
    fn voices(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn read(
        &self,
        _: &crate::speech::Line,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<(), String> {
        Err("此平台暂不支持本地朗读。".into())
    }
}

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::{open_project, reduce_memory, shape, verify, visible, watch_display};

#[cfg(not(target_os = "windows"))]
pub fn open_project() -> Result<(), String> {
    Err("请访问 https://github.com/hywang1124/EvaMate".into())
}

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
