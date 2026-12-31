//! The "Auto clear" settings window, built from an in-memory dialog template.

use crate::schedule::{Schedule, Unit, MAX_COUNT};
use crate::{error_box, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{CheckDlgButton, IsDlgButtonChecked, BST_CHECKED, BST_UNCHECKED, EM_SETLIMITTEXT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const ID_ENABLED: i32 = 101;
const ID_COUNT: i32 = 102;
const ID_UNIT: i32 = 103;

const BUTTON: u16 = 0x80;
const EDIT: u16 = 0x81;
const STATIC: u16 = 0x82;
const COMBOBOX: u16 = 0x85;

const NOTE: &str = "Everything in the bin is permanently deleted, without asking first. \
    The countdown starts when you click OK. If the PC is off when a clear is due, \
    it happens the next time this app starts.";

struct Template(Vec<u16>);

impl Template {
    fn u32(&mut self, v: u32) {
        self.0.extend([v as u16, (v >> 16) as u16]);
    }

    fn new(title: &str, controls: u16, w: u16, h: u16) -> Self {
        let mut t = Template(Vec::new());
        t.u32(WS_POPUP | WS_CAPTION | WS_SYSMENU
            | (DS_MODALFRAME | DS_CENTER | DS_SETFONT | DS_SETFOREGROUND) as u32);
        t.u32(WS_EX_TOPMOST);
        t.0.extend([controls, 0, 0, w, h, 0, 0]); // position, size, no menu, default class
        t.0.extend(wide(title));
        t.0.push(9);
        t.0.extend(wide("Segoe UI"));
        t
    }

    fn control(&mut self, class: u16, id: i32, text: &str, style: u32, [x, y, w, h]: [u16; 4]) {
        if self.0.len() % 2 == 1 {
            self.0.push(0); // each control starts on a 4-byte boundary
        }
        self.u32(style | WS_CHILD | WS_VISIBLE);
        self.u32(0);
        self.0.extend([x, y, w, h, id as u16, 0xFFFF, class]);
        self.0.extend(wide(text));
        self.0.push(0);
    }
}

/// Shows the window and waits. Returns the chosen settings, or None if cancelled.
/// `last` in the result is meaningless; the caller decides when the countdown starts.
pub fn show(current: Schedule) -> Option<Schedule> {
    let mut t = Template::new("Auto clear", 7, 230, 112);
    let tab = WS_TABSTOP;
    t.control(BUTTON, ID_ENABLED, "&Empty the Recycle Bin automatically", tab | BS_AUTOCHECKBOX as u32, [10, 10, 210, 12]);
    t.control(STATIC, -1, "E&very", 0, [22, 31, 24, 10]);
    t.control(EDIT, ID_COUNT, "", tab | WS_BORDER | ES_NUMBER as u32, [48, 29, 30, 13]);
    t.control(COMBOBOX, ID_UNIT, "", tab | CBS_DROPDOWNLIST as u32, [84, 29, 60, 80]);
    t.control(STATIC, -1, NOTE, 0, [10, 50, 210, 36]);
    t.control(BUTTON, IDOK, "OK", tab | BS_DEFPUSHBUTTON as u32, [116, 92, 50, 14]);
    t.control(BUTTON, IDCANCEL, "Cancel", tab, [170, 92, 50, 14]);

    // DLGTEMPLATE must be 4-byte aligned, which a Vec<u16> does not promise.
    let mut aligned = vec![0u32; t.0.len().div_ceil(2)];
    unsafe { std::ptr::copy_nonoverlapping(t.0.as_ptr(), aligned.as_mut_ptr().cast(), t.0.len()) };

    let mut state = current;
    let result = unsafe {
        DialogBoxIndirectParamW(GetModuleHandleW(null()), aligned.as_ptr().cast(), null_mut(),
            Some(proc), (&raw mut state) as LPARAM)
    };
    (result == IDOK as isize).then_some(state)
}

unsafe fn sync_enabled(dlg: HWND) {
    let on = IsDlgButtonChecked(dlg, ID_ENABLED) == BST_CHECKED;
    EnableWindow(GetDlgItem(dlg, ID_COUNT), on as i32);
    EnableWindow(GetDlgItem(dlg, ID_UNIT), on as i32);
}

unsafe extern "system" fn proc(dlg: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    match msg {
        WM_INITDIALOG => {
            SetWindowLongPtrW(dlg, GWLP_USERDATA, lp);
            let s = *(lp as *const Schedule);
            for unit in Unit::ALL {
                SendDlgItemMessageW(dlg, ID_UNIT, CB_ADDSTRING, 0, wide(unit.name()).as_ptr() as LPARAM);
            }
            SendDlgItemMessageW(dlg, ID_UNIT, CB_SETCURSEL, s.unit as usize, 0);
            SendDlgItemMessageW(dlg, ID_COUNT, EM_SETLIMITTEXT, 3, 0);
            SetDlgItemInt(dlg, ID_COUNT, s.count, 0);
            CheckDlgButton(dlg, ID_ENABLED, if s.enabled { BST_CHECKED } else { BST_UNCHECKED });
            sync_enabled(dlg);
            1
        }
        WM_COMMAND => {
            match (wp & 0xFFFF) as i32 {
                ID_ENABLED => sync_enabled(dlg),
                IDCANCEL => {
                    EndDialog(dlg, IDCANCEL as isize);
                }
                IDOK => {
                    let state = GetWindowLongPtrW(dlg, GWLP_USERDATA) as *mut Schedule;
                    let enabled = IsDlgButtonChecked(dlg, ID_ENABLED) == BST_CHECKED;
                    let count = GetDlgItemInt(dlg, ID_COUNT, null_mut(), 0);
                    let unit = Unit::from_index(SendDlgItemMessageW(dlg, ID_UNIT, CB_GETCURSEL, 0, 0) as u32);
                    match unit {
                        Some(unit) if (1..=MAX_COUNT).contains(&count) => {
                            *state = Schedule { enabled, count, unit, last: 0 };
                            EndDialog(dlg, IDOK as isize);
                        }
                        // Turning it off should work whatever is in the number box.
                        _ if !enabled => {
                            (*state).enabled = false;
                            EndDialog(dlg, IDOK as isize);
                        }
                        _ => error_box(dlg, &format!("Enter a number from 1 to {MAX_COUNT}.")),
                    }
                }
                _ => return 0,
            }
            1
        }
        _ => 0,
    }
}
