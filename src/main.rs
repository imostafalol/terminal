#![windows_subsystem = "windows"]
//! Parsi Terminal — a modern tabbed terminal for Windows with first-class Parsi support.

mod app;
mod bidi;
mod config;
mod fonts;
mod input;
mod layout;
mod pane;
mod render;
mod ui;
mod util;

use app::*;
use render::Gfx;
use std::cell::RefCell;
use std::collections::HashMap;
use util::{hi_word, lo_word, wide};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    static APP: RefCell<*mut App> = const { RefCell::new(std::ptr::null_mut()) };
}

fn app() -> Option<&'static mut App> {
    APP.with(|a| {
        let p = *a.borrow();
        if p.is_null() {
            None
        } else {
            Some(unsafe { &mut *p })
        }
    })
}

struct Args {
    profile: Option<String>,
    dir: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args { profile: None, dir: None };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "-p" | "--profile" => a.profile = it.next(),
            "-d" | "--dir" | "--startingDirectory" => a.dir = it.next(),
            other => {
                if a.dir.is_none() && std::path::Path::new(other).is_dir() {
                    a.dir = Some(other.to_string());
                }
            }
        }
    }
    if let Some(d) = &mut a.dir {
        // "C:\path\" from Explorer's %V can end with a stray quote.
        *d = d.trim_end_matches('"').to_string();
    }
    a
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("Parsi Terminal crashed: {info}\n{}", std::backtrace::Backtrace::force_capture());
        config::log(&msg);
        util::message_box(None, &format!("{info}\n\nDetails were written to {}", config::log_path().display()), "Parsi Terminal");
    }));
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if let Err(e) = run() {
        config::log(&format!("fatal: {e}"));
        util::message_box(None, &format!("Parsi Terminal could not start:\n{e}"), "Parsi Terminal");
    }
}

fn run() -> Result<()> {
    let args = parse_args();
    let settings = config::Settings::load();
    unsafe {
        let hinst = GetModuleHandleW(None)?;
        let class = w!("ParsiTerminalWindow");
        let icon = LoadIconW(Some(hinst.into()), PCWSTR(1 as _)).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            hIcon: icon,
            hIconSm: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let dpi = GetDpiForSystem().max(96);
        let scale = dpi as f32 / 96.0;
        let w = (settings.window_width.clamp(400, 4000) as f32 * scale) as i32;
        let h = (settings.window_height.clamp(300, 3000) as f32 * scale) as i32;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("Parsi Terminal"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            w,
            h,
            None,
            None,
            Some(hinst.into()),
            None,
        )?;
        let dpi = GetDpiForWindow(hwnd).max(96);
        let scale = dpi as f32 / 96.0;
        let dark: BOOL = TRUE;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, std::mem::size_of::<BOOL>() as u32);

        let gfx = Gfx::new(&settings, scale)?;
        let pal = Palette::from_settings(&settings);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let app = Box::new(App {
            hwnd,
            gfx,
            settings_mtime: std::fs::metadata(config::settings_path()).and_then(|m| m.modified()).ok(),
            settings,
            pal,
            tabs: Vec::new(),
            active: 0,
            panes: HashMap::new(),
            next_id: 1,
            scale,
            width: (rc.right - rc.left) as f32,
            height: (rc.bottom - rc.top) as f32,
            hits: RefCell::new(Vec::new()),
            hit_clip: RefCell::new(None),
            hover: None,
            pressed_caption: None,
            menu_open: false,
            popup: None,
            input: None,
            toast: None,
            settings_nav: 0,
            settings_scroll: 0.0,
            settings_content_h: RefCell::new(0.0),
            blink_on: true,
            focused: true,
            drag: Drag::None,
            pane_rects: Vec::new(),
            dividers: Vec::new(),
            fullscreen: None,
            tracking: false,
            mouse: (0.0, 0.0),
            last_mouse_cell: (0, 0),
        });
        let ptr = Box::into_raw(app);
        APP.with(|a| *a.borrow_mut() = ptr);
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        {
            let a = &mut *ptr;
            let profile = args.profile.as_ref().map(|n| a.settings.profile_by_name(n));
            a.new_tab(profile, args.dir.clone());
            SetTimer(Some(hwnd), TIMER_BLINK, GetCaretBlinkTime().clamp(300, 1200), None);
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
        // first-run: create Start menu shortcut with the launch hotkey if missing
        {
            let lnk = std::env::var("APPDATA")
                .map(|a| std::path::PathBuf::from(a).join("Microsoft\\Windows\\Start Menu\\Programs\\Parsi Terminal.lnk"))
                .ok();
            if let Some(l) = lnk {
                if !l.exists() {
                    let a = &*ptr;
                    let _ = util::apply_launch_hotkey(&a.settings.launch_hotkey);
                }
            }
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|a| *a.borrow_mut() = std::ptr::null_mut());
        let app = Box::from_raw(ptr);
        drop(app);
    }
    Ok(())
}

fn frame_size(hwnd: HWND) -> (i32, i32) {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        let pad = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
        (GetSystemMetricsForDpi(SM_CXFRAME, dpi) + pad, GetSystemMetricsForDpi(SM_CYFRAME, dpi) + pad)
    }
}

fn client_point(hwnd: HWND, lparam: LPARAM, screen: bool) -> (f32, f32) {
    let mut pt = POINT { x: lo_word(lparam.0), y: hi_word(lparam.0) };
    if screen {
        unsafe {
            let _ = ScreenToClient(hwnd, &mut pt);
        }
    }
    (pt.x as f32, pt.y as f32)
}

fn caption_ht(a: &Act) -> Option<u32> {
    match a {
        Act::Min => Some(HTMINBUTTON),
        Act::Max => Some(HTMAXBUTTON),
        Act::Close => Some(HTCLOSE),
        _ => None,
    }
}

fn act_from_ht(ht: u32) -> Option<Act> {
    match ht {
        HTMINBUTTON => Some(Act::Min),
        HTMAXBUTTON => Some(Act::Max),
        HTCLOSE => Some(Act::Close),
        _ => None,
    }
}

fn do_caption(hwnd: HWND, a: &Act) {
    unsafe {
        match a {
            Act::Min => {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
            Act::Max => {
                if IsZoomed(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
            }
            Act::Close => {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            _ => {}
        }
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let Some(app) = app() else {
            if msg == WM_NCCALCSIZE && wparam.0 != 0 {
                return custom_nccalc(hwnd, lparam, false);
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        };
        match msg {
            WM_NCCALCSIZE => {
                if wparam.0 != 0 && app.fullscreen.is_none() {
                    return custom_nccalc(hwnd, lparam, true);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_NCHITTEST => {
                let def = DefWindowProcW(hwnd, msg, wparam, lparam);
                if def.0 as u32 != HTCLIENT || app.fullscreen.is_some() {
                    return def;
                }
                let (x, y) = client_point(hwnd, lparam, true);
                let maximized = IsZoomed(hwnd).as_bool();
                if !maximized && y < app.s(5.0) {
                    return LRESULT(HTTOP as isize);
                }
                if y < app.tabbar_h() {
                    if app.popup.is_some() || app.input.is_some() {
                        return LRESULT(HTCLIENT as isize);
                    }
                    match app.hit(x, y) {
                        Some(a) => {
                            if let Some(ht) = caption_ht(&a) {
                                return LRESULT(ht as isize);
                            }
                            if a == Act::MenuBg {
                                return LRESULT(HTCLIENT as isize);
                            }
                            return LRESULT(HTCLIENT as isize);
                        }
                        None => return LRESULT(HTCAPTION as isize),
                    }
                }
                LRESULT(HTCLIENT as isize)
            }
            WM_NCMOUSEMOVE => {
                let a = act_from_ht(wparam.0 as u32);
                if a != app.hover {
                    app.hover = a;
                    app.invalidate();
                }
                if !app.tracking {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut t);
                    app.tracking = true;
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_NCMOUSELEAVE | 0x02A3 => {
                app.tracking = false;
                if app.hover.is_some() {
                    app.hover = None;
                    app.pressed_caption = None;
                    app.invalidate();
                }
                LRESULT(0)
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                if let Some(a) = act_from_ht(wparam.0 as u32) {
                    app.pressed_caption = Some(a);
                    app.invalidate();
                    return LRESULT(0);
                }
                if app.menu_open {
                    app.menu_open = false;
                    app.invalidate();
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_NCLBUTTONUP => {
                if let Some(a) = act_from_ht(wparam.0 as u32) {
                    if app.pressed_caption.as_ref() == Some(&a) {
                        app.pressed_caption = None;
                        app.hover = None;
                        do_caption(hwnd, &a);
                    }
                    app.pressed_caption = None;
                    app.invalidate();
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_NCRBUTTONUP => {
                if wparam.0 as u32 == HTCAPTION {
                    // system menu
                    let (x, y) = (lo_word(lparam.0), hi_word(lparam.0));
                    let menu = GetSystemMenu(hwnd, false);
                    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, Some(0), hwnd, None);
                    if cmd.0 != 0 {
                        let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(cmd.0 as usize), LPARAM(0));
                    }
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                app.paint();
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_SIZE => {
                let w = lo_word(lparam.0) as f32;
                let h = hi_word(lparam.0) as f32;
                if w > 0.0 && h > 0.0 {
                    app.width = (lparam.0 & 0xFFFF) as f32;
                    app.height = ((lparam.0 >> 16) & 0xFFFF) as f32;
                    if wparam.0 as u32 == SIZE_RESTORED && app.fullscreen.is_none() {
                        let mut wr = RECT::default();
                        let _ = GetWindowRect(hwnd, &mut wr);
                        app.settings.window_width = ((wr.right - wr.left) as f32 / app.scale) as i32;
                        app.settings.window_height = ((wr.bottom - wr.top) as f32 / app.scale) as i32;
                    }
                    app.relayout();
                    app.paint();
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let dpi = hi_word(wparam.0 as isize).max(96) as f32;
                app.scale = dpi / 96.0;
                let s = app.scale;
                app.gfx.reload_fonts(&app.settings, s);
                let r = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                app.relayout();
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
                mmi.ptMinTrackSize = POINT { x: 420, y: 260 };
                LRESULT(0)
            }
            pane::WM_APP_WAKE => {
                app.process_events();
                LRESULT(0)
            }
            WM_TIMER => {
                match wparam.0 {
                    TIMER_BLINK => {
                        if app.settings.cursor_blink && app.focused {
                            app.blink_on = !app.blink_on;
                            app.invalidate();
                        }
                    }
                    TIMER_TOAST => {
                        let _ = KillTimer(Some(hwnd), TIMER_TOAST);
                        app.toast = None;
                        app.invalidate();
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_SETFOCUS => {
                app.set_window_focus(true);
                LRESULT(0)
            }
            WM_KILLFOCUS => {
                app.set_window_focus(false);
                LRESULT(0)
            }
            WM_ACTIVATE => {
                if (wparam.0 & 0xFFFF) != 0 {
                    app.reload_settings_if_changed();
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let handled = app.key_down(wparam.0 as u16, lparam.0, msg == WM_SYSKEYDOWN);
                if handled {
                    LRESULT(0)
                } else {
                    DefWindowProcW(hwnd, msg, wparam, lparam)
                }
            }
            WM_KEYUP | WM_SYSKEYUP => {
                let vk = wparam.0 as u16;
                let handled = app.key_up(vk, lparam.0);
                if handled || vk == VK_MENU.0 || vk == VK_F10.0 {
                    LRESULT(0)
                } else {
                    DefWindowProcW(hwnd, msg, wparam, lparam)
                }
            }
            WM_CHAR | WM_SYSCHAR => {
                if app.char_input(wparam.0 as u32, msg == WM_SYSCHAR) {
                    LRESULT(0)
                } else {
                    DefWindowProcW(hwnd, msg, wparam, lparam)
                }
            }
            WM_SYSCOMMAND => {
                // Don't let a lone Alt open the window menu (it would steal keys from the terminal).
                if (wparam.0 & 0xFFF0) as u32 == SC_KEYMENU && lparam.0 == 0 {
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_MOUSEMOVE => {
                if !app.tracking {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut t);
                    app.tracking = true;
                }
                let (x, y) = client_point(hwnd, lparam, false);
                app.mouse_move(x, y, wparam.0);
                let cursor = match &app.hover {
                    Some(Act::Pane(_)) => IDC_IBEAM,
                    Some(Act::Divider(i)) => {
                        if app.dividers.get(*i).map(|d| d.vertical).unwrap_or(true) {
                            IDC_SIZEWE
                        } else {
                            IDC_SIZENS
                        }
                    }
                    _ => IDC_ARROW,
                };
                let cursor = match app.drag {
                    Drag::Divider(i) => {
                        if app.dividers.get(i).map(|d| d.vertical).unwrap_or(true) {
                            IDC_SIZEWE
                        } else {
                            IDC_SIZENS
                        }
                    }
                    Drag::Select(_) => IDC_IBEAM,
                    _ => cursor,
                };
                if let Ok(c) = LoadCursorW(None, cursor) {
                    SetCursor(Some(c));
                }
                LRESULT(0)
            }
            WM_SETCURSOR => {
                if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                    return LRESULT(1);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let _ = SetFocus(Some(hwnd));
                let (x, y) = client_point(hwnd, lparam, false);
                app.mouse_down(x, y, 0);
                LRESULT(0)
            }
            WM_MBUTTONDOWN => {
                let (x, y) = client_point(hwnd, lparam, false);
                app.mouse_down(x, y, 1);
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                let (x, y) = client_point(hwnd, lparam, false);
                app.mouse_down(x, y, 2);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = client_point(hwnd, lparam, false);
                app.mouse_up(x, y, 0);
                LRESULT(0)
            }
            WM_MBUTTONUP => {
                let (x, y) = client_point(hwnd, lparam, false);
                app.mouse_up(x, y, 1);
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                let (x, y) = client_point(hwnd, lparam, false);
                app.mouse_up(x, y, 2);
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let (x, y) = client_point(hwnd, lparam, true);
                let delta = hi_word(wparam.0 as isize);
                app.wheel(x, y, delta);
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                app.settings.save();
                for p in app.panes.values() {
                    p.shutdown();
                }
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe fn custom_nccalc(hwnd: HWND, lparam: LPARAM, _app: bool) -> LRESULT {
    let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
    let (fx, fy) = frame_size(hwnd);
    let r = &mut params.rgrc[0];
    r.left += fx;
    r.right -= fx;
    r.bottom -= fy;
    if IsZoomed(hwnd).as_bool() {
        r.top += fy;
    }
    LRESULT(0)
}

#[allow(dead_code)]
fn _w(s: &str) -> Vec<u16> {
    wide(s)
}
