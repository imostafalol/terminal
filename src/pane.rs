//! A terminal session: ConPTY child + terminal state.

use crate::config::{self, Profile};
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config as TermConfig, Term};
use alacritty_terminal::tty;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

pub const WM_APP_WAKE: u32 = 0x8000 + 1;

pub enum AppEvent {
    Title(u64, String),
    ResetTitle(u64),
    Exit(u64),
    Clipboard(String),
    ClipboardLoad(u64, Arc<dyn Fn(&str) -> String + Sync + Send + 'static>),
    ColorRequest(u64, usize, Arc<dyn Fn(alacritty_terminal::vte::ansi::Rgb) -> String + Sync + Send + 'static>),
    SizeRequest(u64, Arc<dyn Fn(WindowSize) -> String + Sync + Send + 'static>),
    Bell(u64),
}

pub static QUEUE: OnceLock<Mutex<VecDeque<AppEvent>>> = OnceLock::new();
static WAKE_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn queue() -> &'static Mutex<VecDeque<AppEvent>> {
    QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

pub fn clear_wake_flag() {
    WAKE_PENDING.store(false, std::sync::atomic::Ordering::SeqCst);
}

#[derive(Clone)]
pub struct Proxy {
    pub hwnd: isize,
    pub id: u64,
    pub sender: Arc<OnceLock<EventLoopSender>>,
}

impl Proxy {
    fn wake(&self) {
        if !WAKE_PENDING.swap(true, std::sync::atomic::Ordering::SeqCst) {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(windows::Win32::Foundation::HWND(self.hwnd as *mut _)),
                    WM_APP_WAKE,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
        }
    }
    fn push(&self, e: AppEvent) {
        queue().lock().unwrap().push_back(e);
        WAKE_PENDING.store(false, std::sync::atomic::Ordering::SeqCst);
        self.wake();
    }
}

impl EventListener for Proxy {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup | Event::CursorBlinkingChange | Event::MouseCursorDirty => self.wake(),
            Event::Title(t) => self.push(AppEvent::Title(self.id, t)),
            Event::ResetTitle => self.push(AppEvent::ResetTitle(self.id)),
            Event::PtyWrite(s) => {
                if let Some(tx) = self.sender.get() {
                    let _ = tx.send(Msg::Input(Cow::Owned(s.into_bytes())));
                }
            }
            Event::ChildExit(_) | Event::Exit => self.push(AppEvent::Exit(self.id)),
            Event::ClipboardStore(_, s) => self.push(AppEvent::Clipboard(s)),
            Event::ClipboardLoad(_, f) => self.push(AppEvent::ClipboardLoad(self.id, f)),
            Event::ColorRequest(i, f) => self.push(AppEvent::ColorRequest(self.id, i, f)),
            Event::TextAreaSizeRequest(f) => self.push(AppEvent::SizeRequest(self.id, f)),
            Event::Bell => self.push(AppEvent::Bell(self.id)),
        }
    }
}

pub struct TermSize {
    pub cols: usize,
    pub rows: usize,
}

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

pub struct Pane {
    pub id: u64,
    pub term: Arc<FairMutex<Term<Proxy>>>,
    pub sender: EventLoopSender,
    pub profile: Profile,
    pub title: String,
    pub cols: usize,
    pub rows: usize,
    pub exited: bool,
    pub last_click: (u32, i32, i32, u32),
    pub selecting: bool,
    pub bell_until: u32,
}

impl Pane {
    pub fn spawn(
        hwnd: isize,
        id: u64,
        profile: &Profile,
        dir_override: Option<String>,
        cols: usize,
        rows: usize,
        cell_w: u16,
        cell_h: u16,
        scrollback: usize,
    ) -> Result<Pane, String> {
        let cols = cols.max(2);
        let rows = rows.max(1);
        let sender_cell: Arc<OnceLock<EventLoopSender>> = Arc::new(OnceLock::new());
        let proxy = Proxy { hwnd, id, sender: sender_cell.clone() };
        let tcfg = TermConfig { scrolling_history: scrollback, ..Default::default() };
        let size = TermSize { cols, rows };
        let term = Arc::new(FairMutex::new(Term::new(tcfg, &size, proxy.clone())));

        let cmd = config::expand_env(&profile.command_line);
        let mut dir = dir_override.unwrap_or_else(|| config::expand_env(&profile.starting_directory));
        if dir.trim().is_empty() || !std::path::Path::new(&dir).is_dir() {
            dir = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".into());
        }
        let mut env = std::collections::HashMap::new();
        env.insert("COLORTERM".to_string(), "truecolor".to_string());
        env.insert("TERM_PROGRAM".to_string(), "ParsiTerminal".to_string());
        env.insert("TERM_PROGRAM_VERSION".to_string(), env!("CARGO_PKG_VERSION").to_string());
        env.insert("WT_SESSION".to_string(), format!("8a9b7c6d-0000-4000-8000-{:012x}", id));
        let opts = tty::Options {
            shell: Some(tty::Shell::new(cmd.clone(), Vec::new())),
            working_directory: Some(std::path::PathBuf::from(dir)),
            drain_on_exit: true,
            env,
            #[cfg(windows)]
            escape_args: false,
        };
        let ws = WindowSize { num_lines: rows as u16, num_cols: cols as u16, cell_width: cell_w.max(1), cell_height: cell_h.max(1) };
        let pty = tty::new(&opts, ws, id).map_err(|e| format!("Could not start \"{cmd}\": {e}"))?;
        let ev = EventLoop::new(term.clone(), proxy, pty, true, false).map_err(|e| e.to_string())?;
        let sender = ev.channel();
        let _ = sender_cell.set(sender.clone());
        ev.spawn();
        Ok(Pane {
            id,
            term,
            sender,
            profile: profile.clone(),
            title: profile.name.clone(),
            cols,
            rows,
            exited: false,
            last_click: (0, 0, 0, 0),
            selecting: false,
            bell_until: 0,
        })
    }

    pub fn write(&self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        let _ = self.sender.send(Msg::Input(Cow::Owned(bytes)));
    }

    pub fn write_str(&self, s: &str) {
        self.write(s.as_bytes().to_vec());
    }

    pub fn resize(&mut self, cols: usize, rows: usize, cell_w: u16, cell_h: u16) {
        let cols = cols.max(2);
        let rows = rows.max(1);
        if cols == self.cols && rows == self.rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        self.term.lock().resize(TermSize { cols, rows });
        let _ = self.sender.send(Msg::Resize(WindowSize {
            num_lines: rows as u16,
            num_cols: cols as u16,
            cell_width: cell_w.max(1),
            cell_height: cell_h.max(1),
        }));
    }

    pub fn shutdown(&self) {
        let _ = self.sender.send(Msg::Shutdown);
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.shutdown();
    }
}
