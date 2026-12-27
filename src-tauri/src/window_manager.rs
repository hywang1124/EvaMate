use crate::{character::Character, platform, Page};
use tauri::{
    AppHandle, Manager, Monitor, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

pub mod dashboard;
mod layout;
use layout::{Bounds, Point, Size, WorkArea};

fn build(app: &AppHandle, label: &str, width: f64, height: f64) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title(match label {
            "pet" => "EvaMate",
            "invite" => "EvaMate · 学习邀请",
            _ => "EvaMate · 学习",
        })
        .inner_size(width, height)
        .transparent(true)
        .shadow(false)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .disable_drag_drop_handler()
        .build()?;
    #[cfg(target_os = "windows")]
    if let Err(error) = platform::reduce_memory(&window) {
        eprintln!("窗口保留默认内存设置：{error}");
    }
    Ok(window)
}

fn monitor(app: &AppHandle) -> tauri::Result<Monitor> {
    app.primary_monitor()?
        .ok_or(tauri::Error::AssetNotFound("没有可用显示器".into()))
}

fn find(app: &AppHandle, label: &str) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(label)
        .ok_or(tauri::Error::WindowNotFound)
}

fn apply_region(pet: &WebviewWindow) {
    if let Some(character) = pet.try_state::<Character>() {
        if let Err(error) = platform::shape(pet, &character.mask) {
            eprintln!("桌宠轮廓不可用：{error}");
        }
    }
}

fn current(window: &WebviewWindow) -> tauri::Result<Bounds> {
    Ok(Bounds {
        pos: window.outer_position()?,
        size: window.outer_size()?,
    })
}

fn work_area(window: &WebviewWindow) -> tauri::Result<WorkArea> {
    let screen = match window.current_monitor()? {
        Some(screen) => screen,
        None => monitor(window.app_handle())?,
    };
    Ok(WorkArea::from(&screen))
}

fn pet_size(app: &AppHandle, screen: WorkArea) -> Size {
    screen.pet_size(crate::pet_size(app), app.state::<Character>().mask.aspect())
}

// 先移动到目标显示器，再依据实际物理尺寸处理 DPI 切换的系统缩放。
fn place(window: &WebviewWindow, bounds: Bounds) -> tauri::Result<()> {
    if window.outer_position()? != bounds.pos {
        window.set_position(bounds.pos)?;
    }
    if window.outer_size()? != bounds.size {
        window.set_size(bounds.size)?;
    }
    Ok(())
}

fn remember(pet: &WebviewWindow) -> tauri::Result<()> {
    let pos = pet.outer_position()?;
    crate::save_position(pet.app_handle(), pos.x, pos.y)
        .map_err(|e| std::io::Error::other(e).into())
}

fn avoid_overlap(pet: &WebviewWindow) -> tauri::Result<()> {
    if let Some(panel) = pet.app_handle().get_webview_window("panel") {
        if panel.is_visible()? {
            let sprite = current(pet)?;
            let bounds = current(&panel)?;
            if sprite.intersects(bounds) {
                let area = work_area(pet)?;
                place(&panel, area.adjacent(sprite, size_for(&panel, area)))?;
            }
        }
    }
    Ok(())
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let height = crate::pet_size(app);
    let aspect = app.state::<Character>().mask.aspect();
    let width = (height as f64 * aspect).round();
    let pet = build(app, "pet", width, height as f64)?;
    let primary = WorkArea::from(&monitor(app)?);
    let screens: Vec<_> = app
        .available_monitors()?
        .iter()
        .map(WorkArea::from)
        .collect();
    let secondary = crate::preview() && std::env::args_os().any(|arg| arg == "--secondary");
    let target = if secondary {
        let other = screens
            .iter()
            .copied()
            .find(|area| area != &primary)
            .unwrap_or(primary);
        other.anchor(other.pet_size(height, aspect))
    } else {
        let saved = crate::saved_position(app).map(|(x, y)| Point::new(x, y));
        primary.restore(&screens, saved, height, aspect)
    };
    place(&pet, target)?;
    apply_region(&pet);
    #[cfg(target_os = "windows")]
    if let Err(error) = platform::watch_display(&pet) {
        eprintln!("无法订阅显示器变更，显示时仍将检查位置：{error}");
    }
    let handle = app.clone();
    pet.on_window_event(move |event| match event {
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            if let Some(pet) = handle.get_webview_window("pet") {
                apply_region(&pet);
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = crate::dispatch(&handle, crate::Intent::Hide);
        }
        _ => {}
    });
    Ok(())
}

// Windows 上不能在同步 WebView 调用栈中嵌套创建另一个 WebView。
// 首次打开时异步创建一次，Surface 订阅后主动拉取最新页面。
pub fn refresh_panel(app: &AppHandle, open: bool) -> tauri::Result<()> {
    use tauri::Emitter;
    if let Some(panel) = app.get_webview_window("panel") {
        return panel.emit_to("panel", "view-changed", ());
    }
    if open {
        let handle = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            static BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _guard = BUILD.lock().unwrap_or_else(|err| err.into_inner());
            if let Err(error) = create_panel(&handle) {
                eprintln!("无法打开学习面板：{error}");
                let _ = crate::dispatch(&handle, crate::Intent::Close);
            }
        });
    }
    Ok(())
}

pub fn release_panel(app: &AppHandle) -> tauri::Result<()> {
    if let Some(panel) = app.get_webview_window("panel") {
        if !panel.is_visible()? {
            panel.destroy()?;
        }
    }
    Ok(())
}

fn create_panel(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window("panel").is_some() {
        return Ok(());
    }
    let panel = build(app, "panel", 248.0, 388.0)?;
    let handle = app.clone();
    panel.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = crate::dispatch(&handle, crate::Intent::Close);
        }
    });
    Ok(())
}

pub fn restore(app: &AppHandle, reset: bool) -> tauri::Result<()> {
    let pet = find(app, "pet")?;
    if reset {
        let primary = WorkArea::from(&monitor(app)?);
        place(&pet, primary.anchor(pet_size(app, primary)))?;
    } else {
        constrain(&pet)?;
    }
    platform::visible(&pet, true)?;
    if reset {
        remember(&pet)?;
        avoid_overlap(&pet)?;
    }
    Ok(())
}

pub fn resize_pet(app: &AppHandle) -> tauri::Result<()> {
    let pet = find(app, "pet")?;
    let area = work_area(&pet)?;
    place(&pet, area.resize(current(&pet)?, pet_size(app, area)))?;
    remember(&pet)?;
    avoid_overlap(&pet)
}

pub fn hide(app: &AppHandle, pet: bool) -> tauri::Result<()> {
    if let Some(panel) = app.get_webview_window("panel") {
        panel.hide()?;
    }
    if pet {
        platform::visible(&find(app, "pet")?, false)?;
    }
    Ok(())
}

fn size_for(window: &WebviewWindow, area: WorkArea) -> Size {
    let app = window.app_handle();
    if window.label() == "pet" {
        return pet_size(app, area);
    }
    let menu = app
        .state::<crate::Shared>()
        .lock()
        .is_ok_and(|d| d.page == Some(Page::Menu));
    area.panel_size(menu)
}

fn constrain(window: &WebviewWindow) -> tauri::Result<()> {
    let area = work_area(window)?;
    place(
        window,
        area.fit(window.outer_position()?, size_for(window, area)),
    )
}

#[cfg(target_os = "windows")]
pub fn display_changed(app: &AppHandle, rearrange: bool) -> tauri::Result<()> {
    if rearrange {
        dashboard::constrain(app)?;
    }
    let pet = find(app, "pet")?;
    constrain(&pet)?;
    if let Some(panel) = app.get_webview_window("panel") {
        if panel.is_visible()? {
            constrain(&panel)?;
            // 分辨率、任务栏或屏幕拓扑变化可能将两个窗口挤到同一区域。
            // 手动跨屏拖动只因 DPI 切换时，保留用户选择的相对位置。
            if rearrange {
                avoid_overlap(&pet)?;
            }
        }
    }
    Ok(())
}

fn follow_cursor(window: &WebviewWindow, x: f64, y: f64) -> tauri::Result<()> {
    let cursor = window.cursor_position()?;
    let Some(screen) = window.monitor_from_point(cursor.x, cursor.y)? else {
        return Ok(());
    };
    let area = WorkArea::from(&screen);
    place(window, area.drag(cursor, x, y, size_for(window, area)))
}

#[tauri::command]
pub fn drag_window(window: WebviewWindow, x: f64, y: f64) -> tauri::Result<()> {
    follow_cursor(&window, x, y)
}

#[tauri::command]
pub fn finish_drag(window: WebviewWindow, x: Option<f64>, y: Option<f64>) -> tauri::Result<()> {
    if let (Some(x), Some(y)) = (x, y) {
        follow_cursor(&window, x, y)?;
    }
    constrain(&window)?;
    if window.label() == "pet" {
        remember(&window)?;
    }
    Ok(())
}

pub fn present(app: &AppHandle, page: Page) -> tauri::Result<()> {
    let panel = find(app, "panel")?;
    let pet = find(app, "pet")?;
    let area = work_area(&pet)?;
    let size = area.panel_size(page == Page::Menu);
    place(&panel, area.adjacent(current(&pet)?, size))?;
    panel.show()?;
    if page == Page::Menu {
        panel.set_focus()?;
    }
    Ok(())
}

pub fn invitation(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let pet = find(app, "pet")?;
    let area = work_area(&pet)?;
    let popup = build(app, "invite", 306.0, 130.0)?;
    let size = Size::new(
        area.px(306.).min(area.size.width),
        area.px(130.).min(area.size.height),
    );
    place(&popup, area.adjacent(current(&pet)?, size))?;
    Ok(popup)
}
