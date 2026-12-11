//! Small Win32 helpers: strings, clipboard, dialogs, shell.

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

const CF_UNICODETEXT: u32 = 13;

pub fn set_clipboard(hwnd: HWND, text: &str) {
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let w: Vec<u16> = text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = w.len() * 2;
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                let _ = GlobalUnlock(h);
                let _ = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(h.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

pub fn get_clipboard(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return None;
        }
        let mut out = None;
        if let Ok(h) = GetClipboardData(CF_UNICODETEXT) {
            let hg = HGLOBAL(h.0);
            let p = GlobalLock(hg) as *const u16;
            if !p.is_null() {
                let mut len = 0usize;
                while *p.add(len) != 0 {
                    len += 1;
                }
                let s = std::slice::from_raw_parts(p, len);
                out = Some(String::from_utf16_lossy(s));
                let _ = GlobalUnlock(hg);
            }
        }
        let _ = CloseClipboard();
        out
    }
}

pub fn open_font_dialog(hwnd: HWND) -> Option<std::path::PathBuf> {
    unsafe {
        let mut buf = vec![0u16; 4096];
        let filter: Vec<u16> = "Font files (*.ttf;*.otf;*.ttc)\0*.ttf;*.otf;*.ttc;*.otc\0All files\0*.*\0\0".encode_utf16().collect();
        let title = wide("Add a font to Parsi Terminal");
        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(buf.as_mut_ptr()),
            nMaxFile: buf.len() as u32,
            lpstrTitle: PCWSTR(title.as_ptr()),
            Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
            ..Default::default()
        };
        if GetOpenFileNameW(&mut ofn).as_bool() {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
            Some(std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len])))
        } else {
            None
        }
    }
}

pub fn shell_open(target: &str) {
    unsafe {
        let t = wide(target);
        ShellExecuteW(None, w!("open"), PCWSTR(t.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

pub fn message_box(hwnd: Option<HWND>, text: &str, title: &str) {
    unsafe {
        let t = wide(text);
        let c = wide(title);
        MessageBoxW(hwnd, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), MB_OK | MB_ICONINFORMATION);
    }
}

/// Create or update the Start Menu shortcut, with an optional global launch hotkey.
pub fn apply_launch_hotkey(hotkey: &str) -> std::result::Result<(), String> {
    use windows::Win32::System::Com::*;
    unsafe {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let appdata = std::env::var("APPDATA").map_err(|e| e.to_string())?;
        let lnk = std::path::PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs\\Parsi Terminal.lnk");
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        let wexe = wide(&exe.to_string_lossy());
        link.SetPath(PCWSTR(wexe.as_ptr())).map_err(|e| e.to_string())?;
        let desc = wide("Parsi Terminal");
        let _ = link.SetDescription(PCWSTR(desc.as_ptr()));
        let _ = link.SetIconLocation(PCWSTR(wexe.as_ptr()), 0);
        let hk = parse_hotkey(hotkey);
        link.SetHotkey(hk).map_err(|e| e.to_string())?;
        let pf: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        let wl = wide(&lnk.to_string_lossy());
        pf.Save(PCWSTR(wl.as_ptr()), true).map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// HOTKEYF_SHIFT=1, CONTROL=2, ALT=4 in the high byte; virtual key in the low byte.
pub fn parse_hotkey(s: &str) -> u16 {
    if s.eq_ignore_ascii_case("none") || s.is_empty() {
        return 0;
    }
    let mut mods = 0u16;
    let mut key = 0u16;
    for part in s.split('+') {
        match part.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= 2,
            "shift" => mods |= 1,
            "alt" => mods |= 4,
            k if k.len() == 1 => key = k.to_ascii_uppercase().as_bytes()[0] as u16,
            _ => {}
        }
    }
    (mods << 8) | key
}

pub fn lo_word(v: isize) -> i32 {
    (v & 0xFFFF) as i16 as i32
}
pub fn hi_word(v: isize) -> i32 {
    ((v >> 16) & 0xFFFF) as i16 as i32
}
