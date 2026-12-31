@echo off
rem Rebuilds RecycleBinTray.exe. Exit the running copy from its tray menu first.
cd /d "%~dp0"
set "OUT=%TEMP%\RecycleBinTray-build"
cargo test --target-dir "%OUT%" || exit /b 1
cargo build --release --target-dir "%OUT%" || exit /b 1
copy /y "%OUT%\release\RecycleBinTray.exe" . || exit /b 1
