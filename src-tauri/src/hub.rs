use crate::{
    glossary::{Mark, Term, TermState},
    preferences::Preferences,
    speech::{Line, LocalSpeech, Speech},
    study::{Action, Entry, Learning, Settings, Snapshot},
    window_manager, Desktop, Page, Shared, View, LOCK_ERROR,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hub {
    version: u64,
    version_name: &'static str,
    #[serde(flatten)]
    learning: Learning,
    snapshot: Snapshot,
    prefs: Preferences,
    settings: Settings,
    terms: Vec<Term>,
    voices: Vec<String>,
    exam_days: Option<i64>,
}

impl Desktop {
    fn hub(&self, voices: &[String]) -> Result<Hub, String> {
        let learning = self.study.learning().map_err(|e| e.to_string())?;
        Ok(Hub {
            version: self.version,
            version_name: env!("CARGO_PKG_VERSION"),
            snapshot: self.study.snapshot().map_err(|e| e.to_string())?,
            exam_days: self.prefs.days(learning.metrics.today),
            prefs: self.prefs.clone(),
            settings: self.settings,
            terms: self.glossary.terms(None),
            voices: voices.to_vec(),
            learning,
        })
    }

    fn expect_version(&self, version: u64) -> Result<(), String> {
        if version != self.version || !self.hub_open {
            return Err("另一窗口已更新学习记录，请确认当前内容后重试。".into());
        }
        Ok(())
    }

    fn apply_hub_action(&mut self, version: u64, action: Action) -> Result<(), String> {
        self.expect_version(version)?;
        self.study.act(action).map_err(|e| e.to_string())?;
        self.changed();
        Ok(())
    }

    // 同一代只接受一次变更。面板关闭后，来自上一个页面的点击不能替换会话。
    fn changed(&mut self) {
        self.version = self.version.wrapping_add(1);
        if self.page.is_some() {
            self.requested = std::time::Instant::now();
            self.generation = self.generation.wrapping_add(1);
            self.keep_panel_position = true;
        }
    }
}

pub fn notify(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("dashboard") {
        if let Err(error) = window.emit_to("dashboard", "hub-changed", ()) {
            eprintln!("学习中心刷新失败：{error}");
        }
    }
}

#[tauri::command]
pub fn hub_view(app: AppHandle) -> Result<Hub, String> {
    let voice = app.state::<Speech>();
    let voices = voice.voices();
    app.state::<Shared>()
        .lock()
        .map_err(|_| LOCK_ERROR)?
        .hub(voices)
}

#[tauri::command]
pub fn hub_history(app: AppHandle, version: u64, offset: u32) -> Result<Vec<Entry>, String> {
    let state = app.state::<Shared>();
    let d = state.lock().map_err(|_| LOCK_ERROR)?;
    d.expect_version(version)?;
    d.study.history(offset, 100).map_err(|e| e.to_string())
}

fn change(
    app: &AppHandle,
    apply: impl FnOnce(&mut Desktop) -> Result<(), String>,
) -> Result<Hub, String> {
    let voice = app.state::<Speech>();
    let voices = voice.voices();
    let (hub, status, resize, quiet, panel_open) = {
        let state = app.state::<Shared>();
        let mut d = state.lock().map_err(|_| LOCK_ERROR)?;
        let before = d.settings;
        let old_voice = (d.prefs.voice_enabled, d.prefs.voice.clone(), d.prefs.rate);
        apply(&mut d)?;
        let changed = old_voice != (d.prefs.voice_enabled, d.prefs.voice.clone(), d.prefs.rate);
        (
            d.hub(voices)?,
            (before != d.settings).then(|| d.status()),
            before.size != d.settings.size,
            changed,
            d.page.is_some(),
        )
    };
    if quiet {
        voice.stop(None, None);
    }
    if let Some(status) = status {
        crate::notify_pet(app, status)?;
    }
    if resize {
        window_manager::resize_pet(app).map_err(|e| e.to_string())?;
    }
    if panel_open {
        window_manager::refresh_panel(app, false).map_err(|e| e.to_string())?;
    }
    Ok(hub)
}

#[tauri::command]
pub fn hub_act(app: AppHandle, version: u64, action: Action) -> Result<Hub, String> {
    change(&app, |d| d.apply_hub_action(version, action))
}

#[tauri::command]
pub fn hub_save(app: AppHandle, version: u64, prefs: Preferences) -> Result<Hub, String> {
    change(&app, |d| {
        d.expect_version(version)?;
        let mut scheduler = d.scheduler.clone();
        scheduler.configure(&d.study, &prefs.reminder)?;
        prefs.save(&mut d.study)?;
        d.scheduler = scheduler;
        d.prefs = prefs;
        d.changed();
        Ok(())
    })
}

#[tauri::command]
pub fn hub_appearance(app: AppHandle, version: u64, settings: Settings) -> Result<Hub, String> {
    change(&app, |d| {
        d.expect_version(version)?;
        d.study.save_settings(settings).map_err(|e| e.to_string())?;
        d.settings = settings;
        d.changed();
        Ok(())
    })
}

#[tauri::command]
pub fn hub_term(
    app: AppHandle,
    version: u64,
    id: String,
    favorite: bool,
    state: TermState,
) -> Result<Hub, String> {
    change(&app, |d| {
        d.expect_version(version)?;
        d.glossary
            .update(&mut d.study, id, Mark { favorite, state })?;
        d.changed();
        Ok(())
    })
}

#[tauri::command]
pub fn panel_term(
    app: AppHandle,
    generation: u32,
    id: String,
    favorite: bool,
    state: TermState,
) -> Result<View, String> {
    let view = {
        let shared = app.state::<Shared>();
        let mut guard = shared.lock().map_err(|_| LOCK_ERROR)?;
        let d = &mut *guard;
        if d.generation != generation || !matches!(d.page, Some(Page::Review | Page::Quiz)) {
            return d.view();
        }
        d.glossary
            .update(&mut d.study, id, Mark { favorite, state })?;
        d.changed();
        d.view()?
    };
    notify(&app);
    Ok(view)
}

#[tauri::command]
pub async fn speak(window: WebviewWindow, text: String, token: String) -> Result<(), String> {
    let app = window.app_handle().clone();
    if !matches!(window.label(), "panel" | "dashboard") || !window.is_visible().unwrap_or(false) {
        return Err("请打开学习窗口后再朗读。".into());
    }
    let (line, request) = {
        let shared = app.state::<Shared>();
        let d = shared.lock().map_err(|_| LOCK_ERROR)?;
        if (window.label() == "panel" && !matches!(d.page, Some(Page::Quiz | Page::Review)))
            || (window.label() == "dashboard" && !d.hub_open)
        {
            return Err("学习窗口已关闭。".into());
        }
        if !d.prefs.voice_enabled {
            return Err("本地朗读已关闭。".into());
        }
        let line = Line::new(text, d.prefs.voice.clone(), d.prefs.rate)?;
        (line, app.state::<Speech>().start(window.label(), token)?)
    };
    if crate::preview() {
        eprintln!("Preview speech: requested rate={}", line.rate);
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        app.state::<Speech>().play(&LocalSpeech, request, &line)
    })
    .await
    .map_err(|_| "本地朗读已中断。")?;
    if crate::preview() {
        eprintln!("Preview speech: finished ok={}", result.is_ok());
    }
    result
}

#[tauri::command]
pub fn stop_speech(window: WebviewWindow, token: String) {
    window
        .state::<Speech>()
        .stop(Some(window.label()), Some(&token));
    if crate::preview() {
        eprintln!("Preview speech: stopped");
    }
}

#[tauri::command]
pub fn open_project() -> Result<(), String> {
    crate::platform::open_project()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{study::Study, Intent};
    use std::path::Path;

    #[test]
    fn two_windows_settle_once_and_ignore_a_replaced_session() {
        let mut d = Desktop::new(Study::open(Path::new(":memory:")).unwrap()).unwrap();
        d.hub_open = true;
        d.transition(Intent::Quiz).unwrap();
        let generation = d.generation;
        let hub = d.hub(&[]).unwrap();
        let session_id = hub.snapshot.session.unwrap().session_id;
        let action = Action::Submit {
            session_id: session_id.clone(),
            option_id: "gt".into(),
        };
        d.apply_hub_action(hub.version, action.clone()).unwrap();
        assert!(d.apply_hub_action(hub.version, action.clone()).is_err());
        let view = d.apply(action, generation).unwrap();
        assert!(
            view.snapshot
                .unwrap()
                .session
                .unwrap()
                .answer
                .unwrap()
                .correct
        );
        d.apply_hub_action(
            d.version,
            Action::Retry {
                session_id: session_id.clone(),
            },
        )
        .unwrap();
        assert!(d
            .apply_hub_action(
                d.version,
                Action::Submit {
                    session_id,
                    option_id: "gt".into()
                }
            )
            .is_err());
        let info = d.hub(&[]).unwrap();
        assert_eq!(info.learning.metrics.attempts, 1);
        assert!(info.snapshot.session.unwrap().answer.is_none());
        assert_eq!(info.snapshot.records.len(), 1);
        let panel = serde_json::to_string(&d.view().unwrap()).unwrap();
        assert!(!panel.contains("correctOptionId") && !panel.contains("explanationJa"));
    }
}
