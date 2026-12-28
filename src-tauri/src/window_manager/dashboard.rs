use super::{current, Bounds, Point, Size, WorkArea};
use crate::{speech::Speech, Shared};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

const KEY: &str = "dashboard-window";

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
struct Geometry {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

fn geometry(window: &WebviewWindow) -> Option<Geometry> {
    if window.is_minimized().ok()? || window.is_maximized().ok()? {
        return None;
    }
    let pos = window.outer_position().ok()?;
    let inner = window
        .inner_size()
        .ok()?
        .to_logical::<u32>(window.scale_factor().ok()?);
    (inner.width > 0 && inner.height > 0).then_some(Geometry {
        x: pos.x,
        y: pos.y,
        width: inner.width,
        height: inner.height,
    })
}

pub fn remember(app: &AppHandle) {
    let Some(bounds) = app
        .get_webview_window("dashboard")
        .and_then(|w| geometry(&w))
    else {
        return;
    };
    let Ok(json) = serde_json::to_string(&bounds) else {
        return;
    };
    if let Ok(mut d) = app.state::<Shared>().lock() {
        if let Err(error) = d.study.set_kv(KEY, &json) {
            eprintln!("无法保存学习中心位置：{error}");
        }
    }
}

fn restore(window: &WebviewWindow, saved: Option<Geometry>) -> tauri::Result<()> {
    let app = window.app_handle();
    let primary = WorkArea::from(&super::monitor(app)?);
    let screens = app.available_monitors()?;
    let (area, position, logical) = match saved {
        Some(g) => {
            let point = Point::new(g.x, g.y);
            let found = screens
                .iter()
                .map(WorkArea::from)
                .find(|s| s.contains(point));
            (
                found.unwrap_or(primary),
                found.map(|_| point),
                (g.width, g.height),
            )
        }
        None => (primary, None, (1080, 744)),
    };
    // 切换到目标屏后再读取非客户区，避免把物理标题栏尺寸当作逻辑像素。
    window.set_position(area.pos)?;
    let frame = window.outer_size()?;
    let inner = window.inner_size()?;
    let width = area
        .size
        .width
        .saturating_sub(frame.width.saturating_sub(inner.width))
        .max(1);
    let height = area
        .size
        .height
        .saturating_sub(frame.height.saturating_sub(inner.height))
        .max(1);
    // 保留逻辑尺寸约束，让系统在跨屏拖动时按目标屏的 DPI 换算。
    let min = area.dashboard_minimum(Size::new(width, height));
    window.set_min_size(Some(min))?;
    let size = Size::new(
        area.px(logical.0.into()).clamp(area.px(min.width), width),
        area.px(logical.1.into()).clamp(area.px(min.height), height),
    );
    window.set_size(size)?;
    let outer = window.outer_size()?;
    let pos = position.unwrap_or_else(|| {
        Point::new(
            area.pos
                .x
                .saturating_add_unsigned(area.size.width.saturating_sub(outer.width) / 2),
            area.pos
                .y
                .saturating_add_unsigned(area.size.height.saturating_sub(outer.height) / 2),
        )
    });
    window.set_position(area.fit(pos, outer).pos)
}

pub fn constrain(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("dashboard") {
        if let Some(g) = geometry(&window) {
            let Bounds { pos, size } = current(&window)?;
            let area = super::work_area(&window)?;
            if area.fit(pos, size).pos != pos
                || size.width > area.size.width
                || size.height > area.size.height
            {
                restore(&window, Some(g))?;
            }
        }
    }
    Ok(())
}

fn closed(app: &AppHandle) {
    app.state::<Speech>().stop(Some("dashboard"), None);
    let status = app.state::<Shared>().lock().ok().map(|mut d| {
        d.hub_open = false;
        d.version = d.version.wrapping_add(1);
        d.status()
    });
    if let Some(status) = status {
        let _ = crate::notify_pet(app, status);
    }
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("dashboard") {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    let saved = app
        .state::<Shared>()
        .lock()
        .ok()
        .and_then(|d| d.study.kv(KEY).ok().flatten())
        .and_then(|json| serde_json::from_str(&json).ok());
    let window = WebviewWindowBuilder::new(app, "dashboard", WebviewUrl::App("index.html".into()))
        .title("EvaMate · 学习中心")
        .inner_size(1080., 744.)
        .resizable(true)
        .visible(false)
        .focused(false)
        .theme(Some(tauri::Theme::Dark))
        .disable_drag_drop_handler()
        .build()?;
    #[cfg(target_os = "windows")]
    if let Err(error) = crate::platform::reduce_memory(&window) {
        eprintln!("学习中心保留默认内存设置：{error}");
    }
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { .. } => remember(&handle),
        WindowEvent::Destroyed => closed(&handle),
        _ => {}
    });
    if let Err(error) = restore(&window, saved) {
        eprintln!("无法还原学习中心位置：{error}");
        window.center()?;
    }
    Ok(())
}

pub fn open(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        static BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = BUILD.lock().unwrap_or_else(|error| error.into_inner());
        if let Err(error) = build(&handle) {
            closed(&handle);
            eprintln!("无法打开学习中心：{error}");
        }
    });
}

#[tauri::command]
pub fn dashboard_ready(window: WebviewWindow) -> tauri::Result<()> {
    if window.label() != "dashboard" {
        return Ok(());
    }
    window.show()?;
    window.set_focus()?;
    if crate::preview() {
        if let Ok(d) = window.state::<Shared>().lock() {
            eprintln!(
                "Preview presented: Dashboard in {:?}",
                d.hub_requested.elapsed()
            );
        }
    }
    Ok(())
}
