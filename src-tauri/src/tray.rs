use crate::{dispatch, Intent};
use tauri::{
    menu::{MenuBuilder, MenuItem, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

struct Controls {
    sleep: MenuItem<tauri::Wry>,
    visibility: MenuItem<tauri::Wry>,
}

pub fn update(app: &AppHandle, sleeping: bool, visible: bool) {
    if let Some(items) = app.try_state::<Controls>() {
        for (item, label) in [
            (
                &items.sleep,
                if sleeping {
                    "唤醒桌宠"
                } else {
                    "进入睡眠"
                },
            ),
            (
                &items.visibility,
                if visible {
                    "隐藏桌宠"
                } else {
                    "显示桌宠"
                },
            ),
        ] {
            if let Err(error) = item.set_text(label) {
                eprintln!("无法更新托盘菜单：{error}");
            }
        }
    }
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let item = |id, label| MenuItemBuilder::with_id(id, label).build(app);
    let controls = Controls {
        sleep: item("sleep", "进入睡眠")?,
        visibility: item("visibility", "隐藏桌宠")?,
    };
    let menu = MenuBuilder::new(app)
        .item(&item("quiz", "来一题")?)
        .item(&item("dashboard", "学习中心")?)
        .item(&item("review", "待复习")?)
        .separator()
        .item(&controls.sleep)
        .item(&controls.visibility)
        .item(&item("settings", "设置")?)
        .item(&item("resetPosition", "恢复默认位置")?)
        .separator()
        .item(&item("exit", "退出 EvaMate")?)
        .build()?;
    app.manage(menu.clone());
    app.manage(controls);
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))?;
    TrayIconBuilder::with_id("evamate")
        .tooltip("EvaMate · 左键恢复 / 右键菜单")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let intent = match event.id.as_ref() {
                "visibility" | "sleep" => {
                    let Ok(status) = crate::pet_status(app.state()) else {
                        return;
                    };
                    match event.id.as_ref() {
                        "sleep" if status.sleeping => Intent::Wake,
                        "sleep" => Intent::Sleep,
                        _ if status.visible => Intent::Hide,
                        _ => Intent::Show,
                    }
                }
                "settings" => Intent::Settings,
                "dashboard" => Intent::Dashboard,
                "resetPosition" => Intent::ResetPosition,
                "quiz" => Intent::Quiz,
                "review" => Intent::Review,
                "exit" => Intent::Exit,
                _ => return,
            };
            if let Err(error) = dispatch(app, intent) {
                eprintln!("{error}");
            }
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = dispatch(tray.app_handle(), Intent::Show);
            }
        })
        .build(app)?;
    Ok(())
}
