![Recycle Bin Tray: the Windows Recycle Bin, next to your clock](assets/banner.png)

![Windows 10 and later](https://img.shields.io/badge/Windows-10%2B-19a7a0)
![Written in Rust](https://img.shields.io/badge/Rust-2021-ff6b2c)
![MIT licence](https://img.shields.io/badge/licence-MIT-10202e)

A small Windows utility that puts the Recycle Bin in the system tray, so you can check it, open it and empty it without going to the desktop. It can also empty the bin on a schedule.

It's a single `.exe` of about 260 KB with nothing to install, and uses around 5 MB of memory.

## Features

- **Live icon:** switches between the standard Windows empty and full bins.
- **Totals on hover:** item count and size across all drives, plus the time until the next auto clear.
- **Double-click to open** the Recycle Bin.
- **Empty from the menu**, with the usual Windows confirmation.
- **Auto clear:** empties the bin every so many hours, days or weeks. Off by default.
- **Start with Windows:** a tick box in the menu. Off by default.

## Auto clear

<img src="assets/auto-clear.png" alt="Auto clear settings: a tick box, a number, and a choice of hours, days or weeks" width="432">

Right-click the icon, choose **Auto clear**, tick the box and pick an interval from 1 to 999 hours, days or weeks.

> [!WARNING]
> Auto clear **permanently deletes everything in the bin, on every drive, without asking**. That includes files you recycled moments before it runs.

- The countdown starts when you click **OK**, so nothing is deleted straight away. Clicking **OK** again restarts it.
- If a clear falls due while the PC is off or the app is closed, it happens within a few seconds of the app next starting.
- If a clear fails, it tries again after 10 minutes.
- Missing or damaged settings turn auto clear off.

## Build it

You need [Rust](https://rustup.rs) with the MSVC toolchain, and the Visual Studio C++ build tools.

```bat
build.cmd
```

This runs the tests, builds the release version and puts `RecycleBinTray.exe` in the project folder. If the app is already running, exit it from its menu first.

Run the `.exe` and look for the bin near the clock. Windows usually hides new icons behind the `^` arrow; drag the bin onto the taskbar to keep it in view.

## Uninstall

1. Untick **Start with Windows** in the menu, then choose **Exit**.
2. Delete the `.exe`.
3. If you ever set up auto clear, delete the registry key `HKEY_CURRENT_USER\Software\RecycleBinTray`.

## How it's put together

| File | What it does |
|---|---|
| `src/main.rs` | Tray icon, menu and timer |
| `src/bin.rs` | Reads, opens and empties the Recycle Bin |
| `src/schedule.rs` | Auto clear timing and display text, with unit tests |
| `src/dialog.rs` | Auto clear settings window |
| `src/settings.rs` | Registry settings and the startup entry |

It calls the Windows API directly through [`windows-sys`](https://crates.io/crates/windows-sys), its only direct dependency.

Debug builds need the `RBTRAY_TEST_ROOT` environment variable set to a drive, such as `D:\`. They only count and empty the bin on that drive, so you can test auto clear without losing files elsewhere. Release builds ignore it.

## Licence

[MIT](LICENSE)
