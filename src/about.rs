//! The "Help and about" window.

use crate::{error_box, wide};
use std::ptr::{null, null_mut};
use windows_sys::core::HRESULT;
use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The icon's resource number, set in build.rs.
pub const APP_ICON: usize = 1;

const REPO: &str = "https://github.com/FrankE-Bailey/recycle-bin-tray";

const HELP: &str = "\
Double-click the icon to open the Recycle Bin. Hover over it to see how much is inside.

Right-click for the menu:
\u{2022} Empty Recycle Bin: Windows asks you to confirm first.
\u{2022} Auto clear: permanently deletes everything in the bin on a schedule, without asking.
\u{2022} Start with Windows: runs this app when you sign in.

Icon hidden? Click the ^ arrow near the clock and drag the bin onto the taskbar.";

/// Shows the window and waits for it to close.
pub fn show() {
    let title = wide("Recycle Bin Tray");
    let heading = wide(&format!("Recycle Bin Tray {}", env!("CARGO_PKG_VERSION")));
    let help = wide(HELP);
    let footer = wide(&format!(
        "\u{a9} 2026 Frank E Bailey. Free under the MIT licence.\n<a href=\"{REPO}\">Website and source code</a>"
    ));
    unsafe {
        let mut config: TASKDIALOGCONFIG = std::mem::zeroed();
        config.cbSize = size_of::<TASKDIALOGCONFIG>() as u32;
        config.hInstance = GetModuleHandleW(null());
        config.dwFlags = TDF_ENABLE_HYPERLINKS | TDF_USE_HICON_MAIN | TDF_ALLOW_DIALOG_CANCELLATION;
        config.dwCommonButtons = TDCBF_CLOSE_BUTTON;
        config.pszWindowTitle = title.as_ptr();
        config.Anonymous1.hMainIcon =
            LoadImageW(config.hInstance, APP_ICON as *const u16, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED);
        config.pszMainInstruction = heading.as_ptr();
        config.pszContent = help.as_ptr();
        config.pszFooter = footer.as_ptr();
        config.pfCallback = Some(callback);
        config.cxWidth = 260;
        if TaskDialogIndirect(&config, null_mut(), null_mut(), null_mut()) != 0 {
            error_box(null_mut(), HELP); // still useful without the nicer window
        }
    }
}

unsafe extern "system" fn callback(hwnd: HWND, msg: u32, _: WPARAM, _: LPARAM, _: isize) -> HRESULT {
    match msg as TASKDIALOG_NOTIFICATIONS {
        TDN_CREATED => {
            SetForegroundWindow(hwnd);
        }
        TDN_HYPERLINK_CLICKED => {
            // There is only one link, so open the known address.
            ShellExecuteW(hwnd, null(), wide(REPO).as_ptr(), null(), null(), SW_SHOWNORMAL);
        }
        _ => {}
    }
    0
}
