use crate::state::{AccentColor, ThemeMode};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};

#[derive(Debug, Clone, Copy)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    pub const fn argb(self, a: u8) -> u32 {
        ((a as u32) << 24) | ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    pub fn blend(self, other: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: u8, b: u8| -> u8 {
            (a as f32 + (b as f32 - a as f32) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Rgb::new(
            lerp(self.r, other.r),
            lerp(self.g, other.g),
            lerp(self.b, other.b),
        )
    }
}

/// Exact Windows 11 Notepad color palette (Light & Dark)
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub titlebar_bg: Rgb,
    pub titlebar_inactive_bg: Rgb,
    pub menubar_bg: Rgb,
    pub editor_bg: Rgb,
    pub editor_fg: Rgb,
    pub statusbar_bg: Rgb,
    pub gutter_bg: Rgb,
    pub gutter_fg: Rgb,
    pub tab_active_bg: Rgb,
    pub tab_hover_bg: Rgb,
    pub tab_inactive_fg: Rgb,
    pub tab_active_fg: Rgb,
    pub tab_sep: Rgb,
    pub border: Rgb,
    pub menu_hover: Rgb,
    pub popup_bg: Rgb,
    pub popup_border: Rgb,
    pub popup_hover: Rgb,
    pub popup_sep: Rgb,
    pub text: Rgb,
    pub text_secondary: Rgb,
    pub accent: Rgb,
    pub accent_fg: Rgb,
    pub close_hover_bg: Rgb,
    pub close_hover_fg: Rgb,
    pub caption_hover_bg: Rgb,
    pub dirty_dot: Rgb,
    pub input_bg: Rgb,
    pub input_border: Rgb,
    pub shadow: Rgb,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            titlebar_bg: Rgb::new(32, 32, 32),          // #202020 Windows 11 dark caption
            titlebar_inactive_bg: Rgb::new(28, 28, 28), // slightly muted inactive
            menubar_bg: Rgb::new(44, 44, 44),           // #2C2C2C seamlessly joined to active tab
            editor_bg: Rgb::new(39, 39, 39),            // #272727 Windows 11 Notepad editor surface
            editor_fg: Rgb::new(255, 255, 255),
            statusbar_bg: Rgb::new(44, 44, 44),         // #2C2C2C
            gutter_bg: Rgb::new(35, 35, 35),
            gutter_fg: Rgb::new(138, 138, 138),
            tab_active_bg: Rgb::new(44, 44, 44),        // #2C2C2C matches menu bar!
            tab_hover_bg: Rgb::new(40, 40, 40),
            tab_inactive_fg: Rgb::new(196, 196, 196),
            tab_active_fg: Rgb::new(255, 255, 255),
            tab_sep: Rgb::new(62, 62, 62),
            border: Rgb::new(58, 58, 58),
            menu_hover: Rgb::new(60, 60, 60),
            popup_bg: Rgb::new(44, 44, 44),
            popup_border: Rgb::new(68, 68, 68),
            popup_hover: Rgb::new(58, 58, 58),
            popup_sep: Rgb::new(64, 64, 64),
            text: Rgb::new(255, 255, 255),
            text_secondary: Rgb::new(178, 178, 178),
            accent: Rgb::new(96, 205, 255),             // #60CDFF Win11 dark accent
            accent_fg: Rgb::new(0, 0, 0),
            close_hover_bg: Rgb::new(196, 43, 28),      // #C42B1C Win11 close hover
            close_hover_fg: Rgb::new(255, 255, 255),
            caption_hover_bg: Rgb::new(52, 52, 52),
            dirty_dot: Rgb::new(255, 255, 255),
            input_bg: Rgb::new(32, 32, 32),
            input_border: Rgb::new(78, 78, 78),
            shadow: Rgb::new(0, 0, 0),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            titlebar_bg: Rgb::new(235, 238, 243),          // #EBEEF3 crisp Mica-like Win11 light caption
            titlebar_inactive_bg: Rgb::new(241, 243, 246),
            menubar_bg: Rgb::new(247, 249, 252),           // #F7F9FC seamlessly joined to active tab
            editor_bg: Rgb::new(255, 255, 255),            // #FFFFFF
            editor_fg: Rgb::new(26, 26, 26),
            statusbar_bg: Rgb::new(247, 249, 252),
            gutter_bg: Rgb::new(248, 249, 251),
            gutter_fg: Rgb::new(138, 144, 154),
            tab_active_bg: Rgb::new(247, 249, 252),        // matches menu bar!
            tab_hover_bg: Rgb::new(225, 230, 237),
            tab_inactive_fg: Rgb::new(92, 96, 102),
            tab_active_fg: Rgb::new(24, 24, 24),
            tab_sep: Rgb::new(208, 213, 221),
            border: Rgb::new(226, 230, 236),
            menu_hover: Rgb::new(232, 236, 242),
            popup_bg: Rgb::new(249, 249, 250),
            popup_border: Rgb::new(214, 218, 224),
            popup_hover: Rgb::new(232, 236, 242),
            popup_sep: Rgb::new(224, 227, 232),
            text: Rgb::new(26, 26, 26),
            text_secondary: Rgb::new(96, 98, 102),
            accent: Rgb::new(0, 103, 192),                 // #0067C0 Win11 light accent
            accent_fg: Rgb::new(255, 255, 255),
            close_hover_bg: Rgb::new(196, 43, 28),
            close_hover_fg: Rgb::new(255, 255, 255),
            caption_hover_bg: Rgb::new(218, 223, 230),
            dirty_dot: Rgb::new(40, 40, 40),
            input_bg: Rgb::new(255, 255, 255),
            input_border: Rgb::new(200, 204, 210),
            shadow: Rgb::new(0, 0, 0),
        }
    }

    pub fn from_mode_accent(mode: ThemeMode, accent: AccentColor) -> Self {
        let mut p = Self::from_mode(mode);
        let (r, g, b) = accent.rgb(p.dark);
        p.accent = Rgb::new(r, g, b);
        let lum = 0.299 * (r as f32) + 0.587 * (g as f32) + 0.114 * (b as f32);
        p.accent_fg = if lum > 150.0 {
            Rgb::new(18, 18, 18)
        } else {
            Rgb::new(255, 255, 255)
        };
        p
    }

    pub fn from_mode(mode: ThemeMode) -> Self {
        let dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_uses_dark_theme(),
        };
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn system_uses_dark_theme() -> bool {
    unsafe {
        let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let value = to_wide("AppsUseLightTheme");
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) == 0 {
            let mut data: u32 = 1;
            let mut size: u32 = std::mem::size_of::<u32>() as u32;
            let mut vtype: u32 = 0;
            let status = RegQueryValueExW(
                hkey,
                value.as_ptr(),
                std::ptr::null_mut(),
                &mut vtype,
                &mut data as *mut u32 as *mut u8,
                &mut size,
            );
            RegCloseKey(hkey);
            if status == 0 {
                return data == 0;
            }
        }
        false
    }
}

pub fn scale_dpi(px: i32, dpi: u32) -> i32 {
    ((px as f32) * (dpi as f32) / 96.0).round() as i32
}

pub fn scale_dpi_f(px: f32, dpi: u32) -> f32 {
    px * (dpi as f32) / 96.0
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide_null(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Enable Windows 11 dark mode for native menus/scrollbars via uxtheme ordinal 135/136
pub fn apply_uxtheme_dark_mode(dark: bool) {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    unsafe {
        let dll = to_wide("uxtheme.dll");
        let hmod = LoadLibraryW(dll.as_ptr());
        if hmod.is_null() {
            return;
        }
        // SetPreferredAppMode (ordinal 135): 0=Default, 1=AllowDark, 2=ForceDark, 3=ForceLight
        if let Some(proc_fn) = GetProcAddress(hmod, 135usize as *const u8) {
            let set_preferred: extern "system" fn(i32) -> i32 = std::mem::transmute(proc_fn);
            set_preferred(if dark { 2 } else { 3 });
        }
        // FlushMenuThemes (ordinal 136)
        if let Some(flush_fn) = GetProcAddress(hmod, 136usize as *const u8) {
            let flush: extern "system" fn() = std::mem::transmute(flush_fn);
            flush();
        }
    }
}
