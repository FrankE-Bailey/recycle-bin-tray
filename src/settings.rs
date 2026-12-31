//! Everything kept in the registry, all under HKEY_CURRENT_USER.

use crate::schedule::{Schedule, Unit, MAX_COUNT};
use crate::wide;
use std::ffi::c_void;
use std::io;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::Registry::*;

const APP_KEY: &str = r"Software\RecycleBinTray";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "RecycleBinTray";

fn check(code: u32) -> io::Result<()> {
    if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(code as i32)) }
}

fn write(key: &str, name: &str, kind: u32, data: *const c_void, len: usize) -> io::Result<()> {
    check(unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), kind, data, len as u32)
    })
}

fn write_u32(name: &str, value: u32) -> io::Result<()> {
    write(APP_KEY, name, REG_DWORD, (&raw const value).cast(), 4)
}

fn write_u64(name: &str, value: u64) -> io::Result<()> {
    write(APP_KEY, name, REG_QWORD, (&raw const value).cast(), 8)
}

/// Reads into `buffer`, returning the byte count, or None if missing or another type.
fn read(key: &str, name: &str, flags: u32, buffer: *mut c_void, size: usize) -> Option<usize> {
    let mut len = size as u32;
    let code = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), flags,
            null_mut(), buffer, &mut len)
    };
    (code == 0).then_some(len as usize)
}

fn read_u32(name: &str) -> Option<u32> {
    let mut value = 0u32;
    read(APP_KEY, name, RRF_RT_REG_DWORD, (&raw mut value).cast(), 4).map(|_| value)
}

fn read_u64(name: &str) -> Option<u64> {
    let mut value = 0u64;
    read(APP_KEY, name, RRF_RT_REG_QWORD, (&raw mut value).cast(), 8).map(|_| value)
}

/// Anything missing or invalid means off, so damaged settings never delete files.
pub fn load_schedule(now: u64) -> Schedule {
    let parts = (read_u32("AutoClearCount"), read_u32("AutoClearUnit").and_then(Unit::from_index));
    let (Some(count @ 1..=MAX_COUNT), Some(unit)) = parts else {
        return Schedule::OFF;
    };
    Schedule {
        enabled: read_u32("AutoClearEnabled") == Some(1),
        count,
        unit,
        // Missing or in the future (the clock was changed): count from now.
        last: read_u64("LastAutoClear").filter(|t| *t <= now).unwrap_or(now),
    }
}

/// Turns the feature off first and on last, so a failed save leaves it off.
pub fn save_schedule(s: &Schedule) -> io::Result<()> {
    write_u32("AutoClearEnabled", 0)?;
    write_u32("AutoClearCount", s.count)?;
    write_u32("AutoClearUnit", s.unit as u32)?;
    save_last(s.last)?;
    if s.enabled { write_u32("AutoClearEnabled", 1) } else { Ok(()) }
}

pub fn save_last(last: u64) -> io::Result<()> {
    write_u64("LastAutoClear", last)
}

fn startup_command() -> io::Result<String> {
    Ok(format!("\"{}\"", std::env::current_exe()?.display()))
}

pub fn startup_enabled() -> bool {
    let mut buffer = [0u16; 1024];
    let Some(len) = read(RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, buffer.as_mut_ptr().cast(), 2048) else {
        return false;
    };
    let value = String::from_utf16_lossy(&buffer[..len / 2]);
    startup_command().is_ok_and(|c| c.to_lowercase() == value.trim_end_matches('\0').to_lowercase())
}

pub fn set_startup(on: bool) -> io::Result<()> {
    if on {
        let command = wide(&startup_command()?);
        return write(RUN_KEY, RUN_VALUE, REG_SZ, command.as_ptr().cast(), command.len() * 2);
    }
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide(RUN_VALUE).as_ptr()) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        code => check(code),
    }
}
