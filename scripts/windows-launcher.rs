#![cfg_attr(desktop_launcher, windows_subsystem = "windows")]

#[path = "../crates/rproj-core/src/managed_install.rs"]
#[allow(dead_code)]
mod managed_install;

use std::{io, process::Command};

#[cfg(desktop_launcher)]
fn show_error(message: &str) {
    use std::ffi::c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *mut c_void, text: *const u16, title: *const u16, style: u32)
        -> i32;
    }

    let text = message.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = "rproj Desktop"
        .encode_utf16()
        .chain([0])
        .collect::<Vec<_>>();
    // Both strings are NUL-terminated and live for the duration of the call.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10) };
}

fn launch() -> io::Result<i32> {
    let root =
        managed_install::root().ok_or_else(|| io::Error::other("LOCALAPPDATA is unavailable"))?;
    let bundle = managed_install::active_bundle(&root)?;
    let executable = if cfg!(desktop_launcher) {
        "rproj-desktop.exe"
    } else {
        "rproj.exe"
    };
    let mut command = Command::new(bundle.join(executable));
    let arguments = std::env::args_os().skip(1).collect::<Vec<_>>();
    command.args(&arguments);
    if cfg!(desktop_launcher)
        && arguments.as_slice() != ["--self-check"]
        && arguments.as_slice() != ["--version"]
    {
        command.spawn()?;
        Ok(0)
    } else {
        Ok(command.status()?.code().unwrap_or(1))
    }
}

fn main() -> std::process::ExitCode {
    match launch() {
        Ok(0) => std::process::ExitCode::SUCCESS,
        Ok(code) => std::process::exit(code),
        Err(error) => {
            let message = format!("Could not start the managed rproj installation: {error}");
            eprintln!("{message}");
            #[cfg(desktop_launcher)]
            if !std::env::args_os()
                .skip(1)
                .any(|arg| arg == "--self-check" || arg == "--version")
            {
                show_error(&message);
            }
            std::process::ExitCode::FAILURE
        }
    }
}
