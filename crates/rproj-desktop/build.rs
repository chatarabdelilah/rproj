use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/rproj.ico");
    println!("cargo:rerun-if-changed=assets/rproj.rc");
    println!("cargo:rerun-if-changed=assets/compile-icon.ps1");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let resource = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("rproj-icon.res");
    let powershell = PathBuf::from(env::var_os("SystemRoot").expect("Windows system directory"))
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let status = Command::new(powershell)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            "assets/compile-icon.ps1",
        ])
        .arg(&resource)
        .status()
        .expect("start Windows icon compiler");
    assert!(status.success(), "Windows icon resource compilation failed");
    println!(
        "cargo:rustc-link-arg-bin=rproj-desktop={}",
        resource.display()
    );
}
