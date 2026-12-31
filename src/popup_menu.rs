use crate::theme::{scale_dpi, to_wide, Palette, Rgb};
use std::ptr;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, TrackPopupMenuEx, HMENU, MF_CHECKED, MF_GRAYED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN,
};

#[derive(Debug, Clone)]
pub enum MenuItemSpec {
    Action {
        id: u32,
        label: String,
        shortcut: String,
        checked: bool,
        enabled: bool,
        dot_color: Option<Rgb>,
    },
    Separator,
    Submenu {
        label: String,
        items: Vec<MenuItemSpec>,
    },
}

impl MenuItemSpec {
    pub fn action(id: u32, label: &str, shortcut: &str) -> Self {
        Self::Action {
            id,
            label: label.to_string(),
            shortcut: shortcut.to_string(),
            checked: false,
            enabled: true,
            dot_color: None,
        }
    }

    pub fn action_checked(id: u32, label: &str, shortcut: &str, checked: bool) -> Self {
        Self::Action {
            id,
            label: label.to_string(),
            shortcut: shortcut.to_string(),
            checked,
            enabled: true,
            dot_color: None,
        }
    }

    pub fn action_enabled(id: u32, label: &str, shortcut: &str, enabled: bool) -> Self {
        Self::Action {
            id,
            label: label.to_string(),
            shortcut: shortcut.to_string(),
            checked: false,
            enabled,
            dot_color: None,
        }
    }

    pub fn action_dot(id: u32, label: &str, dot: Rgb, checked: bool) -> Self {
        Self::Action {
            id,
            label: label.to_string(),
            shortcut: String::new(),
            checked,
            enabled: true,
            dot_color: Some(dot),
        }
    }

    pub fn submenu(label: &str, items: Vec<MenuItemSpec>) -> Self {
        Self::Submenu {
            label: label.to_string(),
            items,
        }
    }
}

/// Show a native Windows 11 styled popup menu at screen coordinates (sx, sy).
/// Note: With uxtheme SetPreferredAppMode(ForceDark/ForceLight), Windows 11
/// automatically renders crisp rounded dark/light menus with keyboard nav!
pub fn show_popup_menu(hwnd: HWND, sx: i32, sy: i32, items: &[MenuItemSpec]) -> u32 {
    unsafe {
        let hmenu = build_hmenu(items);
        if hmenu.is_null() {
            return 0;
        }
        let cmd = TrackPopupMenuEx(
            hmenu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            sx,
            sy,
            hwnd,
            ptr::null(),
        );
        DestroyMenu(hmenu);
        cmd as u32
    }
}

unsafe fn build_hmenu(items: &[MenuItemSpec]) -> HMENU {
    let hmenu = CreatePopupMenu();
    if hmenu.is_null() {
        return ptr::null_mut();
    }
    for item in items {
        match item {
            MenuItemSpec::Separator => {
                AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
            }
            MenuItemSpec::Action {
                id,
                label,
                shortcut,
                checked,
                enabled,
                dot_color,
            } => {
                let mut text = if dot_color.is_some() {
                    format!("●  {}", label)
                } else {
                    label.clone()
                };
                if !shortcut.is_empty() {
                    text.push('\t');
                    text.push_str(shortcut);
                }
                let wide = to_wide(&text);
                let mut flags = MF_STRING;
                if *checked {
                    flags |= MF_CHECKED;
                }
                if !*enabled {
                    flags |= MF_GRAYED;
                }
                AppendMenuW(hmenu, flags, *id as usize, wide.as_ptr());
            }
            MenuItemSpec::Submenu { label, items: sub } => {
                let sub_menu = build_hmenu(sub);
                if !sub_menu.is_null() {
                    let wide = to_wide(label);
                    AppendMenuW(hmenu, MF_POPUP, sub_menu as usize, wide.as_ptr());
                }
            }
        }
    }
    hmenu
}

/// Optional helper for future custom-drawn menu bar items height
pub fn menubar_height(dpi: u32) -> i32 {
    scale_dpi(34, dpi)
}

pub fn statusbar_height(dpi: u32) -> i32 {
    scale_dpi(30, dpi)
}

/// Unused palette helper placeholder kept for clean re-exports if needed
#[allow(dead_code)]
pub fn menu_bg(pal: &Palette) -> Rgb {
    pal.popup_bg
}
