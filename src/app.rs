//! Application state and behaviour (tabs, panes, settings, input).

use crate::config::{self, Profile, Settings};
use crate::input::{self, Mods};
use crate::layout::{DividerInfo, Node};
use crate::pane::{AppEvent, Pane};
use crate::render::{mix, Gfx, R};
use crate::util;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle};
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TIMER_BLINK: usize = 1;
pub const TIMER_TOAST: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Tab(usize),
    TabClose(usize),
    NewTab,
    Menu,
    Min,
    Max,
    Close,
    MenuBg,
    MenuProfile(usize),
    MenuSettings,
    MenuSplitRight,
    MenuSplitDown,
    MenuNewWindow,
    MenuAbout,
    Pane(u64),
    Divider(usize),
    Scrollbar(u64),
    SNav(usize),
    S(&'static str),
    SProfile(&'static str, usize),
    PopupBg,
    PopupCard,
    PopupItem(usize),
    InputBg,
    InputCard,
    InputField(usize),
    InputOk,
    InputCancel,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PopupKind {
    TermFont,
    ParsiFont,
    Theme,
    DefaultProfile,
    CursorShape,
    Hotkey,
    Antialias,
    Weight,
}

#[derive(Clone, Debug)]
pub struct PopupItem {
    pub label: String,
    pub value: String,
    pub badges: Vec<String>,
    pub preview_family: Option<String>,
}

pub struct Popup {
    pub kind: PopupKind,
    pub title: String,
    pub items: Vec<PopupItem>,
    pub filter: String,
    pub sel: usize,
    pub scroll: f32,
    pub current: String,
}

impl Popup {
    pub fn visible(&self) -> Vec<(usize, &PopupItem)> {
        let f = self.filter.to_lowercase();
        self.items.iter().enumerate().filter(|(_, it)| f.is_empty() || it.label.to_lowercase().contains(&f)).collect()
    }
}

pub struct InputDlg {
    pub title: String,
    pub fields: Vec<(String, String)>,
    pub focus: usize,
    pub edit_index: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TabKind {
    Term,
    Settings,
}

pub struct Tab {
    pub kind: TabKind,
    pub root: Option<Node>,
    pub focus: u64,
}

pub struct Palette {
    pub fg: u32,
    pub bg: u32,
    pub cursor: u32,
    pub sel: u32,
    pub ansi: [u32; 256],
    pub light: bool,
    pub chrome: u32,
    pub text: u32,
    pub accent: u32,
    pub card: u32,
}

impl Palette {
    pub fn from_settings(s: &Settings) -> Palette {
        let t = s.current_theme();
        let mut ansi = [0u32; 256];
        for i in 0..16 {
            ansi[i] = t.palette.get(i).map(|c| config::parse_hex(c)).unwrap_or(0x808080);
        }
        let levels = [0u32, 95, 135, 175, 215, 255];
        for i in 16..232 {
            let n = i - 16;
            ansi[i] = levels[n / 36] << 16 | levels[(n / 6) % 6] << 8 | levels[n % 6];
        }
        for i in 232..256 {
            let v = 8 + 10 * (i as u32 - 232);
            ansi[i] = v << 16 | v << 8 | v;
        }
        let bg = config::parse_hex(&t.background);
        let fg = config::parse_hex(&t.foreground);
        let light = t.light;
        Palette {
            fg,
            bg,
            cursor: config::parse_hex(&t.cursor),
            sel: config::parse_hex(&t.selection),
            ansi,
            light,
            chrome: if light { mix(bg, 0x000000, 0.06) } else { mix(bg, 0xFFFFFF, 0.045) },
            text: if light { 0x1A1A1A } else { 0xFFFFFF },
            accent: if light { 0x005FB8 } else { 0x60CDFF },
            card: if light { mix(bg, 0xFFFFFF, 0.7) } else { mix(bg, 0xFFFFFF, 0.06) },
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Drag {
    None,
    Tab(usize),
    Divider(usize),
    Scroll(u64, f32),
    Select(u64),
}

pub struct App {
    pub hwnd: HWND,
    pub gfx: Gfx,
    pub settings: Settings,
    pub settings_mtime: Option<std::time::SystemTime>,
    pub pal: Palette,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub panes: HashMap<u64, Pane>,
    pub next_id: u64,
    pub scale: f32,
    pub width: f32,
    pub height: f32,
    pub hits: RefCell<Vec<(R, Act)>>,
    pub hit_clip: RefCell<Option<R>>,
    pub hover: Option<Act>,
    pub pressed_caption: Option<Act>,
    pub menu_open: bool,
    pub popup: Option<Popup>,
    pub input: Option<InputDlg>,
    pub toast: Option<String>,
    pub settings_nav: usize,
    pub settings_scroll: f32,
    pub settings_content_h: RefCell<f32>,
    pub blink_on: bool,
    pub focused: bool,
    pub drag: Drag,
    pub pane_rects: Vec<(u64, R)>,
    pub dividers: Vec<DividerInfo>,
    pub fullscreen: Option<WINDOWPLACEMENT>,
    pub tracking: bool,
    pub mouse: (f32, f32),
    pub last_mouse_cell: (usize, usize),
}

pub fn scaled(v: f32, s: f32) -> f32 {
    (v * s).round()
}

impl App {
    pub fn s(&self, v: f32) -> f32 {
        scaled(v, self.scale)
    }

    pub fn tabbar_h(&self) -> f32 {
        self.s(40.0)
    }

    pub fn content_rect(&self) -> R {
        R::new(0.0, self.tabbar_h(), self.width, self.height)
    }

    // ---------------- tabs & panes ----------------

    pub fn new_tab(&mut self, profile: Option<Profile>, dir: Option<String>) {
        let profile = profile.unwrap_or_else(|| self.settings.profile_by_name(&self.settings.default_profile.clone()));
        let rect = self.content_rect();
        match self.spawn_pane(&profile, dir, rect) {
            Ok(id) => {
                self.tabs.push(Tab { kind: TabKind::Term, root: Some(Node::Leaf(id)), focus: id });
                self.active = self.tabs.len() - 1;
                self.menu_open = false;
                self.relayout();
            }
            Err(e) => self.show_toast(&e),
        }
    }

    fn spawn_pane(&mut self, profile: &Profile, dir: Option<String>, rect: R) -> Result<u64, String> {
        let id = self.next_id;
        self.next_id += 1;
        let pad = self.s(self.settings.padding);
        let cw = self.gfx.tf.cell_w;
        let ch = self.gfx.tf.cell_h;
        let cols = ((rect.w() - pad * 2.0) / cw).floor().max(2.0) as usize;
        let rows = ((rect.h() - pad * 2.0) / ch).floor().max(1.0) as usize;
        let pane = Pane::spawn(self.hwnd.0 as isize, id, profile, dir, cols, rows, cw as u16, ch as u16, self.settings.scrollback)?;
        {
            let mut t = pane.term.lock();
            t.set_options(self.term_config());
            t.is_focused = self.focused;
        }
        self.panes.insert(id, pane);
        Ok(id)
    }

    pub fn term_config(&self) -> alacritty_terminal::term::Config {
        let shape = match self.settings.cursor_shape.as_str() {
            "block" => CursorShape::Block,
            "underline" => CursorShape::Underline,
            _ => CursorShape::Beam,
        };
        alacritty_terminal::term::Config {
            scrolling_history: self.settings.scrollback,
            default_cursor_style: CursorStyle { shape, blinking: self.settings.cursor_blink },
            ..Default::default()
        }
    }

    pub fn split(&mut self, vertical: Option<bool>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        if tab.kind != TabKind::Term {
            return;
        }
        let focus = tab.focus;
        let profile = self.panes.get(&focus).map(|p| p.profile.clone()).unwrap_or_default();
        let rect = self.pane_rects.iter().find(|(id, _)| *id == focus).map(|(_, r)| *r).unwrap_or(self.content_rect());
        let vertical = vertical.unwrap_or(rect.w() >= rect.h() * 1.6);
        let half = if vertical { R::new(rect.l, rect.t, rect.l + rect.w() / 2.0, rect.b) } else { R::new(rect.l, rect.t, rect.r, rect.t + rect.h() / 2.0) };
        match self.spawn_pane(&profile, None, half) {
            Ok(id) => {
                let tab = &mut self.tabs[self.active];
                if let Some(root) = tab.root.take() {
                    tab.root = Some(root.split(focus, id, vertical));
                }
                tab.focus = id;
                self.relayout();
            }
            Err(e) => self.show_toast(&e),
        }
    }

    pub fn open_settings(&mut self, nav: Option<usize>) {
        if let Some(i) = self.tabs.iter().position(|t| t.kind == TabKind::Settings) {
            self.active = i;
        } else {
            self.tabs.push(Tab { kind: TabKind::Settings, root: None, focus: 0 });
            self.active = self.tabs.len() - 1;
        }
        if let Some(n) = nav {
            self.settings_nav = n;
            self.settings_scroll = 0.0;
        }
        self.menu_open = false;
        self.relayout();
    }

    pub fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(i);
        if let Some(root) = tab.root {
            let mut ids = Vec::new();
            root.leaves(&mut ids);
            for id in ids {
                self.panes.remove(&id);
            }
        }
        self.after_tab_removed(i);
    }

    fn after_tab_removed(&mut self, i: usize) {
        if self.tabs.is_empty() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            return;
        }
        if self.active > i || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
        }
        self.relayout();
    }

    pub fn close_pane(&mut self, id: u64) {
        let Some(ti) = self.tabs.iter().position(|t| t.root.as_ref().map(|r| r.contains(id)).unwrap_or(false)) else {
            self.panes.remove(&id);
            return;
        };
        self.panes.remove(&id);
        let tab = &mut self.tabs[ti];
        let root = tab.root.take().unwrap();
        tab.root = root.remove(id);
        match &tab.root {
            None => {
                self.tabs.remove(ti);
                self.after_tab_removed(ti);
            }
            Some(r) => {
                if tab.focus == id {
                    let mut v = Vec::new();
                    r.leaves(&mut v);
                    tab.focus = v[0];
                }
                self.relayout();
            }
        }
    }

    pub fn close_focused(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        match tab.kind {
            TabKind::Settings => self.close_tab(self.active),
            TabKind::Term => {
                let f = tab.focus;
                self.close_pane(f);
            }
        }
    }

    pub fn focused_pane(&self) -> Option<&Pane> {
        let tab = self.tabs.get(self.active)?;
        if tab.kind != TabKind::Term {
            return None;
        }
        self.panes.get(&tab.focus)
    }

    pub fn focused_pane_id(&self) -> Option<u64> {
        self.focused_pane().map(|p| p.id)
    }

    pub fn set_focus_pane(&mut self, id: u64) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if tab.focus != id {
                let old = tab.focus;
                tab.focus = id;
                self.send_focus(old, false);
                self.send_focus(id, true);
            }
        }
    }

    fn send_focus(&self, id: u64, on: bool) {
        if let Some(p) = self.panes.get(&id) {
            let mode = {
                let mut t = p.term.lock();
                t.is_focused = on && self.focused;
                *t.mode()
            };
            if mode.contains(TermMode::FOCUS_IN_OUT) {
                p.write_str(if on { "\x1b[I" } else { "\x1b[O" });
            }
        }
    }

    pub fn tab_title(&self, i: usize) -> (String, String) {
        let tab = &self.tabs[i];
        match tab.kind {
            TabKind::Settings => ("Settings".into(), "settings".into()),
            TabKind::Term => {
                let p = self.panes.get(&tab.focus);
                let title = p.map(|p| if p.title.trim().is_empty() { p.profile.name.clone() } else { p.title.clone() }).unwrap_or_default();
                let icon = p.map(|p| p.profile.icon.clone()).unwrap_or_else(|| "generic".into());
                (title, icon)
            }
        }
    }

    /// Compute pane rectangles for the active tab and resize terminals.
    pub fn relayout(&mut self) {
        self.pane_rects.clear();
        self.dividers.clear();
        let content = self.content_rect();
        let gap = self.s(1.0).max(1.0);
        let pad = self.s(self.settings.padding);
        let cw = self.gfx.tf.cell_w;
        let ch = self.gfx.tf.cell_h;
        let sb = self.s(4.0);
        // Resize panes of all tabs so background tabs stay correct too.
        for (ti, tab) in self.tabs.iter().enumerate() {
            let Some(root) = &tab.root else { continue };
            let mut rects = Vec::new();
            let mut divs = Vec::new();
            root.layout(content, gap, &mut Vec::new(), &mut rects, &mut divs);
            for (id, r) in &rects {
                if let Some(p) = self.panes.get_mut(id) {
                    let cols = ((r.w() - pad * 2.0 - sb) / cw).floor().max(2.0) as usize;
                    let rows = ((r.h() - pad * 2.0) / ch).floor().max(1.0) as usize;
                    p.resize(cols, rows, cw as u16, ch as u16);
                }
            }
            if ti == self.active {
                self.pane_rects = rects;
                self.dividers = divs;
            }
        }
        self.invalidate();
    }

    pub fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn show_toast(&mut self, msg: &str) {
        self.toast = Some(msg.to_string());
        unsafe {
            SetTimer(Some(self.hwnd), TIMER_TOAST, 3500, None);
        }
        self.invalidate();
    }

    // ---------------- settings ----------------

    pub fn apply_settings(&mut self) {
        self.settings.sanitize();
        self.settings.save();
        self.settings_mtime = std::fs::metadata(config::settings_path()).and_then(|m| m.modified()).ok();
        self.pal = Palette::from_settings(&self.settings);
        let s = self.scale;
        self.gfx.reload_fonts(&self.settings, s);
        let cfg = self.term_config();
        for p in self.panes.values() {
            p.term.lock().set_options(cfg.clone());
        }
        self.relayout();
    }

    pub fn reload_settings_if_changed(&mut self) {
        let m = std::fs::metadata(config::settings_path()).and_then(|m| m.modified()).ok();
        if m.is_some() && m != self.settings_mtime {
            self.settings = Settings::load();
            self.apply_settings();
            self.show_toast("Settings reloaded");
        }
    }

    pub fn open_popup(&mut self, kind: PopupKind) {
        let mut items = Vec::new();
        let (title, current) = match kind {
            PopupKind::TermFont | PopupKind::ParsiFont => {
                let parsi = kind == PopupKind::ParsiFont;
                let mut fams = self.gfx.fonts.families.clone();
                if parsi {
                    fams.sort_by_key(|f| (!f.user, !f.parsi, f.name.to_lowercase()));
                } else {
                    fams.sort_by_key(|f| (!f.user, !f.mono, f.name.to_lowercase()));
                }
                for f in fams {
                    let mut badges = Vec::new();
                    if f.user {
                        badges.push("Added".to_string());
                    }
                    if f.parsi {
                        badges.push("Parsi".to_string());
                    }
                    if f.mono {
                        badges.push("Mono".to_string());
                    }
                    items.push(PopupItem { label: f.name.clone(), value: f.name.clone(), badges, preview_family: Some(f.name.clone()) });
                }
                if parsi {
                    ("Parsi font".to_string(), self.gfx.tf.parsi_family.clone())
                } else {
                    ("Terminal font".to_string(), self.gfx.tf.family.clone())
                }
            }
            PopupKind::Theme => {
                for t in self.settings.all_themes() {
                    let badges = vec![if t.light { "Light".to_string() } else { "Dark".to_string() }];
                    items.push(PopupItem { label: t.name.clone(), value: t.name.clone(), badges, preview_family: None });
                }
                ("Color scheme".into(), self.settings.theme.clone())
            }
            PopupKind::DefaultProfile => {
                for p in &self.settings.profiles {
                    items.push(PopupItem { label: p.name.clone(), value: p.name.clone(), badges: vec![], preview_family: None });
                }
                ("Default profile".into(), self.settings.default_profile.clone())
            }
            PopupKind::CursorShape => {
                for (l, v) in [("Bar ( ┃ )", "bar"), ("Block ( █ )", "block"), ("Underline ( ▁ )", "underline")] {
                    items.push(PopupItem { label: l.into(), value: v.into(), badges: vec![], preview_family: None });
                }
                ("Cursor shape".into(), self.settings.cursor_shape.clone())
            }
            PopupKind::Hotkey => {
                for h in config::LAUNCH_HOTKEYS {
                    items.push(PopupItem { label: h.to_string(), value: h.to_string(), badges: vec![], preview_family: None });
                }
                ("Launch hotkey".into(), self.settings.launch_hotkey.clone())
            }
            PopupKind::Antialias => {
                for (l, v) in [("ClearType", "cleartype"), ("Grayscale", "grayscale")] {
                    items.push(PopupItem { label: l.into(), value: v.into(), badges: vec![], preview_family: None });
                }
                ("Text antialiasing".into(), self.settings.antialiasing.clone())
            }
            PopupKind::Weight => {
                for (l, v) in [("Thin", "100"), ("Extra light", "200"), ("Light", "300"), ("Normal", "400"), ("Medium", "500"), ("Semi-bold", "600"), ("Bold", "700")] {
                    items.push(PopupItem { label: l.into(), value: v.into(), badges: vec![], preview_family: None });
                }
                ("Font weight".into(), self.settings.font_weight.to_string())
            }
        };
        let sel = items.iter().position(|i| i.value == current).unwrap_or(0);
        let item_h = if matches!(kind, PopupKind::TermFont | PopupKind::ParsiFont) { self.s(56.0) } else { self.s(40.0) };
        let scroll = (sel as f32 * item_h - self.s(120.0)).max(0.0);
        self.popup = Some(Popup { kind, title, items, filter: String::new(), sel, scroll, current });
        self.invalidate();
    }

    pub fn popup_choose(&mut self, item_index: usize) {
        let Some(p) = self.popup.take() else { return };
        let Some(item) = p.items.get(item_index) else { return };
        let v = item.value.clone();
        match p.kind {
            PopupKind::TermFont => self.settings.font_family = v,
            PopupKind::ParsiFont => self.settings.parsi_font_family = v,
            PopupKind::Theme => self.settings.theme = v,
            PopupKind::DefaultProfile => self.settings.default_profile = v,
            PopupKind::CursorShape => self.settings.cursor_shape = v,
            PopupKind::Antialias => self.settings.antialiasing = v,
            PopupKind::Weight => self.settings.font_weight = v.parse().unwrap_or(400),
            PopupKind::Hotkey => {
                self.settings.launch_hotkey = v.clone();
                match util::apply_launch_hotkey(&v) {
                    Ok(()) => self.show_toast(&format!("Start menu shortcut updated: {v}")),
                    Err(e) => self.show_toast(&format!("Could not update shortcut: {e}")),
                }
            }
        }
        self.apply_settings();
    }

    pub fn settings_action(&mut self, a: &str) {
        let st = &mut self.settings;
        match a {
            "theme" => return self.open_popup(PopupKind::Theme),
            "cursor_shape" => return self.open_popup(PopupKind::CursorShape),
            "font" => return self.open_popup(PopupKind::TermFont),
            "parsi_font" => return self.open_popup(PopupKind::ParsiFont),
            "default_profile" => return self.open_popup(PopupKind::DefaultProfile),
            "hotkey" => return self.open_popup(PopupKind::Hotkey),
            "antialias" => return self.open_popup(PopupKind::Antialias),
            "weight" => return self.open_popup(PopupKind::Weight),
            "cursor_blink" => st.cursor_blink = !st.cursor_blink,
            "parsi_shaping" => st.parsi_shaping = !st.parsi_shaping,
            "copy_on_select" => st.copy_on_select = !st.copy_on_select,
            "right_click" => st.right_click_paste = !st.right_click_paste,
            "bold_bright" => st.bold_is_bright = !st.bold_is_bright,
            "win32_input" => st.win32_input_mode = !st.win32_input_mode,
            "size-" => st.font_size = (st.font_size - 1.0).max(6.0),
            "size+" => st.font_size = (st.font_size + 1.0).min(48.0),
            "lh-" => st.line_height = ((st.line_height - 0.05) * 100.0).round() / 100.0,
            "lh+" => st.line_height = ((st.line_height + 0.05) * 100.0).round() / 100.0,
            "ps-" => st.parsi_font_scale = ((st.parsi_font_scale - 0.05) * 100.0).round() / 100.0,
            "ps+" => st.parsi_font_scale = ((st.parsi_font_scale + 0.05) * 100.0).round() / 100.0,
            "pad-" => st.padding = (st.padding - 2.0).max(0.0),
            "pad+" => st.padding = (st.padding + 2.0).min(48.0),
            "sb-" => st.scrollback = st.scrollback.saturating_sub(1000).max(1000),
            "sb+" => st.scrollback = (st.scrollback + 1000).min(200_000),
            "add_font" => {
                if let Some(path) = util::open_font_dialog(self.hwnd) {
                    let before: Vec<String> = self.gfx.fonts.families.iter().map(|f| f.name.clone()).collect();
                    match crate::fonts::FontSystem::add_font_file(&path) {
                        Ok(_) => {
                            self.gfx.rebuild_collection(&self.settings);
                            let added: Vec<String> =
                                self.gfx.fonts.families.iter().filter(|f| !before.contains(&f.name)).map(|f| f.name.clone()).collect();
                            if added.is_empty() {
                                self.show_toast("Font added. It is already available in the font lists.");
                            } else {
                                self.show_toast(&format!("Font added: {}", added.join(", ")));
                                let is_parsi = self.gfx.fonts.families.iter().any(|f| f.name == added[0] && f.parsi);
                                self.open_popup(if is_parsi { PopupKind::ParsiFont } else { PopupKind::TermFont });
                            }
                        }
                        Err(e) => self.show_toast(&format!("Could not add font: {e}")),
                    }
                }
                return;
            }
            "fonts_folder" => {
                let _ = std::fs::create_dir_all(config::user_fonts_dir());
                util::shell_open(&config::user_fonts_dir().to_string_lossy());
                return;
            }
            "open_json" => {
                self.settings.save();
                util::shell_open(&config::settings_path().to_string_lossy());
                return;
            }
            "open_folder" => {
                util::shell_open(&config::config_dir().to_string_lossy());
                return;
            }
            "reset" => {
                let profiles = std::mem::take(&mut self.settings.profiles);
                self.settings = Settings::default();
                self.settings.profiles = profiles;
                self.show_toast("Settings reset to defaults");
            }
            "detect" => {
                let found = config::detect_profiles();
                let mut n = 0;
                for p in found {
                    if !self.settings.profiles.iter().any(|q| q.name == p.name) {
                        self.settings.profiles.push(p);
                        n += 1;
                    }
                }
                self.show_toast(&if n == 0 { "No new shells found".to_string() } else { format!("Added {n} profile(s)") });
            }
            "add_profile" => {
                self.input = Some(InputDlg {
                    title: "New profile".into(),
                    fields: vec![
                        ("Name".into(), String::new()),
                        ("Command line".into(), String::new()),
                        ("Starting directory".into(), "%USERPROFILE%".into()),
                    ],
                    focus: 0,
                    edit_index: None,
                });
                self.invalidate();
                return;
            }
            "apply_hotkey" => {
                let hk = self.settings.launch_hotkey.clone();
                match util::apply_launch_hotkey(&hk) {
                    Ok(()) => self.show_toast(&format!("Start menu shortcut updated: {hk}")),
                    Err(e) => self.show_toast(&format!("Could not update shortcut: {e}")),
                }
                return;
            }
            _ => return,
        }
        self.apply_settings();
    }

    pub fn profile_action(&mut self, a: &str, i: usize) {
        if i >= self.settings.profiles.len() {
            return;
        }
        match a {
            "toggle" => {
                let p = &mut self.settings.profiles[i];
                p.hidden = !p.hidden;
            }
            "delete" => {
                if self.settings.profiles.len() > 1 {
                    self.settings.profiles.remove(i);
                } else {
                    self.show_toast("At least one profile is needed");
                    return;
                }
            }
            "edit" => {
                let p = self.settings.profiles[i].clone();
                self.input = Some(InputDlg {
                    title: "Edit profile".into(),
                    fields: vec![("Name".into(), p.name), ("Command line".into(), p.command_line), ("Starting directory".into(), p.starting_directory)],
                    focus: 1,
                    edit_index: Some(i),
                });
                self.invalidate();
                return;
            }
            "open" => {
                let p = self.settings.profiles[i].clone();
                self.new_tab(Some(p), None);
                return;
            }
            _ => return,
        }
        self.apply_settings();
    }

    pub fn input_ok(&mut self) {
        let Some(dlg) = self.input.take() else { return };
        let name = dlg.fields[0].1.trim().to_string();
        let cmd = dlg.fields[1].1.trim().to_string();
        let dir = dlg.fields[2].1.trim().to_string();
        if name.is_empty() || cmd.is_empty() {
            self.show_toast("Name and command line are required");
            self.input = Some(dlg);
            return;
        }
        let lower = cmd.to_lowercase();
        let icon = if lower.contains("pwsh") {
            "pwsh"
        } else if lower.contains("powershell") {
            "powershell"
        } else if lower.contains("cmd") {
            "cmd"
        } else if lower.contains("wsl") || lower.contains("ubuntu") {
            "wsl"
        } else if lower.contains("bash") || lower.contains("zsh") || lower.contains("fish") {
            "bash"
        } else {
            "generic"
        };
        let prof = Profile { name, command_line: cmd, starting_directory: dir, icon: icon.into(), hidden: false };
        match dlg.edit_index {
            Some(i) if i < self.settings.profiles.len() => {
                let old = self.settings.profiles[i].name.clone();
                if self.settings.default_profile == old {
                    self.settings.default_profile = prof.name.clone();
                }
                self.settings.profiles[i] = prof;
            }
            _ => self.settings.profiles.push(prof),
        }
        self.apply_settings();
    }

    // ---------------- clipboard ----------------

    pub fn copy_selection(&mut self) -> bool {
        let Some(p) = self.focused_pane() else { return false };
        let text = {
            let t = p.term.lock();
            t.selection_to_string()
        };
        if let Some(text) = text {
            if !text.is_empty() {
                util::set_clipboard(self.hwnd, &text);
                return true;
            }
        }
        false
    }

    pub fn clear_selection(&mut self) {
        if let Some(p) = self.focused_pane() {
            p.term.lock().selection = None;
        }
        self.invalidate();
    }

    pub fn has_selection(&self) -> bool {
        self.focused_pane().map(|p| p.term.lock().selection.as_ref().map(|s| !s.is_empty()).unwrap_or(false)).unwrap_or(false)
    }

    pub fn paste(&mut self) {
        let Some(text) = util::get_clipboard(self.hwnd) else { return };
        let Some(p) = self.focused_pane() else { return };
        let mode = *p.term.lock().mode();
        let mut t = text.replace("\r\n", "\r").replace('\n', "\r");
        if mode.contains(TermMode::BRACKETED_PASTE) {
            t = format!("\x1b[200~{}\x1b[201~", t.replace('\x1b', ""));
        }
        p.term.lock().scroll_display(Scroll::Bottom);
        p.write_str(&t);
    }

    // ---------------- app events ----------------

    pub fn process_events(&mut self) {
        crate::pane::clear_wake_flag();
        let events: Vec<AppEvent> = crate::pane::queue().lock().unwrap().drain(..).collect();
        for e in events {
            match e {
                AppEvent::Title(id, t) => {
                    if let Some(p) = self.panes.get_mut(&id) {
                        p.title = t;
                    }
                }
                AppEvent::ResetTitle(id) => {
                    if let Some(p) = self.panes.get_mut(&id) {
                        p.title = p.profile.name.clone();
                    }
                }
                AppEvent::Exit(id) => {
                    if self.panes.contains_key(&id) {
                        self.close_pane(id);
                    }
                }
                AppEvent::Clipboard(s) => util::set_clipboard(self.hwnd, &s),
                AppEvent::ClipboardLoad(id, f) => {
                    let text = util::get_clipboard(self.hwnd).unwrap_or_default();
                    if let Some(p) = self.panes.get(&id) {
                        p.write_str(&f(&text));
                    }
                }
                AppEvent::ColorRequest(id, idx, f) => {
                    let c = match idx {
                        0..=255 => self.pal.ansi[idx],
                        256 => self.pal.fg,
                        257 => self.pal.bg,
                        _ => self.pal.cursor,
                    };
                    let rgb = alacritty_terminal::vte::ansi::Rgb { r: (c >> 16) as u8, g: (c >> 8) as u8, b: c as u8 };
                    if let Some(p) = self.panes.get(&id) {
                        p.write_str(&f(rgb));
                    }
                }
                AppEvent::SizeRequest(id, f) => {
                    if let Some(p) = self.panes.get(&id) {
                        let ws = alacritty_terminal::event::WindowSize {
                            num_lines: p.rows as u16,
                            num_cols: p.cols as u16,
                            cell_width: self.gfx.tf.cell_w as u16,
                            cell_height: self.gfx.tf.cell_h as u16,
                        };
                        p.write_str(&f(ws));
                    }
                }
                AppEvent::Bell(_) => unsafe {
                    if !self.focused {
                        let fi = FLASHWINFO {
                            cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                            hwnd: self.hwnd,
                            dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
                            uCount: 3,
                            dwTimeout: 0,
                        };
                        let _ = FlashWindowEx(&fi);
                    }
                },
            }
        }
        self.invalidate();
    }

    // ---------------- keyboard ----------------

    fn take_chars(&self) -> (Vec<u32>, bool) {
        let mut chars = Vec::new();
        let mut dead = false;
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, Some(self.hwnd), WM_CHAR, WM_SYSDEADCHAR, PM_REMOVE).as_bool() {
                match msg.message {
                    WM_CHAR | WM_SYSCHAR => chars.push(msg.wParam.0 as u32),
                    _ => dead = true,
                }
            }
        }
        (chars, dead)
    }

    /// Returns true if handled.
    pub fn key_down(&mut self, vk: u16, lparam: isize, _sys: bool) -> bool {
        let m = input::current_mods();
        let k = VIRTUAL_KEY(vk);

        if self.input.is_some() {
            self.input_key(k, m);
            return true;
        }
        if self.popup.is_some() {
            self.popup_key(k);
            return true;
        }
        if self.menu_open && k == VK_ESCAPE {
            self.menu_open = false;
            self.invalidate();
            return true;
        }

        if self.shortcut(k, m) {
            let _ = self.take_chars();
            self.blink_on = true;
            self.invalidate();
            return true;
        }

        let Some(tab) = self.tabs.get(self.active) else { return false };
        if tab.kind != TabKind::Term {
            if k == VK_ESCAPE {
                return true;
            }
            return false;
        }
        let Some(p) = self.panes.get(&tab.focus) else { return false };
        if input::is_modifier_vk(vk) && !self.settings.win32_input_mode {
            return false;
        }
        let mode = *p.term.lock().mode();
        let sc = ((lparam >> 16) & 0xFF) as u16;
        let enhanced = (lparam >> 24) & 1 == 1;
        let repeat = (lparam & 0xFFFF) as u16;
        if self.settings.win32_input_mode {
            let (chars, dead) = self.take_chars();
            if dead {
                return true;
            }
            let cs = input::control_key_state(enhanced);
            let mut out = String::new();
            if vk == VK_PACKET.0 {
                for c in chars {
                    if let Some(ch) = char::from_u32(c) {
                        out.push(ch);
                    } else {
                        // surrogate halves: send as win32 records
                        out.push_str(&input::win32_key(0, 0, c, true, 0, 1));
                    }
                }
            } else if chars.is_empty() {
                out = input::win32_key(vk, sc, 0, true, cs, repeat);
            } else {
                for c in chars {
                    out.push_str(&input::win32_key(vk, sc, c, true, cs, repeat));
                }
            }
            if !input::is_modifier_vk(vk) {
                p.term.lock().scroll_display(Scroll::Bottom);
                p.term.lock().selection = None;
            }
            p.write_str(&out);
            self.blink_on = true;
            return true;
        }
        if let Some(seq) = input::vt_special_key(vk, m, mode) {
            let _ = self.take_chars();
            p.term.lock().scroll_display(Scroll::Bottom);
            p.write_str(&seq);
            self.blink_on = true;
            return true;
        }
        false
    }

    pub fn key_up(&mut self, vk: u16, lparam: isize) -> bool {
        if self.input.is_some() || self.popup.is_some() {
            return true;
        }
        if !self.settings.win32_input_mode {
            return false;
        }
        let Some(p) = self.focused_pane() else { return false };
        if vk == VK_PACKET.0 {
            return true;
        }
        let sc = ((lparam >> 16) & 0xFF) as u16;
        let enhanced = (lparam >> 24) & 1 == 1;
        let cs = input::control_key_state(enhanced);
        p.write_str(&input::win32_key(vk, sc, 0, false, cs, 1));
        true
    }

    pub fn char_input(&mut self, ch: u32, sys: bool) -> bool {
        if let Some(dlg) = &mut self.input {
            if ch >= 0x20 && ch != 0x7f {
                if let Some(c) = char::from_u32(ch) {
                    dlg.fields[dlg.focus].1.push(c);
                }
            }
            self.invalidate();
            return true;
        }
        if let Some(p) = &mut self.popup {
            if ch >= 0x20 && ch != 0x7f {
                if let Some(c) = char::from_u32(ch) {
                    p.filter.push(c);
                    p.sel = 0;
                    p.scroll = 0.0;
                }
            }
            self.invalidate();
            return true;
        }
        let Some(p) = self.focused_pane() else { return false };
        let m = input::current_mods();
        let s = if self.settings.win32_input_mode {
            char::from_u32(ch).map(|c| c.to_string()).unwrap_or_default()
        } else {
            input::vt_char(ch, m, sys)
        };
        p.term.lock().scroll_display(Scroll::Bottom);
        p.write_str(&s);
        self.blink_on = true;
        true
    }

    fn input_key(&mut self, k: VIRTUAL_KEY, m: Mods) {
        if self.input.is_none() {
            return;
        }
        match k {
            VK_ESCAPE => self.input = None,
            VK_RETURN => {
                let _ = self.take_chars();
                self.input_ok();
                return;
            }
            VK_TAB => {
                let _ = self.take_chars();
                let dlg = self.input.as_mut().unwrap();
                let n = dlg.fields.len();
                dlg.focus = if m.shift { (dlg.focus + n - 1) % n } else { (dlg.focus + 1) % n };
            }
            VK_BACK => {
                let _ = self.take_chars();
                let dlg = self.input.as_mut().unwrap();
                dlg.fields[dlg.focus].1.pop();
            }
            VK_V if m.ctrl => {
                let _ = self.take_chars();
                if let Some(t) = util::get_clipboard(self.hwnd) {
                    let dlg = self.input.as_mut().unwrap();
                    dlg.fields[dlg.focus].1.push_str(t.lines().next().unwrap_or(""));
                }
            }
            _ => {}
        }
        self.invalidate();
    }

    fn popup_key(&mut self, k: VIRTUAL_KEY) {
        let item_h = self.popup_item_h();
        let list_h = self.popup_list_h();
        if matches!(k, VK_ESCAPE | VK_RETURN | VK_BACK) {
            let _ = self.take_chars();
        }
        let Some(p) = &mut self.popup else { return };
        let n = p.visible().len();
        match k {
            VK_ESCAPE => {
                self.popup = None;
            }
            VK_RETURN => {
                let vis = p.visible();
                if let Some((idx, _)) = vis.get(p.sel) {
                    let idx = *idx;
                    self.popup_choose(idx);
                }
            }
            VK_DOWN => {
                if n > 0 {
                    p.sel = (p.sel + 1).min(n - 1);
                }
            }
            VK_UP => p.sel = p.sel.saturating_sub(1),
            VK_NEXT => {
                if n > 0 {
                    p.sel = (p.sel + 8).min(n - 1);
                }
            }
            VK_PRIOR => p.sel = p.sel.saturating_sub(8),
            VK_BACK => {
                p.filter.pop();
                p.sel = 0;
                p.scroll = 0.0;
            }
            _ => {}
        }
        // keep selection visible
        if let Some(p) = &mut self.popup {
            let top = p.sel as f32 * item_h;
            if top < p.scroll {
                p.scroll = top;
            }
            if top + item_h > p.scroll + list_h {
                p.scroll = top + item_h - list_h;
            }
        }
        self.invalidate();
    }

    pub fn popup_item_h(&self) -> f32 {
        match &self.popup {
            Some(p) if matches!(p.kind, PopupKind::TermFont | PopupKind::ParsiFont) => self.s(56.0),
            _ => self.s(40.0),
        }
    }

    pub fn popup_card(&self) -> R {
        let w = self.s(560.0).min(self.width - self.s(40.0));
        let h = self.s(600.0).min(self.height - self.s(80.0));
        let x = ((self.width - w) / 2.0).round();
        let y = ((self.height - h) / 2.0).round().max(self.s(20.0));
        R::xywh(x, y, w, h)
    }

    pub fn popup_list_h(&self) -> f32 {
        let c = self.popup_card();
        c.h() - self.s(120.0)
    }

    fn shortcut(&mut self, k: VIRTUAL_KEY, m: Mods) -> bool {
        let digit = if (0x31..=0x39).contains(&k.0) { Some((k.0 - 0x31) as usize) } else { None };
        let term_tab = self.tabs.get(self.active).map(|t| t.kind == TabKind::Term).unwrap_or(false);
        match (m.ctrl, m.shift, m.alt) {
            (true, true, false) => match k {
                VK_T => self.new_tab(None, None),
                VK_W => self.close_focused(),
                VK_N => spawn_new_window(),
                VK_C => {
                    if self.copy_selection() {
                        self.clear_selection();
                    }
                }
                VK_V => self.paste(),
                VK_TAB => self.cycle_tab(-1),
                VK_UP => self.scroll_focused(Scroll::Delta(1)),
                VK_DOWN => self.scroll_focused(Scroll::Delta(-1)),
                VK_HOME => self.scroll_focused(Scroll::Top),
                VK_END => self.scroll_focused(Scroll::Bottom),
                VK_OEM_COMMA => util::shell_open(&config::settings_path().to_string_lossy()),
                _ => {
                    if let Some(d) = digit {
                        let profs = self.settings.visible_profiles();
                        if let Some(p) = profs.get(d) {
                            self.new_tab(Some(p.clone()), None);
                        }
                    } else {
                        return false;
                    }
                }
            },
            (true, false, false) => match k {
                VK_TAB => self.cycle_tab(1),
                VK_OEM_COMMA => self.open_settings(None),
                VK_OEM_PLUS => self.zoom(1.0),
                VK_OEM_MINUS => self.zoom(-1.0),
                VK_0 => {
                    self.settings.font_size = 12.0;
                    self.apply_settings();
                }
                VK_INSERT => {
                    self.copy_selection();
                }
                VK_C if term_tab && self.has_selection() => {
                    self.copy_selection();
                    self.clear_selection();
                }
                VK_V if term_tab => self.paste(),
                _ => return false,
            },
            (true, false, true) => {
                if let Some(d) = digit {
                    if d < self.tabs.len() {
                        self.active = d;
                        self.relayout();
                    }
                } else {
                    return false;
                }
            }
            (false, true, true) => match k {
                VK_D => self.split(None),
                VK_OEM_PLUS => self.split(Some(true)),
                VK_OEM_MINUS => self.split(Some(false)),
                VK_LEFT => self.nudge(true, -0.03),
                VK_RIGHT => self.nudge(true, 0.03),
                VK_UP => self.nudge(false, -0.03),
                VK_DOWN => self.nudge(false, 0.03),
                _ => return false,
            },
            (false, false, true) => match k {
                VK_LEFT => self.move_focus(-1, 0),
                VK_RIGHT => self.move_focus(1, 0),
                VK_UP => self.move_focus(0, -1),
                VK_DOWN => self.move_focus(0, 1),
                VK_RETURN => self.toggle_fullscreen(),
                VK_F4 => unsafe {
                    let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                },
                _ => return false,
            },
            (false, true, false) => match k {
                VK_PRIOR => self.scroll_focused(Scroll::PageUp),
                VK_NEXT => self.scroll_focused(Scroll::PageDown),
                VK_INSERT => self.paste(),
                _ => return false,
            },
            (false, false, false) => match k {
                VK_F11 => self.toggle_fullscreen(),
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    pub fn zoom(&mut self, d: f32) {
        self.settings.font_size = (self.settings.font_size + d).clamp(6.0, 48.0);
        self.apply_settings();
    }

    pub fn cycle_tab(&mut self, d: i32) {
        if self.tabs.is_empty() {
            return;
        }
        let n = self.tabs.len() as i32;
        self.active = (((self.active as i32 + d) % n + n) % n) as usize;
        self.relayout();
    }

    fn nudge(&mut self, vertical: bool, delta: f32) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            let f = tab.focus;
            if let Some(root) = &mut tab.root {
                root.nudge(f, vertical, delta);
            }
        }
        self.relayout();
    }

    fn move_focus(&mut self, dx: i32, dy: i32) {
        let Some(cur) = self.focused_pane_id() else { return };
        let Some((_, cr)) = self.pane_rects.iter().find(|(id, _)| *id == cur).cloned() else { return };
        let (cx, cy) = ((cr.l + cr.r) / 2.0, (cr.t + cr.b) / 2.0);
        let mut best: Option<(f32, u64)> = None;
        for (id, r) in &self.pane_rects {
            if *id == cur {
                continue;
            }
            let ok = match (dx, dy) {
                (-1, _) => r.r <= cr.l + 2.0 && r.b > cr.t && r.t < cr.b,
                (1, _) => r.l >= cr.r - 2.0 && r.b > cr.t && r.t < cr.b,
                (_, -1) => r.b <= cr.t + 2.0 && r.r > cr.l && r.l < cr.r,
                _ => r.t >= cr.b - 2.0 && r.r > cr.l && r.l < cr.r,
            };
            if ok {
                let d = ((r.l + r.r) / 2.0 - cx).abs() + ((r.t + r.b) / 2.0 - cy).abs();
                if best.map(|b| d < b.0).unwrap_or(true) {
                    best = Some((d, *id));
                }
            }
        }
        if let Some((_, id)) = best {
            self.set_focus_pane(id);
            self.invalidate();
        }
    }

    pub fn scroll_focused(&mut self, s: Scroll) {
        if let Some(p) = self.focused_pane() {
            p.term.lock().scroll_display(s);
        }
        self.invalidate();
    }

    pub fn toggle_fullscreen(&mut self) {
        unsafe {
            let style = GetWindowLongW(self.hwnd, GWL_STYLE) as u32;
            if let Some(wp) = self.fullscreen.take() {
                SetWindowLongW(self.hwnd, GWL_STYLE, (style | WS_OVERLAPPEDWINDOW.0) as i32);
                let _ = SetWindowPlacement(self.hwnd, &wp);
                let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
            } else {
                let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(self.hwnd, &mut wp);
                let mon = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                if GetMonitorInfoW(mon, &mut mi).as_bool() {
                    self.fullscreen = Some(wp);
                    SetWindowLongW(self.hwnd, GWL_STYLE, (style & !WS_OVERLAPPEDWINDOW.0) as i32);
                    let r = mi.rcMonitor;
                    let _ = SetWindowPos(
                        self.hwnd,
                        Some(HWND_TOP),
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                    );
                }
            }
        }
    }

    // ---------------- mouse ----------------

    pub fn hit(&self, x: f32, y: f32) -> Option<Act> {
        let hits = self.hits.borrow();
        for (r, a) in hits.iter().rev() {
            if r.contains(x, y) {
                return Some(a.clone());
            }
        }
        None
    }

    pub fn cell_at(&self, id: u64, x: f32, y: f32) -> Option<(usize, usize, Side)> {
        let (_, r) = self.pane_rects.iter().find(|(pid, _)| *pid == id)?;
        let p = self.panes.get(&id)?;
        let pad = self.s(self.settings.padding);
        let cw = self.gfx.tf.cell_w;
        let ch = self.gfx.tf.cell_h;
        let fx = ((x - r.l - pad) / cw).max(0.0);
        let col = (fx.floor() as usize).min(p.cols.saturating_sub(1));
        let row = (((y - r.t - pad) / ch).floor().max(0.0) as usize).min(p.rows.saturating_sub(1));
        let side = if fx.fract() < 0.5 { Side::Left } else { Side::Right };
        Some((col, row, side))
    }

    fn grid_point(&self, id: u64, col: usize, row: usize) -> Point {
        let off = self.panes.get(&id).map(|p| p.term.lock().grid().display_offset()).unwrap_or(0);
        Point::new(Line(row as i32 - off as i32), Column(col))
    }

    fn mouse_report_mode(&self, id: u64) -> Option<TermMode> {
        let p = self.panes.get(&id)?;
        let mode = *p.term.lock().mode();
        if mode.intersects(TermMode::MOUSE_MODE) {
            Some(mode)
        } else {
            None
        }
    }

    pub fn mouse_down(&mut self, x: f32, y: f32, button: u8) {
        let hit = self.hit(x, y);
        let m = input::current_mods();
        if button == 1 {
            // middle
            if let Some(Act::Tab(i)) = hit {
                self.close_tab(i);
            } else if let Some(Act::Pane(id)) = hit {
                if let (Some(mode), false) = (self.mouse_report_mode(id), m.shift) {
                    let _ = mode;
                    if let Some((c, r, _)) = self.cell_at(id, x, y) {
                        if let Some(p) = self.panes.get(&id) {
                            p.write_str(&input::sgr_mouse(1, c, r, true, m, false));
                        }
                    }
                } else {
                    self.paste();
                }
            }
            return;
        }
        if button == 2 {
            if let Some(Act::Pane(id)) = hit {
                self.set_focus_pane(id);
                if let (Some(_), false) = (self.mouse_report_mode(id), m.shift) {
                    if let Some((c, r, _)) = self.cell_at(id, x, y) {
                        if let Some(p) = self.panes.get(&id) {
                            p.write_str(&input::sgr_mouse(2, c, r, true, m, false));
                        }
                    }
                    return;
                }
                if self.settings.right_click_paste {
                    if self.has_selection() {
                        self.copy_selection();
                        self.clear_selection();
                    } else {
                        self.paste();
                    }
                }
            }
            return;
        }
        let Some(hit) = hit else {
            self.menu_open = false;
            self.invalidate();
            return;
        };
        if self.menu_open && !matches!(hit, Act::MenuProfile(_) | Act::MenuSettings | Act::MenuAbout | Act::MenuSplitDown | Act::MenuSplitRight | Act::MenuNewWindow | Act::Menu) {
            self.menu_open = false;
            self.invalidate();
            if hit == Act::MenuBg {
                return;
            }
        }
        match hit {
            Act::Tab(i) => {
                if i < self.tabs.len() {
                    self.active = i;
                    self.drag = Drag::Tab(i);
                    self.relayout();
                }
            }
            Act::TabClose(i) => self.close_tab(i),
            Act::NewTab => {
                if m.alt {
                    self.split(None);
                } else {
                    self.new_tab(None, None);
                }
            }
            Act::Menu => {
                self.menu_open = !self.menu_open;
                self.invalidate();
            }
            Act::MenuBg => {}
            Act::MenuProfile(i) => {
                self.menu_open = false;
                let profs = self.settings.visible_profiles();
                if let Some(p) = profs.get(i).cloned() {
                    if m.alt {
                        if let Some(tab) = self.tabs.get(self.active) {
                            if tab.kind == TabKind::Term {
                                let focus = tab.focus;
                                let rect = self.content_rect();
                                if let Ok(id) = self.spawn_pane(&p, None, rect) {
                                    let tab = &mut self.tabs[self.active];
                                    if let Some(root) = tab.root.take() {
                                        tab.root = Some(root.split(focus, id, true));
                                    }
                                    tab.focus = id;
                                    self.relayout();
                                }
                                return;
                            }
                        }
                    }
                    self.new_tab(Some(p), None);
                }
            }
            Act::MenuSettings => self.open_settings(None),
            Act::MenuAbout => self.open_settings(Some(5)),
            Act::MenuSplitRight => {
                self.menu_open = false;
                self.split(Some(true));
            }
            Act::MenuSplitDown => {
                self.menu_open = false;
                self.split(Some(false));
            }
            Act::MenuNewWindow => {
                self.menu_open = false;
                spawn_new_window();
                self.invalidate();
            }
            Act::Min | Act::Max | Act::Close => {}
            Act::Pane(id) => {
                self.set_focus_pane(id);
                self.invalidate();
                if let (Some(_), false) = (self.mouse_report_mode(id), m.shift) {
                    if let Some((c, r, _)) = self.cell_at(id, x, y) {
                        if let Some(p) = self.panes.get(&id) {
                            p.write_str(&input::sgr_mouse(0, c, r, true, m, false));
                        }
                        self.last_mouse_cell = (c, r);
                    }
                    self.drag = Drag::Select(id);
                    unsafe { SetCapture(self.hwnd) };
                    return;
                }
                let Some((c, r, side)) = self.cell_at(id, x, y) else { return };
                let now = unsafe { GetMessageTime() } as u32;
                let dbl = unsafe { GetDoubleClickTime() };
                let p = self.panes.get_mut(&id).unwrap();
                let (lt, lx, ly, count) = p.last_click;
                let close = (lx - x as i32).abs() < 6 && (ly - y as i32).abs() < 6;
                let count = if now.wrapping_sub(lt) <= dbl && close { (count % 3) + 1 } else { 1 };
                p.last_click = (now, x as i32, y as i32, count);
                let ty = match count {
                    2 => SelectionType::Semantic,
                    3 => SelectionType::Lines,
                    _ => if m.alt { SelectionType::Block } else { SelectionType::Simple },
                };
                let point = self.grid_point(id, c, r);
                let p = self.panes.get(&id).unwrap();
                {
                    let mut t = p.term.lock();
                    if m.shift && t.selection.is_some() {
                        if let Some(sel) = t.selection.as_mut() {
                            sel.update(point, side);
                        }
                    } else {
                        t.selection = Some(Selection::new(ty, point, side));
                    }
                }
                self.drag = Drag::Select(id);
                unsafe { SetCapture(self.hwnd) };
                self.invalidate();
            }
            Act::Divider(i) => {
                self.drag = Drag::Divider(i);
                unsafe { SetCapture(self.hwnd) };
            }
            Act::Scrollbar(id) => {
                self.drag = Drag::Scroll(id, y);
                unsafe { SetCapture(self.hwnd) };
                self.scrollbar_drag(id, y);
            }
            Act::SNav(i) => {
                self.settings_nav = i;
                self.settings_scroll = 0.0;
                self.invalidate();
            }
            Act::S(a) => self.settings_action(a),
            Act::SProfile(a, i) => self.profile_action(a, i),
            Act::PopupBg => {
                self.popup = None;
                self.invalidate();
            }
            Act::PopupCard => {}
            Act::PopupItem(i) => self.popup_choose(i),
            Act::InputBg => {
                self.input = None;
                self.invalidate();
            }
            Act::InputCard => {}
            Act::InputField(i) => {
                if let Some(d) = &mut self.input {
                    d.focus = i;
                }
                self.invalidate();
            }
            Act::InputOk => self.input_ok(),
            Act::InputCancel => {
                self.input = None;
                self.invalidate();
            }
        }
    }

    fn scrollbar_drag(&mut self, id: u64, y: f32) {
        let Some((_, r)) = self.pane_rects.iter().find(|(pid, _)| *pid == id).cloned() else { return };
        let Some(p) = self.panes.get(&id) else { return };
        let mut t = p.term.lock();
        let hist = t.grid().history_size();
        if hist == 0 {
            return;
        }
        let rows = t.grid().screen_lines();
        let total = (hist + rows) as f32;
        let frac = ((y - r.t) / r.h()).clamp(0.0, 1.0);
        let top_line = (frac * total - rows as f32 / 2.0).clamp(0.0, hist as f32);
        let target_off = hist as i32 - top_line as i32;
        let cur = t.grid().display_offset() as i32;
        t.scroll_display(Scroll::Delta(target_off - cur));
        drop(t);
        self.invalidate();
    }

    pub fn mouse_move(&mut self, x: f32, y: f32, buttons: usize) {
        self.mouse = (x, y);
        let hit = self.hit(x, y);
        if hit != self.hover {
            self.hover = hit.clone();
            self.invalidate();
        }
        let m = input::current_mods();
        match self.drag {
            Drag::Tab(i) => {
                // reorder tabs by dragging
                let hits = self.hits.borrow().clone();
                for (r, a) in hits {
                    if let Act::Tab(j) = a {
                        if j != i && r.contains(x, r.t + 1.0) {
                            let mid = (r.l + r.r) / 2.0;
                            if (j > i && x > mid) || (j < i && x < mid) {
                                let t = self.tabs.remove(i);
                                self.tabs.insert(j, t);
                                self.active = j;
                                self.drag = Drag::Tab(j);
                                self.invalidate();
                            }
                            break;
                        }
                    }
                }
            }
            Drag::Divider(i) => {
                if let Some(d) = self.dividers.get(i) {
                    let ratio = if d.vertical { (x - d.area.l) / d.area.w() } else { (y - d.area.t) / d.area.h() };
                    let path = d.path.clone();
                    if let Some(tab) = self.tabs.get_mut(self.active) {
                        if let Some(root) = &mut tab.root {
                            root.set_ratio(&path, ratio);
                        }
                    }
                    self.relayout();
                }
            }
            Drag::Scroll(id, _) => self.scrollbar_drag(id, y),
            Drag::Select(id) => {
                if let Some(_mode) = self.mouse_report_mode(id).filter(|_| !m.shift) {
                    let mode = _mode;
                    if mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) {
                        if let Some((c, r, _)) = self.cell_at(id, x, y) {
                            if (c, r) != self.last_mouse_cell {
                                self.last_mouse_cell = (c, r);
                                if let Some(p) = self.panes.get(&id) {
                                    p.write_str(&input::sgr_mouse(0, c, r, true, m, true));
                                }
                            }
                        }
                    }
                    return;
                }
                if buttons & 1 != 0 {
                    // auto-scroll when dragging outside
                    if let Some((_, r)) = self.pane_rects.iter().find(|(pid, _)| *pid == id).cloned() {
                        if y < r.t {
                            if let Some(p) = self.panes.get(&id) {
                                p.term.lock().scroll_display(Scroll::Delta(1));
                            }
                        } else if y > r.b {
                            if let Some(p) = self.panes.get(&id) {
                                p.term.lock().scroll_display(Scroll::Delta(-1));
                            }
                        }
                    }
                    if let Some((c, r, side)) = self.cell_at(id, x, y) {
                        let point = self.grid_point(id, c, r);
                        if let Some(p) = self.panes.get(&id) {
                            if let Some(sel) = p.term.lock().selection.as_mut() {
                                sel.update(point, side);
                            }
                        }
                        self.invalidate();
                    }
                }
            }
            Drag::None => {
                if let Some(Act::Pane(id)) = &hit {
                    if let Some(mode) = self.mouse_report_mode(*id) {
                        if mode.contains(TermMode::MOUSE_MOTION) {
                            if let Some((c, r, _)) = self.cell_at(*id, x, y) {
                                if (c, r) != self.last_mouse_cell {
                                    self.last_mouse_cell = (c, r);
                                    if let Some(p) = self.panes.get(id) {
                                        p.write_str(&input::sgr_mouse(3, c, r, true, m, true));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn mouse_up(&mut self, x: f32, y: f32, button: u8) {
        let drag = self.drag;
        self.drag = Drag::None;
        unsafe {
            let _ = ReleaseCapture();
        }
        let m = input::current_mods();
        if let Drag::Select(id) = drag {
            if self.mouse_report_mode(id).is_some() && !m.shift {
                if let Some((c, r, _)) = self.cell_at(id, x, y) {
                    if let Some(p) = self.panes.get(&id) {
                        p.write_str(&input::sgr_mouse(button, c, r, false, m, false));
                    }
                }
                return;
            }
            if let Some(p) = self.panes.get(&id) {
                let mut t = p.term.lock();
                if t.selection.as_ref().map(|s| s.is_empty()).unwrap_or(false) {
                    t.selection = None;
                }
            }
            if self.settings.copy_on_select {
                self.copy_selection();
            }
            self.invalidate();
        } else if button != 0 {
            if let Some(Act::Pane(id)) = self.hit(x, y) {
                if self.mouse_report_mode(id).is_some() && !m.shift {
                    if let Some((c, r, _)) = self.cell_at(id, x, y) {
                        if let Some(p) = self.panes.get(&id) {
                            p.write_str(&input::sgr_mouse(button, c, r, false, m, false));
                        }
                    }
                }
            }
        }
    }

    pub fn wheel(&mut self, x: f32, y: f32, delta: i32) {
        let m = input::current_mods();
        let step = self.s(120.0);
        if let Some(p) = &mut self.popup {
            p.scroll = (p.scroll - delta as f32 / 120.0 * step).max(0.0);
            self.invalidate();
            return;
        }
        if self.input.is_some() {
            return;
        }
        if m.ctrl {
            self.zoom(if delta > 0 { 1.0 } else { -1.0 });
            return;
        }
        let tab_kind = self.tabs.get(self.active).map(|t| t.kind);
        if tab_kind == Some(TabKind::Settings) {
            self.settings_scroll = (self.settings_scroll - delta as f32 / 120.0 * self.s(80.0)).max(0.0);
            self.invalidate();
            return;
        }
        let id = match self.hit(x, y) {
            Some(Act::Pane(id)) | Some(Act::Scrollbar(id)) => id,
            _ => match self.focused_pane_id() {
                Some(id) => id,
                None => return,
            },
        };
        let Some(p) = self.panes.get(&id) else { return };
        let mode = *p.term.lock().mode();
        let lines = (delta as f32 / 120.0 * 3.0).round() as i32;
        if lines == 0 {
            return;
        }
        if mode.intersects(TermMode::MOUSE_MODE) && !m.shift {
            if let Some((c, r, _)) = self.cell_at(id, x, y) {
                let b = if lines > 0 { 64 } else { 65 };
                let mut s = String::new();
                for _ in 0..lines.abs() {
                    s.push_str(&input::sgr_mouse(b, c, r, true, m, false));
                }
                p.write_str(&s);
            }
            return;
        }
        if mode.contains(TermMode::ALT_SCREEN) && mode.contains(TermMode::ALTERNATE_SCROLL) && !m.shift {
            let app = mode.contains(TermMode::APP_CURSOR);
            let seq = match (lines > 0, app) {
                (true, true) => "\x1bOA",
                (true, false) => "\x1b[A",
                (false, true) => "\x1bOB",
                (false, false) => "\x1b[B",
            };
            p.write_str(&seq.repeat(lines.unsigned_abs() as usize));
            return;
        }
        p.term.lock().scroll_display(Scroll::Delta(lines));
        self.invalidate();
    }

    pub fn set_window_focus(&mut self, on: bool) {
        self.focused = on;
        if let Some(id) = self.focused_pane_id() {
            self.send_focus(id, on);
        }
        self.blink_on = true;
        self.invalidate();
    }
}

pub fn spawn_new_window() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}
