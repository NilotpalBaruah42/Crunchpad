// Crisp floating Windows 11 tooltip popup rendered above child controls (never clipped by RichEdit!).

use crate::gfx::{Gfx, HAlign};
use crate::theme::{scale_dpi_f, to_wide, Palette};
use std::ptr;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
    EndPaint, GetDC, InvalidateRect, ReleaseDC, SelectObject, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    RegisterClassW, SetWindowLongPtrW, SetWindowPos, ShowWindow, SWP_NOACTIVATE, SW_HIDE,
    SW_SHOWNA, WM_ERASEBKGND, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, GWLP_USERDATA,
};

struct TipData {
    text: String,
    pal: Palette,
    dpi: u32,
}

pub struct TooltipPopup {
    hwnd: HWND,
    data: *mut TipData,
    visible: bool,
    last_text: String,
    last_x: i32,
    last_y: i32,
}

impl TooltipPopup {
    pub fn create(parent: HWND, hinstance: HINSTANCE, pal: Palette, dpi: u32) -> Self {
        let class = to_wide("CrunchPad_Tooltip");
        unsafe {
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(tip_wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                class.as_ptr(),
                ptr::null(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                parent,
                ptr::null_mut(),
                hinstance,
                ptr::null(),
            );
            let data = Box::into_raw(Box::new(TipData {
                text: String::new(),
                pal,
                dpi,
            }));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, data as isize);

            let dark_val: i32 = if pal.dark { 1 } else { 0 };
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark_val as *const _ as *const _,
                std::mem::size_of::<i32>() as u32,
            );
            let corner: i32 = 2; // DWMWCP_ROUND
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner as *const _ as *const _,
                std::mem::size_of::<i32>() as u32,
            );

            Self {
                hwnd,
                data,
                visible: false,
                last_text: String::new(),
                last_x: -1,
                last_y: -1,
            }
        }
    }

    pub fn show(&mut self, text: &str, screen_cx: i32, screen_y: i32, pal: Palette, dpi: u32) {
        if text.is_empty() {
            self.hide();
            return;
        }
        if self.visible && self.last_text == text && self.last_x == screen_cx && self.last_y == screen_y {
            return;
        }
        let s = |v: f32| scale_dpi_f(v, dpi);
        let (w, h) = unsafe {
            let hdc = GetDC(self.hwnd);
            let tw = Gfx::from_hdc(hdc)
                .map(|g| g.measure_text_width(text, "Segoe UI", s(11.6), false))
                .unwrap_or(text.len() as f32 * s(6.5));
            ReleaseDC(self.hwnd, hdc);
            ((tw + s(20.0)).ceil() as i32, s(28.0).ceil() as i32)
        };
        let x = (screen_cx - w / 2).max(4);
        let y = screen_y.max(4);

        unsafe {
            (*self.data).text = text.to_string();
            (*self.data).pal = pal;
            (*self.data).dpi = dpi;
            let dark_val: i32 = if pal.dark { 1 } else { 0 };
            DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark_val as *const _ as *const _,
                std::mem::size_of::<i32>() as u32,
            );
            SetWindowPos(self.hwnd, ptr::null_mut(), x, y, w, h, SWP_NOACTIVATE);
            ShowWindow(self.hwnd, SW_SHOWNA);
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
        self.visible = true;
        self.last_text = text.to_string();
        self.last_x = screen_cx;
        self.last_y = screen_y;
    }

    pub fn hide(&mut self) {
        if !self.visible {
            return;
        }
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        self.visible = false;
        self.last_text.clear();
    }
}

impl Drop for TooltipPopup {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                DestroyWindow(self.hwnd);
            }
            if !self.data.is_null() {
                drop(Box::from_raw(self.data));
                self.data = ptr::null_mut();
            }
        }
    }
}

unsafe extern "system" fn tip_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TipData;
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() {
                let d = &*ptr;
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);
                let memdc = CreateCompatibleDC(hdc);
                let bmp = CreateCompatibleBitmap(hdc, w, h);
                let old = SelectObject(memdc, bmp);
                if let Some(gfx) = Gfx::from_hdc(memdc) {
                    let s = |v: f32| scale_dpi_f(v, d.dpi);
                    gfx.fill_rect(0.0, 0.0, w as f32, h as f32, d.pal.popup_bg, 255);
                    gfx.stroke_round_rect(
                        0.5,
                        0.5,
                        w as f32 - 1.0,
                        h as f32 - 1.0,
                        s(6.0),
                        s(6.0),
                        s(6.0),
                        s(6.0),
                        d.pal.popup_border,
                        255,
                        1.0,
                    );
                    gfx.draw_text(
                        &d.text,
                        s(8.0),
                        0.0,
                        (w as f32 - s(16.0)).max(1.0),
                        h as f32,
                        "Segoe UI",
                        s(11.6),
                        false,
                        d.pal.text,
                        255,
                        HAlign::Center,
                        false,
                    );
                }
                BitBlt(hdc, 0, 0, w, h, memdc, 0, 0, SRCCOPY);
                SelectObject(memdc, old);
                DeleteObject(bmp);
                DeleteDC(memdc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
