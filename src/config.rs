//! Settings, profiles and themes.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub command_line: String,
    pub starting_directory: String,
    /// cmd | powershell | pwsh | bash | wsl | generic
    pub icon: String,
    pub hidden: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            name: "Command Prompt".into(),
            command_line: "%SystemRoot%\\System32\\cmd.exe".into(),
            starting_directory: "%USERPROFILE%".into(),
            icon: "cmd".into(),
            hidden: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Theme {
    pub name: String,
    pub background: String,
    pub foreground: String,
    pub cursor: String,
    pub selection: String,
    pub palette: Vec<String>,
    pub light: bool,
}

impl Default for Theme {
    fn default() -> Self {
        builtin_themes().remove(0)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    pub font_family: String,
    pub font_size: f32,
    pub font_weight: u32,
    pub line_height: f32,
    pub parsi_font_family: String,
    pub parsi_font_scale: f32,
    pub parsi_shaping: bool,
    pub cursor_shape: String,
    pub cursor_blink: bool,
    pub padding: f32,
    pub scrollback: usize,
    pub copy_on_select: bool,
    pub right_click_paste: bool,
    pub bold_is_bright: bool,
    pub antialiasing: String,
    pub win32_input_mode: bool,
    pub background_opacity: f32,
    pub launch_hotkey: String,
    pub default_profile: String,
    pub profiles: Vec<Profile>,
    pub custom_themes: Vec<Theme>,
    pub window_width: i32,
    pub window_height: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "Parsi Dark".into(),
            font_family: String::new(),
            font_size: 12.0,
            font_weight: 400,
            line_height: 1.2,
            parsi_font_family: "Vazirmatn".into(),
            parsi_font_scale: 1.0,
            parsi_shaping: true,
            cursor_shape: "bar".into(),
            cursor_blink: true,
            padding: 8.0,
            scrollback: 10000,
            copy_on_select: false,
            right_click_paste: true,
            bold_is_bright: false,
            antialiasing: "cleartype".into(),
            win32_input_mode: windows_build() >= 22000,
            background_opacity: 1.0,
            launch_hotkey: "Ctrl+Alt+T".into(),
            default_profile: "Windows PowerShell".into(),
            profiles: Vec::new(),
            custom_themes: Vec::new(),
            window_width: 1280,
            window_height: 760,
        }
    }
}

/// Windows build number (22000+ is Windows 11).
pub fn windows_build() -> u32 {
    use windows::Win32::System::SystemInformation::{GetVersionExW, OSVERSIONINFOW};
    let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    unsafe {
        if GetVersionExW(&mut v).is_ok() {
            return v.dwBuildNumber;
        }
    }
    0
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    base.join("ParsiTerminal")
}

pub fn user_fonts_dir() -> PathBuf {
    config_dir().join("fonts")
}

pub fn bundled_fonts_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    base.join("ParsiTerminal").join("bundled-fonts")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn log_path() -> PathBuf {
    config_dir().join("parsiterminal.log")
}

pub fn log(msg: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(config_dir());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log_path()) {
        let _ = writeln!(f, "{msg}");
    }
}

/// Expand %VAR% environment variables.
pub fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(j) = after.find('%') {
            let name = &after[..j];
            match std::env::var(name) {
                Ok(v) if !name.is_empty() => out.push_str(&v),
                _ => {
                    out.push('%');
                    out.push_str(name);
                    out.push('%');
                }
            }
            rest = &after[j + 1..];
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn exists(p: &str) -> bool {
    Path::new(&expand_env(p)).exists()
}

/// Shells found on this machine.
pub fn detect_profiles() -> Vec<Profile> {
    let mut v = Vec::new();
    let home = "%USERPROFILE%".to_string();
    v.push(Profile {
        name: "Windows PowerShell".into(),
        command_line: "%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe".into(),
        starting_directory: home.clone(),
        icon: "powershell".into(),
        hidden: false,
    });
    v.push(Profile {
        name: "Command Prompt".into(),
        command_line: "%SystemRoot%\\System32\\cmd.exe".into(),
        starting_directory: home.clone(),
        icon: "cmd".into(),
        hidden: false,
    });
    for p in [
        "%ProgramFiles%\\PowerShell\\7\\pwsh.exe",
        "%ProgramFiles%\\PowerShell\\7-preview\\pwsh.exe",
        "%LOCALAPPDATA%\\Microsoft\\WindowsApps\\pwsh.exe",
    ] {
        if exists(p) {
            v.push(Profile {
                name: "PowerShell 7".into(),
                command_line: format!("\"{}\"", p),
                starting_directory: home.clone(),
                icon: "pwsh".into(),
                hidden: false,
            });
            break;
        }
    }
    for p in ["%ProgramFiles%\\Git\\bin\\bash.exe", "%LOCALAPPDATA%\\Programs\\Git\\bin\\bash.exe"] {
        if exists(p) {
            v.push(Profile {
                name: "Git Bash".into(),
                command_line: format!("\"{}\" -i -l", p),
                starting_directory: home.clone(),
                icon: "bash".into(),
                hidden: false,
            });
            break;
        }
    }
    if exists("%SystemRoot%\\System32\\wsl.exe") {
        v.push(Profile {
            name: "WSL".into(),
            command_line: "%SystemRoot%\\System32\\wsl.exe".into(),
            starting_directory: home.clone(),
            icon: "wsl".into(),
            hidden: false,
        });
    }
    v
}

impl Settings {
    pub fn load() -> Settings {
        let path = settings_path();
        let mut s: Settings = match std::fs::read_to_string(&path) {
            Ok(text) => {
                let text = text.trim_start_matches('\u{feff}');
                match serde_json::from_str(text) {
                    Ok(s) => s,
                    Err(e) => {
                        log(&format!("settings.json parse error: {e}"));
                        let _ = std::fs::copy(&path, path.with_extension("json.bad"));
                        Settings::default()
                    }
                }
            }
            Err(_) => Settings::default(),
        };
        if s.profiles.is_empty() {
            s.profiles = detect_profiles();
        }
        s.sanitize();
        s.save();
        s
    }

    pub fn sanitize(&mut self) {
        self.font_size = self.font_size.clamp(6.0, 48.0);
        self.line_height = self.line_height.clamp(0.8, 2.5);
        self.parsi_font_scale = self.parsi_font_scale.clamp(0.6, 1.8);
        self.padding = self.padding.clamp(0.0, 48.0);
        self.scrollback = self.scrollback.clamp(100, 200_000);
        self.background_opacity = self.background_opacity.clamp(0.3, 1.0);
        if !(100..=900).contains(&self.font_weight) {
            self.font_weight = 400;
        }
        if self.profiles.is_empty() {
            self.profiles = detect_profiles();
        }
        if !self.profiles.iter().any(|p| p.name == self.default_profile) {
            self.default_profile = self.profiles[0].name.clone();
        }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(settings_path(), text);
        }
    }

    pub fn all_themes(&self) -> Vec<Theme> {
        let mut v = builtin_themes();
        for t in &self.custom_themes {
            v.retain(|b| b.name != t.name);
            v.push(t.clone());
        }
        v
    }

    pub fn current_theme(&self) -> Theme {
        let all = self.all_themes();
        all.iter().find(|t| t.name == self.theme).cloned().unwrap_or_else(|| all[0].clone())
    }

    pub fn visible_profiles(&self) -> Vec<Profile> {
        self.profiles.iter().filter(|p| !p.hidden).cloned().collect()
    }

    pub fn profile_by_name(&self, name: &str) -> Profile {
        self.profiles
            .iter()
            .find(|p| p.name == name)
            .cloned()
            .or_else(|| self.profiles.first().cloned())
            .unwrap_or_default()
    }
}

fn theme(name: &str, bg: &str, fg: &str, cursor: &str, sel: &str, pal: [&str; 16], light: bool) -> Theme {
    Theme {
        name: name.into(),
        background: bg.into(),
        foreground: fg.into(),
        cursor: cursor.into(),
        selection: sel.into(),
        palette: pal.iter().map(|s| s.to_string()).collect(),
        light,
    }
}

pub fn builtin_themes() -> Vec<Theme> {
    const CAMPBELL: [&str; 16] = [
        "#0C0C0C", "#C50F1F", "#13A10E", "#C19C00", "#0037DA", "#881798", "#3A96DD", "#CCCCCC", "#767676", "#E74856",
        "#16C60C", "#F9F1A5", "#3B78FF", "#B4009E", "#61D6D6", "#F2F2F2",
    ];
    vec![
        theme("Parsi Dark", "#1E1E1E", "#D4D4D4", "#FFFFFF", "#264F78",
            ["#1E1E1E", "#F14C4C", "#23D18B", "#E5E510", "#3B8EEA", "#D670D6", "#29B8DB", "#CCCCCC", "#767676", "#F14C4C",
             "#23D18B", "#F5F543", "#3B8EEA", "#D670D6", "#29B8DB", "#F2F2F2"], false),
        theme("Campbell", "#0C0C0C", "#CCCCCC", "#FFFFFF", "#3A3A3A", CAMPBELL, false),
        theme("One Half Dark", "#282C34", "#DCDFE4", "#FFFFFF", "#3E4451",
            ["#282C34", "#E06C75", "#98C379", "#E5C07B", "#61AFEF", "#C678DD", "#56B6C2", "#DCDFE4", "#5A6374", "#E06C75",
             "#98C379", "#E5C07B", "#61AFEF", "#C678DD", "#56B6C2", "#DCDFE4"], false),
        theme("Tokyo Night", "#1A1B26", "#C0CAF5", "#C0CAF5", "#33467C",
            ["#15161E", "#F7768E", "#9ECE6A", "#E0AF68", "#7AA2F7", "#BB9AF7", "#7DCFFF", "#A9B1D6", "#414868", "#F7768E",
             "#9ECE6A", "#E0AF68", "#7AA2F7", "#BB9AF7", "#7DCFFF", "#C0CAF5"], false),
        theme("Catppuccin Mocha", "#1E1E2E", "#CDD6F4", "#F5E0DC", "#45475A",
            ["#45475A", "#F38BA8", "#A6E3A1", "#F9E2AF", "#89B4FA", "#F5C2E7", "#94E2D5", "#BAC2DE", "#585B70", "#F38BA8",
             "#A6E3A1", "#F9E2AF", "#89B4FA", "#F5C2E7", "#94E2D5", "#A6ADC8"], false),
        theme("Dracula", "#282A36", "#F8F8F2", "#F8F8F2", "#44475A",
            ["#21222C", "#FF5555", "#50FA7B", "#F1FA8C", "#BD93F9", "#FF79C6", "#8BE9FD", "#F8F8F2", "#6272A4", "#FF6E6E",
             "#69FF94", "#FFFFA5", "#D6ACFF", "#FF92DF", "#A4FFFF", "#FFFFFF"], false),
        theme("Solarized Dark", "#002B36", "#839496", "#93A1A1", "#073642",
            ["#073642", "#DC322F", "#859900", "#B58900", "#268BD2", "#D33682", "#2AA198", "#EEE8D5", "#586E75", "#CB4B16",
             "#586E75", "#657B83", "#839496", "#6C71C4", "#93A1A1", "#FDF6E3"], false),
        theme("Nord", "#2E3440", "#D8DEE9", "#D8DEE9", "#434C5E",
            ["#3B4252", "#BF616A", "#A3BE8C", "#EBCB8B", "#81A1C1", "#B48EAD", "#88C0D0", "#E5E9F0", "#4C566A", "#BF616A",
             "#A3BE8C", "#EBCB8B", "#81A1C1", "#B48EAD", "#8FBCBB", "#ECEFF4"], false),
        theme("One Half Light", "#FAFAFA", "#383A42", "#4F525D", "#C8DDF5",
            ["#383A42", "#E45649", "#50A14F", "#C18401", "#0184BC", "#A626A4", "#0997B3", "#FAFAFA", "#4F525D", "#DF6C75",
             "#98C379", "#E4C07A", "#61AFEF", "#C577DD", "#56B5C1", "#FFFFFF"], true),
    ]
}

/// Parse "#RRGGBB" into 0xRRGGBB.
pub fn parse_hex(s: &str) -> u32 {
    let s = s.trim().trim_start_matches('#');
    if s.len() == 6 {
        u32::from_str_radix(s, 16).unwrap_or(0xCCCCCC)
    } else if s.len() == 3 {
        let v = u32::from_str_radix(s, 16).unwrap_or(0xCCC);
        let r = (v >> 8) & 0xF;
        let g = (v >> 4) & 0xF;
        let b = v & 0xF;
        (r * 17) << 16 | (g * 17) << 8 | (b * 17)
    } else {
        0xCCCCCC
    }
}

pub const LAUNCH_HOTKEYS: &[&str] = &["Ctrl+Alt+T", "Ctrl+Alt+R", "Ctrl+Alt+P", "Ctrl+Shift+Alt+T", "None"];
