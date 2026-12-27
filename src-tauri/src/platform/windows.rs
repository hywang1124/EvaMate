use crate::character::Mask;

pub fn open_project() -> Result<(), String> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let url = windows_sys::w!("https://github.com/hywang1124/EvaMate");
    // SAFETY: 仅处理应用内的固定项目链接，不接受网页或文件路径输入。
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::w!("open"),
            url,
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err("无法打开浏览器，请访问 https://github.com/hywang1124/EvaMate".into())
    }
}
use tauri::Manager;
use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
};
use windows_core::Interface;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, GetWindowRgn, PtInRegion, SetWindowRgn, RGN_OR,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, KillTimer, SetTimer, ShowWindow, GWL_EXSTYLE, SPI_SETWORKAREA, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_NCDESTROY, WM_SETTINGCHANGE, WM_TIMER,
    WS_EX_TOPMOST,
};

// 只观察本进程唯一桌宠窗口的显示器消息。系统切换屏幕时往往连发多个消息，
// 等事件稳定后修正一次位置。正常待机没有轮询，也不订阅其他窗口的输入。
const DISPLAY_TIMER: usize = 0x4556_414d;
thread_local! {
    static DISPLAY_APP: std::cell::RefCell<Option<tauri::AppHandle>> = const { std::cell::RefCell::new(None) };
    static REARRANGE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn watch_display(window: &WebviewWindow) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0;
    // SAFETY: 在 setup 中由 HWND 所在线程注册，不传递裸的应用指针。
    let installed = unsafe { SetWindowSubclass(hwnd, Some(display_proc), DISPLAY_TIMER, 0) };
    if installed == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    DISPLAY_APP.set(Some(window.app_handle().clone()));
    Ok(())
}

unsafe extern "system" fn display_proc(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: comctl32 在所属 UI 线程上为此窗口派发消息，本函数仅消费私有定时器。
    unsafe {
        let rearrange = message == WM_DISPLAYCHANGE
            || (message == WM_SETTINGCHANGE && wp == SPI_SETWORKAREA as usize);
        if rearrange || message == WM_DPICHANGED {
            if rearrange {
                REARRANGE.set(true);
            }
            SetTimer(hwnd, DISPLAY_TIMER, 320, None);
        } else if message == WM_TIMER && wp == DISPLAY_TIMER {
            KillTimer(hwnd, DISPLAY_TIMER);
            if let Some(app) = DISPLAY_APP.with_borrow(Clone::clone) {
                if let Err(error) = crate::window_manager::display_changed(&app, REARRANGE.take()) {
                    eprintln!("无法更新显示器布局：{error}");
                }
            }
            return 0;
        } else if message == WM_NCDESTROY {
            KillTimer(hwnd, DISPLAY_TIMER);
            RemoveWindowSubclass(hwnd, Some(display_proc), id);
            DISPLAY_APP.take();
        }
        DefSubclassProc(hwnd, message, wp, lp)
    }
}

pub fn reduce_memory(window: &WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|view| {
        // SAFETY: with_webview runs on the owning UI thread, and no COM
        // object escapes it. Older WebView2 installations retain defaults.
        let result = unsafe {
            view.controller()
                .CoreWebView2()
                .and_then(|web| web.cast::<ICoreWebView2_19>())
                .and_then(|web| {
                    web.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW)
                })
        };
        if let Err(error) = result {
            eprintln!("WebView2 低内存模式不可用：{error}");
        }
    })
}

// Tao clears its initial "don't focus" flag after window creation. A later
// show (including the first show after the sprite loads) must not activate
// the window. Use the matching native hide so both transitions agree.
pub fn visible(window: &WebviewWindow, show: bool) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0;
    // SAFETY: the handle belongs to this live Tauri window.
    unsafe {
        ShowWindow(hwnd, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
    Ok(())
}

// Read back the region from the live HWND in the isolated preview profile.
// No desktop capture or inspection of other windows is required.
pub fn verify(app: &tauri::AppHandle) -> tauri::Result<()> {
    let pet = app
        .get_webview_window("pet")
        .ok_or(tauri::Error::WindowNotFound)?;
    let hwnd = pet.hwnd()?.0;
    let size = pet.inner_size()?;
    let mask = &app.state::<crate::character::Character>().mask;
    let mut expected = vec![false; (size.width * size.height) as usize];
    for (left, right, y) in mask.runs(size.width, size.height) {
        let row = y as usize * size.width as usize;
        expected[row + left as usize..row + right as usize].fill(true);
    }
    // SAFETY: the pet is live and the temporary region remains owned here.
    let (style, mismatches) = unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        if region.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let kind = GetWindowRgn(hwnd, region);
        let mismatches = expected
            .iter()
            .enumerate()
            .filter(|(i, solid)| {
                let x = (*i as u32 % size.width) as i32;
                let y = (*i as u32 / size.width) as i32;
                kind == 0 || (PtInRegion(region, x, y) != 0) != **solid
            })
            .count();
        DeleteObject(region);
        (GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32, mismatches)
    };
    let tray = app
        .tray_by_id("evamate")
        .and_then(|tray| tray.rect().ok().flatten());
    if let Some(rect) = &tray {
        eprintln!(
            "Preview tray: position={:?} size={:?}",
            rect.position, rect.size
        );
    }
    for screen in pet.available_monitors()? {
        eprintln!(
            "Preview display: {:?} {:?} scale={}",
            screen.position(),
            screen.size(),
            screen.scale_factor()
        );
    }
    eprintln!("Preview: size={size:?} scale={} monitors={} focused={} topmost={} tray_rect={} transparent={} mismatches={mismatches}",
        pet.scale_factor()?, pet.available_monitors()?.len(), pet.is_focused()?,
        style & WS_EX_TOPMOST != 0, tray.is_some(),
        expected.iter().filter(|&&solid| !solid).count());
    Ok(())
}

pub fn shape(window: &WebviewWindow, mask: &Mask) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    let size = window.inner_size().map_err(|e| e.to_string())?;
    let spans = mask.runs(size.width, size.height);
    if spans.is_empty() {
        return Err("窗口区域为空".to_owned());
    }
    // SAFETY: regions are private GDI handles until SetWindowRgn succeeds.
    // Windows then owns the combined region; temporary rows always stay ours.
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        if region.is_null() {
            return Err("无法创建桌宠轮廓".to_owned());
        }
        for (left, right, y) in spans {
            let row = CreateRectRgn(left, y, right, y + 1);
            let failed = row.is_null() || CombineRgn(region, region, row, RGN_OR) == 0;
            if !row.is_null() {
                DeleteObject(row);
            }
            if failed {
                DeleteObject(region);
                return Err("无法合成桌宠轮廓".to_owned());
            }
        }
        if SetWindowRgn(hwnd.0, region, 1) == 0 {
            DeleteObject(region);
            return Err("无法应用桌宠轮廓".to_owned());
        }
    }
    Ok(())
}
