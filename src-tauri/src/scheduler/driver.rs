use super::{now, Context, Response, TICK_SECONDS};
use crate::{reminder, Desktop, Shared, LOCK_ERROR};
use std::{sync::mpsc, thread, time::Duration};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

fn poll(app: &AppHandle) -> Result<(), String> {
    let (before, pending, changed_day, result) = {
        let state = app.state::<Shared>();
        let mut d = state.lock().map_err(|_| LOCK_ERROR)?;
        let t = now();
        let before = d.scheduler.is_pending();
        let changed_day = d.hub_open
            && d.scheduler
                .last
                .is_some_and(|last| last.date_naive() != t.date_naive());
        let ctx = Context {
            visible: d.visible,
            sleeping: d.sleeping,
            panel_open: d.page.is_some(),
            hub_open: d.hub_open,
            goal: d.prefs.goal,
            mode: d.prefs.mode,
        };
        let Desktop {
            scheduler,
            study,
            prefs,
            ..
        } = &mut *d;
        let result = scheduler.tick(study, &prefs.reminder, ctx, t);
        if result.is_err() {
            scheduler.postpone(&prefs.reminder, t);
        }
        (before, scheduler.is_pending(), changed_day, result)
    };

    // 任何窗口操作都在学习锁外完成。前端重载时也可以直接查询后端当前状态。
    if changed_day {
        if let Err(error) = app.emit_to("dashboard", "hub-changed", ()) {
            eprintln!("无法通知学习中心更新日期：{error}");
        }
    }
    if before && !pending {
        reminder::dismiss(app);
    } else if !before && pending {
        if let Err(error) = reminder::present(app) {
            {
                let state = app.state::<Shared>();
                let mut d = state.lock().map_err(|_| LOCK_ERROR)?;
                let Desktop {
                    scheduler,
                    study,
                    prefs,
                    ..
                } = &mut *d;
                scheduler.respond(study, &prefs.reminder, Response::Cancel)?;
            }
            reminder::dismiss(app);
            return Err(error);
        }
    }
    result
}

/// 使用独立等待，不占用 UI 或工作线程池。主窗口销毁会立即中断等待。
pub fn start(app: &AppHandle) -> Result<(), String> {
    let pet = app.get_webview_window("pet").ok_or("桌宠窗口尚未就绪。")?;
    let (stop, receiver) = mpsc::channel();
    pet.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            let _ = stop.send(());
        }
    });
    let handle = app.clone();
    thread::Builder::new()
        .name("evamate-reminder".into())
        .spawn(move || {
            let mut previous = None;
            loop {
                let error = poll(&handle).err();
                if previous != error {
                    if let Some(message) = &error {
                        eprintln!("暂时无法发送学习提醒：{message}");
                    }
                    previous = error;
                }
                match receiver.recv_timeout(Duration::from_secs(TICK_SECONDS)) {
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    _ => break,
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}
