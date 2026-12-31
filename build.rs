//! Embeds the icon, version details and app.manifest (modern Windows controls).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/app.ico");

    let dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let (script, compiled) = (out.join("app.rc"), out.join("app.res"));
    fs::write(&script, resource_script(&Path::new(&dir).join("assets/app.ico"))).unwrap();

    let status = Command::new(find_rc()).arg("/nologo").arg("/fo").arg(&compiled).arg(&script).status();
    assert!(status.expect("could not run rc.exe").success(), "rc.exe failed");

    println!("cargo:rustc-link-arg={}", compiled.display());
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{dir}\\app.manifest");
}

/// The resource compiler from the newest Windows 10/11 SDK.
fn find_rc() -> PathBuf {
    let base = env::var("ProgramFiles(x86)").expect("ProgramFiles(x86) is not set");
    let versions = fs::read_dir(Path::new(&base).join(r"Windows Kits\10\bin")).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> =
        versions.map(|v| v.path().join(r"x64\rc.exe")).filter(|p| p.exists()).collect();
    found.sort();
    found.pop().expect("rc.exe not found: install a Windows SDK with the Visual Studio C++ build tools")
}

fn resource_script(icon: &Path) -> String {
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = version.replace('.', ",");
    let icon = icon.display().to_string().replace('\\', "/");
    format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Recycle Bin Tray"
      VALUE "ProductName", "Recycle Bin Tray"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
      VALUE "OriginalFilename", "RecycleBinTray.exe"
      VALUE "LegalCopyright", "Copyright 2026 Frank E Bailey. MIT licence."
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}
