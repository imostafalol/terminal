//! Drawing of the whole window: tab bar, panes, settings, overlays.

use crate::app::*;
use crate::render::{mix, Align, CellView, Gfx, R, *};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::UI::WindowsAndMessaging::IsZoomed;

const G_ADD: char = '\u{E710}';
const G_DOWN: char = '\u{E70D}';
const G_CLOSE: char = '\u{E8BB}';
const G_MIN: char = '\u{E921}';
const G_MAX: char = '\u{E922}';
const G_RESTORE: char = '\u{E923}';
const G_SETTINGS: char = '\u{E713}';
const G_FONT: char = '\u{E8D2}';
const G_COLOR: char = '\u{E790}';
const G_PROFILE: char = '\u{E756}';
const G_KEYBOARD: char = '\u{E765}';
const G_INFO: char = '\u{E946}';
const G_MOUSE: char = '\u{E962}';
const G_CHECK: char = '\u{E73E}';
const G_SEARCH: char = '\u{E721}';
const G_EDIT: char = '\u{E70F}';
const G_DELETE: char = '\u{E74D}';
const G_VIEW: char = '\u{E7B3}';
const G_HIDE: char = '\u{ED1A}';
const G_OPEN: char = '\u{E8A7}';
const G_SPLITV: char = '\u{E89F}';
const G_SPLITH: char = '\u{E8A0}';
const G_WINDOW: char = '\u{E78B}';

pub const NAV: &[(&str, char)] = &[
    ("Appearance", G_COLOR),
    ("Text & Parsi", G_FONT),
    ("Profiles", G_PROFILE),
    ("Interaction", G_MOUSE),
    ("Keyboard", G_KEYBOARD),
    ("About", G_INFO),
];

pub const SHORTCUTS: &[(&str, &str)] = &[
    ("New tab", "Ctrl+Shift+T"),
    ("New tab with profile 1-9", "Ctrl+Shift+1…9"),
    ("New window", "Ctrl+Shift+N"),
    ("Close pane / tab", "Ctrl+Shift+W"),
    ("Next / previous tab", "Ctrl+Tab / Ctrl+Shift+Tab"),
    ("Go to tab 1-9", "Ctrl+Alt+1…9"),
    ("Split pane (auto)", "Alt+Shift+D"),
    ("Split side by side", "Alt+Shift+="),
    ("Split top and bottom", "Alt+Shift+-"),
    ("Move focus between panes", "Alt+Arrow keys"),
    ("Resize pane", "Alt+Shift+Arrow keys"),
    ("Copy", "Ctrl+C (with selection) / Ctrl+Shift+C"),
    ("Paste", "Ctrl+V / Ctrl+Shift+V / Shift+Insert"),
    ("Scroll up / down a page", "Shift+PgUp / Shift+PgDn"),
    ("Scroll to top / bottom", "Ctrl+Shift+Home / End"),
    ("Zoom in / out / reset", "Ctrl+= / Ctrl+- / Ctrl+0"),
    ("Settings", "Ctrl+,"),
    ("Open settings.json", "Ctrl+Shift+,"),
    ("Full screen", "F11 / Alt+Enter"),
    ("Launch Parsi Terminal (Start menu shortcut)", "Ctrl+Alt+T (configurable)"),
];

fn resolve(c: Color, colors: &Colors, pal: &Palette, bold_bright: bool, bold: bool) -> u32 {
    let from_override = |i: usize| colors[i].map(|rgb| (rgb.r as u32) << 16 | (rgb.g as u32) << 8 | rgb.b as u32);
    match c {
        Color::Spec(rgb) => (rgb.r as u32) << 16 | (rgb.g as u32) << 8 | rgb.b as u32,
        Color::Indexed(i) => {
            let mut i = i as usize;
            if bold_bright && bold && i < 8 {
                i += 8;
            }
            from_override(i).unwrap_or(pal.ansi[i])
        }
        Color::Named(n) => {
            let mut idx = n as usize;
            if bold_bright && bold && idx < 8 {
                idx += 8;
            }
            if let Some(v) = from_override(idx) {
                return v;
            }
            match n {
                NamedColor::Foreground | NamedColor::BrightForeground => pal.fg,
                NamedColor::Background => pal.bg,
                NamedColor::Cursor => pal.cursor,
                NamedColor::DimForeground => mix(pal.fg, pal.bg, 0.35),
                _ if idx < 16 => pal.ansi[idx],
                _ if (259..=266).contains(&idx) => mix(pal.ansi[idx - 259], pal.bg, 0.35),
                _ => pal.fg,
            }
        }
    }
}

impl App {
    pub fn paint(&mut self) {
        let hwnd = self.hwnd;
        let (w, h) = (self.width as u32, self.height as u32);
        if !self.gfx.ensure_target(hwnd, w, h) {
            return;
        }
        // clamp scrolls before drawing
        if let Some(p) = &mut self.popup {
            let n = p.visible().len() as f32;
            let item_h = match p.kind {
                PopupKind::TermFont | PopupKind::ParsiFont => scaled(56.0, self.scale),
                _ => scaled(40.0, self.scale),
            };
            let list_h = {
                let hh = scaled(600.0, self.scale).min(self.height - scaled(80.0, self.scale));
                hh - scaled(120.0, self.scale)
            };
            p.scroll = p.scroll.min((n * item_h - list_h).max(0.0)).max(0.0);
        }
        let max_scroll = (*self.settings_content_h.borrow() - (self.height - self.tabbar_h())).max(0.0);
        self.settings_scroll = self.settings_scroll.min(max_scroll);

        let rt = self.gfx.rt().clone();
        unsafe {
            rt.BeginDraw();
            rt.SetTextAntialiasMode(if self.gfx.cleartype { D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE } else { D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE });
        }
        self.hits.borrow_mut().clear();
        self.draw_all();
        let res = unsafe { rt.EndDraw(None, None) };
        if let Err(e) = res {
            crate::config::log(&format!("EndDraw: {e}"));
            self.gfx.discard_target();
            self.invalidate();
        }
    }

    fn push_hit(&self, r: R, a: Act) {
        let r = match *self.hit_clip.borrow() {
            Some(c) => R::new(r.l.max(c.l), r.t.max(c.t), r.r.min(c.r), r.b.min(c.b)),
            None => r,
        };
        if r.w() > 0.0 && r.h() > 0.0 {
            self.hits.borrow_mut().push((r, a));
        }
    }

    fn set_hit_clip(&self, c: Option<R>) {
        *self.hit_clip.borrow_mut() = c;
    }

    fn hovered(&self, a: &Act) -> bool {
        self.hover.as_ref() == Some(a)
    }

    fn draw_all(&self) {
        let g = &self.gfx;
        g.clear(self.pal.chrome);
        let content = self.content_rect();
        g.fill(content, self.pal.bg);
        match self.tabs.get(self.active).map(|t| t.kind) {
            Some(TabKind::Term) => self.draw_panes(),
            _ => {}
        }
        // UI text and icons always grayscale: ClearType leaves colour fringes on icons
        g.set_text_aa(false);
        if let Some(TabKind::Settings) = self.tabs.get(self.active).map(|t| t.kind) {
            self.draw_settings(content);
        }
        self.draw_tabbar();
        if self.menu_open {
            self.draw_menu();
        }
        if self.popup.is_some() {
            self.draw_popup();
        }
        if self.input.is_some() {
            self.draw_input();
        }
        if let Some(t) = &self.toast {
            self.draw_toast(t);
        }
    }

    // ---------------- tab bar ----------------

    fn draw_profile_icon(&self, kind: &str, r: R) {
        let g = &self.gfx;
        let s = self.scale;
        let rad = scaled(3.0, s);
        let mono = g.tf.family.clone();
        match kind {
            "cmd" => {
                g.fill_round(r, rad, 0x0C0C0C, 1.0);
                g.stroke_round(r.inset(0.5), rad, 0xA0A0A0, 1.0, 1.0);
                g.text_family("C:\\", r, &mono, scaled(7.0, s), 700, 0xFFFFFF, Align::Center, 1.0);
            }
            "powershell" => {
                g.fill_round(r, rad, 0x2671BE, 1.0);
                g.text_family(">_", r, &mono, scaled(8.5, s), 700, 0xFFFFFF, Align::Center, 1.0);
            }
            "pwsh" => {
                g.fill_round(r, rad, 0x0D2A4A, 1.0);
                g.stroke_round(r.inset(0.5), rad, 0x4AA3F0, 1.0, 1.0);
                g.text_family(">_", r, &mono, scaled(8.5, s), 700, 0x9AD0FF, Align::Center, 1.0);
            }
            "bash" => {
                g.fill_round(r, rad, 0xF05033, 1.0);
                g.text_family("$_", r, &mono, scaled(8.5, s), 700, 0xFFFFFF, Align::Center, 1.0);
            }
            "wsl" => {
                g.fill_round(r, r.w() / 2.0, 0xE95420, 1.0);
                g.text_family("λ", r, &mono, scaled(10.0, s), 700, 0xFFFFFF, Align::Center, 1.0);
            }
            "settings" => g.icon(G_SETTINGS, r, scaled(14.0, s), self.pal.text, 0.9),
            _ => {
                g.fill_round(r, rad, 0x4A4A4A, 1.0);
                g.text_family(">_", r, &mono, scaled(8.5, s), 700, 0xFFFFFF, Align::Center, 1.0);
            }
        }
    }

    fn draw_tabbar(&self) {
        let g = &self.gfx;
        let s = self.scale;
        let bar_h = self.tabbar_h();
        let text = self.pal.text;
        let maximized = unsafe { IsZoomed(self.hwnd).as_bool() };
        // caption buttons
        let cap_w = scaled(46.0, s);
        let cap_h = bar_h.min(scaled(32.0, s)).max(scaled(32.0, s));
        let caps = [(Act::Min, G_MIN), (Act::Max, if maximized { G_RESTORE } else { G_MAX }), (Act::Close, G_CLOSE)];
        let mut cx = self.width - cap_w * 3.0;
        for (a, glyph) in caps.iter() {
            let r = R::new(cx, 0.0, cx + cap_w, cap_h);
            let hov = self.hovered(a) || self.pressed_caption.as_ref() == Some(a);
            let mut fg = text;
            if hov {
                if *a == Act::Close {
                    g.fill(r, 0xC42B1C);
                    fg = 0xFFFFFF;
                } else {
                    g.fill_a(r, text, 0.08);
                }
            }
            g.icon(*glyph, r, scaled(10.0, s), fg, if self.focused || hov { 1.0 } else { 0.55 });
            self.push_hit(r, a.clone());
            cx += cap_w;
        }
        let caps_left = self.width - cap_w * 3.0;

        // tabs
        let left = scaled(8.0, s);
        let tab_top = scaled(8.0, s);
        let tab_h = bar_h - tab_top;
        let btn_w = scaled(40.0, s);
        let drag_space = scaled(48.0, s);
        let avail = (caps_left - left - btn_w * 2.0 - drag_space).max(scaled(100.0, s));
        let n = self.tabs.len().max(1) as f32;
        let tab_w = (avail / n).clamp(scaled(60.0, s), scaled(240.0, s)).floor();
        let mut x = left;
        let rad = scaled(8.0, s);
        g.push_clip(R::new(0.0, 0.0, caps_left, bar_h));
        // pass 1: backgrounds of inactive tabs (hover, separators)
        for i in 0..self.tabs.len() {
            let r = R::xywh(left + tab_w * i as f32, tab_top, tab_w, tab_h);
            let hov = self.hovered(&Act::Tab(i)) || self.hovered(&Act::TabClose(i));
            if i == self.active {
                continue;
            }
            if hov {
                g.fill_round(R::new(r.l + scaled(4.0, s), r.t + scaled(3.0, s), r.r - scaled(4.0, s), r.b - scaled(5.0, s)), scaled(6.0, s), text, 0.06);
            } else if i + 1 != self.active && i + 1 < self.tabs.len() {
                g.line(r.r, r.t + scaled(9.0, s), r.r, r.b - scaled(9.0, s), text, 0.15, 1.0);
            }
        }
        // pass 2: the active tab shape, on top of its neighbours
        if self.active < self.tabs.len() {
            let r = R::xywh(left + tab_w * self.active as f32, tab_top, tab_w, tab_h);
            g.fill_tab_shape(R::new(r.l, r.t, r.r, r.b + 1.0), rad, self.pal.bg);
        }
        // pass 3: icons, titles, close buttons
        for i in 0..self.tabs.len() {
            let r = R::new(x, tab_top, x + tab_w, bar_h);
            let active = i == self.active;
            let hov = self.hovered(&Act::Tab(i)) || self.hovered(&Act::TabClose(i));
            self.push_hit(r, Act::Tab(i));
            let (title, icon) = self.tab_title(i);
            let icon_sz = scaled(16.0, s);
            let iy = r.t + (r.h() - icon_sz) / 2.0 - scaled(1.0, s);
            self.draw_profile_icon(&icon, R::xywh(r.l + scaled(12.0, s), iy, icon_sz, icon_sz));
            let close_sz = scaled(26.0, s);
            let show_close = active || hov || tab_w > scaled(120.0, s);
            let title_r = R::new(r.l + scaled(36.0, s), r.t, r.r - if show_close { close_sz + scaled(8.0, s) } else { scaled(8.0, s) }, r.b - scaled(2.0, s));
            g.text_a(&title, title_r, scaled(12.0, s), 400, text, if active { 1.0 } else { 0.78 }, Align::Left);
            if show_close {
                let cr = R::xywh(r.r - close_sz - scaled(6.0, s), r.t + (r.h() - close_sz) / 2.0 - scaled(1.0, s), close_sz, close_sz);
                if self.hovered(&Act::TabClose(i)) {
                    g.fill_round(cr, scaled(4.0, s), text, 0.09);
                }
                g.icon(G_CLOSE, cr, scaled(9.0, s), text, if active || hov { 0.9 } else { 0.55 });
                self.push_hit(cr, Act::TabClose(i));
            }
            x += tab_w;
        }
        g.pop_clip();
        // new tab + dropdown
        let br = R::xywh(x + scaled(4.0, s), tab_top + scaled(2.0, s), scaled(36.0, s), tab_h - scaled(8.0, s));
        if self.hovered(&Act::NewTab) {
            g.fill_round(br, scaled(5.0, s), text, 0.08);
        }
        g.icon(G_ADD, br, scaled(12.0, s), text, 0.9);
        self.push_hit(br, Act::NewTab);
        let dr = R::xywh(br.r + scaled(2.0, s), br.t, scaled(30.0, s), br.h());
        if self.hovered(&Act::Menu) || self.menu_open {
            g.fill_round(dr, scaled(5.0, s), text, 0.08);
        }
        g.icon(G_DOWN, dr, scaled(10.0, s), text, 0.9);
        self.push_hit(dr, Act::Menu);
        // top accent line when unfocused is subtle; nothing else.
    }

    fn draw_menu(&self) {
        let g = &self.gfx;
        let s = self.scale;
        let text = self.pal.text;
        // backdrop (click outside closes)
        self.push_hit(R::new(0.0, 0.0, self.width, self.height), Act::MenuBg);
        let hits = self.hits.borrow().clone();
        let anchor = hits.iter().find(|(_, a)| *a == Act::Menu).map(|(r, _)| *r).unwrap_or(R::xywh(0.0, 0.0, 10.0, 10.0));
        let profs = self.settings.visible_profiles();
        let item_h = scaled(36.0, s);
        let sep = scaled(9.0, s);
        let count = profs.len() + 5;
        let w = scaled(320.0, s);
        let h = item_h * count as f32 + sep * 2.0 + scaled(12.0, s);
        let x = (anchor.l).min(self.width - w - scaled(8.0, s)).max(scaled(8.0, s));
        let y = self.tabbar_h() + scaled(2.0, s);
        let card = R::xywh(x, y, w, h);
        self.draw_shadow(card, scaled(8.0, s));
        g.fill_round(card, scaled(8.0, s), self.menu_bg(), 1.0);
        g.stroke_round(card.inset(0.5), scaled(8.0, s), text, 0.1, 1.0);
        self.push_hit(card, Act::MenuBg);
        let mut yy = y + scaled(6.0, s);
        let row = |yy: f32, label: &str, hint: &str, act: Act, icon: Option<&str>, glyph: Option<char>| {
            let r = R::xywh(x + scaled(5.0, s), yy, w - scaled(10.0, s), item_h);
            if self.hovered(&act) {
                g.fill_round(r, scaled(5.0, s), text, 0.07);
            }
            let ir = R::xywh(r.l + scaled(10.0, s), r.t + (item_h - scaled(16.0, s)) / 2.0, scaled(16.0, s), scaled(16.0, s));
            if let Some(k) = icon {
                self.draw_profile_icon(k, ir);
            }
            if let Some(gl) = glyph {
                g.icon(gl, ir, scaled(13.0, s), text, 0.9);
            }
            g.text(label, R::new(r.l + scaled(38.0, s), r.t, r.r - scaled(110.0, s), r.b), scaled(12.5, s), 400, text, Align::Left);
            g.text_a(hint, R::new(r.r - scaled(140.0, s), r.t, r.r - scaled(10.0, s), r.b), scaled(11.0, s), 400, text, 0.5, Align::Right);
            self.push_hit(r, act);
        };
        for (i, p) in profs.iter().enumerate() {
            let hint = if i < 9 { format!("Ctrl+Shift+{}", i + 1) } else { String::new() };
            row(yy, &p.name, &hint, Act::MenuProfile(i), Some(&p.icon), None);
            yy += item_h;
        }
        g.line(x + scaled(12.0, s), yy + sep / 2.0, x + w - scaled(12.0, s), yy + sep / 2.0, text, 0.1, 1.0);
        yy += sep;
        row(yy, "Split pane side by side", "Alt+Shift+=", Act::MenuSplitRight, None, Some(G_SPLITV));
        yy += item_h;
        row(yy, "Split pane top and bottom", "Alt+Shift+-", Act::MenuSplitDown, None, Some(G_SPLITH));
        yy += item_h;
        row(yy, "New window", "Ctrl+Shift+N", Act::MenuNewWindow, None, Some(G_WINDOW));
        yy += item_h;
        g.line(x + scaled(12.0, s), yy + sep / 2.0, x + w - scaled(12.0, s), yy + sep / 2.0, text, 0.1, 1.0);
        yy += sep;
        row(yy, "Settings", "Ctrl+,", Act::MenuSettings, None, Some(G_SETTINGS));
        yy += item_h;
        row(yy, "About", "", Act::MenuAbout, None, Some(G_INFO));
    }

    fn menu_bg(&self) -> u32 {
        if self.pal.light {
            0xF9F9F9
        } else {
            0x2C2C2C
        }
    }

    fn draw_shadow(&self, r: R, rad: f32) {
        let g = &self.gfx;
        for i in 1..=6 {
            let d = i as f32 * self.scale * 1.5;
            g.fill_round(R::new(r.l - d * 0.6, r.t - d * 0.3, r.r + d * 0.6, r.b + d), rad + d, 0x000000, 0.035);
        }
    }

    // ---------------- panes ----------------

    fn draw_panes(&self) {
        let g = &self.gfx;
        let multi = self.pane_rects.len() > 1;
        let focus = self.focused_pane_id();
        for (id, r) in &self.pane_rects {
            if let Some(p) = self.panes.get(id) {
                g.push_clip(*r);
                self.draw_terminal(p, *r, Some(*id) == focus);
                g.pop_clip();
                self.push_hit(*r, Act::Pane(*id));
                self.draw_scrollbar(p, *r);
                if multi && Some(*id) == focus {
                    g.stroke(r.inset(0.5), self.pal.accent, 1.0);
                }
            }
        }
        for (i, d) in self.dividers.iter().enumerate() {
            g.fill_a(d.line, self.pal.text, 0.18);
            self.push_hit(d.hit, Act::Divider(i));
        }
    }

    fn draw_scrollbar(&self, p: &crate::pane::Pane, r: R) {
        let g = &self.gfx;
        let (hist, off, rows) = {
            let t = p.term.lock();
            (t.grid().history_size(), t.grid().display_offset(), t.grid().screen_lines())
        };
        if hist == 0 {
            return;
        }
        let track = R::new(r.r - scaled(12.0, self.scale), r.t + scaled(2.0, self.scale), r.r, r.b - scaled(2.0, self.scale));
        let hover = self.hovered(&Act::Scrollbar(p.id)) || matches!(self.drag, Drag::Scroll(id, _) if id == p.id);
        if off == 0 && !hover {
            self.push_hit(track, Act::Scrollbar(p.id));
            return;
        }
        let total = (hist + rows) as f32;
        let th = (track.h() * rows as f32 / total).max(scaled(24.0, self.scale));
        let top_line = (hist - off) as f32;
        let y = track.t + (track.h() - th) * (top_line / hist as f32);
        let w = if hover { scaled(6.0, self.scale) } else { scaled(3.0, self.scale) };
        let thumb = R::xywh(track.r - w - scaled(3.0, self.scale), y, w, th);
        g.fill_round(thumb, w / 2.0, self.pal.fg, if hover { 0.55 } else { 0.35 });
        self.push_hit(track, Act::Scrollbar(p.id));
    }

    fn draw_terminal(&self, p: &crate::pane::Pane, r: R, focused: bool) {
        let g = &self.gfx;
        let pad = scaled(self.settings.padding, self.scale);
        let cw = g.tf.cell_w;
        let chh = g.tf.cell_h;
        let x0 = r.l + pad;
        let y0 = r.t + pad;
        let term = p.term.lock();
        let content = term.renderable_content();
        let cursor = content.cursor;
        let sel = content.selection;
        let colors = content.colors;
        let grid = term.grid();
        let off = grid.display_offset();
        let rows = grid.screen_lines().min(p.rows);
        let cols = grid.columns().min(p.cols);
        let bb = self.settings.bold_is_bright;
        let pal = &self.pal;
        let default_bg = colors[NamedColor::Background as usize]
            .map(|c| (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32)
            .unwrap_or(pal.bg);
        if default_bg != pal.bg {
            g.fill(r, default_bg);
        }
        let mut cursor_cell: Option<(CellView, f32, f32)> = None;
        let cursor_row = cursor.point.line.0 + off as i32;
        for row in 0..rows {
            let line = Line(row as i32 - off as i32);
            let grow = &grid[line];
            let mut cells: Vec<CellView> = Vec::with_capacity(cols);
            for col in 0..cols {
                let cell = &grow[Column(col)];
                let fl = cell.flags;
                let bold = fl.contains(Flags::BOLD);
                let mut fg = resolve(cell.fg, colors, pal, bb, bold);
                let mut bg = resolve(cell.bg, colors, pal, false, false);
                if cell.bg == Color::Named(NamedColor::Background) {
                    bg = default_bg;
                }
                if fl.contains(Flags::DIM) {
                    fg = mix(fg, bg, 0.35);
                }
                if fl.contains(Flags::INVERSE) {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if let Some(sr) = &sel {
                    if sr.contains(Point::new(line, Column(col))) {
                        bg = pal.sel;
                        if pal.light {
                            fg = pal.fg;
                        }
                    }
                }
                let mut f = 0u16;
                if bold {
                    f |= F_BOLD;
                }
                if fl.contains(Flags::ITALIC) {
                    f |= F_ITALIC;
                }
                if fl.contains(Flags::UNDERLINE) || fl.contains(Flags::DOTTED_UNDERLINE) || fl.contains(Flags::DASHED_UNDERLINE) {
                    f |= F_UNDERLINE;
                }
                if fl.contains(Flags::DOUBLE_UNDERLINE) {
                    f |= F_UNDERLINE | F_DUNDER;
                }
                if fl.contains(Flags::UNDERCURL) {
                    f |= F_UNDERLINE;
                }
                if fl.contains(Flags::STRIKEOUT) {
                    f |= F_STRIKE;
                }
                if fl.contains(Flags::WIDE_CHAR) {
                    f |= F_WIDE;
                }
                if fl.contains(Flags::WIDE_CHAR_SPACER) || fl.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
                    f |= F_SPACER;
                }
                if fl.contains(Flags::HIDDEN) {
                    f |= F_HIDDEN;
                }
                let zw = cell.zerowidth().map(|z| z.to_vec());
                cells.push(CellView { c: cell.c, zw, fg, bg, flags: f });
            }
            let y = y0 + row as f32 * chh;
            g.draw_row(&cells, x0, y, default_bg, self.settings.parsi_shaping);
            if row as i32 == cursor_row && cursor.point.column.0 < cells.len() {
                let c = cells[cursor.point.column.0].clone();
                cursor_cell = Some((c, x0 + cursor.point.column.0 as f32 * cw, y));
            }
        }
        drop(term);
        // cursor
        if let Some((cv, cx, cy)) = cursor_cell {
            if cursor.shape != CursorShape::Hidden {
                let visible = !focused || !self.focused || self.blink_on || !self.settings.cursor_blink;
                let wide = cv.flags & F_WIDE != 0;
                let w = if wide { cw * 2.0 } else { cw };
                let color = pal.cursor;
                let th = scaled(2.0, self.scale).max(1.0);
                if !(focused && self.focused) {
                    g.stroke(R::xywh(cx + 0.5, cy + 0.5, w - 1.0, chh - 1.0), color, 1.0);
                } else if visible {
                    match cursor.shape {
                        CursorShape::Block => {
                            g.fill(R::xywh(cx, cy, w, chh), color);
                            let fg = if luminance(color) > 0.5 { mix(pal.bg, 0x000000, 0.2) } else { 0xFFFFFF };
                            g.draw_cell_char(&cv, cx, cy, fg);
                        }
                        CursorShape::Underline => g.fill(R::xywh(cx, cy + chh - th, w, th), color),
                        CursorShape::Beam => g.fill(R::xywh(cx, cy, th, chh), color),
                        CursorShape::HollowBlock => g.stroke(R::xywh(cx + 0.5, cy + 0.5, w - 1.0, chh - 1.0), color, 1.0),
                        CursorShape::Hidden => {}
                    }
                }
            }
        }
    }

    // ---------------- settings ----------------

    fn draw_settings(&self, area: R) {
        let g = &self.gfx;
        let s = self.scale;
        let text = self.pal.text;
        let nav_w = scaled(240.0, s);
        // nav
        let nav = R::new(area.l, area.t, area.l + nav_w, area.b);
        g.fill(nav, mix(self.pal.bg, self.pal.chrome, 0.5));
        g.text("Settings", R::xywh(nav.l + scaled(24.0, s), nav.t + scaled(18.0, s), nav_w, scaled(32.0, s)), scaled(20.0, s), 600, text, Align::Left);
        let mut y = nav.t + scaled(70.0, s);
        for (i, (name, glyph)) in NAV.iter().enumerate() {
            let r = R::xywh(nav.l + scaled(10.0, s), y, nav_w - scaled(20.0, s), scaled(38.0, s));
            let sel = i == self.settings_nav;
            if sel {
                g.fill_round(r, scaled(5.0, s), text, 0.07);
                g.fill_round(R::xywh(r.l, r.t + scaled(11.0, s), scaled(3.0, s), scaled(16.0, s)), scaled(1.5, s), self.pal.accent, 1.0);
            } else if self.hovered(&Act::SNav(i)) {
                g.fill_round(r, scaled(5.0, s), text, 0.04);
            }
            g.icon(*glyph, R::xywh(r.l + scaled(12.0, s), r.t, scaled(20.0, s), r.h()), scaled(14.0, s), text, 0.9);
            g.text(name, R::new(r.l + scaled(44.0, s), r.t, r.r, r.b), scaled(13.0, s), 400, text, Align::Left);
            self.push_hit(r, Act::SNav(i));
            y += scaled(42.0, s);
        }
        // page
        let page = R::new(nav.r, area.t, area.r, area.b);
        g.push_clip(page);
        self.set_hit_clip(Some(page));
        let maxw = scaled(860.0, s);
        let px = page.l + scaled(36.0, s);
        let pw = (page.w() - scaled(72.0, s)).min(maxw);
        let mut y = page.t + scaled(24.0, s) - self.settings_scroll;
        let start_y = y;
        g.text(NAV[self.settings_nav].0, R::xywh(px, y, pw, scaled(40.0, s)), scaled(26.0, s), 600, text, Align::Left);
        y += scaled(56.0, s);
        let st = &self.settings;
        match self.settings_nav {
            0 => {
                y = self.row_choice(px, y, pw, "Color scheme", "Colors of the terminal and the window.", &st.theme, "theme");
                y = self.row_choice(px, y, pw, "Cursor shape", "Programs can still change it while running.", &title_case(&st.cursor_shape), "cursor_shape");
                y = self.row_toggle(px, y, pw, "Blinking cursor", "", st.cursor_blink, "cursor_blink");
                y = self.row_stepper(px, y, pw, "Padding", "Space around the text, in pixels.", &format!("{}", st.padding), "pad-", "pad+");
                y = self.row_choice(px, y, pw, "Text antialiasing", "", &title_case(&st.antialiasing), "antialias");
                y = self.theme_swatches(px, y, pw);
            }
            1 => {
                y = self.row_choice(px, y, pw, "Terminal font", "Used for Latin text, symbols and the grid.", &self.gfx.tf.family, "font");
                y = self.row_stepper(px, y, pw, "Font size", "Also Ctrl+= / Ctrl+- / Ctrl+mouse wheel.", &format!("{} pt", st.font_size), "size-", "size+");
                y = self.row_choice(px, y, pw, "Font weight", "", &weight_name(st.font_weight), "weight");
                y = self.row_stepper(px, y, pw, "Line height", "", &format!("{:.2}", st.line_height), "lh-", "lh+");
                y = self.section_label(px, y, "Parsi");
                y = self.row_choice(px, y, pw, "Parsi font", "Used to draw Parsi text with joined letters and correct order.", &self.gfx.tf.parsi_family, "parsi_font");
                y = self.row_stepper(px, y, pw, "Parsi text size", "Relative to the terminal font size.", &format!("{:.0}%", st.parsi_font_scale * 100.0), "ps-", "ps+");
                y = self.row_toggle(px, y, pw, "Parsi shaping", "Join letters and order right-to-left words correctly.", st.parsi_shaping, "parsi_shaping");
                y = self.row_buttons(px, y, pw, "Your fonts", "Add any .ttf or .otf file. It is copied into Parsi Terminal's fonts folder.", &[("Add font…", "add_font"), ("Open fonts folder", "fonts_folder")]);
                y = self.preview(px, y, pw);
            }
            2 => {
                y = self.row_choice(px, y, pw, "Default profile", "Opened by the + button and Ctrl+Shift+T.", &st.default_profile, "default_profile");
                y = self.row_buttons(px, y, pw, "Profiles", "Add any shell or program (for example claude, codex, wsl, ssh).", &[("Add profile…", "add_profile"), ("Detect shells", "detect")]);
                for (i, p) in st.profiles.iter().enumerate() {
                    y = self.profile_row(px, y, pw, i, p);
                }
            }
            3 => {
                y = self.row_toggle(px, y, pw, "Copy on select", "Copy text as soon as you select it.", st.copy_on_select, "copy_on_select");
                y = self.row_toggle(px, y, pw, "Right-click copies / pastes", "Right-click copies the selection, or pastes when nothing is selected.", st.right_click_paste, "right_click");
                y = self.row_toggle(px, y, pw, "Bold text in bright colors", "", st.bold_is_bright, "bold_bright");
                y = self.row_stepper(px, y, pw, "Scrollback", "Lines of history kept for each pane.", &format!("{}", st.scrollback), "sb-", "sb+");
                y = self.row_toggle(
                    px,
                    y,
                    pw,
                    "Full keyboard mode",
                    "Sends complete key events (Shift+Enter, Ctrl+Space…). Best for Claude Code, Codex and modern CLIs.",
                    st.win32_input_mode,
                    "win32_input",
                );
                y = self.row_choice(px, y, pw, "Launch hotkey", "Opens Parsi Terminal from anywhere through its Start menu shortcut.", &st.launch_hotkey, "hotkey");
                y = self.row_buttons(px, y, pw, "Start menu shortcut", "Creates or repairs the shortcut that carries the launch hotkey.", &[("Apply", "apply_hotkey")]);
            }
            4 => {
                for (name, keys) in SHORTCUTS {
                    let r = R::xywh(px, y, pw, scaled(40.0, s));
                    g.fill_round(r, scaled(5.0, s), self.pal.card, 1.0);
                    g.text(name, R::new(r.l + scaled(16.0, s), r.t, r.r - scaled(300.0, s), r.b), scaled(13.0, s), 400, text, Align::Left);
                    g.text_a(keys, R::new(r.r - scaled(320.0, s), r.t, r.r - scaled(16.0, s), r.b), scaled(12.5, s), 600, text, 0.8, Align::Right);
                    y += scaled(44.0, s);
                }
            }
            _ => {
                let r = R::xywh(px, y, pw, scaled(120.0, s));
                g.fill_round(r, scaled(6.0, s), self.pal.card, 1.0);
                g.text("Parsi Terminal", R::xywh(r.l + scaled(20.0, s), r.t + scaled(14.0, s), pw, scaled(30.0, s)), scaled(20.0, s), 600, text, Align::Left);
                g.text_a(
                    &format!("Version {}  ·  A modern terminal for Windows with first-class Parsi support", env!("CARGO_PKG_VERSION")),
                    R::xywh(r.l + scaled(20.0, s), r.t + scaled(48.0, s), pw - scaled(40.0, s), scaled(22.0, s)),
                    scaled(12.5, s),
                    400,
                    text,
                    0.75,
                    Align::Left,
                );
                g.text_a(
                    "Bundled Parsi fonts: Vazirmatn, Vazir Code, Sahel, Shabnam, Samim — by Saber Rastikerdar (SIL Open Font License 1.1)",
                    R::xywh(r.l + scaled(20.0, s), r.t + scaled(76.0, s), pw - scaled(40.0, s), scaled(22.0, s)),
                    scaled(12.0, s),
                    400,
                    text,
                    0.6,
                    Align::Left,
                );
                y += scaled(132.0, s);
                y = self.row_buttons(px, y, pw, "Settings file", "Every option is also in settings.json. Changes there are picked up automatically.", &[("Open settings.json", "open_json"), ("Open folder", "open_folder")]);
                y = self.row_buttons(px, y, pw, "Reset", "Restore all options to their defaults (profiles are kept).", &[("Reset settings", "reset")]);
            }
        }
        *self.settings_content_h.borrow_mut() = y - start_y + scaled(60.0, s);
        self.set_hit_clip(None);
        g.pop_clip();
    }

    fn section_label(&self, x: f32, y: f32, label: &str) -> f32 {
        let s = self.scale;
        self.gfx.text(label, R::xywh(x, y + scaled(10.0, s), scaled(400.0, s), scaled(28.0, s)), scaled(14.0, s), 600, self.pal.text, Align::Left);
        y + scaled(42.0, s)
    }

    fn row_base(&self, x: f32, y: f32, w: f32, title: &str, desc: &str) -> R {
        let g = &self.gfx;
        let s = self.scale;
        let h = scaled(if desc.is_empty() { 56.0 } else { 68.0 }, s);
        let r = R::xywh(x, y, w, h);
        g.fill_round(r, scaled(6.0, s), self.pal.card, 1.0);
        g.stroke_round(r.inset(0.5), scaled(6.0, s), self.pal.text, 0.05, 1.0);
        let tx = r.l + scaled(18.0, s);
        let tw = (w * 0.55).max(scaled(200.0, s));
        if desc.is_empty() {
            g.text(title, R::new(tx, r.t, tx + tw, r.b), scaled(13.5, s), 400, self.pal.text, Align::Left);
        } else {
            g.text(title, R::new(tx, r.t + scaled(12.0, s), tx + tw, r.t + scaled(34.0, s)), scaled(13.5, s), 400, self.pal.text, Align::Left);
            g.text_a(desc, R::new(tx, r.t + scaled(34.0, s), tx + tw, r.t + scaled(56.0, s)), scaled(11.5, s), 400, self.pal.text, 0.62, Align::Left);
        }
        r
    }

    fn row_choice(&self, x: f32, y: f32, w: f32, title: &str, desc: &str, value: &str, act: &'static str) -> f32 {
        let g = &self.gfx;
        let s = self.scale;
        let r = self.row_base(x, y, w, title, desc);
        let bw = scaled(260.0, s).min(w * 0.4);
        let b = R::xywh(r.r - bw - scaled(16.0, s), r.t + (r.h() - scaled(34.0, s)) / 2.0, bw, scaled(34.0, s));
        let a = Act::S(act);
        g.fill_round(b, scaled(5.0, s), self.pal.text, if self.hovered(&a) { 0.1 } else { 0.06 });
        g.stroke_round(b.inset(0.5), scaled(5.0, s), self.pal.text, 0.08, 1.0);
        g.text(value, R::new(b.l + scaled(12.0, s), b.t, b.r - scaled(34.0, s), b.b), scaled(13.0, s), 400, self.pal.text, Align::Left);
        g.icon(G_DOWN, R::new(b.r - scaled(32.0, s), b.t, b.r - scaled(8.0, s), b.b), scaled(10.0, s), self.pal.text, 0.8);
        self.push_hit(b, a);
        r.b + scaled(6.0, s)
    }

    fn row_toggle(&self, x: f32, y: f32, w: f32, title: &str, desc: &str, on: bool, act: &'static str) -> f32 {
        let g = &self.gfx;
        let s = self.scale;
        let r = self.row_base(x, y, w, title, desc);
        let tw = scaled(40.0, s);
        let th = scaled(20.0, s);
        let t = R::xywh(r.r - tw - scaled(20.0, s), r.t + (r.h() - th) / 2.0, tw, th);
        let a = Act::S(act);
        if on {
            g.fill_round(t, th / 2.0, self.pal.accent, 1.0);
            g.circle(t.r - th / 2.0, t.t + th / 2.0, th * 0.3, if self.pal.light { 0xFFFFFF } else { 0x000000 }, 1.0);
        } else {
            g.stroke_round(t.inset(0.5), th / 2.0, self.pal.text, 0.6, 1.0);
            g.circle(t.l + th / 2.0, t.t + th / 2.0, th * 0.25, self.pal.text, 0.8);
        }
        g.text_a(if on { "On" } else { "Off" }, R::xywh(t.l - scaled(44.0, s), r.t, scaled(36.0, s), r.h()), scaled(12.5, s), 400, self.pal.text, 0.8, Align::Right);
        self.push_hit(R::new(t.l - scaled(50.0, s), r.t, r.r, r.b), a);
        r.b + scaled(6.0, s)
    }

    fn row_stepper(&self, x: f32, y: f32, w: f32, title: &str, desc: &str, value: &str, dec: &'static str, inc: &'static str) -> f32 {
        let g = &self.gfx;
        let s = self.scale;
        let r = self.row_base(x, y, w, title, desc);
        let bh = scaled(32.0, s);
        let by = r.t + (r.h() - bh) / 2.0;
        let plus = R::xywh(r.r - scaled(16.0, s) - bh, by, bh, bh);
        let val = R::xywh(plus.l - scaled(96.0, s), by, scaled(96.0, s), bh);
        let minus = R::xywh(val.l - bh, by, bh, bh);
        for (b, a, label) in [(minus, Act::S(dec), "−"), (plus, Act::S(inc), "+")] {
            g.fill_round(b, scaled(5.0, s), self.pal.text, if self.hovered(&a) { 0.12 } else { 0.06 });
            g.text(label, b, scaled(16.0, s), 400, self.pal.text, Align::Center);
            self.push_hit(b, a);
        }
        g.text(value, val, scaled(13.0, s), 600, self.pal.text, Align::Center);
        r.b + scaled(6.0, s)
    }

    fn row_buttons(&self, x: f32, y: f32, w: f32, title: &str, desc: &str, buttons: &[(&str, &'static str)]) -> f32 {
        let g = &self.gfx;
        let s = self.scale;
        let r = self.row_base(x, y, w, title, desc);
        let mut bx = r.r - scaled(16.0, s);
        for (i, (label, act)) in buttons.iter().enumerate().rev() {
            let bw = g.measure(label, scaled(13.0, s), 400) + scaled(32.0, s);
            let b = R::xywh(bx - bw, r.t + (r.h() - scaled(32.0, s)) / 2.0, bw, scaled(32.0, s));
            let a = Act::S(act);
            let primary = i == 0;
            if primary {
                g.fill_round(b, scaled(5.0, s), self.pal.accent, if self.hovered(&a) { 0.9 } else { 1.0 });
                g.text(label, b, scaled(13.0, s), 600, if self.pal.light { 0xFFFFFF } else { 0x000000 }, Align::Center);
            } else {
                g.fill_round(b, scaled(5.0, s), self.pal.text, if self.hovered(&a) { 0.12 } else { 0.07 });
                g.text(label, b, scaled(13.0, s), 400, self.pal.text, Align::Center);
            }
            self.push_hit(b, a);
            bx = b.l - scaled(8.0, s);
        }
        r.b + scaled(6.0, s)
    }

    fn profile_row(&self, x: f32, y: f32, w: f32, i: usize, p: &crate::config::Profile) -> f32 {
        let g = &self.gfx;
        let s = self.scale;
        let h = scaled(60.0, s);
        let r = R::xywh(x, y, w, h);
        g.fill_round(r, scaled(6.0, s), self.pal.card, 1.0);
        self.draw_profile_icon(&p.icon, R::xywh(r.l + scaled(18.0, s), r.t + (h - scaled(20.0, s)) / 2.0, scaled(20.0, s), scaled(20.0, s)));
        let a = if p.hidden { 0.45 } else { 1.0 };
        let mut name = p.name.clone();
        if p.name == self.settings.default_profile {
            name.push_str("   (default)");
        }
        g.text_a(&name, R::new(r.l + scaled(52.0, s), r.t + scaled(10.0, s), r.r - scaled(200.0, s), r.t + scaled(32.0, s)), scaled(13.5, s), 400, self.pal.text, a, Align::Left);
        g.text_family(&p.command_line, R::new(r.l + scaled(52.0, s), r.t + scaled(32.0, s), r.r - scaled(200.0, s), r.t + scaled(52.0, s)), &g.tf.family.clone(), scaled(11.0, s), 400, self.pal.text, Align::Left, 0.55 * a);
        let mut bx = r.r - scaled(12.0, s);
        for (glyph, act) in [(G_DELETE, "delete"), (if p.hidden { G_HIDE } else { G_VIEW }, "toggle"), (G_EDIT, "edit"), (G_OPEN, "open")] {
            let b = R::xywh(bx - scaled(36.0, s), r.t + (h - scaled(32.0, s)) / 2.0, scaled(36.0, s), scaled(32.0, s));
            let ac = Act::SProfile(act, i);
            if self.hovered(&ac) {
                g.fill_round(b, scaled(5.0, s), self.pal.text, 0.1);
            }
            g.icon(glyph, b, scaled(13.0, s), self.pal.text, 0.85);
            self.push_hit(b, ac);
            bx = b.l - scaled(4.0, s);
        }
        r.b + scaled(6.0, s)
    }

    fn theme_swatches(&self, x: f32, y: f32, w: f32) -> f32 {
        let g = &self.gfx;
        let s = self.scale;
        let h = scaled(64.0, s);
        let r = R::xywh(x, y + scaled(10.0, s), w, h);
        g.fill_round(r, scaled(6.0, s), self.pal.bg, 1.0);
        g.stroke_round(r.inset(0.5), scaled(6.0, s), self.pal.text, 0.1, 1.0);
        let sw = ((w - scaled(32.0, s)) / 16.0).floor();
        for i in 0..16 {
            let rr = R::xywh(r.l + scaled(16.0, s) + i as f32 * sw, r.t + scaled(16.0, s), sw - scaled(4.0, s), h - scaled(32.0, s));
            g.fill_round(rr, scaled(3.0, s), self.pal.ansi[i], 1.0);
        }
        r.b + scaled(6.0, s)
    }

    fn preview(&self, x: f32, y: f32, w: f32) -> f32 {
        let g = &self.gfx;
        let s = self.scale;
        let y = self.section_label(x, y, "Preview");
        let lines: [(&str, u32); 5] = [
            ("PS C:\\Users\\you> claude", self.pal.fg),
            ("● سلام! من Claude هستم. چطور می‌تونم کمکت کنم؟", self.pal.ansi[14]),
            ("  ⎿ فایل main.rs با ۱۲۰ خط تغییر کرد ✓", self.pal.ansi[10]),
            ("  Codex: این تابع رو بازنویسی کردم (version 2.1)", self.pal.ansi[11]),
            ("  The quick brown fox → 0123456789 {}[]<>=!", self.pal.fg),
        ];
        let ch = g.tf.cell_h;
        let pad = scaled(14.0, s);
        let h = ch * lines.len() as f32 + pad * 2.0;
        let r = R::xywh(x, y, w, h);
        g.fill_round(r, scaled(6.0, s), self.pal.bg, 1.0);
        g.stroke_round(r.inset(0.5), scaled(6.0, s), self.pal.text, 0.12, 1.0);
        g.push_clip(r);
        let cols = ((w - pad * 2.0) / g.tf.cell_w).floor() as usize;
        for (i, (line, color)) in lines.iter().enumerate() {
            let mut cells: Vec<CellView> = Vec::new();
            for c in line.chars() {
                let zero = matches!(c as u32, 0x200C | 0x200D | 0x064B..=0x065F | 0x0670);
                if zero {
                    if let Some(last) = cells.last_mut() {
                        last.zw.get_or_insert_with(Vec::new).push(c);
                    }
                    continue;
                }
                cells.push(CellView { c, zw: None, fg: *color, bg: self.pal.bg, flags: if i == 1 && c == '●' { F_BOLD } else { 0 } });
            }
            cells.truncate(cols);
            while cells.len() < cols {
                cells.push(CellView::blank(self.pal.fg, self.pal.bg));
            }
            g.draw_row(&cells, r.l + pad, r.t + pad + i as f32 * ch, self.pal.bg, self.settings.parsi_shaping);
        }
        g.pop_clip();
        r.b + scaled(6.0, s)
    }

    // ---------------- overlays ----------------

    fn draw_popup(&self) {
        let g = &self.gfx;
        let s = self.scale;
        let Some(p) = &self.popup else { return };
        let text = self.pal.text;
        g.fill_a(R::new(0.0, 0.0, self.width, self.height), 0x000000, 0.35);
        self.push_hit(R::new(0.0, 0.0, self.width, self.height), Act::PopupBg);
        let card = self.popup_card();
        self.draw_shadow(card, scaled(8.0, s));
        g.fill_round(card, scaled(8.0, s), self.menu_bg(), 1.0);
        g.stroke_round(card.inset(0.5), scaled(8.0, s), text, 0.1, 1.0);
        self.push_hit(card, Act::PopupCard);
        g.text(&p.title, R::xywh(card.l + scaled(20.0, s), card.t + scaled(14.0, s), card.w() - scaled(40.0, s), scaled(30.0, s)), scaled(16.0, s), 600, text, Align::Left);
        // search
        let sr = R::xywh(card.l + scaled(16.0, s), card.t + scaled(52.0, s), card.w() - scaled(32.0, s), scaled(36.0, s));
        g.fill_round(sr, scaled(5.0, s), text, 0.06);
        g.fill(R::new(sr.l + scaled(4.0, s), sr.b - scaled(2.0, s), sr.r - scaled(4.0, s), sr.b), self.pal.accent);
        g.icon(G_SEARCH, R::xywh(sr.l + scaled(8.0, s), sr.t, scaled(20.0, s), sr.h()), scaled(12.0, s), text, 0.6);
        if p.filter.is_empty() {
            g.text_a("Type to search…", R::new(sr.l + scaled(36.0, s), sr.t, sr.r, sr.b), scaled(13.0, s), 400, text, 0.45, Align::Left);
        } else {
            g.text(&format!("{}│", p.filter), R::new(sr.l + scaled(36.0, s), sr.t, sr.r, sr.b), scaled(13.0, s), 400, text, Align::Left);
        }
        // list
        let item_h = self.popup_item_h();
        let list = R::new(card.l + scaled(8.0, s), sr.b + scaled(12.0, s), card.r - scaled(8.0, s), card.b - scaled(12.0, s));
        g.push_clip(list);
        self.set_hit_clip(Some(list));
        let vis = p.visible();
        let first = (p.scroll / item_h).floor() as usize;
        let font_mode = matches!(p.kind, PopupKind::TermFont | PopupKind::ParsiFont);
        for (k, (idx, it)) in vis.iter().enumerate().skip(first) {
            let y = list.t + k as f32 * item_h - p.scroll;
            if y > list.b {
                break;
            }
            let r = R::xywh(list.l, y, list.w(), item_h);
            let a = Act::PopupItem(*idx);
            if k == p.sel {
                g.fill_round(r.inset(scaled(1.0, s)), scaled(5.0, s), text, 0.09);
            } else if self.hovered(&a) {
                g.fill_round(r.inset(scaled(1.0, s)), scaled(5.0, s), text, 0.05);
            }
            if it.value == p.current {
                g.fill_round(R::xywh(r.l + scaled(2.0, s), r.t + item_h / 2.0 - scaled(8.0, s), scaled(3.0, s), scaled(16.0, s)), scaled(1.5, s), self.pal.accent, 1.0);
            }
            if font_mode {
                g.text(&it.label, R::new(r.l + scaled(16.0, s), r.t + scaled(4.0, s), r.r - scaled(160.0, s), r.t + scaled(26.0, s)), scaled(12.0, s), 400, text, Align::Left);
                let sample = if p.kind == PopupKind::ParsiFont { "سلام دنیا — ترمینال پارسی ۱۲۳" } else { "Parsi >_ 0Oo1lI سلام" };
                if let Some(fam) = &it.preview_family {
                    g.preview_text(sample, fam, scaled(15.0, s), R::new(r.l + scaled(16.0, s), r.t + scaled(24.0, s), r.r - scaled(160.0, s), r.b - scaled(2.0, s)), text);
                }
            } else {
                g.text(&it.label, R::new(r.l + scaled(16.0, s), r.t, r.r - scaled(160.0, s), r.b), scaled(13.0, s), 400, text, Align::Left);
                if p.kind == PopupKind::Theme {
                    if let Some(t) = self.settings.all_themes().into_iter().find(|t| t.name == it.value) {
                        let bx = r.r - scaled(250.0, s);
                        let bg = crate::config::parse_hex(&t.background);
                        g.fill_round(R::xywh(bx, r.t + scaled(10.0, s), scaled(140.0, s), item_h - scaled(20.0, s)), scaled(3.0, s), bg, 1.0);
                        for c in 0..8 {
                            let col = t.palette.get(c + 8).map(|h| crate::config::parse_hex(h)).unwrap_or(0);
                            g.fill_round(R::xywh(bx + scaled(6.0, s) + c as f32 * scaled(16.5, s), r.t + scaled(15.0, s), scaled(12.0, s), item_h - scaled(30.0, s)), scaled(2.0, s), col, 1.0);
                        }
                    }
                }
            }
            let mut bx = r.r - scaled(10.0, s);
            for b in it.badges.iter().rev() {
                let bw = g.measure(b, scaled(10.5, s), 600) + scaled(14.0, s);
                let br = R::xywh(bx - bw, r.t + item_h / 2.0 - scaled(10.0, s), bw, scaled(20.0, s));
                let col = match b.as_str() {
                    "Parsi" => 0x23D18B,
                    "Added" => self.pal.accent,
                    _ => text,
                };
                g.fill_round(br, scaled(10.0, s), col, 0.16);
                g.text(b, br, scaled(10.5, s), 600, if b == "Mono" || b == "Dark" || b == "Light" { text } else { col }, Align::Center);
                bx = br.l - scaled(6.0, s);
            }
            if it.value == p.current {
                g.icon(G_CHECK, R::xywh(bx - scaled(26.0, s), r.t, scaled(20.0, s), item_h), scaled(12.0, s), self.pal.accent, 1.0);
            }
            self.push_hit(r, a);
        }
        if vis.is_empty() {
            g.text_a("Nothing found", list, scaled(13.0, s), 400, text, 0.5, Align::Center);
        }
        self.set_hit_clip(None);
        g.pop_clip();
    }

    fn draw_input(&self) {
        let g = &self.gfx;
        let s = self.scale;
        let Some(d) = &self.input else { return };
        let text = self.pal.text;
        g.fill_a(R::new(0.0, 0.0, self.width, self.height), 0x000000, 0.35);
        self.push_hit(R::new(0.0, 0.0, self.width, self.height), Act::InputBg);
        let w = scaled(560.0, s).min(self.width - scaled(40.0, s));
        let h = scaled(130.0, s) + d.fields.len() as f32 * scaled(64.0, s);
        let card = R::xywh(((self.width - w) / 2.0).round(), ((self.height - h) / 2.0).round(), w, h);
        self.draw_shadow(card, scaled(8.0, s));
        g.fill_round(card, scaled(8.0, s), self.menu_bg(), 1.0);
        g.stroke_round(card.inset(0.5), scaled(8.0, s), text, 0.1, 1.0);
        self.push_hit(card, Act::InputCard);
        g.text(&d.title, R::xywh(card.l + scaled(20.0, s), card.t + scaled(14.0, s), w, scaled(30.0, s)), scaled(16.0, s), 600, text, Align::Left);
        let mut y = card.t + scaled(54.0, s);
        for (i, (label, value)) in d.fields.iter().enumerate() {
            g.text_a(label, R::xywh(card.l + scaled(20.0, s), y, w, scaled(20.0, s)), scaled(12.0, s), 400, text, 0.7, Align::Left);
            let fr = R::xywh(card.l + scaled(20.0, s), y + scaled(22.0, s), w - scaled(40.0, s), scaled(34.0, s));
            g.fill_round(fr, scaled(5.0, s), text, 0.06);
            if i == d.focus {
                g.fill(R::new(fr.l + scaled(4.0, s), fr.b - scaled(2.0, s), fr.r - scaled(4.0, s), fr.b), self.pal.accent);
            }
            let shown = if i == d.focus { format!("{value}│") } else { value.clone() };
            g.text(&shown, R::new(fr.l + scaled(10.0, s), fr.t, fr.r - scaled(10.0, s), fr.b), scaled(13.0, s), 400, text, Align::Left);
            self.push_hit(fr, Act::InputField(i));
            y += scaled(64.0, s);
        }
        let bw = scaled(110.0, s);
        let ok = R::xywh(card.r - scaled(20.0, s) - bw, card.b - scaled(52.0, s), bw, scaled(34.0, s));
        let cancel = R::xywh(ok.l - scaled(10.0, s) - bw, ok.t, bw, ok.h());
        g.fill_round(ok, scaled(5.0, s), self.pal.accent, 1.0);
        g.text("Save", ok, scaled(13.0, s), 600, if self.pal.light { 0xFFFFFF } else { 0x000000 }, Align::Center);
        g.fill_round(cancel, scaled(5.0, s), text, if self.hovered(&Act::InputCancel) { 0.12 } else { 0.07 });
        g.text("Cancel", cancel, scaled(13.0, s), 400, text, Align::Center);
        self.push_hit(ok, Act::InputOk);
        self.push_hit(cancel, Act::InputCancel);
        g.text_a("Example: claude   ·   codex   ·   wsl -d Ubuntu   ·   ssh user@host", R::xywh(card.l + scaled(20.0, s), card.b - scaled(52.0, s), w - bw * 2.0 - scaled(60.0, s), scaled(34.0, s)), scaled(11.0, s), 400, text, 0.5, Align::Left);
    }

    fn draw_toast(&self, t: &str) {
        let g = &self.gfx;
        let s = self.scale;
        let w = (g.measure(t, scaled(13.0, s), 400) + scaled(40.0, s)).min(self.width - scaled(40.0, s));
        let h = scaled(40.0, s);
        let r = R::xywh(((self.width - w) / 2.0).round(), self.height - h - scaled(28.0, s), w, h);
        self.draw_shadow(r, h / 2.0);
        g.fill_round(r, h / 2.0, self.menu_bg(), 1.0);
        g.stroke_round(r.inset(0.5), h / 2.0, self.pal.text, 0.12, 1.0);
        g.text(t, r, scaled(13.0, s), 400, self.pal.text, Align::Center);
    }
}

fn title_case(s: &str) -> String {
    match s {
        "cleartype" => "ClearType".into(),
        _ => {
            let mut c = s.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        }
    }
}

fn weight_name(w: u32) -> String {
    match w {
        100 => "Thin",
        200 => "Extra light",
        300 => "Light",
        400 => "Normal",
        500 => "Medium",
        600 => "Semi-bold",
        700 => "Bold",
        _ => "Custom",
    }
    .into()
}

#[allow(dead_code)]
fn _unused(_: HWND, _: &Gfx) {}
