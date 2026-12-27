use crate::{scheduler::Response, window_manager, Desktop, Intent, Shared, LOCK_ERROR};
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};

pub fn cancel(d: &mut Desktop) -> Result<bool, String> {
    let pending = d.scheduler.is_pending();
    if pending {
        d.scheduler
            .respond(&mut d.study, &d.prefs.reminder, Response::Cancel)?;
    }
    Ok(pending)
}

fn allowed(d: &Desktop) -> bool {
    d.scheduler.accepts(&d.prefs.reminder)
        && d.visible
        && !d.sleeping
        && !d.hub_open
        && d.page.is_none()
}

pub fn present(app: &AppHandle) -> Result<(), String> {
    if !app.state::<Shared>().lock().is_ok_and(|d| allowed(&d)) {
        return Ok(());
    }
    let window = window_manager::invitation(app).map_err(|e| e.to_string())?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::CloseRequested { .. }) {
            let _ = resolve(&handle, Response::Ignore);
        }
    });
    if !app.state::<Shared>().lock().is_ok_and(|d| allowed(&d)) {
        dismiss(app);
    }
    Ok(())
}

pub fn dismiss(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("invite") {
        let _ = window.destroy();
    }
}

#[tauri::command]
pub fn invitation(window: WebviewWindow) -> Result<Option<crate::Settings>, String> {
    if window.label() != "invite" {
        return Ok(None);
    }
    let settings = {
        let shared = window.state::<Shared>();
        let d = shared.lock().map_err(|_| LOCK_ERROR)?;
        allowed(&d).then_some(d.settings)
    };
    if settings.is_some() {
        crate::platform::visible(&window, true).map_err(|e| e.to_string())?;
        if crate::preview() {
            eprintln!(
                "Preview invitation: focused={}",
                window.is_focused().unwrap_or(false)
            );
        }
    }
    Ok(settings)
}

fn resolve(app: &AppHandle, action: Response) -> Result<bool, String> {
    let shared = app.state::<Shared>();
    let mut guard = shared.lock().map_err(|_| LOCK_ERROR)?;
    let d = &mut *guard;
    if !allowed(d) {
        return Ok(false);
    }
    d.scheduler
        .respond(&mut d.study, &d.prefs.reminder, action)?;
    Ok(true)
}

#[tauri::command]
pub fn respond(window: WebviewWindow, action: Response) -> Result<(), String> {
    if window.label() != "invite" {
        return Ok(());
    }
    let app = window.app_handle();
    let accepted = resolve(app, action)?;
    dismiss(app);
    if crate::preview() {
        eprintln!("Preview invitation: {action:?} accepted={accepted}");
    }
    if accepted && action == Response::Start {
        crate::dispatch(app, Intent::Quiz)?;
    }
    Ok(())
}
