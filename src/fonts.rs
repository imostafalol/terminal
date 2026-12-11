//! Font collection: system fonts + bundled Parsi fonts + user-added fonts.

use crate::config;
use crate::util::wide;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Graphics::DirectWrite::*;

pub const BUNDLED: &[(&str, &[u8])] = &[
    ("Vazirmatn-Regular.ttf", include_bytes!("../assets/fonts/Vazirmatn-Regular.ttf")),
    ("Vazirmatn-Bold.ttf", include_bytes!("../assets/fonts/Vazirmatn-Bold.ttf")),
    ("Vazir-Code-Hack.ttf", include_bytes!("../assets/fonts/Vazir-Code-Hack.ttf")),
    ("Sahel.ttf", include_bytes!("../assets/fonts/Sahel.ttf")),
    ("Sahel-Bold.ttf", include_bytes!("../assets/fonts/Sahel-Bold.ttf")),
    ("Shabnam.ttf", include_bytes!("../assets/fonts/Shabnam.ttf")),
    ("Shabnam-Bold.ttf", include_bytes!("../assets/fonts/Shabnam-Bold.ttf")),
    ("Samim.ttf", include_bytes!("../assets/fonts/Samim.ttf")),
    ("Samim-Bold.ttf", include_bytes!("../assets/fonts/Samim-Bold.ttf")),
];

#[derive(Clone, Debug)]
pub struct FamilyInfo {
    pub name: String,
    pub parsi: bool,
    pub mono: bool,
    pub user: bool,
}

pub struct FontSystem {
    pub factory: IDWriteFactory5,
    pub collection: IDWriteFontCollection1,
    pub families: Vec<FamilyInfo>,
}

fn extract_bundled() -> Vec<PathBuf> {
    let dir = config::bundled_fonts_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut out = Vec::new();
    for (name, data) in BUNDLED {
        let p = dir.join(name);
        let ok = std::fs::metadata(&p).map(|m| m.len() == data.len() as u64).unwrap_or(false);
        if !ok {
            let _ = std::fs::write(&p, data);
        }
        if p.exists() {
            out.push(p);
        }
    }
    out
}

pub fn user_font_files() -> Vec<PathBuf> {
    let dir = config::user_fonts_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext == "ttf" || ext == "otf" || ext == "ttc" || ext == "otc" {
                out.push(p);
            }
        }
    }
    out
}

pub fn localized_name(names: &IDWriteLocalizedStrings) -> String {
    unsafe {
        let mut index = 0u32;
        let mut exists = windows::core::BOOL(0);
        let _ = names.FindLocaleName(w!("en-us"), &mut index, &mut exists);
        if !exists.as_bool() {
            index = 0;
        }
        let len = names.GetStringLength(index).unwrap_or(0);
        let mut buf = vec![0u16; len as usize + 1];
        if names.GetString(index, &mut buf).is_ok() {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        }
    }
}

impl FontSystem {
    pub fn new() -> Result<FontSystem> {
        let factory: IDWriteFactory5 = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let (collection, families) = Self::build(&factory)?;
        Ok(FontSystem { factory, collection, families })
    }

    pub fn rebuild(&mut self) -> Result<()> {
        let (c, f) = Self::build(&self.factory)?;
        self.collection = c;
        self.families = f;
        Ok(())
    }

    fn build(factory: &IDWriteFactory5) -> Result<(IDWriteFontCollection1, Vec<FamilyInfo>)> {
        unsafe {
            let builder: IDWriteFontSetBuilder1 = factory.CreateFontSetBuilder()?.cast()?;
            let mut user_names = Vec::new();
            let bundled = extract_bundled();
            let users = user_font_files();
            for (i, p) in bundled.iter().chain(users.iter()).enumerate() {
                let wp = wide(&p.to_string_lossy());
                match factory.CreateFontFileReference(PCWSTR(wp.as_ptr()), None) {
                    Ok(file) => {
                        if let Err(e) = builder.AddFontFile(&file) {
                            config::log(&format!("font add failed {}: {e}", p.display()));
                        } else if i >= bundled.len() {
                            user_names.push(p.clone());
                        }
                    }
                    Err(e) => config::log(&format!("font ref failed {}: {e}", p.display())),
                }
            }
            let system = factory.GetSystemFontSet()?;
            builder.AddFontSet(&system)?;
            let set = builder.CreateFontSet()?;
            let collection = factory.CreateFontCollectionFromFontSet(&set)?;

            // Families that came from user files.
            let mut user_families = std::collections::HashSet::new();
            {
                let ub: IDWriteFontSetBuilder1 = factory.CreateFontSetBuilder()?.cast()?;
                let mut any = false;
                for p in &user_names {
                    let wp = wide(&p.to_string_lossy());
                    if let Ok(file) = factory.CreateFontFileReference(PCWSTR(wp.as_ptr()), None) {
                        if ub.AddFontFile(&file).is_ok() {
                            any = true;
                        }
                    }
                }
                if any {
                    if let Ok(us) = ub.CreateFontSet() {
                        if let Ok(uc) = factory.CreateFontCollectionFromFontSet(&us) {
                            for i in 0..uc.GetFontFamilyCount() {
                                if let Ok(fam) = uc.GetFontFamily(i) {
                                    if let Ok(n) = fam.GetFamilyNames() {
                                        user_families.insert(localized_name(&n));
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let mut families = Vec::new();
            let count = collection.GetFontFamilyCount();
            for i in 0..count {
                let Ok(fam) = collection.GetFontFamily(i) else { continue };
                let Ok(names) = fam.GetFamilyNames() else { continue };
                let name = localized_name(&names);
                if name.is_empty() || name.starts_with('@') {
                    continue;
                }
                let mut parsi = false;
                let mut mono = false;
                if let Ok(font) =
                    fam.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)
                {
                    parsi = font.HasCharacter(0x0647).map(|b| b.as_bool()).unwrap_or(false)
                        && font.HasCharacter(0x067E).map(|b| b.as_bool()).unwrap_or(false);
                    if let Ok(f1) = font.cast::<IDWriteFont1>() {
                        mono = f1.IsMonospacedFont().as_bool();
                    }
                }
                let user = user_families.contains(&name);
                families.push(FamilyInfo { name, parsi, mono, user });
            }
            families.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            families.dedup_by(|a, b| a.name == b.name);
            Ok((collection, families))
        }
    }

    pub fn has_family(&self, name: &str) -> bool {
        self.families.iter().any(|f| f.name.eq_ignore_ascii_case(name))
    }

    pub fn find_font(&self, family: &str, weight: DWRITE_FONT_WEIGHT, style: DWRITE_FONT_STYLE) -> Option<IDWriteFont> {
        unsafe {
            let wf = wide(family);
            let mut index = 0u32;
            let mut exists = windows::core::BOOL(0);
            self.collection.FindFamilyName(PCWSTR(wf.as_ptr()), &mut index, &mut exists).ok()?;
            if !exists.as_bool() {
                return None;
            }
            let fam = self.collection.GetFontFamily(index).ok()?;
            fam.GetFirstMatchingFont(weight, DWRITE_FONT_STRETCH_NORMAL, style).ok()
        }
    }

    pub fn text_format(&self, family: &str, size: f32, weight: DWRITE_FONT_WEIGHT, style: DWRITE_FONT_STYLE) -> Result<IDWriteTextFormat> {
        unsafe {
            let wf = wide(family);
            self.factory.CreateTextFormat(
                PCWSTR(wf.as_ptr()),
                &self.collection,
                weight,
                style,
                DWRITE_FONT_STRETCH_NORMAL,
                size.max(1.0),
                w!("en-us"),
            )
        }
    }

    pub fn default_terminal_family(&self) -> String {
        for f in ["Cascadia Mono", "Cascadia Code", "Consolas", "Vazir Code Hack", "Courier New"] {
            if self.has_family(f) {
                return f.to_string();
            }
        }
        "Consolas".into()
    }

    /// Copy a font file into the user fonts folder. Returns the destination.
    pub fn add_font_file(src: &std::path::Path) -> std::io::Result<PathBuf> {
        let dir = config::user_fonts_dir();
        std::fs::create_dir_all(&dir)?;
        let name = src.file_name().map(|n| n.to_owned()).unwrap_or_default();
        let dst = dir.join(name);
        std::fs::copy(src, &dst)?;
        Ok(dst)
    }
}
