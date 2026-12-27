mod character;
mod db;
#[cfg(test)]
mod desktop_tests;
mod platform;
mod profile;
pub mod speech;
pub mod study;
mod tray;
mod window_manager;

use character::Character;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use study::{Action, Settings, Snapshot, Study};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Intent {
    Menu,
    Quiz,
    Review,
    Settings,
    ResetPosition,
    AutoSleep,
    Sleep,
    Wake,
    Close,
    Show,
    Hide,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Page {
    Menu,
    Quiz,
    Review,
    Settings,
}

struct Desktop {
    study: Study,
    settings: Settings,
    sleeping: bool,
    visible: bool,
    page: Option<Page>,
    generation: u32,
    requested: std::time::Instant,
    keep_panel_position: bool,
}

#[derive(Serialize)]
struct View {
    generation: u32,
    page: Option<Page>,
    snapshot: Option<Snapshot>,
    settings: Settings,
    sleeping: bool,
}

#[derive(Clone, Copy, Serialize)]
struct PetStatus {
    settings: Settings,
    sleeping: bool,
    visible: bool,
    studying: bool,
}

impl Desktop {
    fn new(study: Study) -> Result<Self, study::StudyError> {
        Ok(Self {
            settings: study.settings()?,
            study,
            sleeping: false,
            visible: true,
            generation: 0,
            requested: std::time::Instant::now(),
            keep_panel_position: false,
            page: None,
        })
    }

    fn status(&self) -> PetStatus {
        PetStatus {
            settings: self.settings,
            sleeping: self.sleeping,
            visible: self.visible,
            studying: self.page.is_some(),
        }
    }

    fn view(&self) -> Result<View, String> {
        let snapshot = match self.page {
            None | Some(Page::Menu | Page::Settings) => None,
            Some(Page::Quiz) => Some(self.study.quiz_snapshot().map_err(|e| e.to_string())?),
            _ => Some(self.study.snapshot().map_err(|e| e.to_string())?),
        };
        Ok(self.with_snapshot(snapshot))
    }

    fn with_snapshot(&self, mut snapshot: Option<Snapshot>) -> View {
        // 历史含答案，只给复习页。即使刚从详情重新挑战，也不能带回旧答案。
        if self.page != Some(Page::Review) {
            if let Some(s) = snapshot.as_mut() {
                s.records.clear();
            }
        }
        View {
            generation: self.generation,
            page: self.page,
            snapshot,
            settings: self.settings,
            sleeping: self.sleeping,
        }
    }

    fn change_page(&mut self, page: Option<Page>) {
        self.page = page;
        self.keep_panel_position = false;
        self.generation = self.generation.wrapping_add(1);
    }

    fn transition(&mut self, intent: Intent) -> Result<(), String> {
        self.requested = std::time::Instant::now();
        match intent {
            Intent::Menu => self.change_page(Some(Page::Menu)),
            Intent::Quiz | Intent::Review | Intent::Settings => {
                let page = match intent {
                    Intent::Quiz => {
                        self.study.act(Action::Begin).map_err(|e| e.to_string())?;
                        Page::Quiz
                    }
                    Intent::Review => Page::Review,
                    _ => Page::Settings,
                };
                if page != Page::Settings {
                    self.sleeping = false;
                }
                self.visible = true;
                self.change_page(Some(page));
            }
            Intent::Hide | Intent::Close => {
                if matches!(intent, Intent::Hide) {
                    self.visible = false;
                }
                self.change_page(None);
            }
            Intent::AutoSleep => {
                // 计时到点与开题可能同时发生，最终由后端检查当前窗口。
                if self.page.is_none() && self.visible && self.settings.auto_sleep {
                    self.sleeping = true;
                }
            }
            Intent::Sleep | Intent::Wake | Intent::ResetPosition | Intent::Show => {
                match intent {
                    Intent::Sleep => self.sleeping = true,
                    Intent::Wake => self.sleeping = false,
                    _ => self.visible = true,
                }
                if self.page == Some(Page::Menu) {
                    self.change_page(None);
                }
            }
            Intent::Exit => {}
        }
        Ok(())
    }

    fn apply(&mut self, action: Action, generation: u32) -> Result<View, String> {
        let allowed = match action {
            Action::Challenge { .. } | Action::FlagExpression { .. } => {
                self.page == Some(Page::Review)
            }
            Action::Submit { .. } | Action::Retry { .. } | Action::MarkExpression { .. } => {
                self.page == Some(Page::Quiz)
            }
            _ => matches!(self.page, Some(Page::Quiz | Page::Review)),
        };
        if !allowed || generation != self.generation {
            return self.view();
        }
        if let (Some(Page::Quiz), Action::Master { question_id }) = (self.page, &action) {
            let current = self.study.quiz_snapshot().map_err(|e| e.to_string())?;
            if *question_id != current.question.id
                || current.session.as_ref().is_none_or(|s| s.answer.is_none())
            {
                return Ok(self.with_snapshot(Some(current)));
            }
        }
        let review_changed = matches!(
            action,
            Action::Master { .. } | Action::FlagExpression { .. }
        );
        let start = matches!(
            action,
            Action::Begin | Action::Retry { .. } | Action::Challenge { .. }
        );
        if start || review_changed {
            self.requested = std::time::Instant::now();
        }
        let snapshot = self.study.act(action).map_err(|e| e.to_string())?;
        if start {
            self.sleeping = false;
            self.page = Some(Page::Quiz);
        }
        if start || review_changed {
            // 旧复习事件不能撤销刚完成的掌握。原面板不移动，也不重置筛选。
            self.change_page(self.page);
            self.keep_panel_position = true;
        }
        Ok(self.with_snapshot(Some(snapshot)))
    }
}

type Shared = Mutex<Desktop>;
const LOCK_ERROR: &str = "学习状态暂时不可用，请重新启动 EvaMate。";

fn pet_size(app: &AppHandle) -> u16 {
    app.state::<Shared>()
        .lock()
        .map_or(220, |d| d.settings.size)
}

fn saved_position(app: &AppHandle) -> Option<(i32, i32)> {
    app.state::<Shared>()
        .lock()
        .ok()?
        .study
        .position()
        .unwrap_or_else(|error| {
            eprintln!("无法读取桌宠位置：{error}");
            None
        })
}

fn save_position(app: &AppHandle, x: i32, y: i32) -> Result<(), String> {
    app.state::<Shared>()
        .lock()
        .map_err(|_| LOCK_ERROR)?
        .study
        .save_position(x, y)
        .map_err(|e| e.to_string())
}

fn notify_pet(app: &AppHandle, status: PetStatus) -> Result<(), String> {
    tray::update(app, status.sleeping, status.visible);
    app.emit_to("pet", "pet-status", status)
        .map_err(|e| e.to_string())
}

fn dispatch(app: &AppHandle, intent: Intent) -> Result<(), String> {
    dispatch_from(app, intent, None)
}

fn dispatch_from(app: &AppHandle, intent: Intent, generation: Option<u32>) -> Result<(), String> {
    if preview() {
        eprintln!("Preview command: {intent:?}");
    }
    if matches!(intent, Intent::Exit) {
        if let Some(expected) = generation {
            if app
                .state::<Shared>()
                .lock()
                .map_err(|_| LOCK_ERROR)?
                .generation
                != expected
            {
                return Ok(());
            }
        }
        // Let both WebView2 controllers close before the event loop ends.
        for name in ["panel", "pet"] {
            if let Some(window) = app.get_webview_window(name) {
                if let Err(error) = window.destroy() {
                    eprintln!("关闭窗口失败：{error}");
                    app.exit(0);
                    break;
                }
            }
        }
        return Ok(());
    }
    let (status, changed, was_visible) = {
        let state = app.state::<Shared>();
        let mut d = state.lock().map_err(|_| LOCK_ERROR)?;
        if generation.is_some_and(|expected| d.generation != expected) {
            return Ok(());
        }
        let before = (d.generation, d.visible);
        d.transition(intent)?;
        (d.status(), before.0 != d.generation, before.1)
    };
    // 窗口位置与尺寸事件也需要读设置，不能持有学习锁调用系统窗口。
    if matches!(intent, Intent::Show | Intent::ResetPosition) || (!was_visible && status.visible) {
        window_manager::restore(app, matches!(intent, Intent::ResetPosition))
            .map_err(|e| e.to_string())?;
    }
    if changed && !status.studying {
        window_manager::hide(app, !status.visible).map_err(|e| e.to_string())?;
    }
    notify_pet(app, status)?;
    if !status.studying && (status.sleeping || !status.visible) {
        window_manager::release_panel(app).map_err(|e| e.to_string())?;
    } else if changed {
        window_manager::refresh_panel(app, status.studying).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn release_panel(app: AppHandle, generation: u32) -> Result<(), String> {
    {
        let state = app.state::<Shared>();
        let d = state.lock().map_err(|_| LOCK_ERROR)?;
        if generation != d.generation || d.page.is_some() {
            return Ok(());
        }
    }
    window_manager::release_panel(&app).map_err(|e| e.to_string())
}

#[tauri::command]
fn navigate(app: AppHandle, intent: Intent, generation: Option<u32>) -> Result<(), String> {
    dispatch_from(&app, intent, generation)
}

#[tauri::command]
fn current_view(state: State<'_, Shared>) -> Result<View, String> {
    state.lock().map_err(|_| LOCK_ERROR)?.view()
}

#[tauri::command]
fn pet_status(state: State<'_, Shared>) -> Result<PetStatus, String> {
    Ok(state.lock().map_err(|_| LOCK_ERROR)?.status())
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: State<'_, Shared>,
    settings: Settings,
    generation: u32,
) -> Result<View, String> {
    let (status, view, resize) = {
        let mut d = state.lock().map_err(|_| LOCK_ERROR)?;
        if d.page != Some(Page::Settings) || d.generation != generation {
            return d.view();
        }
        let resize = d.settings.size != settings.size;
        d.study.save_settings(settings).map_err(|e| e.to_string())?;
        d.settings = settings;
        (d.status(), d.view()?, resize)
    };
    notify_pet(&app, status)?;
    if resize {
        window_manager::resize_pet(&app).map_err(|e| e.to_string())?;
    }
    Ok(view)
}

#[tauri::command]
fn present(app: AppHandle, generation: u32) -> Result<(), String> {
    let (page, requested, keep_position) = {
        let state = app.state::<Shared>();
        let d = state.lock().map_err(|_| LOCK_ERROR)?;
        if generation != d.generation {
            return Ok(());
        }
        (d.page, d.requested, d.keep_panel_position)
    };
    if let Some(page) = page {
        if !keep_position
            || !app
                .get_webview_window("panel")
                .is_some_and(|w| w.is_visible().unwrap_or(false))
        {
            window_manager::present(&app, page).map_err(|e| e.to_string())?;
        }
        if preview() {
            eprintln!("Preview presented: {page:?} in {:?}", requested.elapsed());
        }
    }
    Ok(())
}

#[tauri::command]
fn act(
    app: AppHandle,
    state: State<'_, Shared>,
    action: Action,
    generation: u32,
) -> Result<View, String> {
    let (view, status) = {
        let mut d = state.lock().map_err(|_| LOCK_ERROR)?;
        let previous = d.sleeping;
        let view = d.apply(action, generation)?;
        (view, (previous != d.sleeping).then(|| d.status()))
    };
    if let Some(status) = status {
        notify_pet(&app, status)?;
    }
    Ok(view)
}

#[tauri::command]
fn character(state: State<'_, Character>) -> Result<serde_json::Value, String> {
    serde_json::to_value(state.inner()).map_err(|e| e.to_string())
}

#[tauri::command]
fn pet_ready(app: AppHandle) -> Result<(), String> {
    if !pet_status(app.state())?.visible {
        return Ok(());
    }
    window_manager::restore(&app, false).map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    if preview() {
        if let Err(e) = platform::verify(&app) {
            eprintln!("Preview check: {e}");
        }
    }
    Ok(())
}

fn preview() -> bool {
    std::env::args_os().any(|arg| arg == "--preview")
}

#[tauri::command]
fn tray_menu(
    window: tauri::WebviewWindow,
    menu: State<'_, tauri::menu::Menu<tauri::Wry>>,
) -> tauri::Result<()> {
    window.popup_menu_at(menu.inner(), tauri::LogicalPosition::new(14., 28.))
}

pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Err(error) = dispatch(app, Intent::Show) {
                eprintln!("无法恢复桌宠：{error}");
            }
        }))
        .setup(|app| {
            let root = app.path().app_data_dir()?;
            let args = std::env::args_os().skip(1).collect::<Vec<_>>();
            let data = profile::data_dir(&root, &args)?;
            let character = if args.iter().any(|a| a == "--orbit") {
                Character::builtin()
            } else {
                Character::load(&root.join("characters/local"))
            }
            .ok_or("内置角色资源无效")?;
            app.manage(character);
            std::fs::create_dir_all(&data)?;
            app.manage(Mutex::new(Desktop::new(Study::open(
                &data.join("learning.sqlite3"),
            )?)?));
            tray::install(app.handle())?;
            window_manager::create(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            character,
            pet_ready,
            pet_status,
            release_panel,
            save_settings,
            tray_menu,
            current_view,
            navigate,
            window_manager::drag_window,
            window_manager::finish_drag,
            present,
            act
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("EvaMate 启动失败：{error}");
    }
}
