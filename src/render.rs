//! Direct2D / DirectWrite rendering: terminal grid with Parsi shaping, plus UI helpers.

use crate::bidi;
use crate::config::{self, Settings};
use crate::fonts::FontSystem;
use crate::util::wide;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}

impl R {
    pub fn new(l: f32, t: f32, r: f32, b: f32) -> R {
        R { l, t, r, b }
    }
    pub fn xywh(x: f32, y: f32, w: f32, h: f32) -> R {
        R { l: x, t: y, r: x + w, b: y + h }
    }
    pub fn w(&self) -> f32 {
        self.r - self.l
    }
    pub fn h(&self) -> f32 {
        self.b - self.t
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.l && x < self.r && y >= self.t && y < self.b
    }
    pub fn inset(&self, d: f32) -> R {
        R { l: self.l + d, t: self.t + d, r: self.r - d, b: self.b - d }
    }
    pub fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.l, top: self.t, right: self.r, bottom: self.b }
    }
}

pub fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| -> (f32, f32) { (((a >> s) & 0xFF) as f32, ((b >> s) & 0xFF) as f32) };
    let f = |s: u32| -> u32 {
        let (x, y) = ch(s);
        ((x + (y - x) * t).round().clamp(0.0, 255.0) as u32) << s
    };
    f(16) | f(8) | f(0)
}

pub fn luminance(c: u32) -> f32 {
    let r = ((c >> 16) & 0xFF) as f32 / 255.0;
    let g = ((c >> 8) & 0xFF) as f32 / 255.0;
    let b = (c & 0xFF) as f32 / 255.0;
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

// Cell flags used by the renderer.
pub const F_BOLD: u16 = 1;
pub const F_ITALIC: u16 = 2;
pub const F_UNDERLINE: u16 = 4;
pub const F_STRIKE: u16 = 8;
pub const F_WIDE: u16 = 16;
pub const F_SPACER: u16 = 32;
pub const F_HIDDEN: u16 = 64;
pub const F_DUNDER: u16 = 128;
pub const F_UNDERCURL: u16 = 256;

#[derive(Clone, Debug)]
pub struct CellView {
    pub c: char,
    pub zw: Option<Vec<char>>,
    pub fg: u32,
    pub bg: u32,
    pub flags: u16,
}

impl CellView {
    pub fn blank(fg: u32, bg: u32) -> CellView {
        CellView { c: ' ', zw: None, fg, bg, flags: 0 }
    }
}

pub struct TermFont {
    pub family: String,
    pub parsi_family: String,
    pub size_px: f32,
    pub faces: Vec<IDWriteFontFace>,
    pub formats: Vec<IDWriteTextFormat>,
    pub parsi_formats: Vec<IDWriteTextFormat>,
    pub cell_w: f32,
    pub cell_h: f32,
    pub baseline: f32,
    pub underline_pos: f32,
    pub underline_th: f32,
    pub design_units: f32,
    glyphs: RefCell<HashMap<u32, Option<u16>>>,
}

pub struct UiFonts {
    pub family: String,
    pub icon_family: String,
    cache: RefCell<HashMap<(String, u32, u32), IDWriteTextFormat>>,
}

pub struct Gfx {
    pub d2d: ID2D1Factory,
    pub rt: Option<ID2D1HwndRenderTarget>,
    pub fonts: FontSystem,
    brushes: RefCell<HashMap<u32, ID2D1SolidColorBrush>>,
    pub tf: TermFont,
    pub ui: UiFonts,
    pub scale: f32,
    pub cleartype: bool,
    stroke_round: Option<ID2D1StrokeStyle>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

impl Gfx {
    pub fn new(settings: &Settings, scale: f32) -> Result<Gfx> {
        let d2d: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let fonts = FontSystem::new()?;
        let ui_family = if fonts.has_family("Segoe UI Variable Text") {
            "Segoe UI Variable Text".to_string()
        } else {
            "Segoe UI".to_string()
        };
        let icon_family = if fonts.has_family("Segoe Fluent Icons") {
            "Segoe Fluent Icons".to_string()
        } else {
            "Segoe MDL2 Assets".to_string()
        };
        let tf = Self::make_term_font(&fonts, settings, scale)?;
        let stroke_round = unsafe {
            let props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 1.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            };
            d2d.CreateStrokeStyle(&props, None).ok()
        };
        Ok(Gfx {
            d2d,
            rt: None,
            fonts,
            brushes: RefCell::new(HashMap::new()),
            tf,
            ui: UiFonts { family: ui_family, icon_family, cache: RefCell::new(HashMap::new()) },
            scale,
            cleartype: settings.antialiasing != "grayscale",
            stroke_round,
        })
    }

    pub fn reload_fonts(&mut self, settings: &Settings, scale: f32) {
        self.scale = scale;
        self.cleartype = settings.antialiasing != "grayscale";
        match Self::make_term_font(&self.fonts, settings, scale) {
            Ok(tf) => self.tf = tf,
            Err(e) => config::log(&format!("font reload failed: {e}")),
        }
        self.ui.cache.borrow_mut().clear();
    }

    pub fn rebuild_collection(&mut self, settings: &Settings) {
        if let Err(e) = self.fonts.rebuild() {
            config::log(&format!("font collection rebuild failed: {e}"));
        }
        let s = self.scale;
        self.reload_fonts(settings, s);
    }

    fn make_term_font(fonts: &FontSystem, settings: &Settings, scale: f32) -> Result<TermFont> {
        let mut family = settings.font_family.clone();
        if family.is_empty() || !fonts.has_family(&family) {
            family = fonts.default_terminal_family();
        }
        let mut parsi_family = settings.parsi_font_family.clone();
        if parsi_family.is_empty() || !fonts.has_family(&parsi_family) {
            parsi_family = "Vazirmatn".into();
        }
        let size_px = (settings.font_size * 96.0 / 72.0 * scale).max(4.0);
        let weight = DWRITE_FONT_WEIGHT(settings.font_weight as i32);
        let bold = DWRITE_FONT_WEIGHT(((settings.font_weight as i32) + 300).min(900).max(700));
        let combos = [
            (weight, DWRITE_FONT_STYLE_NORMAL),
            (bold, DWRITE_FONT_STYLE_NORMAL),
            (weight, DWRITE_FONT_STYLE_ITALIC),
            (bold, DWRITE_FONT_STYLE_ITALIC),
        ];
        let mut faces = Vec::new();
        let mut formats = Vec::new();
        for (w, s) in combos {
            let font = fonts
                .find_font(&family, w, s)
                .or_else(|| fonts.find_font("Consolas", w, s))
                .ok_or_else(|| Error::new(E_FAIL, "no usable terminal font"))?;
            faces.push(unsafe { font.CreateFontFace()? });
            let f = fonts.text_format(&family, size_px, w, s)?;
            unsafe {
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            formats.push(f);
        }
        let mut parsi_formats = Vec::new();
        for w in [weight, bold] {
            let f = fonts.text_format(&parsi_family, size_px * settings.parsi_font_scale, w, DWRITE_FONT_STYLE_NORMAL)?;
            unsafe {
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
                f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            }
            parsi_formats.push(f);
        }
        let mut m = DWRITE_FONT_METRICS::default();
        unsafe { faces[0].GetMetrics(&mut m) };
        let du = m.designUnitsPerEm.max(1) as f32;
        let k = size_px / du;
        // Cell width from the advance of '0'.
        let mut idx = 0u16;
        let cp = '0' as u32;
        unsafe {
            let _ = faces[0].GetGlyphIndices(&cp, 1, &mut idx);
        }
        let mut gm = DWRITE_GLYPH_METRICS::default();
        unsafe {
            let _ = faces[0].GetDesignGlyphMetrics(&idx, 1, &mut gm, false);
        }
        let mut cell_w = (gm.advanceWidth as f32 * k).round();
        if cell_w < 1.0 {
            cell_w = (size_px * 0.6).round();
        }
        let asc = m.ascent as f32 * k;
        let desc = m.descent as f32 * k;
        let gap = m.lineGap as f32 * k;
        let natural = asc + desc + gap;
        let cell_h = (natural * settings.line_height).round().max(1.0);
        let baseline = ((cell_h - (asc + desc)) / 2.0 + asc).round();
        let underline_pos = baseline + (-(m.underlinePosition as f32) * k).max(1.0);
        let underline_th = (m.underlineThickness as f32 * k).max(1.0).round();
        Ok(TermFont {
            family,
            parsi_family,
            size_px,
            faces,
            formats,
            parsi_formats,
            cell_w,
            cell_h,
            baseline,
            underline_pos,
            underline_th,
            design_units: du,
            glyphs: RefCell::new(HashMap::new()),
        })
    }

    // ---------- render target ----------

    pub fn ensure_target(&mut self, hwnd: HWND, w: u32, h: u32) -> bool {
        if self.rt.is_none() {
            unsafe {
                let props = D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                    pixelFormat: D2D1_PIXEL_FORMAT { format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN, alphaMode: D2D1_ALPHA_MODE_UNKNOWN },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    usage: D2D1_RENDER_TARGET_USAGE_NONE,
                    minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
                };
                let hp = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: D2D_SIZE_U { width: w.max(1), height: h.max(1) },
                    presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                };
                match self.d2d.CreateHwndRenderTarget(&props, &hp) {
                    Ok(rt) => {
                        rt.SetDpi(96.0, 96.0);
                        self.rt = Some(rt);
                        self.brushes.borrow_mut().clear();
                    }
                    Err(e) => {
                        config::log(&format!("CreateHwndRenderTarget failed: {e}"));
                        return false;
                    }
                }
            }
        } else if let Some(rt) = &self.rt {
            unsafe {
                let s = rt.GetPixelSize();
                if s.width != w.max(1) || s.height != h.max(1) {
                    let _ = rt.Resize(&D2D_SIZE_U { width: w.max(1), height: h.max(1) });
                }
            }
        }
        true
    }

    pub fn discard_target(&mut self) {
        self.rt = None;
        self.brushes.borrow_mut().clear();
    }

    pub fn rt(&self) -> &ID2D1HwndRenderTarget {
        self.rt.as_ref().unwrap()
    }

    pub fn brush(&self, rgb: u32) -> ID2D1SolidColorBrush {
        self.brush_a(rgb, 1.0)
    }

    pub fn brush_a(&self, rgb: u32, a: f32) -> ID2D1SolidColorBrush {
        let key = (rgb & 0xFFFFFF) | (((a.clamp(0.0, 1.0) * 255.0) as u32) << 24);
        if let Some(b) = self.brushes.borrow().get(&key) {
            return b.clone();
        }
        let c = D2D1_COLOR_F {
            r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
            g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
            b: (rgb & 0xFF) as f32 / 255.0,
            a,
        };
        let b = unsafe { self.rt().CreateSolidColorBrush(&c, None).unwrap() };
        let mut map = self.brushes.borrow_mut();
        if map.len() > 4096 {
            map.clear();
        }
        map.insert(key, b.clone());
        b
    }

    pub fn clear(&self, rgb: u32) {
        let c = D2D1_COLOR_F {
            r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
            g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
            b: (rgb & 0xFF) as f32 / 255.0,
            a: 1.0,
        };
        unsafe { self.rt().Clear(Some(&c)) };
    }

    // ---------- primitives ----------

    pub fn fill(&self, r: R, rgb: u32) {
        unsafe { self.rt().FillRectangle(&r.d2d(), &self.brush(rgb)) };
    }

    pub fn fill_a(&self, r: R, rgb: u32, a: f32) {
        unsafe { self.rt().FillRectangle(&r.d2d(), &self.brush_a(rgb, a)) };
    }

    pub fn fill_round(&self, r: R, radius: f32, rgb: u32, a: f32) {
        let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.rt().FillRoundedRectangle(&rr, &self.brush_a(rgb, a)) };
    }

    /// Active tab shape: rounded top corners and outward (concave) curves at the bottom,
    /// drawn as one path so nothing paints over the neighbour tabs.
    pub fn fill_tab_shape(&self, r: R, rad: f32, rgb: u32) {
        unsafe {
            let Ok(geo) = self.d2d.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            let sz = D2D_SIZE_F { width: rad, height: rad };
            let arc = |x: f32, y: f32, cw: bool| D2D1_ARC_SEGMENT {
                point: v2(x, y),
                size: sz,
                rotationAngle: 0.0,
                sweepDirection: if cw { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                arcSize: D2D1_ARC_SIZE_SMALL,
            };
            sink.BeginFigure(v2(r.l - rad, r.b), D2D1_FIGURE_BEGIN_FILLED);
            sink.AddArc(&arc(r.l, r.b - rad, false));
            sink.AddLine(v2(r.l, r.t + rad));
            sink.AddArc(&arc(r.l + rad, r.t, true));
            sink.AddLine(v2(r.r - rad, r.t));
            sink.AddArc(&arc(r.r, r.t + rad, true));
            sink.AddLine(v2(r.r, r.b - rad));
            sink.AddArc(&arc(r.r + rad, r.b, false));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_err() {
                return;
            }
            self.rt().FillGeometry(&geo, &self.brush(rgb), None);
        }
    }

    pub fn set_text_aa(&self, cleartype: bool) {
        unsafe {
            self.rt().SetTextAntialiasMode(if cleartype { D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE } else { D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE });
        }
    }

    pub fn stroke_round(&self, r: R, radius: f32, rgb: u32, a: f32, width: f32) {
        let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.rt().DrawRoundedRectangle(&rr, &self.brush_a(rgb, a), width, None) };
    }

    pub fn stroke(&self, r: R, rgb: u32, width: f32) {
        unsafe { self.rt().DrawRectangle(&r.d2d(), &self.brush(rgb), width, None) };
    }

    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: u32, a: f32, width: f32) {
        unsafe {
            self.rt().DrawLine(v2(x0, y0), v2(x1, y1), &self.brush_a(rgb, a), width, self.stroke_round.as_ref());
        }
    }

    pub fn circle(&self, cx: f32, cy: f32, rad: f32, rgb: u32, a: f32) {
        let e = D2D1_ELLIPSE { point: v2(cx, cy), radiusX: rad, radiusY: rad };
        unsafe { self.rt().FillEllipse(&e, &self.brush_a(rgb, a)) };
    }

    pub fn push_clip(&self, r: R) {
        unsafe { self.rt().PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_ALIASED) };
    }
    pub fn pop_clip(&self) {
        unsafe { self.rt().PopAxisAlignedClip() };
    }

    // ---------- UI text ----------

    pub fn ui_format(&self, family: &str, size: f32, weight: u32) -> IDWriteTextFormat {
        let key = (family.to_string(), (size * 10.0) as u32, weight);
        if let Some(f) = self.ui.cache.borrow().get(&key) {
            return f.clone();
        }
        let f = self
            .fonts
            .text_format(family, size, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL)
            .or_else(|_| self.fonts.text_format("Segoe UI", size, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL))
            .unwrap();
        unsafe {
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(sign) = self.fonts.factory.CreateEllipsisTrimmingSign(&f) {
                let t = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let _ = f.SetTrimming(&t, &sign);
            }
        }
        let mut c = self.ui.cache.borrow_mut();
        if c.len() > 512 {
            c.clear();
        }
        c.insert(key, f.clone());
        f
    }

    /// Draw a single line of text, vertically centered in `r`.
    pub fn text(&self, s: &str, r: R, size: f32, weight: u32, rgb: u32, align: Align) {
        let fam = self.ui.family.clone();
        self.text_family(s, r, &fam, size, weight, rgb, align, 1.0);
    }

    pub fn text_a(&self, s: &str, r: R, size: f32, weight: u32, rgb: u32, a: f32, align: Align) {
        let fam = self.ui.family.clone();
        self.text_family(s, r, &fam, size, weight, rgb, align, a);
    }

    pub fn icon(&self, glyph: char, r: R, size: f32, rgb: u32, a: f32) {
        let fam = self.ui.icon_family.clone();
        self.text_family(&glyph.to_string(), r, &fam, size, 400, rgb, Align::Center, a);
    }

    pub fn text_family(&self, s: &str, r: R, family: &str, size: f32, weight: u32, rgb: u32, align: Align, a: f32) {
        let f = self.ui_format(family, size, weight);
        let ws: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let _ = f.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            self.rt().DrawText(
                &ws,
                &f,
                &r.d2d(),
                &self.brush_a(rgb, a),
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn measure(&self, s: &str, size: f32, weight: u32) -> f32 {
        let f = self.ui_format(&self.ui.family.clone(), size, weight);
        let ws: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            if let Ok(l) = self.fonts.factory.CreateTextLayout(&ws, &f, 10000.0, 1000.0) {
                let mut m = DWRITE_TEXT_METRICS::default();
                if l.GetMetrics(&mut m).is_ok() {
                    return m.widthIncludingTrailingWhitespace;
                }
            }
        }
        s.chars().count() as f32 * size * 0.5
    }

    // ---------- terminal grid ----------

    fn simple_glyph(&self, c: char, style: usize) -> Option<u16> {
        let key = (c as u32) | ((style as u32) << 22);
        if let Some(v) = self.tf.glyphs.borrow().get(&key) {
            return *v;
        }
        let face = &self.tf.faces[style];
        let mut idx = 0u16;
        let cp = c as u32;
        let mut result = None;
        unsafe {
            if face.GetGlyphIndices(&cp, 1, &mut idx).is_ok() && idx != 0 {
                if (c as u32) < 0x80 {
                    result = Some(idx);
                } else {
                    let mut gm = DWRITE_GLYPH_METRICS::default();
                    if face.GetDesignGlyphMetrics(&idx, 1, &mut gm, false).is_ok() {
                        let adv = gm.advanceWidth as f32 * self.tf.size_px / self.tf.design_units;
                        if (adv - self.tf.cell_w).abs() <= self.tf.cell_w * 0.2 {
                            result = Some(idx);
                        }
                    }
                }
            }
        }
        self.tf.glyphs.borrow_mut().insert(key, result);
        result
    }

    fn style_of(flags: u16) -> usize {
        (if flags & F_BOLD != 0 { 1 } else { 0 }) + (if flags & F_ITALIC != 0 { 2 } else { 0 })
    }

    fn draw_glyphs(&self, x: f32, baseline_y: f32, style: usize, fg: u32, glyphs: &[u16]) {
        if glyphs.is_empty() {
            return;
        }
        let advances = vec![self.tf.cell_w; glyphs.len()];
        let run = DWRITE_GLYPH_RUN {
            fontFace: std::mem::ManuallyDrop::new(Some(self.tf.faces[style].clone())),
            fontEmSize: self.tf.size_px,
            glyphCount: glyphs.len() as u32,
            glyphIndices: glyphs.as_ptr(),
            glyphAdvances: advances.as_ptr(),
            glyphOffsets: std::ptr::null(),
            isSideways: false.into(),
            bidiLevel: 0,
        };
        unsafe {
            self.rt().DrawGlyphRun(v2(x, baseline_y), &run, &self.brush(fg), DWRITE_MEASURING_MODE_NATURAL);
            let _ = std::mem::ManuallyDrop::into_inner(run.fontFace);
        }
    }

    /// Draw a piece of text with font fallback, fitted into `span_w` starting at `x`.
    fn draw_complex(&self, s: &str, x: f32, row_y: f32, span_w: f32, style: usize, fg: u32, center: bool) {
        let ws: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.fonts.factory.CreateTextLayout(&ws, &self.tf.formats[style], 100000.0, self.tf.cell_h * 4.0) else {
                return;
            };
            let mut tm = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut tm);
            let mut lm = [DWRITE_LINE_METRICS::default(); 1];
            let mut n = 0u32;
            let _ = layout.GetLineMetrics(Some(&mut lm), &mut n);
            let base = lm[0].baseline;
            let w = tm.widthIncludingTrailingWhitespace.max(0.01);
            let y = row_y + self.tf.baseline - base;
            let opts = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
            if w > span_w * 1.05 {
                let sx = span_w / w;
                let rt = self.rt();
                let mut old = Matrix3x2::default();
                rt.GetTransform(&mut old);
                let m = Matrix3x2 { m11: sx, m12: 0.0, m21: 0.0, m22: 1.0, m31: x - x * sx, m32: 0.0 };
                rt.SetTransform(&m);
                rt.DrawTextLayout(v2(x, y), &layout, &self.brush(fg), opts);
                rt.SetTransform(&old);
            } else {
                let dx = if center { (span_w - w) / 2.0 } else { 0.0 };
                self.rt().DrawTextLayout(v2(x + dx, y), &layout, &self.brush(fg), opts);
            }
        }
    }

    /// Draw a right-to-left run (logical order) shaped as one piece of text.
    fn draw_rtl_run(&self, cells: &[CellView], x: f32, row_y: f32, span_w: f32) {
        let mut s: Vec<u16> = Vec::new();
        let mut ranges: Vec<(u32, u32, u32, u16)> = Vec::new(); // start, len, fg, flags
        for cv in cells {
            if cv.flags & F_SPACER != 0 {
                continue;
            }
            let start = s.len() as u32;
            let mut buf = [0u16; 2];
            let ch = if cv.flags & F_HIDDEN != 0 { ' ' } else { cv.c };
            s.extend_from_slice(ch.encode_utf16(&mut buf));
            if let Some(zw) = &cv.zw {
                for z in zw {
                    s.extend_from_slice(z.encode_utf16(&mut buf));
                }
            }
            let len = s.len() as u32 - start;
            match ranges.last_mut() {
                Some(last) if last.2 == cv.fg && last.3 & F_BOLD == cv.flags & F_BOLD && last.0 + last.1 == start => last.1 += len,
                _ => ranges.push((start, len, cv.fg, cv.flags)),
            }
        }
        if s.is_empty() {
            return;
        }
        let all_bold = ranges.iter().all(|r| r.3 & F_BOLD != 0);
        let fmt = &self.tf.parsi_formats[if all_bold { 1 } else { 0 }];
        unsafe {
            let Ok(layout) = self.fonts.factory.CreateTextLayout(&s, fmt, 100000.0, self.tf.cell_h * 4.0) else {
                return;
            };
            for (start, len, fg, flags) in &ranges {
                let range = DWRITE_TEXT_RANGE { startPosition: *start, length: *len };
                let b: ID2D1Brush = self.brush(*fg).cast().unwrap();
                let _ = layout.SetDrawingEffect(&b, range);
                if flags & F_BOLD != 0 && !all_bold {
                    let _ = layout.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, range);
                }
            }
            let mut tm = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut tm);
            let w = tm.widthIncludingTrailingWhitespace.max(0.01);
            let _ = layout.SetMaxWidth(w);
            let mut lm = [DWRITE_LINE_METRICS::default(); 1];
            let mut n = 0u32;
            let _ = layout.GetLineMetrics(Some(&mut lm), &mut n);
            let y = row_y + self.tf.baseline - lm[0].baseline;
            let fg0 = ranges[0].2;
            let opts = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
            if w > span_w {
                let sx = span_w / w;
                let rt = self.rt();
                let mut old = Matrix3x2::default();
                rt.GetTransform(&mut old);
                let m = Matrix3x2 { m11: sx, m12: 0.0, m21: 0.0, m22: 1.0, m31: x - x * sx, m32: 0.0 };
                rt.SetTransform(&m);
                rt.DrawTextLayout(v2(x, y), &layout, &self.brush(fg0), opts);
                rt.SetTransform(&old);
            } else {
                self.rt().DrawTextLayout(v2(x, y), &layout, &self.brush(fg0), opts);
            }
        }
    }

    /// Draw one terminal row. Backgrounds equal to `default_bg` are skipped.
    pub fn draw_row(&self, cells: &[CellView], x0: f32, y: f32, default_bg: u32, shaping: bool) {
        let cw = self.tf.cell_w;
        let ch = self.tf.cell_h;
        let n = cells.len();
        // Backgrounds
        let mut i = 0;
        while i < n {
            let bg = cells[i].bg;
            let mut j = i + 1;
            while j < n && cells[j].bg == bg {
                j += 1;
            }
            if bg != default_bg {
                self.fill(R::new(x0 + i as f32 * cw, y, x0 + j as f32 * cw, y + ch), bg);
            }
            i = j;
        }
        // RTL runs
        let runs = if shaping {
            let chars: Vec<Option<char>> = cells.iter().map(|c| if c.flags & F_SPACER != 0 { None } else { Some(c.c) }).collect();
            if chars.iter().any(|c| c.map(bidi::is_rtl).unwrap_or(false)) {
                bidi::rtl_runs(&chars)
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        let in_run = |col: usize| runs.iter().any(|&(a, b)| col >= a && col <= b);

        // Simple glyph batches
        let baseline = y + self.tf.baseline;
        let mut batch: Vec<u16> = Vec::new();
        let mut batch_x = 0.0;
        let mut batch_style = 0usize;
        let mut batch_fg = 0u32;
        let mut next_col = usize::MAX;
        let flush = |batch: &mut Vec<u16>, bx: f32, st: usize, fg: u32| {
            self.draw_glyphs(bx, baseline, st, fg, batch);
            batch.clear();
        };
        for col in 0..n {
            let cv = &cells[col];
            if cv.flags & F_SPACER != 0 || in_run(col) {
                continue;
            }
            if cv.flags & F_HIDDEN != 0 || (cv.c == ' ' && cv.zw.is_none()) || cv.c == '\0' {
                continue;
            }
            let style = Self::style_of(cv.flags);
            let wide = cv.flags & F_WIDE != 0;
            let simple = if wide || cv.zw.is_some() { None } else { self.simple_glyph(cv.c, style) };
            match simple {
                Some(g) => {
                    let contiguous = next_col == col && batch_style == style && batch_fg == cv.fg;
                    if !contiguous && !batch.is_empty() {
                        flush(&mut batch, batch_x, batch_style, batch_fg);
                    }
                    if batch.is_empty() {
                        batch_x = x0 + col as f32 * cw;
                        batch_style = style;
                        batch_fg = cv.fg;
                    }
                    batch.push(g);
                    next_col = col + 1;
                }
                None => {
                    if !batch.is_empty() {
                        flush(&mut batch, batch_x, batch_style, batch_fg);
                    }
                    let mut s = String::new();
                    s.push(cv.c);
                    if let Some(zw) = &cv.zw {
                        s.extend(zw.iter());
                    }
                    let span = if wide { cw * 2.0 } else { cw };
                    self.draw_complex(&s, x0 + col as f32 * cw, y, span, style, cv.fg, true);
                }
            }
        }
        if !batch.is_empty() {
            flush(&mut batch, batch_x, batch_style, batch_fg);
        }
        for &(a, b) in &runs {
            let span_w = (b - a + 1) as f32 * cw;
            self.draw_rtl_run(&cells[a..=b], x0 + a as f32 * cw, y, span_w);
        }
        // Decorations
        for col in 0..n {
            let cv = &cells[col];
            let x = x0 + col as f32 * cw;
            if cv.flags & (F_UNDERLINE | F_DUNDER | F_UNDERCURL) != 0 {
                let uy = (y + self.tf.underline_pos).min(y + ch - self.tf.underline_th);
                self.fill(R::new(x, uy, x + cw, uy + self.tf.underline_th), cv.fg);
                if cv.flags & F_DUNDER != 0 {
                    let uy2 = (uy - self.tf.underline_th * 2.0).max(y);
                    self.fill(R::new(x, uy2, x + cw, uy2 + self.tf.underline_th), cv.fg);
                }
            }
            if cv.flags & F_STRIKE != 0 {
                let sy = y + self.tf.baseline - self.tf.size_px * 0.28;
                self.fill(R::new(x, sy, x + cw, sy + self.tf.underline_th), cv.fg);
            }
        }
    }

    /// Draw a single cell's character with a given color (used for block cursors).
    pub fn draw_cell_char(&self, cv: &CellView, x: f32, y: f32, fg: u32) {
        if cv.c == ' ' || cv.flags & F_HIDDEN != 0 {
            return;
        }
        let style = Self::style_of(cv.flags);
        let wide = cv.flags & F_WIDE != 0;
        if !wide && cv.zw.is_none() {
            if let Some(g) = self.simple_glyph(cv.c, style) {
                self.draw_glyphs(x, y + self.tf.baseline, style, fg, &[g]);
                return;
            }
        }
        let mut s = String::new();
        s.push(cv.c);
        if let Some(zw) = &cv.zw {
            s.extend(zw.iter());
        }
        let span = if wide { self.tf.cell_w * 2.0 } else { self.tf.cell_w };
        self.draw_complex(&s, x, y, span, style, fg, true);
    }

    /// A preview line in any font (used in the font picker).
    pub fn preview_text(&self, s: &str, family: &str, size: f32, r: R, rgb: u32) {
        self.text_family(s, r, family, size, 400, rgb, Align::Left, 1.0);
    }

    pub fn wstr(s: &str) -> Vec<u16> {
        wide(s)
    }
}
