//! The Recycle Bin itself: totals, emptying, opening and its icons.

use crate::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{HICON, SW_SHOWNORMAL};

/// Which bin to use: empty text means every drive. Debug builds can be limited to one
/// drive, so testing auto clear never touches real files. Release builds cannot.
fn root() -> Vec<u16> {
    #[cfg(debug_assertions)]
    return wide(&std::env::var("RBTRAY_TEST_ROOT").expect("debug builds need RBTRAY_TEST_ROOT"));
    #[cfg(not(debug_assertions))]
    wide("")
}

/// (items, bytes) across all drives, or None if Windows can't say.
pub fn query() -> Option<(i64, i64)> {
    let mut info: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHQUERYRBINFO>() as u32;
    let hr = unsafe { SHQueryRecycleBinW(root().as_ptr(), &mut info) };
    (hr == 0).then_some((info.i64NumItems, info.i64Size))
}

/// Empties every drive's bin. Unless `silent`, Windows shows its own confirmation.
/// Can take a while: call it off the UI thread. Returns false if cancelled or failed.
pub fn empty(silent: bool) -> bool {
    match query() {
        None => return false,
        Some((0, _)) => return true, // Windows reports an error for an empty bin
        _ => {}
    }
    let flags = if silent { SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND } else { 0 };
    unsafe {
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let hr = SHEmptyRecycleBinW(null_mut(), root().as_ptr(), flags);
        if com >= 0 {
            CoUninitialize();
        }
        hr == 0
    }
}

pub fn open() -> bool {
    let (file, args) = (wide("explorer.exe"), wide("shell:RecycleBinFolder"));
    let result = unsafe {
        ShellExecuteW(null_mut(), null(), file.as_ptr(), args.as_ptr(), null(), SW_SHOWNORMAL)
    };
    result as isize > 32
}

pub fn load_icon(full: bool) -> HICON {
    let mut info: SHSTOCKICONINFO = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHSTOCKICONINFO>() as u32;
    let id = if full { SIID_RECYCLERFULL } else { SIID_RECYCLER };
    unsafe { SHGetStockIconInfo(id, SHGSI_ICON | SHGSI_SMALLICON, &mut info) };
    info.hIcon
}
