#![windows_subsystem = "windows"]

mod commands;
mod dialogs;
mod editor;
mod encoding;
mod find_bar;
mod gfx;
mod popup_menu;
mod settings_page;
mod state;
mod tab_bar;
mod table_ops;
mod theme;
mod tooltip;
mod window;

use std::io::Write;
use std::ptr;
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::Console::{
    AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
};

fn handle_cli_flags(args: &[String]) -> bool {
    let want_version = args.iter().any(|a| a == "--version" || a == "-V");
    let want_help = args.iter().any(|a| a == "--help" || a == "-h");
    if !want_version && !want_help {
        return false;
    }

    let text = if want_version {
        format!("CrunchPad {}\n", env!("CARGO_PKG_VERSION"))
    } else {
        format!(
            "CrunchPad {} - Native pure-Rust Windows 11 Notepad replacement\n\n\
Usage:\n\
  crunchpad [OPTIONS] [FILE...]\n\n\
Options:\n\
  -h, --help       Print this help message and exit\n\
  -V, --version    Print version information and exit\n",
            env!("CARGO_PKG_VERSION")
        )
    };

    write_cli_output(&text);
    true
}

fn write_cli_output(text: &str) {
    unsafe {
        let std_handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if !std_handle.is_null() && std_handle != (-1isize as *mut std::ffi::c_void) {
            // Piped or redirected stdout (CI / sandbox / shell pipe)
            let _ = std::io::stdout().write_all(text.as_bytes());
            let _ = std::io::stdout().flush();
            return;
        }
        // Interactive GUI launch from PowerShell / cmd: attach parent console and write to CONOUT$
        if AttachConsole(ATTACH_PARENT_PROCESS) != 0 {
            if let Ok(mut con) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
                let _ = con.write_all(text.as_bytes());
                let _ = con.flush();
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if handle_cli_flags(&args) {
        return;
    }

    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
    }

    let _gdiplus = gfx::GdiPlusGuard::init();
    editor::load_richedit_library();

    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let _hwnd = window::create_main_window(hinstance, args);

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
