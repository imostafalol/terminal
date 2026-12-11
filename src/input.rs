//! Keyboard and mouse encoding for the PTY.

use alacritty_terminal::term::TermMode;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, Default, Debug)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub win: bool,
}

pub fn current_mods() -> Mods {
    unsafe {
        let down = |vk: VIRTUAL_KEY| (GetKeyState(vk.0 as i32) as u16 & 0x8000) != 0;
        Mods {
            shift: down(VK_SHIFT),
            ctrl: down(VK_CONTROL),
            alt: down(VK_MENU),
            win: down(VK_LWIN) || down(VK_RWIN),
        }
    }
}

/// Control key state flags as used by Windows console INPUT_RECORDs.
pub fn control_key_state(enhanced: bool) -> u32 {
    unsafe {
        let down = |vk: VIRTUAL_KEY| (GetKeyState(vk.0 as i32) as u16 & 0x8000) != 0;
        let toggled = |vk: VIRTUAL_KEY| (GetKeyState(vk.0 as i32) as u16 & 0x0001) != 0;
        let mut s = 0u32;
        if down(VK_RMENU) {
            s |= 0x0001;
        }
        if down(VK_LMENU) {
            s |= 0x0002;
        }
        if down(VK_RCONTROL) {
            s |= 0x0004;
        }
        if down(VK_LCONTROL) {
            s |= 0x0008;
        }
        if down(VK_SHIFT) {
            s |= 0x0010;
        }
        if toggled(VK_NUMLOCK) {
            s |= 0x0020;
        }
        if toggled(VK_SCROLL) {
            s |= 0x0040;
        }
        if toggled(VK_CAPITAL) {
            s |= 0x0080;
        }
        if enhanced {
            s |= 0x0100;
        }
        s
    }
}

/// win32-input-mode sequence: ESC [ Vk ; Sc ; Uc ; Kd ; Cs ; Rc _
pub fn win32_key(vk: u16, sc: u16, uc: u32, down: bool, cs: u32, repeat: u16) -> String {
    format!("\x1b[{};{};{};{};{};{}_", vk, sc, uc, if down { 1 } else { 0 }, cs, repeat.max(1))
}

fn mod_param(m: Mods) -> u8 {
    1 + (m.shift as u8) + (m.alt as u8) * 2 + (m.ctrl as u8) * 4
}

/// Legacy VT encoding for non-character keys. Returns None if the key produces text via WM_CHAR.
pub fn vt_special_key(vk: u16, m: Mods, mode: TermMode) -> Option<String> {
    let app_cursor = mode.contains(TermMode::APP_CURSOR);
    let mp = mod_param(m);
    let csi_letter = |c: char| -> String {
        if mp > 1 {
            format!("\x1b[1;{mp}{c}")
        } else if app_cursor {
            format!("\x1bO{c}")
        } else {
            format!("\x1b[{c}")
        }
    };
    let tilde = |n: u8| -> String {
        if mp > 1 {
            format!("\x1b[{n};{mp}~")
        } else {
            format!("\x1b[{n}~")
        }
    };
    let ss3 = |c: char| -> String {
        if mp > 1 {
            format!("\x1b[1;{mp}{c}")
        } else {
            format!("\x1bO{c}")
        }
    };
    let v = VIRTUAL_KEY(vk);
    let s = match v {
        VK_UP => csi_letter('A'),
        VK_DOWN => csi_letter('B'),
        VK_RIGHT => csi_letter('C'),
        VK_LEFT => csi_letter('D'),
        VK_HOME => csi_letter('H'),
        VK_END => csi_letter('F'),
        VK_INSERT => tilde(2),
        VK_DELETE => tilde(3),
        VK_PRIOR => tilde(5),
        VK_NEXT => tilde(6),
        VK_F1 => ss3('P'),
        VK_F2 => ss3('Q'),
        VK_F3 => ss3('R'),
        VK_F4 => ss3('S'),
        VK_F5 => tilde(15),
        VK_F6 => tilde(17),
        VK_F7 => tilde(18),
        VK_F8 => tilde(19),
        VK_F9 => tilde(20),
        VK_F10 => tilde(21),
        VK_F11 => tilde(23),
        VK_F12 => tilde(24),
        VK_SPACE if m.ctrl && !m.alt => "\0".to_string(),
        _ => return None,
    };
    Some(s)
}

/// Legacy VT encoding of a WM_CHAR character.
pub fn vt_char(ch: u32, m: Mods, alt_sys: bool) -> String {
    let mut out = String::new();
    let c = match ch {
        0x08 => {
            if m.ctrl {
                '\x08'
            } else {
                '\x7f'
            }
        }
        0x7f => '\x08',
        0x09 if m.shift => return "\x1b[Z".to_string(),
        0x0d if m.alt => return "\x1b\r".to_string(),
        _ => match char::from_u32(ch) {
            Some(c) => c,
            None => return out,
        },
    };
    if alt_sys {
        out.push('\x1b');
    }
    out.push(c);
    out
}

/// SGR mouse report.
pub fn sgr_mouse(button: u8, col: usize, row: usize, pressed: bool, m: Mods, motion: bool) -> String {
    let mut b = button as u32;
    if m.shift {
        b += 4;
    }
    if m.alt {
        b += 8;
    }
    if m.ctrl {
        b += 16;
    }
    if motion {
        b += 32;
    }
    format!("\x1b[<{};{};{}{}", b, col + 1, row + 1, if pressed { 'M' } else { 'm' })
}

pub fn is_modifier_vk(vk: u16) -> bool {
    matches!(
        VIRTUAL_KEY(vk),
        VK_SHIFT | VK_CONTROL | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_LCONTROL | VK_RCONTROL | VK_LMENU | VK_RMENU | VK_LWIN | VK_RWIN | VK_CAPITAL | VK_NUMLOCK | VK_SCROLL
    )
}
