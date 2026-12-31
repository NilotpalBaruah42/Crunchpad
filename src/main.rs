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

use std::ptr;
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
};

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
    }

    let _gdiplus = gfx::GdiPlusGuard::init();
    editor::load_richedit_library();

    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let initial_files: Vec<String> = std::env::args().skip(1).collect();
    let _hwnd = window::create_main_window(hinstance, initial_files);

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
