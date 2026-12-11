# Changelog

## 1.0.0 — first release

- Builds for Windows 10 (1809) and 11: x64, x86 (32-bit) and ARM64. Installer and portable zip for each.
- The installer checks the Windows version and the PC type and tells you if you picked the wrong file.

## 0.1.2 — test build

- Fixed: dark notch at the corner of the active tab when the tab next to it is hovered. The active tab is now drawn as one shape, on top of its neighbours.
- Tab bar and settings text and icons use grayscale smoothing (no colour fringes).

## 0.1.1 — test build

- New name: Parsi Terminal (ترمینال پارسی), was Rastchin. Exe is `parsiterminal.exe`, Win+R `parsiterminal`, settings in `%APPDATA%\ParsiTerminal`. Uninstall the old Rastchin first.
- New "P" logo and app icon.
- Parsi sentences that contain Latin words (file names, code, "Claude") now read in the right order: a line part that starts with Parsi is laid out as one right-to-left paragraph.
- Punctuation right after Parsi text (". : ! ؟ »") stays with it; file extensions like ".docx" are not pulled in.
- README with screenshots.

## 0.1.0 — first test build

- Tabbed terminal for Windows (ConPTY) with Windows 11 style tab bar and custom title bar.
- Split panes (side by side / top and bottom), drag to resize, keyboard focus movement.
- Parsi support: right-to-left runs shaped with DirectWrite (joined letters, correct order, ZWNJ, diacritics).
- Bundled Parsi fonts: Vazirmatn, Vazir Code, Sahel, Shabnam, Samim. Add any .ttf/.otf from Settings.
- Settings UI + settings.json (auto reload): color schemes, fonts, Parsi font and size, cursor, padding, line height, scrollback, copy on select, right-click paste, full keyboard mode, launch hotkey.
- Profiles auto-detected: Windows PowerShell, Command Prompt, PowerShell 7, Git Bash, WSL; custom profiles.
- Launch hotkey Ctrl+Alt+T (Start menu shortcut), Win+R `parsiterminal`, folder right-click "Open in Parsi Terminal".
- NSIS per-user installer and portable single exe.
