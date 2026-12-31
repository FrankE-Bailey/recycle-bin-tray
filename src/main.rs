#![cfg_attr(not(test), windows_subsystem = "windows")]
//! Recycle Bin in the system tray, with an optional scheduled auto clear.

mod about;
mod bin;
mod dialog;
mod schedule;
mod settings;

use schedule::{describe, Schedule};
use std::cell::{Cell, OnceCell};
use std::ptr::{null, null_mut};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
/// Posted by the emptying thread: wparam = was automatic, lparam = succeeded.
const WM_EMPTIED: u32 = WM_APP + 2;
const TRAY_ID: u32 = 1;
const REFRESH_MS: u32 = 5000;
const RETRY_SECS: u64 = 600;

const CMD_OPEN: usize = 1;
const CMD_EMPTY: usize = 2;
const CMD_AUTO: usize = 3;
const CMD_STARTUP: usize = 4;
const CMD_EXIT: usize = 5;
const CMD_ABOUT: usize = 6;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn error_box(owner: HWND, text: &str) {
    let (text, title) = (wide(text), wide("Recycle Bin Tray"));
    unsafe { MessageBoxW(owner, text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND) };
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Lives on the UI thread. Fields are Cells because menus and dialogs run nested
/// message loops, so the window procedure can be re-entered at any time.
struct App {
    hwnd: HWND,
    empty_icon: HICON,
    full_icon: HICON,
    taskbar_created: u32,
    schedule: Cell<Schedule>,
    icon_added: Cell<bool>,
    emptying: Cell<bool>,
    dialog_open: Cell<bool>,
    about_open: Cell<bool>,
    retry_at: Cell<u64>,
}

thread_local!(static APP: OnceCell<App> = const { OnceCell::new() });

impl App {
    fn refresh(&self) {
        let totals = bin::query();
        let mut tip = match totals {
            Some((items, bytes)) => describe(items, bytes),
            None => "Recycle Bin: status unavailable".into(),
        };
        if let Some(line) = self.schedule.get().countdown(now()) {
            tip = format!("{tip}\n{line}");
        }

        let mut data = self.icon_data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = if totals.is_some_and(|t| t.0 > 0) { self.full_icon } else { self.empty_icon };
        for (slot, c) in data.szTip[..127].iter_mut().zip(tip.encode_utf16()) {
            *slot = c;
        }
        // Adding fails while the taskbar is still starting, so keep trying each refresh.
        let action = if self.icon_added.get() { NIM_MODIFY } else { NIM_ADD };
        self.icon_added.set(unsafe { Shell_NotifyIconW(action, &data) } != 0);
    }

    fn icon_data(&self) -> NOTIFYICONDATAW {
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.hwnd;
        data.uID = TRAY_ID;
        data
    }

    fn tick(&self) {
        let now = now();
        if self.schedule.get().is_due(now) && now >= self.retry_at.get() {
            self.start_emptying(true);
        }
        self.refresh();
    }

    fn start_emptying(&self, automatic: bool) {
        if self.emptying.replace(true) {
            return;
        }
        let hwnd = self.hwnd as usize;
        std::thread::spawn(move || {
            let ok = bin::empty(automatic);
            unsafe { PostMessageW(hwnd as HWND, WM_EMPTIED, automatic as usize, ok as isize) };
        });
    }

    fn emptied(&self, automatic: bool, ok: bool) {
        self.emptying.set(false);
        if automatic && ok {
            let mut s = self.schedule.get();
            s.last = now();
            self.schedule.set(s);
            // If this can't be saved the running app still has the right time.
            let _ = settings::save_last(s.last);
        } else if automatic {
            self.retry_at.set(now() + RETRY_SECS);
        }
        self.refresh();
    }

    fn edit_schedule(&self) {
        if self.dialog_open.replace(true) {
            return;
        }
        let old = self.schedule.get();
        let chosen = dialog::show(old);
        self.dialog_open.set(false);
        let Some(mut new) = chosen else { return };
        new.last = now();
        match settings::save_schedule(&new) {
            Ok(()) => self.schedule.set(new),
            Err(e) => {
                self.schedule.set(Schedule { enabled: false, ..old });
                error_box(null_mut(), &format!("Auto clear is off because its settings could not be saved.\n\n{e}"));
            }
        }
        self.retry_at.set(0);
        self.refresh();
    }

    fn show_menu(&self) {
        self.refresh();
        let can_empty = !self.emptying.get() && bin::query().is_none_or(|t| t.0 > 0);
        unsafe {
            let menu = CreatePopupMenu();
            let add = |id: usize, text: &str, flags: u32| {
                AppendMenuW(menu, MF_STRING | flags, id, wide(text).as_ptr());
            };
            let line = || AppendMenuW(menu, MF_SEPARATOR, 0, null());
            let checked = |on: bool| if on { MF_CHECKED } else { 0 };
            add(CMD_OPEN, "Open", 0);
            add(CMD_EMPTY, "Empty Recycle Bin", if can_empty { 0 } else { MF_GRAYED });
            line();
            let s = self.schedule.get();
            add(CMD_AUTO, &s.menu_text(), checked(s.enabled) | if self.dialog_open.get() { MF_GRAYED } else { 0 });
            add(CMD_STARTUP, "Start with Windows", checked(settings::startup_enabled()));
            line();
            add(CMD_ABOUT, "Help and about...", if self.about_open.get() { MF_GRAYED } else { 0 });
            add(CMD_EXIT, "Exit", 0);
            SetMenuDefaultItem(menu, CMD_OPEN as u32, 0);

            let mut at = POINT { x: 0, y: 0 };
            GetCursorPos(&mut at);
            // Both of these are needed for the menu to close when you click elsewhere.
            SetForegroundWindow(self.hwnd);
            TrackPopupMenu(menu, TPM_RIGHTBUTTON, at.x, at.y, 0, self.hwnd, null());
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
        }
    }

    fn command(&self, id: usize) {
        match id {
            CMD_OPEN => {
                if !bin::open() {
                    error_box(null_mut(), "Windows could not open the Recycle Bin.");
                }
            }
            CMD_EMPTY => self.start_emptying(false),
            CMD_AUTO => self.edit_schedule(),
            CMD_STARTUP => {
                if let Err(e) = settings::set_startup(!settings::startup_enabled()) {
                    error_box(null_mut(), &format!("The startup setting could not be changed.\n\n{e}"));
                }
            }
            CMD_ABOUT => {
                if !self.about_open.replace(true) {
                    about::show();
                    self.about_open.set(false);
                }
            }
            CMD_EXIT => unsafe {
                DestroyWindow(self.hwnd);
            },
            _ => {}
        }
    }

    /// Returns false for messages Windows should handle.
    fn message(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
        match msg {
            WM_TRAY => match lp as u32 & 0xFFFF {
                WM_LBUTTONDBLCLK => self.command(CMD_OPEN),
                WM_RBUTTONUP => self.show_menu(),
                _ => {}
            },
            WM_COMMAND => self.command(wp & 0xFFFF),
            WM_TIMER => self.tick(),
            WM_EMPTIED => self.emptied(wp != 0, lp != 0),
            WM_DESTROY => unsafe {
                Shell_NotifyIconW(NIM_DELETE, &self.icon_data());
                PostQuitMessage(0);
            },
            // Explorer restarted and lost every tray icon.
            _ if msg == self.taskbar_created => {
                self.icon_added.set(false);
                self.refresh();
            }
            _ => return false,
        }
        true
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = APP.with(|app| app.get().is_some_and(|app| app.message(msg, wp, lp)));
    if handled { 0 } else { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn main() {
    unsafe {
        let name = wide(r"Local\RecycleBinTray");
        let _mutex = CreateMutexW(null(), 1, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return; // already running
        }
        SetProcessDPIAware();

        let class = wide("RecycleBinTray");
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = instance;
        wc.hIcon = LoadIconW(instance, about::APP_ICON as *const u16);
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        // A hidden normal window: message-only windows don't hear about Explorer restarts.
        let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0,
            null_mut(), null_mut(), instance, null());
        if hwnd.is_null() {
            error_box(null_mut(), "Recycle Bin Tray could not start.");
            return;
        }

        APP.with(|cell| {
            let app = cell.get_or_init(|| App {
                hwnd,
                empty_icon: bin::load_icon(false),
                full_icon: bin::load_icon(true),
                taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
                schedule: Cell::new(settings::load_schedule(now())),
                icon_added: Cell::new(false),
                emptying: Cell::new(false),
                dialog_open: Cell::new(false),
                about_open: Cell::new(false),
                retry_at: Cell::new(0),
            });
            app.refresh();
        });
        SetTimer(hwnd, 1, REFRESH_MS, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
