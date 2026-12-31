use crate::gfx::{Gfx, HAlign};
use crate::tab_bar::RectF;
use crate::theme::{scale_dpi_f, to_wide, Palette, Rgb};
use std::ptr;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND};
use windows_sys::Win32::Graphics::Gdi::{CreateFontW, DeleteObject};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetWindowTextLengthW, GetWindowTextW, SendMessageW, SetWindowPos,
    SetWindowTextW, ShowWindow, ES_AUTOHSCROLL, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_SHOW,
    WM_SETFONT, WS_CHILD, WS_TABSTOP,
};

pub const ID_FIND_EDIT: usize = 7001;
pub const ID_REPLACE_EDIT: usize = 7002;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindHit {
    None,
    ToggleReplace,
    Prev,
    Next,
    MatchCase,
    Wrap,
    Close,
    ReplaceOne,
    ReplaceAll,
}

#[derive(Debug, Clone)]
pub struct FindBar {
    pub visible: bool,
    pub show_replace: bool,
    pub match_case: bool,
    pub wrap_around: bool,
    pub status_text: String,
    pub not_found: bool,
    pub find_hwnd: HWND,
    pub replace_hwnd: HWND,
    pub orig_find_proc: isize,
    pub orig_replace_proc: isize,
    pub edit_font: *mut std::ffi::c_void,
    pub bar_rect: RectF,
    pub hit_toggle: RectF,
    pub hit_prev: RectF,
    pub hit_next: RectF,
    pub hit_case: RectF,
    pub hit_wrap: RectF,
    pub hit_close: RectF,
    pub hit_replace: RectF,
    pub hit_replace_all: RectF,
    pub hovered: FindHit,
}

impl FindBar {
    pub fn create(parent: HWND, hinstance: HINSTANCE) -> Self {
        unsafe {
            let class = to_wide("EDIT");
            let find_hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                ptr::null(),
                WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                0,
                0,
                160,
                24,
                parent,
                ID_FIND_EDIT as _,
                hinstance,
                ptr::null(),
            );
            let replace_hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                ptr::null(),
                WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                0,
                0,
                160,
                24,
                parent,
                ID_REPLACE_EDIT as _,
                hinstance,
                ptr::null(),
            );
            Self {
                visible: false,
                show_replace: false,
                match_case: false,
                wrap_around: true,
                status_text: String::new(),
                not_found: false,
                find_hwnd,
                replace_hwnd,
                orig_find_proc: 0,
                orig_replace_proc: 0,
                edit_font: ptr::null_mut(),
                bar_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
                hit_toggle: RectF::new(0.0, 0.0, 0.0, 0.0),
                hit_prev: RectF::new(0.0, 0.0, 0.0, 0.0),
                hit_next: RectF::new(0.0, 0.0, 0.0, 0.0),
                hit_case: RectF::new(0.0, 0.0, 0.0, 0.0),
                hit_wrap: RectF::new(0.0, 0.0, 0.0, 0.0),
                hit_close: RectF::new(0.0, 0.0, 0.0, 0.0),
                hit_replace: RectF::new(0.0, 0.0, 0.0, 0.0),
                hit_replace_all: RectF::new(0.0, 0.0, 0.0, 0.0),
                hovered: FindHit::None,
            }
        }
    }

    pub fn update_font(&mut self, dpi: u32) {
        unsafe {
            if !self.edit_font.is_null() {
                DeleteObject(self.edit_font);
            }
            let h = -(scale_dpi_f(13.0, dpi).round() as i32);
            let face = to_wide("Segoe UI");
            let font = CreateFontW(h, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
            self.edit_font = font;
            SendMessageW(self.find_hwnd, WM_SETFONT, font as usize, 1);
            SendMessageW(self.replace_hwnd, WM_SETFONT, font as usize, 1);
        }
    }

    pub fn open(&mut self, with_replace: bool, prefill: Option<&str>) {
        self.visible = true;
        if with_replace {
            self.show_replace = true;
        }
        if let Some(txt) = prefill {
            if !txt.is_empty() && !txt.contains('\n') && !txt.contains('\r') {
                let wide = to_wide(txt);
                unsafe {
                    SetWindowTextW(self.find_hwnd, wide.as_ptr());
                }
            }
        }
        self.focus_find();
    }

    pub fn close(&mut self) {
        self.visible = false;
        unsafe {
            ShowWindow(self.find_hwnd, SW_HIDE);
            ShowWindow(self.replace_hwnd, SW_HIDE);
        }
    }

    pub fn focus_find(&self) {
        unsafe {
            ShowWindow(self.find_hwnd, SW_SHOW);
            SetFocus(self.find_hwnd);
            // Select all text inside find input
            SendMessageW(self.find_hwnd, 0x00B1 /* EM_SETSEL */, 0, -1);
        }
    }

    pub fn get_query(&self) -> String {
        read_hwnd_text(self.find_hwnd)
    }

    pub fn get_replacement(&self) -> String {
        read_hwnd_text(self.replace_hwnd)
    }

    pub fn layout(&mut self, win_w: i32, top_y: i32, dpi: u32) {
        let s = |v: f32| scale_dpi_f(v, dpi);
        let pad = s(8.0);
        let row_h = s(32.0);
        let bar_w = s(468.0).min((win_w as f32) - s(24.0)).max(s(300.0));
        let bar_h = if self.show_replace {
            row_h * 2.0 + pad * 2.0 + s(6.0)
        } else {
            row_h + pad * 2.0
        };
        let bar_x = (win_w as f32) - bar_w - s(14.0);
        let bar_y = top_y as f32 + s(6.0);
        self.bar_rect = RectF::new(bar_x, bar_y, bar_w, bar_h);

        let r1_y = bar_y + pad;
        let btn = s(28.0);
        self.hit_toggle = RectF::new(bar_x + s(6.0), r1_y + s(2.0), s(24.0), btn);

        let right_controls_w = btn * 5.0 + s(20.0);
        let input_x = self.hit_toggle.x + self.hit_toggle.w + s(4.0);
        let input_w = (bar_w - (input_x - bar_x) - right_controls_w - s(6.0)).max(s(90.0));

        let mut cx = input_x + input_w + s(6.0);
        self.hit_prev = RectF::new(cx, r1_y + s(2.0), btn, btn);
        cx += btn + s(2.0);
        self.hit_next = RectF::new(cx, r1_y + s(2.0), btn, btn);
        cx += btn + s(4.0);
        self.hit_case = RectF::new(cx, r1_y + s(2.0), btn, btn);
        cx += btn + s(2.0);
        self.hit_wrap = RectF::new(cx, r1_y + s(2.0), btn, btn);
        cx += btn + s(4.0);
        self.hit_close = RectF::new(cx, r1_y + s(2.0), btn, btn);

        unsafe {
            if self.visible {
                SetWindowPos(
                    self.find_hwnd,
                    ptr::null_mut(),
                    (input_x + s(6.0)) as i32,
                    (r1_y + s(6.0)) as i32,
                    (input_w - s(12.0)).max(20.0) as i32,
                    s(20.0) as i32,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                ShowWindow(self.find_hwnd, SW_SHOW);
            } else {
                ShowWindow(self.find_hwnd, SW_HIDE);
            }
        }

        if self.visible && self.show_replace {
            let r2_y = r1_y + row_h + s(6.0);
            let rep_btn_w = s(68.0);
            let rep_all_w = s(78.0);
            let rep_in_w = (bar_w - (input_x - bar_x) - rep_btn_w - rep_all_w - s(22.0)).max(s(90.0));
            self.hit_replace = RectF::new(
                input_x + rep_in_w + s(8.0),
                r2_y + s(2.0),
                rep_btn_w,
                btn,
            );
            self.hit_replace_all = RectF::new(
                self.hit_replace.x + rep_btn_w + s(6.0),
                r2_y + s(2.0),
                rep_all_w,
                btn,
            );
            unsafe {
                SetWindowPos(
                    self.replace_hwnd,
                    ptr::null_mut(),
                    (input_x + s(6.0)) as i32,
                    (r2_y + s(6.0)) as i32,
                    (rep_in_w - s(12.0)).max(20.0) as i32,
                    s(20.0) as i32,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                ShowWindow(self.replace_hwnd, SW_SHOW);
            }
        } else {
            unsafe {
                ShowWindow(self.replace_hwnd, SW_HIDE);
            }
        }
    }

    pub fn hit_test(&self, px: f32, py: f32) -> FindHit {
        if !self.visible || !self.bar_rect.contains(px, py) {
            return FindHit::None;
        }
        if self.hit_toggle.contains(px, py) {
            return FindHit::ToggleReplace;
        }
        if self.hit_prev.contains(px, py) {
            return FindHit::Prev;
        }
        if self.hit_next.contains(px, py) {
            return FindHit::Next;
        }
        if self.hit_case.contains(px, py) {
            return FindHit::MatchCase;
        }
        if self.hit_wrap.contains(px, py) {
            return FindHit::Wrap;
        }
        if self.hit_close.contains(px, py) {
            return FindHit::Close;
        }
        if self.show_replace {
            if self.hit_replace.contains(px, py) {
                return FindHit::ReplaceOne;
            }
            if self.hit_replace_all.contains(px, py) {
                return FindHit::ReplaceAll;
            }
        }
        FindHit::None
    }

    pub fn draw(&self, gfx: &Gfx, pal: &Palette, dpi: u32) {
        if !self.visible {
            return;
        }
        let s = |v: f32| scale_dpi_f(v, dpi);
        let b = self.bar_rect;
        let r = s(8.0);

        // Soft shadow
        gfx.fill_round_rect(
            b.x + s(1.0),
            b.y + s(3.0),
            b.w,
            b.h,
            r,
            r,
            r,
            r,
            pal.shadow,
            if pal.dark { 95 } else { 32 },
        );
        // Card surface
        gfx.fill_round_rect(b.x, b.y, b.w, b.h, r, r, r, r, pal.popup_bg, 255);
        gfx.stroke_round_rect(b.x + 0.5, b.y + 0.5, b.w - 1.0, b.h - 1.0, r, r, r, r, pal.popup_border, 255, 1.0);

        // Find input border frame
        let pad = s(8.0);
        let row_h = s(32.0);
        let r1_y = b.y + pad;
        let input_x = self.hit_toggle.x + self.hit_toggle.w + s(4.0);
        let input_w = (self.hit_prev.x - s(6.0) - input_x).max(s(60.0));
        gfx.fill_round_rect(
            input_x,
            r1_y + s(2.0),
            input_w,
            s(28.0),
            s(5.0),
            s(5.0),
            s(5.0),
            s(5.0),
            pal.input_bg,
            255,
        );
        let border_col = if self.not_found {
            Rgb::new(232, 92, 82)
        } else {
            pal.input_border
        };
        gfx.stroke_round_rect(
            input_x + 0.5,
            r1_y + s(2.5),
            input_w - 1.0,
            s(27.0),
            s(5.0),
            s(5.0),
            s(5.0),
            s(5.0),
            border_col,
            255,
            1.0,
        );

        // Match count badge inside right of bar bottom or status area
        if !self.status_text.is_empty() && !self.show_replace {
            gfx.draw_text(
                &self.status_text,
                input_x,
                b.y + b.h - s(13.0),
                input_w,
                s(12.0),
                "Segoe UI",
                s(9.8),
                false,
                if self.not_found {
                    Rgb::new(232, 92, 82)
                } else {
                    pal.text_secondary
                },
                220,
                HAlign::Right,
                false,
            );
        }

        // Toggle chevron button
        let draw_btn = |rect: RectF, hit: FindHit, active: bool| {
            let hov = self.hovered == hit;
            if active {
                gfx.fill_round_rect(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    pal.accent,
                    if pal.dark { 65 } else { 42 },
                );
                gfx.stroke_round_rect(
                    rect.x + 0.5,
                    rect.y + 0.5,
                    rect.w - 1.0,
                    rect.h - 1.0,
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    pal.accent,
                    200,
                    1.0,
                );
            } else if hov {
                gfx.fill_round_rect(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    pal.popup_hover,
                    255,
                );
            }
        };

        draw_btn(self.hit_toggle, FindHit::ToggleReplace, false);
        let tcx = self.hit_toggle.x + self.hit_toggle.w * 0.5;
        let tcy = self.hit_toggle.y + self.hit_toggle.h * 0.5;
        if self.show_replace {
            gfx.icon_chevron_down(tcx, tcy, s(4.2), pal.text_secondary, s(1.3));
        } else {
            gfx.icon_chevron_right(tcx, tcy, s(4.5), pal.text_secondary, s(1.3));
        }

        draw_btn(self.hit_prev, FindHit::Prev, false);
        gfx.icon_chevron_up(
            self.hit_prev.x + self.hit_prev.w * 0.5,
            self.hit_prev.y + self.hit_prev.h * 0.5,
            s(4.2),
            pal.text,
            s(1.3),
        );

        draw_btn(self.hit_next, FindHit::Next, false);
        gfx.icon_chevron_down(
            self.hit_next.x + self.hit_next.w * 0.5,
            self.hit_next.y + self.hit_next.h * 0.5,
            s(4.2),
            pal.text,
            s(1.3),
        );

        draw_btn(self.hit_case, FindHit::MatchCase, self.match_case);
        gfx.draw_text(
            "Aa",
            self.hit_case.x,
            self.hit_case.y,
            self.hit_case.w,
            self.hit_case.h,
            "Segoe UI",
            s(11.5),
            self.match_case,
            if self.match_case { pal.accent } else { pal.text },
            255,
            HAlign::Center,
            false,
        );

        draw_btn(self.hit_wrap, FindHit::Wrap, self.wrap_around);
        gfx.draw_text(
            "↻",
            self.hit_wrap.x,
            self.hit_wrap.y,
            self.hit_wrap.w,
            self.hit_wrap.h,
            "Segoe UI Symbol",
            s(12.5),
            false,
            if self.wrap_around { pal.accent } else { pal.text_secondary },
            255,
            HAlign::Center,
            false,
        );

        draw_btn(self.hit_close, FindHit::Close, false);
        gfx.icon_close(
            self.hit_close.x + self.hit_close.w * 0.5,
            self.hit_close.y + self.hit_close.h * 0.5,
            s(4.3),
            pal.text_secondary,
            s(1.3),
        );

        // Replace row
        if self.show_replace {
            let r2_y = r1_y + row_h + s(6.0);
            let rep_in_w = (self.hit_replace.x - s(8.0) - input_x).max(s(60.0));
            gfx.fill_round_rect(
                input_x,
                r2_y + s(2.0),
                rep_in_w,
                s(28.0),
                s(5.0),
                s(5.0),
                s(5.0),
                s(5.0),
                pal.input_bg,
                255,
            );
            gfx.stroke_round_rect(
                input_x + 0.5,
                r2_y + s(2.5),
                rep_in_w - 1.0,
                s(27.0),
                s(5.0),
                s(5.0),
                s(5.0),
                s(5.0),
                pal.input_border,
                255,
                1.0,
            );

            // Replace & Replace All buttons
            let draw_text_btn = |rect: RectF, hit: FindHit, label: &str| {
                let hov = self.hovered == hit;
                gfx.fill_round_rect(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    if hov { pal.popup_hover } else { pal.input_bg },
                    255,
                );
                gfx.stroke_round_rect(
                    rect.x + 0.5,
                    rect.y + 0.5,
                    rect.w - 1.0,
                    rect.h - 1.0,
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    pal.input_border,
                    255,
                    1.0,
                );
                gfx.draw_text(
                    label,
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    "Segoe UI",
                    s(11.5),
                    false,
                    pal.text,
                    255,
                    HAlign::Center,
                    false,
                );
            };
            draw_text_btn(self.hit_replace, FindHit::ReplaceOne, "Replace");
            draw_text_btn(self.hit_replace_all, FindHit::ReplaceAll, "Replace all");

            if !self.status_text.is_empty() {
                gfx.draw_text(
                    &self.status_text,
                    input_x,
                    b.y + b.h - s(13.0),
                    rep_in_w,
                    s(12.0),
                    "Segoe UI",
                    s(9.8),
                    false,
                    if self.not_found {
                        Rgb::new(232, 92, 82)
                    } else {
                        pal.text_secondary
                    },
                    220,
                    HAlign::Right,
                    false,
                );
            }
        }
    }
}

fn read_hwnd_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 2];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..(n.max(0) as usize)])
    }
}
