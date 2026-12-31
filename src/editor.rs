use crate::encoding::{count_chars, normalize_to_crlf};
use crate::state::Settings;
use crate::theme::{scale_dpi, to_wide, Palette, Rgb};
use std::ptr;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetDC, GetDeviceCaps, InvalidateRect, ReleaseDC, LOGPIXELSY,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, SendMessageW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN, GWLP_USERDATA,
    GWLP_WNDPROC, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_SHOW, WM_CLEAR, WM_COPY, WM_CUT,
    WM_GETTEXT, WM_GETTEXTLENGTH, WM_SETTEXT, WM_USER, WS_CHILD, WS_HSCROLL, WS_VISIBLE,
    WS_VSCROLL,
};

// RichEdit messages
pub const EM_EXGETSEL: u32 = WM_USER + 52;
pub const EM_EXLINEFROMCHAR: u32 = WM_USER + 54;
pub const EM_EXSETSEL: u32 = WM_USER + 55;
pub const EM_GETCHARFORMAT: u32 = WM_USER + 58;
pub const EM_GETPARAFORMAT: u32 = WM_USER + 61;
pub const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
pub const EM_SETCHARFORMAT: u32 = WM_USER + 68;
pub const EM_SETEVENTMASK: u32 = WM_USER + 69;
pub const EM_SETPARAFORMAT: u32 = WM_USER + 71;
pub const EM_SETTARGETDEVICE: u32 = WM_USER + 72;
pub const EM_STREAMIN: u32 = WM_USER + 73;
pub const EM_STREAMOUT: u32 = WM_USER + 74;
pub const EM_REDO: u32 = WM_USER + 84;
pub const EM_CANREDO: u32 = WM_USER + 85;
pub const EM_SETTEXTMODE: u32 = WM_USER + 89;
pub const EM_GETTEXTEX: u32 = WM_USER + 94;
pub const EM_LIMITTEXT_EX: u32 = WM_USER + 53;
pub const EM_SETZOOM: u32 = WM_USER + 225;

pub const EM_LINEINDEX: u32 = 0x00BB;
pub const EM_GETLINECOUNT: u32 = 0x00BA;
pub const EM_CANUNDO: u32 = 0x00C6;
pub const EM_UNDO: u32 = 0x00C7;
pub const EM_EMPTYUNDOBUFFER: u32 = 0x00CD;
pub const EM_GETFIRSTVISIBLELINE: u32 = 0x00CE;
pub const EM_SETREADONLY: u32 = 0x00CF;
pub const EM_LINESCROLL: u32 = 0x00B6;
pub const EM_SETMARGINS: u32 = 0x00D3;
pub const EM_REPLACESEL: u32 = 0x00C2;
pub const EM_SCROLLCARET: u32 = 0x00B7;
pub const EM_POSFROMCHAR: u32 = 0x00D6;

pub const EC_LEFTMARGIN: usize = 0x0001;
pub const EC_RIGHTMARGIN: usize = 0x0002;

pub const TM_RICHTEXT: usize = 2;
pub const TM_MULTILEVELUNDO: usize = 8;
pub const TM_MULTICODEPAGE: usize = 32;

pub const ENM_CHANGE: usize = 0x0000_0001;
pub const ENM_SCROLL: usize = 0x0000_0004;
pub const ENM_SELCHANGE: usize = 0x0008_0000;

pub const SCF_DEFAULT: usize = 0x0000;
pub const SCF_SELECTION: usize = 0x0001;
pub const SCF_ALL: usize = 0x0004;

pub const CFM_BOLD: u32 = 0x0000_0001;
pub const CFM_ITALIC: u32 = 0x0000_0002;
pub const CFM_UNDERLINE: u32 = 0x0000_0004;
pub const CFM_STRIKEOUT: u32 = 0x0000_0008;
pub const CFM_COLOR: u32 = 0x4000_0000;
pub const CFM_FACE: u32 = 0x2000_0000;
pub const CFM_SIZE: u32 = 0x8000_0000;
pub const CFM_BACKCOLOR: u32 = 0x0400_0000;

pub const CFE_BOLD: u32 = 0x0000_0001;
pub const CFE_ITALIC: u32 = 0x0000_0002;
pub const CFE_UNDERLINE: u32 = 0x0000_0004;
pub const CFE_STRIKEOUT: u32 = 0x0000_0008;
pub const CFE_AUTOBACKCOLOR: u32 = 0x0400_0000;

pub const PFM_STARTINDENT: u32 = 0x0000_0001;
pub const PFM_OFFSET: u32 = 0x0000_0004;
pub const PFM_NUMBERING: u32 = 0x0000_0020;
pub const PFM_NUMBERINGSTART: u32 = 0x0000_8000;
pub const PFM_NUMBERINGSTYLE: u32 = 0x0000_2000;
pub const PFM_SPACEAFTER: u32 = 0x0000_0080;

pub const PFN_BULLET: u16 = 1;
pub const PFN_ARABIC: u16 = 2;
pub const PFNS_PERIOD: u16 = 0x0200;

pub const SF_RTF: usize = 0x0002;
pub const SFF_SELECTION: usize = 0x8000;

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct CharRange {
    pub cp_min: i32,
    pub cp_max: i32,
}

#[repr(C)]
struct CharFormat2W {
    cb_size: u32,
    dw_mask: u32,
    dw_effects: u32,
    y_height: i32,
    y_offset: i32,
    cr_text_color: u32,
    b_char_set: u8,
    b_pitch_and_family: u8,
    sz_face_name: [u16; 32],
    w_weight: u16,
    s_spacing: i16,
    cr_back_color: u32,
    lcid: u32,
    dw_reserved: u32,
    s_style: i16,
    w_kerning: u16,
    b_underline_type: u8,
    b_animation: u8,
    b_rev_author: u8,
    b_underline_color: u8,
}

#[repr(C)]
struct ParaFormat2 {
    cb_size: u32,
    dw_mask: u32,
    w_numbering: u16,
    w_effects: u16,
    dx_start_indent: i32,
    dx_right_indent: i32,
    dx_offset: i32,
    w_alignment: u16,
    c_tab_count: i16,
    rgx_tabs: [i32; 32],
    dy_space_before: i32,
    dy_space_after: i32,
    dy_line_spacing: i32,
    s_style: i16,
    b_line_spacing_rule: u8,
    b_outline_level: u8,
    w_shading_weight: u16,
    w_shading_style: u16,
    w_numbering_start: u16,
    w_numbering_style: u16,
    w_numbering_tab: u16,
    w_border_space: u16,
    w_border_width: u16,
    w_borders: u16,
}

// Richedit.h uses #pragma pack(4) on Windows x64!
#[repr(C, packed(4))]
struct EditStream {
    dw_cookie: usize,
    dw_error: u32,
    pfn_callback: Option<unsafe extern "system" fn(usize, *mut u8, i32, *mut i32) -> u32>,
}

#[repr(C, packed(4))]
struct GetTextEx {
    cb: u32,
    flags: u32,
    codepage: u32,
    lp_default_char: *const u8,
    lp_used_def_char: *mut i32,
}

/// Active formatting state at the caret (powers live toolbar highlighting!)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FormatState {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub underline: bool,
    pub highlighted: bool,
    pub heading_pt: i32,
    pub is_bullet: bool,
    pub is_numbered: bool,
    pub in_table: bool,
}

pub fn highlight_palette(dark: bool) -> [(u8, &'static str, Rgb); 6] {
    if dark {
        [
            (1, "Yellow", Rgb::new(112, 96, 18)),
            (2, "Green", Rgb::new(34, 96, 56)),
            (3, "Cyan", Rgb::new(22, 92, 108)),
            (4, "Pink", Rgb::new(118, 42, 82)),
            (5, "Orange", Rgb::new(124, 66, 20)),
            (6, "Purple", Rgb::new(82, 46, 118)),
        ]
    } else {
        [
            (1, "Yellow", Rgb::new(255, 243, 148)),
            (2, "Green", Rgb::new(190, 242, 198)),
            (3, "Cyan", Rgb::new(186, 238, 248)),
            (4, "Pink", Rgb::new(255, 204, 228)),
            (5, "Orange", Rgb::new(255, 222, 180)),
            (6, "Purple", Rgb::new(228, 206, 255)),
        ]
    }
}

pub fn highlight_swatch_bright(idx: u8) -> Rgb {
    match idx {
        1 => Rgb::new(253, 214, 72),
        2 => Rgb::new(110, 208, 136),
        3 => Rgb::new(98, 212, 236),
        4 => Rgb::new(248, 128, 192),
        5 => Rgb::new(252, 166, 88),
        6 => Rgb::new(196, 138, 250),
        _ => Rgb::new(253, 214, 72),
    }
}

pub fn load_richedit_library() {
    unsafe {
        let dll = to_wide("Msftedit.dll");
        LoadLibraryW(dll.as_ptr());
    }
}

fn apply_scrollbar_theme(hwnd: HWND, dark: bool) {
    unsafe {
        let dll = to_wide("uxtheme.dll");
        let hmod = LoadLibraryW(dll.as_ptr());
        if hmod.is_null() {
            return;
        }
        let name = b"SetWindowTheme\0";
        if let Some(f) = GetProcAddress(hmod, name.as_ptr()) {
            let set_theme: extern "system" fn(HWND, *const u16, *const u16) -> i32 =
                std::mem::transmute(f);
            let theme = to_wide(if dark { "DarkMode_Explorer" } else { "Explorer" });
            set_theme(hwnd, theme.as_ptr(), ptr::null());
        }
    }
}

pub struct Editor {
    pub hwnd: HWND,
    pub suppressing_change: bool,
    current_font_h: *mut std::ffi::c_void,
}

impl Editor {
    pub fn create(
        parent: HWND,
        hinstance: HINSTANCE,
        control_id: usize,
        subclass_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> isize,
    ) -> Self {
        unsafe {
            let class = to_wide("RICHEDIT50W");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                ptr::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_VSCROLL
                    | WS_HSCROLL
                    | ES_MULTILINE as u32
                    | ES_AUTOVSCROLL as u32
                    | ES_AUTOHSCROLL as u32
                    | ES_WANTRETURN as u32
                    | ES_NOHIDESEL as u32,
                0,
                0,
                100,
                100,
                parent,
                control_id as _,
                hinstance,
                ptr::null(),
            );

            // Rich text mode enables real Headings, Bold, Italic, Strike, Highlight, Lists & Tables!
            SendMessageW(
                hwnd,
                EM_SETTEXTMODE,
                TM_RICHTEXT | TM_MULTILEVELUNDO | TM_MULTICODEPAGE,
                0,
            );
            SendMessageW(hwnd, EM_LIMITTEXT_EX, 0, 256 * 1024 * 1024);
            SendMessageW(
                hwnd,
                EM_SETEVENTMASK,
                0,
                (ENM_CHANGE | ENM_SELCHANGE | ENM_SCROLL) as isize,
            );
            let margin = (18usize) | (18usize << 16);
            SendMessageW(
                hwnd,
                EM_SETMARGINS,
                EC_LEFTMARGIN | EC_RIGHTMARGIN,
                margin as isize,
            );

            let orig = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, subclass_proc as *const () as isize);
            // CRITICAL: Store orig_wndproc on the child HWND itself so subclass_proc ALWAYS forwards
            // messages to RichEdit even during parent WM_CREATE before parent GWLP_USERDATA is set!
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, orig);

            Self {
                hwnd,
                suppressing_change: false,
                current_font_h: ptr::null_mut(),
            }
        }
    }

    pub fn set_bounds(&self, x: i32, y: i32, w: i32, h: i32, visible: bool) {
        unsafe {
            if visible {
                SetWindowPos(
                    self.hwnd,
                    ptr::null_mut(),
                    x,
                    y,
                    w.max(32),
                    h.max(32),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                ShowWindow(self.hwnd, SW_SHOW);
            } else {
                // CRITICAL: Never shrink RICHEDIT50W to 1x1 — Msftedit.dll can crash inside
                // table layout (0xc000041d) when resizing a wide RTF table to 1px!
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn focus(&self) {
        unsafe {
            SetFocus(self.hwnd);
        }
    }

    pub fn apply_theme_and_font(&mut self, pal: &Palette, settings: &Settings, dpi: u32) {
        unsafe {
            apply_scrollbar_theme(self.hwnd, pal.dark);

            // Force dark/light editor background cleanly!
            SendMessageW(self.hwnd, EM_SETBKGNDCOLOR, 0, pal.editor_bg.colorref() as isize);

            // Update default format (and selection if empty)
            let mut cf: CharFormat2W = std::mem::zeroed();
            cf.cb_size = std::mem::size_of::<CharFormat2W>() as u32;
            cf.dw_mask = CFM_FACE | CFM_SIZE | CFM_COLOR | CFM_BOLD | CFM_ITALIC;
            cf.dw_effects = (if settings.font_bold { CFE_BOLD } else { 0 })
                | (if settings.font_italic { CFE_ITALIC } else { 0 });
            cf.y_height = (settings.font_size.max(6) * 20) as i32;
            cf.cr_text_color = pal.editor_fg.colorref();

            let face: Vec<u16> = settings.font_name.encode_utf16().take(31).collect();
            for (i, ch) in face.iter().enumerate() {
                cf.sz_face_name[i] = *ch;
            }

            let prev = self.suppressing_change;
            self.suppressing_change = true;
            SendMessageW(self.hwnd, EM_SETCHARFORMAT, SCF_DEFAULT, &cf as *const _ as isize);
            // Update base text color across existing content without destroying bold/italic/headings!
            let mut col_cf: CharFormat2W = std::mem::zeroed();
            col_cf.cb_size = std::mem::size_of::<CharFormat2W>() as u32;
            col_cf.dw_mask = CFM_COLOR;
            col_cf.cr_text_color = pal.editor_fg.colorref();
            SendMessageW(self.hwnd, EM_SETCHARFORMAT, SCF_ALL, &col_cf as *const _ as isize);
            self.suppressing_change = prev;

            let m = scale_dpi(20, dpi).max(10) as usize;
            SendMessageW(
                self.hwnd,
                EM_SETMARGINS,
                EC_LEFTMARGIN | EC_RIGHTMARGIN,
                (m | (m << 16)) as isize,
            );

            self.set_zoom(settings.zoom_percent);

            if !self.current_font_h.is_null() {
                DeleteObject(self.current_font_h);
                self.current_font_h = ptr::null_mut();
            }
            let hdc = GetDC(self.hwnd);
            let log_y = GetDeviceCaps(hdc, LOGPIXELSY as i32).max(96);
            ReleaseDC(self.hwnd, hdc);
            let scaled_pt = (settings.font_size as f32) * (settings.zoom_percent as f32 / 100.0);
            let lf_height = -((scaled_pt * log_y as f32 / 72.0).round() as i32);
            let face_w = to_wide(&settings.font_name);
            self.current_font_h = CreateFontW(
                lf_height,
                0,
                0,
                0,
                if settings.font_bold { 700 } else { 400 },
                if settings.font_italic { 1 } else { 0 },
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                face_w.as_ptr(),
            );

            InvalidateRect(self.hwnd, ptr::null(), 1);
        }
    }

    pub fn set_word_wrap(&self, wrap: bool) {
        unsafe {
            SendMessageW(self.hwnd, EM_SETTARGETDEVICE, 0, if wrap { 0 } else { 1 });
        }
    }

    pub fn set_read_only(&self, ro: bool) {
        unsafe {
            SendMessageW(self.hwnd, EM_SETREADONLY, if ro { 1 } else { 0 }, 0);
        }
    }

    pub fn set_zoom(&self, percent: i32) {
        let p = percent.clamp(10, 500) as usize;
        unsafe {
            SendMessageW(self.hwnd, EM_SETZOOM, p, 100);
        }
    }

    pub fn set_text(&mut self, text_crlf: &str) {
        let prev = self.suppressing_change;
        self.suppressing_change = true;
        unsafe {
            let wide = to_wide(text_crlf);
            SendMessageW(self.hwnd, WM_SETTEXT, 0, wide.as_ptr() as isize);
            SendMessageW(self.hwnd, EM_EMPTYUNDOBUFFER, 0, 0);
        }
        self.suppressing_change = prev;
    }

    pub fn set_rtf(&mut self, rtf: &str) {
        let trimmed = rtf.trim_end_matches('\0');
        let prev = self.suppressing_change;
        self.suppressing_change = true;
        unsafe {
            struct StreamInState<'a> {
                bytes: &'a [u8],
                pos: usize,
            }
            unsafe extern "system" fn read_cb(
                cookie: usize,
                buf: *mut u8,
                cb: i32,
                pcb: *mut i32,
            ) -> u32 {
                if cookie == 0 || buf.is_null() || pcb.is_null() {
                    return 1;
                }
                let st = &mut *(cookie as *mut StreamInState);
                let remain = st.bytes.len().saturating_sub(st.pos);
                let take = remain.min(cb.max(0) as usize);
                if take > 0 {
                    ptr::copy_nonoverlapping(st.bytes[st.pos..].as_ptr(), buf, take);
                    st.pos += take;
                }
                *pcb = take as i32;
                0
            }
            let mut st = StreamInState {
                bytes: trimmed.as_bytes(),
                pos: 0,
            };
            let mut es = EditStream {
                dw_cookie: &mut st as *mut _ as usize,
                dw_error: 0,
                pfn_callback: Some(read_cb),
            };
            SendMessageW(self.hwnd, EM_STREAMIN, SF_RTF, &mut es as *mut _ as isize);
            SendMessageW(self.hwnd, EM_EMPTYUNDOBUFFER, 0, 0);
        }
        self.suppressing_change = prev;
    }

    pub fn insert_rtf_at_selection(&self, rtf: &str) {
        let trimmed = rtf.trim_end_matches('\0');
        unsafe {
            struct StreamInState<'a> {
                bytes: &'a [u8],
                pos: usize,
            }
            unsafe extern "system" fn read_cb(
                cookie: usize,
                buf: *mut u8,
                cb: i32,
                pcb: *mut i32,
            ) -> u32 {
                if cookie == 0 || buf.is_null() || pcb.is_null() {
                    return 1;
                }
                let st = &mut *(cookie as *mut StreamInState);
                let remain = st.bytes.len().saturating_sub(st.pos);
                let take = remain.min(cb.max(0) as usize);
                if take > 0 {
                    ptr::copy_nonoverlapping(st.bytes[st.pos..].as_ptr(), buf, take);
                    st.pos += take;
                }
                *pcb = take as i32;
                0
            }
            let mut st = StreamInState {
                bytes: trimmed.as_bytes(),
                pos: 0,
            };
            let mut es = EditStream {
                dw_cookie: &mut st as *mut _ as usize,
                dw_error: 0,
                pfn_callback: Some(read_cb),
            };
            SendMessageW(
                self.hwnd,
                EM_STREAMIN,
                SF_RTF | SFF_SELECTION,
                &mut es as *mut _ as isize,
            );
        }
    }

    pub fn get_rtf(&self) -> String {
        unsafe {
            unsafe extern "system" fn write_cb(
                cookie: usize,
                buf: *mut u8,
                cb: i32,
                pcb: *mut i32,
            ) -> u32 {
                if cookie == 0 || pcb.is_null() {
                    return 1;
                }
                let out = &mut *(cookie as *mut Vec<u8>);
                if cb > 0 && !buf.is_null() {
                    let slice = std::slice::from_raw_parts(buf, cb as usize);
                    out.extend_from_slice(slice);
                }
                *pcb = cb.max(0);
                0
            }
            let mut out: Vec<u8> = Vec::with_capacity(512);
            let mut es = EditStream {
                dw_cookie: &mut out as *mut _ as usize,
                dw_error: 0,
                pfn_callback: Some(write_cb),
            };
            SendMessageW(self.hwnd, EM_STREAMOUT, SF_RTF, &mut es as *mut _ as isize);
            while out.last() == Some(&0) {
                out.pop();
            }
            String::from_utf8_lossy(&out).into_owned()
        }
    }

    pub fn get_text(&self) -> String {
        unsafe {
            let len = SendMessageW(self.hwnd, WM_GETTEXTLENGTH, 0, 0);
            if len <= 0 {
                return String::new();
            }
            let buf_chars = (len as usize) * 2 + 16;
            let mut buf = vec![0u16; buf_chars];
            let gtx = GetTextEx {
                cb: (buf.len() * 2) as u32,
                flags: 2, // GT_USECRLF
                codepage: 1200,
                lp_default_char: ptr::null(),
                lp_used_def_char: ptr::null_mut(),
            };
            let copied = SendMessageW(
                self.hwnd,
                EM_GETTEXTEX,
                &gtx as *const _ as usize,
                buf.as_mut_ptr() as isize,
            );
            if copied >= 0 {
                let slice = &buf[..(copied as usize).min(buf.len())];
                let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                return normalize_to_crlf(&String::from_utf16_lossy(&slice[..end]));
            }
            let mut fallback = vec![0u16; (len as usize) + 4];
            let n = SendMessageW(
                self.hwnd,
                WM_GETTEXT,
                fallback.len(),
                fallback.as_mut_ptr() as isize,
            );
            let n = (n as usize).min(fallback.len());
            normalize_to_crlf(&String::from_utf16_lossy(&fallback[..n]))
        }
    }

    // =========================================================================
    // Rich Formatting Controls (Windows 11 Notepad Toolbar + Highlighter!)
    // =========================================================================

    pub fn query_format_state(&self) -> FormatState {
        unsafe {
            let mut cf: CharFormat2W = std::mem::zeroed();
            cf.cb_size = std::mem::size_of::<CharFormat2W>() as u32;
            SendMessageW(
                self.hwnd,
                EM_GETCHARFORMAT,
                SCF_SELECTION,
                &mut cf as *mut _ as isize,
            );
            let mut pf: ParaFormat2 = std::mem::zeroed();
            pf.cb_size = std::mem::size_of::<ParaFormat2>() as u32;
            SendMessageW(self.hwnd, EM_GETPARAFORMAT, 0, &mut pf as *mut _ as isize);

            let highlighted = (cf.dw_effects & CFE_AUTOBACKCOLOR) == 0 && (cf.dw_mask & CFM_BACKCOLOR) != 0;
            // PFE_TABLE (0x0008) / PFE_TABLEROWDELIMITER (0x1000) indicate caret is inside a RichEdit table
            let in_table = (pf.w_effects & 0x0008) != 0 || (pf.w_effects & 0x1000) != 0;
            FormatState {
                bold: (cf.dw_effects & CFE_BOLD) != 0,
                italic: (cf.dw_effects & CFE_ITALIC) != 0,
                strike: (cf.dw_effects & CFE_STRIKEOUT) != 0,
                underline: (cf.dw_effects & CFE_UNDERLINE) != 0,
                highlighted,
                heading_pt: cf.y_height / 20,
                is_bullet: pf.w_numbering == PFN_BULLET,
                is_numbered: pf.w_numbering == PFN_ARABIC,
                in_table,
            }
        }
    }

    pub fn toggle_bold(&self) {
        self.toggle_effect(CFM_BOLD, CFE_BOLD);
    }

    pub fn toggle_italic(&self) {
        self.toggle_effect(CFM_ITALIC, CFE_ITALIC);
    }

    pub fn toggle_strike(&self) {
        self.toggle_effect(CFM_STRIKEOUT, CFE_STRIKEOUT);
    }

    fn toggle_effect(&self, mask: u32, effect: u32) {
        unsafe {
            let mut cur: CharFormat2W = std::mem::zeroed();
            cur.cb_size = std::mem::size_of::<CharFormat2W>() as u32;
            SendMessageW(self.hwnd, EM_GETCHARFORMAT, SCF_SELECTION, &mut cur as *mut _ as isize);
            let turning_on = (cur.dw_effects & effect) == 0;

            let mut cf: CharFormat2W = std::mem::zeroed();
            cf.cb_size = std::mem::size_of::<CharFormat2W>() as u32;
            cf.dw_mask = mask;
            cf.dw_effects = if turning_on { effect } else { 0 };
            SendMessageW(self.hwnd, EM_SETCHARFORMAT, SCF_SELECTION, &cf as *const _ as isize);
            self.focus();
        }
    }

    pub fn apply_heading(&self, size_pt: i32, bold: bool, italic: bool, color: Rgb) {
        unsafe {
            let mut cf: CharFormat2W = std::mem::zeroed();
            cf.cb_size = std::mem::size_of::<CharFormat2W>() as u32;
            cf.dw_mask = CFM_SIZE | CFM_BOLD | CFM_ITALIC | CFM_COLOR;
            cf.y_height = size_pt.max(8) * 20;
            cf.dw_effects = (if bold { CFE_BOLD } else { 0 }) | (if italic { CFE_ITALIC } else { 0 });
            cf.cr_text_color = color.colorref();
            SendMessageW(self.hwnd, EM_SETCHARFORMAT, SCF_SELECTION, &cf as *const _ as isize);
            self.focus();
        }
    }

    pub fn apply_highlight(&self, color: Option<Rgb>) {
        unsafe {
            let mut cf: CharFormat2W = std::mem::zeroed();
            cf.cb_size = std::mem::size_of::<CharFormat2W>() as u32;
            cf.dw_mask = CFM_BACKCOLOR;
            match color {
                Some(rgb) => {
                    cf.dw_effects = 0;
                    cf.cr_back_color = rgb.colorref();
                }
                None => {
                    cf.dw_effects = CFE_AUTOBACKCOLOR;
                }
            }
            SendMessageW(self.hwnd, EM_SETCHARFORMAT, SCF_SELECTION, &cf as *const _ as isize);
            self.focus();
        }
    }

    pub fn apply_list(&self, numbered: bool) {
        unsafe {
            let mut cur: ParaFormat2 = std::mem::zeroed();
            cur.cb_size = std::mem::size_of::<ParaFormat2>() as u32;
            SendMessageW(self.hwnd, EM_GETPARAFORMAT, 0, &mut cur as *mut _ as isize);
            let target = if numbered { PFN_ARABIC } else { PFN_BULLET };
            let turn_off = cur.w_numbering == target;

            let mut pf: ParaFormat2 = std::mem::zeroed();
            pf.cb_size = std::mem::size_of::<ParaFormat2>() as u32;
            pf.dw_mask = PFM_NUMBERING | PFM_STARTINDENT | PFM_OFFSET | PFM_NUMBERINGSTART | PFM_NUMBERINGSTYLE | PFM_SPACEAFTER;
            if turn_off {
                pf.w_numbering = 0;
                pf.dx_start_indent = 0;
                pf.dx_offset = 0;
            } else {
                pf.w_numbering = target;
                pf.w_numbering_start = 1;
                pf.w_numbering_style = PFNS_PERIOD;
                pf.dx_start_indent = 360;
                pf.dx_offset = 240;
                pf.dy_space_after = 60;
            }
            SendMessageW(self.hwnd, EM_SETPARAFORMAT, 0, &pf as *const _ as isize);
            self.focus();
        }
    }

    pub fn insert_checklist_item(&self) {
        self.replace_sel("☐ ", true);
        self.focus();
    }

    pub fn insert_link(&self, label: &str, url: &str, accent: Rgb) {
        let display = if label.trim().is_empty() { url } else { label };
        let start = self.get_sel().cp_min;
        self.replace_sel(display, true);
        let end = start + display.encode_utf16().count() as i32;
        self.set_sel(start, end);
        unsafe {
            let mut cf: CharFormat2W = std::mem::zeroed();
            cf.cb_size = std::mem::size_of::<CharFormat2W>() as u32;
            cf.dw_mask = CFM_COLOR | CFM_UNDERLINE;
            cf.dw_effects = CFE_UNDERLINE;
            cf.cr_text_color = accent.colorref();
            SendMessageW(self.hwnd, EM_SETCHARFORMAT, SCF_SELECTION, &cf as *const _ as isize);
        }
        self.set_sel(end, end);
        self.replace_sel(&format!(" ({}) ", url), true);
        self.focus();
    }

    /// Inserts a genuine bordered, header-shaded RTF table right into RichEdit!
    /// Uses dynamic width fitting the actual editor width (never drifts off-screen!).
    pub fn insert_table_rtf(&self, rows: usize, cols: usize, pal: &Palette) {
        let mut rc = windows_sys::Win32::Foundation::RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(self.hwnd, &mut rc);
        }
        let px_w = (rc.right - rc.left - 80).max(360) as usize;
        let twips = (px_w * 12).clamp(4800, 12000);
        let rtf = crate::table_ops::build_new_table_rtf(rows, cols, twips, pal.dark, pal.editor_fg);
        self.insert_rtf_at_selection(&rtf);
        self.focus();
    }

    pub fn has_any_table(&self) -> bool {
        let rtf = self.get_rtf();
        !crate::table_ops::find_tables(&rtf).is_empty()
    }

    /// Perform Add/Delete Row, Add/Delete Column, or Delete Table on the active (or nearest) RTF table!
    pub fn apply_table_op(
        &mut self,
        op: crate::table_ops::TableOp,
        pal: &Palette,
        settings: &Settings,
        dpi: u32,
    ) -> bool {
        let rtf = self.get_rtf();
        let tables = crate::table_ops::find_tables(&rtf);
        if tables.is_empty() {
            return false;
        }
        let tbl_idx = 0usize;
        let tbl = &tables[tbl_idx];
        // Infer best row & column from caret position inside the table (defaults cleanly to last row/col)
        let (row_idx, col_idx) = self.estimate_caret_table_cell(tbl);
        if let Some(new_rtf) = crate::table_ops::apply_table_op(
            &rtf,
            tbl_idx,
            row_idx,
            col_idx,
            op,
            pal.dark,
            pal.editor_fg,
        ) {
            self.set_rtf(&new_rtf);
            self.apply_theme_and_font(pal, settings, dpi);
            self.focus();
            true
        } else {
            false
        }
    }

    fn estimate_caret_table_cell(&self, tbl: &crate::table_ops::TableInfo) -> (usize, usize) {
        // Use caret line relative to first visible table line as a reliable heuristic
        let (line, col) = self.caret_line_col();
        let r = ((line - 1).max(0) as usize).min(tbl.rows.len().saturating_sub(1));
        let c = if col > 1 {
            ((col as usize) / 10).min(tbl.col_count.saturating_sub(1))
        } else {
            tbl.col_count.saturating_sub(1)
        };
        (r, c)
    }

    pub fn insert_table_markdown(&self, rows: usize, cols: usize) {
        let mut s = String::new();
        for c in 0..cols {
            s.push_str(&format!("| Header {} ", c + 1));
        }
        s.push_str("|\r\n");
        for _ in 0..cols {
            s.push_str("| -------- ");
        }
        s.push_str("|\r\n");
        for _ in 1..rows.max(2) {
            for _ in 0..cols {
                s.push_str("|          ");
            }
            s.push_str("|\r\n");
        }
        self.replace_sel(&s, true);
        self.focus();
    }

    pub fn clear_formatting(&self, pal: &Palette, settings: &Settings) {
        unsafe {
            let mut cf: CharFormat2W = std::mem::zeroed();
            cf.cb_size = std::mem::size_of::<CharFormat2W>() as u32;
            cf.dw_mask =
                CFM_BOLD | CFM_ITALIC | CFM_UNDERLINE | CFM_STRIKEOUT | CFM_SIZE | CFM_COLOR | CFM_BACKCOLOR | CFM_FACE;
            cf.dw_effects = CFE_AUTOBACKCOLOR
                | (if settings.font_bold { CFE_BOLD } else { 0 })
                | (if settings.font_italic { CFE_ITALIC } else { 0 });
            cf.y_height = settings.font_size.max(6) * 20;
            cf.cr_text_color = pal.editor_fg.colorref();
            let face: Vec<u16> = settings.font_name.encode_utf16().take(31).collect();
            for (i, ch) in face.iter().enumerate() {
                cf.sz_face_name[i] = *ch;
            }
            SendMessageW(self.hwnd, EM_SETCHARFORMAT, SCF_SELECTION, &cf as *const _ as isize);

            let mut pf: ParaFormat2 = std::mem::zeroed();
            pf.cb_size = std::mem::size_of::<ParaFormat2>() as u32;
            pf.dw_mask = PFM_NUMBERING | PFM_STARTINDENT | PFM_OFFSET;
            pf.w_numbering = 0;
            pf.dx_start_indent = 0;
            pf.dx_offset = 0;
            SendMessageW(self.hwnd, EM_SETPARAFORMAT, 0, &pf as *const _ as isize);
            self.focus();
        }
    }

    /// Plain-text paste keeps Dark Mode spotless when pasting from web browsers!
    pub fn paste_plain_text(&self) {
        use windows_sys::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, OpenClipboard,
        };
        use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
        unsafe {
            if OpenClipboard(self.hwnd) == 0 {
                return;
            }
            let h = GetClipboardData(13 /* CF_UNICODETEXT */);
            if !h.is_null() {
                let ptr_u16 = GlobalLock(h) as *const u16;
                if !ptr_u16.is_null() {
                    let mut len = 0usize;
                    while *ptr_u16.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr_u16, len);
                    let s = String::from_utf16_lossy(slice);
                    GlobalUnlock(h);
                    CloseClipboard();
                    self.replace_sel(&s, true);
                    return;
                }
            }
            CloseClipboard();
        }
    }

    pub fn get_sel(&self) -> CharRange {
        let mut cr = CharRange::default();
        unsafe {
            SendMessageW(self.hwnd, EM_EXGETSEL, 0, &mut cr as *mut _ as isize);
        }
        cr
    }

    pub fn set_sel(&self, start: i32, end: i32) {
        let cr = CharRange {
            cp_min: start,
            cp_max: end,
        };
        unsafe {
            SendMessageW(self.hwnd, EM_EXSETSEL, 0, &cr as *const _ as isize);
            SendMessageW(self.hwnd, EM_SCROLLCARET, 0, 0);
        }
    }

    pub fn replace_sel(&self, text: &str, can_undo: bool) {
        let wide = to_wide(text);
        unsafe {
            SendMessageW(
                self.hwnd,
                EM_REPLACESEL,
                if can_undo { 1 } else { 0 },
                wide.as_ptr() as isize,
            );
        }
    }

    pub fn get_first_visible_line(&self) -> i32 {
        unsafe { SendMessageW(self.hwnd, EM_GETFIRSTVISIBLELINE, 0, 0) as i32 }
    }

    pub fn set_first_visible_line(&self, target_line: i32) {
        let cur = self.get_first_visible_line();
        let delta = target_line - cur;
        if delta != 0 {
            unsafe {
                SendMessageW(self.hwnd, EM_LINESCROLL, 0, delta as isize);
            }
        }
    }

    pub fn line_count(&self) -> i32 {
        unsafe { SendMessageW(self.hwnd, EM_GETLINECOUNT, 0, 0).max(1) as i32 }
    }

    pub fn caret_line_col(&self) -> (i32, i32) {
        let cr = self.get_sel();
        let pos = cr.cp_max.max(0);
        unsafe {
            let line = SendMessageW(self.hwnd, EM_EXLINEFROMCHAR, 0, pos as isize) as i32;
            let line_start = SendMessageW(self.hwnd, EM_LINEINDEX, line as usize, 0) as i32;
            (line + 1, (pos - line_start).max(0) + 1)
        }
    }

    pub fn goto_line(&self, one_based_line: i32) {
        let line_idx = (one_based_line - 1).clamp(0, self.line_count() - 1);
        unsafe {
            let ch_idx = SendMessageW(self.hwnd, EM_LINEINDEX, line_idx as usize, 0) as i32;
            if ch_idx >= 0 {
                self.set_sel(ch_idx, ch_idx);
            }
        }
    }

    pub fn char_stats(&self) -> (usize, usize) {
        let text = self.get_text();
        let total = count_chars(&text);
        let cr = self.get_sel();
        if cr.cp_max > cr.cp_min {
            let sel = (cr.cp_max - cr.cp_min).max(0) as usize;
            (sel.min(total), total)
        } else {
            (0, total)
        }
    }

    pub fn pos_from_line(&self, line_idx: i32) -> i32 {
        unsafe {
            let ch = SendMessageW(self.hwnd, EM_LINEINDEX, line_idx as usize, 0) as i32;
            if ch < 0 {
                return -1;
            }
            let mut pt = POINT { x: 0, y: 0 };
            SendMessageW(self.hwnd, EM_POSFROMCHAR, &mut pt as *mut _ as usize, ch as isize);
            pt.y
        }
    }

    pub fn undo(&self) {
        unsafe {
            SendMessageW(self.hwnd, EM_UNDO, 0, 0);
        }
    }

    pub fn redo(&self) {
        unsafe {
            SendMessageW(self.hwnd, EM_REDO, 0, 0);
        }
    }

    pub fn can_undo(&self) -> bool {
        unsafe { SendMessageW(self.hwnd, EM_CANUNDO, 0, 0) != 0 }
    }

    pub fn can_redo(&self) -> bool {
        unsafe { SendMessageW(self.hwnd, EM_CANREDO, 0, 0) != 0 }
    }

    pub fn cut(&self) {
        unsafe {
            SendMessageW(self.hwnd, WM_CUT, 0, 0);
        }
    }

    pub fn copy(&self) {
        unsafe {
            SendMessageW(self.hwnd, WM_COPY, 0, 0);
        }
    }

    pub fn paste(&self) {
        self.paste_plain_text();
    }

    pub fn delete_sel(&self) {
        unsafe {
            SendMessageW(self.hwnd, WM_CLEAR, 0, 0);
        }
    }

    pub fn select_all(&self) {
        self.set_sel(0, -1);
    }

    pub fn find_next(
        &self,
        query: &str,
        forward: bool,
        match_case: bool,
        wrap: bool,
    ) -> (Option<(usize, usize)>, usize) {
        if query.is_empty() {
            return (None, 0);
        }
        let text = self.get_text();
        let re_text = text.replace("\r\n", "\r");
        let needle_str = if match_case {
            query.to_string()
        } else {
            query.to_lowercase()
        };
        let hay_str = if match_case {
            re_text.clone()
        } else {
            re_text.to_lowercase()
        };
        let needle_len_u16 = query.encode_utf16().count();

        let matches = collect_match_offsets_u16(&hay_str, &needle_str);
        let total = matches.len();
        if total == 0 {
            return (None, 0);
        }

        let cr = self.get_sel();
        let chosen_idx = if forward {
            let after = cr.cp_max.max(0) as usize;
            matches
                .iter()
                .position(|&off| off >= after)
                .or_else(|| if wrap { Some(0) } else { None })
        } else {
            let before = cr.cp_min.max(0) as usize;
            matches
                .iter()
                .rposition(|&off| off + needle_len_u16 <= before && off < before)
                .or_else(|| if wrap { Some(total - 1) } else { None })
        };

        if let Some(i) = chosen_idx {
            let start = matches[i] as i32;
            let end = start + needle_len_u16 as i32;
            self.set_sel(start, end);
            (Some((i + 1, total)), total)
        } else {
            (None, total)
        }
    }

    pub fn count_matches(&self, query: &str, match_case: bool) -> (usize, usize) {
        if query.is_empty() {
            return (0, 0);
        }
        let text = self.get_text().replace("\r\n", "\r");
        let hay = if match_case {
            text.clone()
        } else {
            text.to_lowercase()
        };
        let ndl = if match_case {
            query.to_string()
        } else {
            query.to_lowercase()
        };
        let matches = collect_match_offsets_u16(&hay, &ndl);
        let total = matches.len();
        let cr = self.get_sel();
        let cur = matches
            .iter()
            .position(|&off| off as i32 == cr.cp_min)
            .map(|i| i + 1)
            .unwrap_or(0);
        (cur, total)
    }

    pub fn replace_all(&self, query: &str, replacement: &str, match_case: bool) -> usize {
        if query.is_empty() {
            return 0;
        }
        let text = self.get_text();
        let (new_text, count) = replace_all_str(&text, query, replacement, match_case);
        if count > 0 {
            let prev_sel = self.get_sel();
            self.set_sel(0, -1);
            self.replace_sel(&new_text, true);
            self.set_sel(prev_sel.cp_min, prev_sel.cp_min);
        }
        count
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        if !self.current_font_h.is_null() {
            unsafe {
                DeleteObject(self.current_font_h);
            }
        }
    }
}

fn collect_match_offsets_u16(hay_cmp: &str, needle_cmp: &str) -> Vec<usize> {
    if needle_cmp.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut search_byte = 0usize;
    let mut u16_pos = 0usize;
    let needle_u16 = needle_cmp.encode_utf16().count();
    while let Some(rel) = hay_cmp[search_byte..].find(needle_cmp) {
        let match_byte = search_byte + rel;
        u16_pos += hay_cmp[search_byte..match_byte].encode_utf16().count();
        out.push(u16_pos);
        search_byte = match_byte + needle_cmp.len();
        u16_pos += needle_u16;
    }
    out
}

fn replace_all_str(hay: &str, needle: &str, replacement: &str, match_case: bool) -> (String, usize) {
    if needle.is_empty() {
        return (hay.to_string(), 0);
    }
    if match_case {
        let count = hay.matches(needle).count();
        return (hay.replace(needle, replacement), count);
    }
    let hay_low = hay.to_lowercase();
    let ndl_low = needle.to_lowercase();
    if hay_low.len() != hay.len() {
        let hay_chars: Vec<char> = hay.chars().collect();
        let ndl_chars: Vec<char> = needle.chars().flat_map(|c| c.to_lowercase()).collect();
        let mut out = String::with_capacity(hay.len());
        let mut i = 0;
        let mut count = 0;
        while i < hay_chars.len() {
            let mut matched = true;
            if i + ndl_chars.len() <= hay_chars.len() {
                for (j, &nc) in ndl_chars.iter().enumerate() {
                    if hay_chars[i + j].to_lowercase().next() != Some(nc) {
                        matched = false;
                        break;
                    }
                }
            } else {
                matched = false;
            }
            if matched {
                out.push_str(replacement);
                i += ndl_chars.len();
                count += 1;
            } else {
                out.push(hay_chars[i]);
                i += 1;
            }
        }
        return (out, count);
    }
    let mut out = String::with_capacity(hay.len());
    let mut last = 0;
    let mut count = 0;
    while let Some(rel) = hay_low[last..].find(&ndl_low) {
        let start = last + rel;
        out.push_str(&hay[last..start]);
        out.push_str(replacement);
        last = start + ndl_low.len();
        count += 1;
    }
    out.push_str(&hay[last..]);
    (out, count)
}
