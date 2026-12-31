use crate::gfx::{Gfx, HAlign};
use crate::state::{AppState, ClosedEntry, GroupColor, Settings, ThemeMode};
use crate::tab_bar::RectF;
use crate::theme::{from_wide_null, scale_dpi, scale_dpi_f, to_wide, Palette, Rgb};
use std::ptr;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, GetDeviceCaps, GetTextMetricsW,
    InvalidateRect, SelectObject, SetBkMode, SetTextColor, DT_LEFT, DT_NOPREFIX, DT_WORDBREAK,
    LOGPIXELSY, PAINTSTRUCT, SRCCOPY, TEXTMETRICW, TRANSPARENT,
};
use windows_sys::Win32::Storage::Xps::{EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
use windows_sys::Win32::UI::Controls::Dialogs::{
    ChooseFontW, GetOpenFileNameW, GetSaveFileNameW, PrintDlgW, CF_EFFECTS, CF_INITTOLOGFONTSTRUCT,
    CF_SCREENFONTS, CHOOSEFONTW, OFN_ALLOWMULTISELECT, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW, PD_NOPAGENUMS, PD_NOSELECTION,
    PD_RETURNDC, PRINTDLGW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, SetFocus, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, IsDialogMessageW,
    MessageBoxW, RegisterClassW, SendMessageW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, CS_DROPSHADOW, ES_AUTOHSCROLL, GWLP_USERDATA, IDNO, IDYES,
    MB_ICONQUESTION, MB_YESNOCANCEL, MSG, SW_SHOW, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_CTLCOLOREDIT, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT, WM_SETFONT, WNDCLASSW, WS_CHILD, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavePromptResult {
    Save,
    DontSave,
    Cancel,
}

pub fn prompt_save_changes(hwnd: HWND, doc_title: &str) -> SavePromptResult {
    let text = to_wide(&format!("Do you want to save changes to {}?", doc_title));
    let caption = to_wide("CrunchPad");
    let res = unsafe {
        MessageBoxW(
            hwnd,
            text.as_ptr(),
            caption.as_ptr(),
            MB_YESNOCANCEL | MB_ICONQUESTION,
        )
    };
    match res {
        IDYES => SavePromptResult::Save,
        IDNO => SavePromptResult::DontSave,
        _ => SavePromptResult::Cancel,
    }
}

pub fn open_file_dialog(hwnd: HWND) -> Vec<String> {
    unsafe {
        let filter = "Text Documents (*.txt)\0*.txt\0Source & Markup (*.rs;*.md;*.json;*.toml;*.js;*.ts;*.py;*.html;*.css;*.xml;*.yaml;*.yml;*.log)\0*.rs;*.md;*.json;*.toml;*.js;*.ts;*.py;*.html;*.css;*.xml;*.yaml;*.yml;*.log\0All Files (*.*)\0*.*\0\0";
        let filter_w: Vec<u16> = filter.encode_utf16().collect();
        let mut buf = vec![0u16; 32768];
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = hwnd;
        ofn.lpstrFilter = filter_w.as_ptr();
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_ALLOWMULTISELECT | OFN_PATHMUSTEXIST;

        if GetOpenFileNameW(&mut ofn) == 0 {
            return Vec::new();
        }
        // Parse single or multi-select double-null-terminated result
        let mut parts: Vec<String> = Vec::new();
        let mut start = 0usize;
        while start < buf.len() {
            let Some(rel_end) = buf[start..].iter().position(|&c| c == 0) else {
                break;
            };
            if rel_end == 0 {
                break;
            }
            parts.push(String::from_utf16_lossy(&buf[start..start + rel_end]));
            start += rel_end + 1;
        }
        if parts.len() <= 1 {
            parts
        } else {
            let dir = &parts[0];
            parts[1..]
                .iter()
                .map(|name| format!(r"{}\{}", dir.trim_end_matches('\\'), name))
                .collect()
        }
    }
}

pub fn save_file_dialog(hwnd: HWND, suggested_name: &str) -> Option<String> {
    unsafe {
        let filter = "Text Documents (*.txt)\0*.txt\0All Files (*.*)\0*.*\0\0";
        let filter_w: Vec<u16> = filter.encode_utf16().collect();
        let def_ext = to_wide("txt");
        let mut buf = vec![0u16; 4096];
        let sug_w: Vec<u16> = suggested_name.encode_utf16().take(255).collect();
        for (i, ch) in sug_w.iter().enumerate() {
            buf[i] = *ch;
        }
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = hwnd;
        ofn.lpstrFilter = filter_w.as_ptr();
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrDefExt = def_ext.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST;

        if GetSaveFileNameW(&mut ofn) != 0 {
            Some(from_wide_null(&buf))
        } else {
            None
        }
    }
}

pub fn choose_font_dialog(hwnd: HWND, settings: &mut Settings) -> bool {
    unsafe {
        let hdc = windows_sys::Win32::Graphics::Gdi::GetDC(hwnd);
        let log_y = GetDeviceCaps(hdc, LOGPIXELSY as i32).max(96);
        windows_sys::Win32::Graphics::Gdi::ReleaseDC(hwnd, hdc);

        let mut lf: windows_sys::Win32::Graphics::Gdi::LOGFONTW = std::mem::zeroed();
        lf.lfHeight = -((settings.font_size as f32 * log_y as f32 / 72.0).round() as i32);
        lf.lfWeight = if settings.font_bold { 700 } else { 400 };
        lf.lfItalic = if settings.font_italic { 1 } else { 0 };
        let face_w: Vec<u16> = settings.font_name.encode_utf16().take(31).collect();
        for (i, c) in face_w.iter().enumerate() {
            lf.lfFaceName[i] = *c;
        }

        let mut cf: CHOOSEFONTW = std::mem::zeroed();
        cf.lStructSize = std::mem::size_of::<CHOOSEFONTW>() as u32;
        cf.hwndOwner = hwnd;
        cf.lpLogFont = &mut lf;
        cf.Flags = CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_EFFECTS;

        if ChooseFontW(&mut cf) != 0 {
            let name = from_wide_null(&lf.lfFaceName);
            if !name.is_empty() {
                settings.font_name = name;
            }
            settings.font_size = ((cf.iPointSize as f32) / 10.0).round().max(6.0) as i32;
            settings.font_bold = lf.lfWeight >= 600;
            settings.font_italic = lf.lfItalic != 0;
            true
        } else {
            false
        }
    }
}

pub fn print_text(hwnd: HWND, title: &str, text: &str, settings: &Settings) {
    unsafe {
        let mut pd: PRINTDLGW = std::mem::zeroed();
        pd.lStructSize = std::mem::size_of::<PRINTDLGW>() as u32;
        pd.hwndOwner = hwnd;
        pd.Flags = PD_RETURNDC | PD_NOPAGENUMS | PD_NOSELECTION;
        if PrintDlgW(&mut pd) == 0 || pd.hDC.is_null() {
            return;
        }
        let hdc = pd.hDC;
        let dpi_y = GetDeviceCaps(hdc, LOGPIXELSY as i32).max(96);
        let page_w = GetDeviceCaps(hdc, 8 /* HORZRES */).max(100);
        let page_h = GetDeviceCaps(hdc, 10 /* VERTRES */).max(100);
        let margin_x = dpi_y / 2;
        let margin_y = dpi_y / 2;

        let doc_name = to_wide(title);
        let di = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: doc_name.as_ptr(),
            lpszOutput: ptr::null(),
            lpszDatatype: ptr::null(),
            fwType: 0,
        };

        if StartDocW(hdc, &di) <= 0 {
            DeleteDC(hdc);
            return;
        }

        let font_h = -((settings.font_size as f32 * dpi_y as f32 / 72.0).round() as i32);
        let face = to_wide(&settings.font_name);
        let hfont = CreateFontW(
            font_h,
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
            face.as_ptr(),
        );
        let old_font = SelectObject(hdc, hfont);
        let mut tm: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(hdc, &mut tm);
        let line_h = (tm.tmHeight + tm.tmExternalLeading).max(12);
        let lines_per_page = ((page_h - margin_y * 2 - line_h * 2) / line_h).max(1) as usize;

        let lines: Vec<&str> = text.lines().collect();
        let chunks: Vec<&[&str]> = if lines.is_empty() {
            vec![&[]]
        } else {
            lines.chunks(lines_per_page).collect()
        };

        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, 0);

        for (pi, chunk) in chunks.iter().enumerate() {
            StartPage(hdc);
            let mut hdr_rc = RECT {
                left: margin_x,
                top: margin_y / 2,
                right: page_w - margin_x,
                bottom: margin_y,
            };
            let hdr_w = to_wide(&format!("{}  —  Page {}", title, pi + 1));
            DrawTextW(hdc, hdr_w.as_ptr(), -1, &mut hdr_rc, DT_LEFT | DT_NOPREFIX);

            for (li, line) in chunk.iter().enumerate() {
                let mut rc = RECT {
                    left: margin_x,
                    top: margin_y + li as i32 * line_h,
                    right: page_w - margin_x,
                    bottom: margin_y + (li as i32 + 1) * line_h + 2,
                };
                let lw = to_wide(line);
                DrawTextW(
                    hdc,
                    lw.as_ptr(),
                    -1,
                    &mut rc,
                    DT_LEFT | DT_NOPREFIX | DT_WORDBREAK,
                );
            }
            EndPage(hdc);
        }

        EndDoc(hdc);
        SelectObject(hdc, old_font);
        DeleteObject(hfont);
        DeleteDC(hdc);
    }
}

/// Returns true if a mouse click landed outside the popup (and its child edit box),
/// enabling instant Chrome/Brave-style light-dismiss on click outside!
unsafe fn is_click_outside(popup: HWND, child: HWND, msg: &MSG) -> bool {
    let is_btn_down = matches!(
        msg.message,
        0x0201 /* WM_LBUTTONDOWN */
            | 0x0204 /* WM_RBUTTONDOWN */
            | 0x0207 /* WM_MBUTTONDOWN */
            | 0x00A1 /* WM_NCLBUTTONDOWN */
            | 0x00A4 /* WM_NCRBUTTONDOWN */
    );
    if !is_btn_down {
        return false;
    }
    msg.hwnd != popup && (child.is_null() || msg.hwnd != child)
}

fn enable_rounded_dark_window(hwnd: HWND, dark: bool) {
    unsafe {
        let dark_val: i32 = if dark { 1 } else { 0 };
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
    }
}

// =========================================================================
// 1. Sleek Themed Text Prompt (Go To Line / Rename Tab)
// =========================================================================

struct PromptState {
    title: String,
    label: String,
    pal: Palette,
    dpi: u32,
    edit_hwnd: HWND,
    _font: *mut std::ffi::c_void,
    edit_brush: *mut std::ffi::c_void,
    result: Option<String>,
    done: bool,
    ok_rect: RectF,
    cancel_rect: RectF,
    hover_ok: bool,
    hover_cancel: bool,
}

pub fn show_text_prompt(
    parent: HWND,
    hinstance: HINSTANCE,
    title: &str,
    label: &str,
    initial: &str,
    pal: Palette,
    dpi: u32,
) -> Option<String> {
    let class = to_wide("CrunchPad_Prompt");
    unsafe {
        let wc = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(prompt_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: windows_sys::Win32::UI::WindowsAndMessaging::LoadCursorW(
                ptr::null_mut(),
                windows_sys::Win32::UI::WindowsAndMessaging::IDC_ARROW,
            ),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);

        let mut pr = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(parent, &mut pr);
        let w = scale_dpi(340, dpi);
        let h = scale_dpi(156, dpi);
        let x = pr.left + (pr.right - pr.left - w) / 2;
        let y = pr.top + (pr.bottom - pr.top - h) / 2;

        let font_h = -(scale_dpi_f(13.5, dpi).round() as i32);
        let face = to_wide("Segoe UI");
        let font = CreateFontW(font_h, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let edit_brush = CreateSolidBrush(pal.input_bg.colorref());

        let mut st = Box::new(PromptState {
            title: title.to_string(),
            label: label.to_string(),
            pal,
            dpi,
            edit_hwnd: ptr::null_mut(),
            _font: font,
            edit_brush,
            result: None,
            done: false,
            ok_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            cancel_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            hover_ok: false,
            hover_cancel: false,
        });

        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            to_wide(title).as_ptr(),
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            w,
            h,
            parent,
            ptr::null_mut(),
            hinstance,
            &mut *st as *mut _ as *const _,
        );
        enable_rounded_dark_window(hwnd, pal.dark);

        let edit = CreateWindowExW(
            0,
            to_wide("EDIT").as_ptr(),
            to_wide(initial).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            scale_dpi(22, dpi),
            scale_dpi(68, dpi),
            w - scale_dpi(44, dpi),
            scale_dpi(22, dpi),
            hwnd,
            101 as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(edit, WM_SETFONT, font as usize, 1);
        SendMessageW(edit, 0x00B1 /* EM_SETSEL */, 0, -1);
        st.edit_hwnd = edit;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut *st as *mut _ as isize);

        EnableWindow(parent, 0);
        ShowWindow(hwnd, SW_SHOW);
        windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
        SetFocus(edit);
        InvalidateRect(hwnd, ptr::null(), 0);

        let mut msg: MSG = std::mem::zeroed();
        while !st.done && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN {
                if msg.wParam == VK_ESCAPE as usize {
                    st.done = true;
                    break;
                }
                if msg.wParam == VK_RETURN as usize {
                    st.result = Some(get_hwnd_text(st.edit_hwnd));
                    st.done = true;
                    break;
                }
            }
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        EnableWindow(parent, 1);
        DestroyWindow(hwnd);
        DeleteObject(font);
        DeleteObject(edit_brush);
        SetFocus(parent);
        st.result
    }
}

unsafe extern "system" fn prompt_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if msg == WM_CREATE {
        let cs = lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        return 0;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PromptState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;
    match msg {
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let hdc = wparam as *mut std::ffi::c_void;
            SetTextColor(hdc, st.pal.text.colorref());
            windows_sys::Win32::Graphics::Gdi::SetBkColor(hdc, st.pal.input_bg.colorref());
            st.edit_brush as isize
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let memdc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(memdc, bmp);
            if let Some(gfx) = Gfx::from_hdc(memdc) {
                let s = |v: f32| scale_dpi_f(v, st.dpi);
                gfx.fill_rect(0.0, 0.0, w as f32, h as f32, st.pal.popup_bg, 255);
                gfx.stroke_round_rect(
                    0.5,
                    0.5,
                    w as f32 - 1.0,
                    h as f32 - 1.0,
                    s(8.0),
                    s(8.0),
                    s(8.0),
                    s(8.0),
                    st.pal.popup_border,
                    255,
                    1.0,
                );
                gfx.draw_text(
                    &st.title,
                    s(18.0),
                    s(12.0),
                    w as f32 - s(36.0),
                    s(24.0),
                    "Segoe UI",
                    s(15.0),
                    true,
                    st.pal.text,
                    255,
                    HAlign::Left,
                    false,
                );
                gfx.draw_text(
                    &st.label,
                    s(18.0),
                    s(38.0),
                    w as f32 - s(36.0),
                    s(20.0),
                    "Segoe UI",
                    s(12.0),
                    false,
                    st.pal.text_secondary,
                    255,
                    HAlign::Left,
                    false,
                );
                gfx.fill_round_rect(
                    s(16.0),
                    s(62.0),
                    w as f32 - s(32.0),
                    s(33.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    st.pal.input_bg,
                    255,
                );
                gfx.stroke_round_rect(
                    s(16.5),
                    s(62.5),
                    w as f32 - s(33.0),
                    s(32.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    st.pal.accent,
                    210,
                    1.2,
                );

                let bw = s(86.0);
                let bh = s(32.0);
                let by = h as f32 - bh - s(16.0);
                st.cancel_rect = RectF::new(w as f32 - bw - s(16.0), by, bw, bh);
                st.ok_rect = RectF::new(st.cancel_rect.x - bw - s(10.0), by, bw, bh);

                gfx.fill_round_rect(
                    st.ok_rect.x,
                    st.ok_rect.y,
                    bw,
                    bh,
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    st.pal.accent,
                    if st.hover_ok { 230 } else { 255 },
                );
                gfx.draw_text(
                    "OK",
                    st.ok_rect.x,
                    st.ok_rect.y,
                    bw,
                    bh,
                    "Segoe UI",
                    s(12.5),
                    true,
                    st.pal.accent_fg,
                    255,
                    HAlign::Center,
                    false,
                );

                gfx.fill_round_rect(
                    st.cancel_rect.x,
                    st.cancel_rect.y,
                    bw,
                    bh,
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    if st.hover_cancel {
                        st.pal.popup_hover
                    } else {
                        st.pal.input_bg
                    },
                    255,
                );
                gfx.stroke_round_rect(
                    st.cancel_rect.x + 0.5,
                    st.cancel_rect.y + 0.5,
                    bw - 1.0,
                    bh - 1.0,
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    st.pal.input_border,
                    255,
                    1.0,
                );
                gfx.draw_text(
                    "Cancel",
                    st.cancel_rect.x,
                    st.cancel_rect.y,
                    bw,
                    bh,
                    "Segoe UI",
                    s(12.5),
                    false,
                    st.pal.text,
                    255,
                    HAlign::Center,
                    false,
                );
            }
            BitBlt(hdc, 0, 0, w, h, memdc, 0, 0, SRCCOPY);
            SelectObject(memdc, old);
            DeleteObject(bmp);
            DeleteDC(memdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            let ho = st.ok_rect.contains(x, y);
            let hc = st.cancel_rect.contains(x, y);
            if ho != st.hover_ok || hc != st.hover_cancel {
                st.hover_ok = ho;
                st.hover_cancel = hc;
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            if st.ok_rect.contains(x, y) {
                st.result = Some(get_hwnd_text(st.edit_hwnd));
                st.done = true;
            } else if st.cancel_rect.contains(x, y) {
                st.done = true;
            }
            0
        }
        WM_CLOSE => {
            st.done = true;
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// =========================================================================
// 2. Brave-Style Tab Group Editor Popover (name + 9 colored swatches!)
// =========================================================================

pub enum GroupEditAction {
    Save { name: String, color: GroupColor },
    Ungroup,
    CloseGroup,
    Cancel,
}

struct GroupEditorState {
    pal: Palette,
    dpi: u32,
    edit_hwnd: HWND,
    _font: *mut std::ffi::c_void,
    edit_brush: *mut std::ffi::c_void,
    selected_color: GroupColor,
    swatches: Vec<(GroupColor, RectF)>,
    save_rect: RectF,
    ungroup_rect: RectF,
    close_rect: RectF,
    hover_idx: i32,
    result: GroupEditAction,
    done: bool,
    activated: bool,
    opened_at: u64,
    is_new: bool,
}

pub fn show_group_editor_dialog(
    parent: HWND,
    hinstance: HINSTANCE,
    initial_name: &str,
    initial_color: GroupColor,
    is_new: bool,
    anchor_x: i32,
    anchor_y: i32,
    pal: Palette,
    dpi: u32,
) -> GroupEditAction {
    let class = to_wide("CrunchPad_GroupEditor");
    unsafe {
        let wc = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(group_editor_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: windows_sys::Win32::UI::WindowsAndMessaging::LoadCursorW(
                ptr::null_mut(),
                windows_sys::Win32::UI::WindowsAndMessaging::IDC_ARROW,
            ),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);

        let w = scale_dpi(304, dpi);
        let h = scale_dpi(178, dpi);
        let mut x = anchor_x;
        let mut y = anchor_y;
        // Clamp to parent window right edge
        let mut pr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(parent, &mut pr);
        if x + w > pr.right - 8 {
            x = (pr.right - w - 8).max(pr.left + 8);
        }
        if y + h > pr.bottom - 8 {
            y = (pr.bottom - h - 8).max(pr.top + 8);
        }

        let font_h = -(scale_dpi_f(13.5, dpi).round() as i32);
        let face = to_wide("Segoe UI");
        let font = CreateFontW(font_h, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let edit_brush = CreateSolidBrush(pal.input_bg.colorref());

        let mut st = Box::new(GroupEditorState {
            pal,
            dpi,
            edit_hwnd: ptr::null_mut(),
            _font: font,
            edit_brush,
            selected_color: initial_color,
            swatches: Vec::new(),
            save_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            ungroup_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            close_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            hover_idx: -1,
            result: GroupEditAction::Cancel,
            done: false,
            activated: false,
            opened_at: windows_sys::Win32::System::SystemInformation::GetTickCount64(),
            is_new,
        });

        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            to_wide("Tab Group").as_ptr(),
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            w,
            h,
            parent,
            ptr::null_mut(),
            hinstance,
            &mut *st as *mut _ as *const _,
        );
        enable_rounded_dark_window(hwnd, pal.dark);

        let edit = CreateWindowExW(
            0,
            to_wide("EDIT").as_ptr(),
            to_wide(initial_name).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            scale_dpi(20, dpi),
            scale_dpi(46, dpi),
            w - scale_dpi(40, dpi),
            scale_dpi(22, dpi),
            hwnd,
            102 as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(edit, WM_SETFONT, font as usize, 1);
        SendMessageW(edit, 0x00B1, 0, -1);
        st.edit_hwnd = edit;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut *st as *mut _ as isize);

        ShowWindow(hwnd, SW_SHOW);
        windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
        SetFocus(edit);
        InvalidateRect(hwnd, ptr::null(), 0);

        let mut msg: MSG = std::mem::zeroed();
        while !st.done && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            if is_click_outside(hwnd, st.edit_hwnd, &msg) {
                st.result = GroupEditAction::Cancel;
                st.done = true;
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                break;
            }
            if msg.message == WM_KEYDOWN {
                if msg.wParam == VK_ESCAPE as usize {
                    st.result = GroupEditAction::Cancel;
                    st.done = true;
                    break;
                }
                if msg.wParam == VK_RETURN as usize {
                    st.result = GroupEditAction::Save {
                        name: get_hwnd_text(st.edit_hwnd).trim().to_string(),
                        color: st.selected_color,
                    };
                    st.done = true;
                    break;
                }
            }
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        DestroyWindow(hwnd);
        DeleteObject(font);
        DeleteObject(edit_brush);
        st.result
    }
}

unsafe extern "system" fn group_editor_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if msg == WM_CREATE {
        let cs = lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        return 0;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut GroupEditorState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;
    match msg {
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let hdc = wparam as *mut std::ffi::c_void;
            SetTextColor(hdc, st.pal.text.colorref());
            windows_sys::Win32::Graphics::Gdi::SetBkColor(hdc, st.pal.input_bg.colorref());
            st.edit_brush as isize
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let memdc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(memdc, bmp);
            if let Some(gfx) = Gfx::from_hdc(memdc) {
                let s = |v: f32| scale_dpi_f(v, st.dpi);
                gfx.fill_rect(0.0, 0.0, w as f32, h as f32, st.pal.popup_bg, 255);
                gfx.stroke_round_rect(
                    0.5,
                    0.5,
                    w as f32 - 1.0,
                    h as f32 - 1.0,
                    s(8.0),
                    s(8.0),
                    s(8.0),
                    s(8.0),
                    st.pal.popup_border,
                    255,
                    1.0,
                );
                let title = if st.is_new {
                    "New tab group"
                } else {
                    "Edit tab group"
                };
                gfx.draw_text(
                    title,
                    s(16.0),
                    s(10.0),
                    w as f32 - s(32.0),
                    s(24.0),
                    "Segoe UI",
                    s(13.5),
                    true,
                    st.pal.text,
                    255,
                    HAlign::Left,
                    false,
                );
                gfx.fill_round_rect(
                    s(15.0),
                    s(40.0),
                    w as f32 - s(30.0),
                    s(32.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    st.pal.input_bg,
                    255,
                );
                let (sr, sg, sb) = st.selected_color.rgb(st.pal.dark);
                let btn_lum = 0.299 * (sr as f32) + 0.587 * (sg as f32) + 0.114 * (sb as f32);
                let btn_fg = if btn_lum > 150.0 {
                    Rgb::new(18, 18, 18)
                } else {
                    Rgb::new(255, 255, 255)
                };
                gfx.stroke_round_rect(
                    s(15.5),
                    s(40.5),
                    w as f32 - s(31.0),
                    s(31.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    s(5.0),
                    Rgb::new(sr, sg, sb),
                    240,
                    1.5,
                );

                // 9 Brave color swatches
                st.swatches.clear();
                let colors = GroupColor::all();
                let gap = (w as f32 - s(32.0)) / (colors.len() as f32);
                let cy = s(98.0);
                for (i, &c) in colors.iter().enumerate() {
                    let cx = s(16.0) + gap * (i as f32 + 0.5);
                    let r = s(10.0);
                    let (cr, cg, cb) = c.rgb(st.pal.dark);
                    let col = Rgb::new(cr, cg, cb);
                    if c == st.selected_color {
                        gfx.stroke_circle(cx, cy, r + s(3.0), st.pal.text, 240, s(1.6));
                    }
                    gfx.fill_circle(cx, cy, r, col, 255);
                    st.swatches.push((c, RectF::new(cx - r - 3.0, cy - r - 3.0, (r + 3.0) * 2.0, (r + 3.0) * 2.0)));
                }

                // Divider
                gfx.fill_rect(s(14.0), s(122.0), w as f32 - s(28.0), 1.0, st.pal.popup_sep, 255);

                // Action buttons
                let bh = s(32.0);
                let by = h as f32 - bh - s(14.0);
                if st.is_new {
                    let bw = s(92.0);
                    st.save_rect = RectF::new(w as f32 - bw - s(16.0), by, bw, bh);
                    st.ungroup_rect = RectF::new(0.0, 0.0, 0.0, 0.0);
                    st.close_rect = RectF::new(st.save_rect.x - bw - s(8.0), by, bw, bh);

                    gfx.fill_round_rect(st.save_rect.x, by, bw, bh, s(5.0), s(5.0), s(5.0), s(5.0), Rgb::new(sr, sg, sb), 255);
                    gfx.draw_text("Create", st.save_rect.x, by, bw, bh, "Segoe UI", s(12.2), true, btn_fg, 255, HAlign::Center, false);

                    gfx.fill_round_rect(st.close_rect.x, by, bw, bh, s(5.0), s(5.0), s(5.0), s(5.0), if st.hover_idx == 2 { st.pal.popup_hover } else { st.pal.input_bg }, 255);
                    gfx.stroke_round_rect(st.close_rect.x + 0.5, by + 0.5, bw - 1.0, bh - 1.0, s(5.0), s(5.0), s(5.0), s(5.0), st.pal.input_border, 255, 1.0);
                    gfx.draw_text("Cancel", st.close_rect.x, by, bw, bh, "Segoe UI", s(12.2), false, st.pal.text, 255, HAlign::Center, false);
                } else {
                    let bw_sm = s(84.0);
                    st.ungroup_rect = RectF::new(s(14.0), by, bw_sm, bh);
                    st.close_rect = RectF::new(st.ungroup_rect.x + bw_sm + s(6.0), by, bw_sm + s(6.0), bh);
                    st.save_rect = RectF::new(w as f32 - s(76.0) - s(14.0), by, s(76.0), bh);

                    let draw_sec = |r: RectF, label: &str, hov: bool, danger: bool| {
                        gfx.fill_round_rect(r.x, r.y, r.w, r.h, s(5.0), s(5.0), s(5.0), s(5.0), if hov { st.pal.popup_hover } else { st.pal.input_bg }, 255);
                        gfx.stroke_round_rect(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, s(5.0), s(5.0), s(5.0), s(5.0), st.pal.input_border, 255, 1.0);
                        gfx.draw_text(
                            label,
                            r.x,
                            r.y,
                            r.w,
                            r.h,
                            "Segoe UI",
                            s(11.8),
                            false,
                            if danger { Rgb::new(242, 110, 102) } else { st.pal.text },
                            255,
                            HAlign::Center,
                            false,
                        );
                    };
                    draw_sec(st.ungroup_rect, "Ungroup", st.hover_idx == 1, false);
                    draw_sec(st.close_rect, "Close group", st.hover_idx == 2, true);

                    gfx.fill_round_rect(st.save_rect.x, by, st.save_rect.w, bh, s(5.0), s(5.0), s(5.0), s(5.0), Rgb::new(sr, sg, sb), 255);
                    gfx.draw_text("Save", st.save_rect.x, by, st.save_rect.w, bh, "Segoe UI", s(12.2), true, btn_fg, 255, HAlign::Center, false);
                }
            }
            BitBlt(hdc, 0, 0, w, h, memdc, 0, 0, SRCCOPY);
            SelectObject(memdc, old);
            DeleteObject(bmp);
            DeleteDC(memdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            let nh = if st.save_rect.contains(x, y) {
                0
            } else if st.ungroup_rect.contains(x, y) {
                1
            } else if st.close_rect.contains(x, y) {
                2
            } else {
                -1
            };
            if nh != st.hover_idx {
                st.hover_idx = nh;
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            for &(c, ref r) in &st.swatches {
                if r.contains(x, y) {
                    st.selected_color = c;
                    InvalidateRect(hwnd, ptr::null(), 0);
                    return 0;
                }
            }
            if st.save_rect.contains(x, y) {
                st.result = GroupEditAction::Save {
                    name: get_hwnd_text(st.edit_hwnd).trim().to_string(),
                    color: st.selected_color,
                };
                st.done = true;
            } else if !st.is_new && st.ungroup_rect.contains(x, y) {
                st.result = GroupEditAction::Ungroup;
                st.done = true;
            } else if st.close_rect.contains(x, y) {
                st.result = if st.is_new {
                    GroupEditAction::Cancel
                } else {
                    GroupEditAction::CloseGroup
                };
                st.done = true;
            }
            0
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xFFFF) != 0;
            if active {
                st.activated = true;
            } else if st.activated {
                let elapsed = windows_sys::Win32::System::SystemInformation::GetTickCount64()
                    .saturating_sub(st.opened_at);
                let other = lparam as HWND;
                if elapsed > 120 && other != st.edit_hwnd {
                    st.done = true;
                }
            }
            0
        }
        WM_CLOSE => {
            st.done = true;
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// =========================================================================
// 3. Brave-Style Tab Search / Quick Switcher (Ctrl+Shift+A or '⌄')
// =========================================================================

#[derive(Clone, Copy)]
pub enum TabSearchChoice {
    None,
    SwitchTab(usize),
    ReopenClosed(usize), // index from end (0 = most recent)
}

#[derive(Clone)]
struct SearchRow {
    is_header: bool,
    title: String,
    subtitle: String,
    dot_color: Option<Rgb>,
    dirty: bool,
    pinned: bool,
    locked: bool,
    choice: TabSearchChoice,
}

struct TabSearchState {
    pal: Palette,
    dpi: u32,
    edit_hwnd: HWND,
    _font: *mut std::ffi::c_void,
    edit_brush: *mut std::ffi::c_void,
    all_open: Vec<SearchRow>,
    all_closed: Vec<SearchRow>,
    visible_rows: Vec<SearchRow>,
    row_rects: Vec<(usize, RectF)>,
    selected: usize,
    scroll: usize,
    result: TabSearchChoice,
    done: bool,
    activated: bool,
    opened_at: u64,
}

pub fn show_tab_search_dialog(
    parent: HWND,
    hinstance: HINSTANCE,
    state: &AppState,
    anchor_x: i32,
    anchor_y: i32,
    pal: Palette,
    dpi: u32,
) -> TabSearchChoice {
    let class = to_wide("CrunchPad_TabSearch");
    unsafe {
        let wc = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(tab_search_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: windows_sys::Win32::UI::WindowsAndMessaging::LoadCursorW(
                ptr::null_mut(),
                windows_sys::Win32::UI::WindowsAndMessaging::IDC_ARROW,
            ),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);

        let w = scale_dpi(380, dpi);
        let h = scale_dpi(420, dpi);
        let mut pr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(parent, &mut pr);
        let mut x = anchor_x;
        let y = anchor_y.max(pr.top + 40);
        if x + w > pr.right - 10 {
            x = (pr.right - w - 10).max(pr.left + 10);
        }

        let mut all_open = Vec::new();
        for (idx, doc) in state.docs.iter().enumerate() {
            let group_info = doc.group_id.and_then(|gid| state.find_group(gid));
            let dot_color = group_info.map(|g| {
                let (r, g, b) = g.color.rgb(pal.dark);
                Rgb::new(r, g, b)
            });
            let subtitle = match (group_info, &doc.path) {
                (Some(gr), Some(p)) => format!("{}  •  {}", gr.name, p),
                (Some(gr), None) => format!("Group: {}", gr.name),
                (None, Some(p)) => p.clone(),
                (None, None) => if idx == state.active_idx { "Active tab".to_string() } else { "Unsaved buffer".to_string() },
            };
            all_open.push(SearchRow {
                is_header: false,
                title: doc.display_title(),
                subtitle,
                dot_color,
                dirty: doc.dirty,
                pinned: doc.pinned,
                locked: doc.read_only,
                choice: TabSearchChoice::SwitchTab(idx),
            });
        }

        let mut all_closed = Vec::new();
        for (rev_i, entry) in state.closed_stack.iter().rev().take(20).enumerate() {
            match entry {
                ClosedEntry::Tab(ct) => {
                    let dot_color = ct.group_snapshot.as_ref().map(|g| {
                        let (r, g, b) = g.color.rgb(pal.dark);
                        Rgb::new(r, g, b)
                    });
                    all_closed.push(SearchRow {
                        is_header: false,
                        title: ct.doc.display_title(),
                        subtitle: ct.doc.path.clone().unwrap_or_else(|| "Reopen closed tab".to_string()),
                        dot_color,
                        dirty: ct.doc.dirty,
                        pinned: ct.doc.pinned,
                        locked: ct.doc.read_only,
                        choice: TabSearchChoice::ReopenClosed(rev_i),
                    });
                }
                ClosedEntry::Group { group, tabs } => {
                    let (r, g, b) = group.color.rgb(pal.dark);
                    all_closed.push(SearchRow {
                        is_header: false,
                        title: format!("Group: {} ({} tabs)", group.name, tabs.len()),
                        subtitle: "Reopen closed group".to_string(),
                        dot_color: Some(Rgb::new(r, g, b)),
                        dirty: false,
                        pinned: false,
                        locked: false,
                        choice: TabSearchChoice::ReopenClosed(rev_i),
                    });
                }
            }
        }

        let font_h = -(scale_dpi_f(13.5, dpi).round() as i32);
        let face = to_wide("Segoe UI");
        let font = CreateFontW(font_h, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let edit_brush = CreateSolidBrush(pal.input_bg.colorref());

        let mut st = Box::new(TabSearchState {
            pal,
            dpi,
            edit_hwnd: ptr::null_mut(),
            _font: font,
            edit_brush,
            all_open,
            all_closed,
            visible_rows: Vec::new(),
            row_rects: Vec::new(),
            selected: 0,
            scroll: 0,
            result: TabSearchChoice::None,
            done: false,
            activated: false,
            opened_at: windows_sys::Win32::System::SystemInformation::GetTickCount64(),
        });
        rebuild_search_rows(&mut st, "");

        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            to_wide("Search tabs").as_ptr(),
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            w,
            h,
            parent,
            ptr::null_mut(),
            hinstance,
            &mut *st as *mut _ as *const _,
        );
        enable_rounded_dark_window(hwnd, pal.dark);

        let edit = CreateWindowExW(
            0,
            to_wide("EDIT").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            scale_dpi(38, dpi),
            scale_dpi(18, dpi),
            w - scale_dpi(58, dpi),
            scale_dpi(22, dpi),
            hwnd,
            103 as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(edit, WM_SETFONT, font as usize, 1);
        st.edit_hwnd = edit;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut *st as *mut _ as isize);

        ShowWindow(hwnd, SW_SHOW);
        windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
        SetFocus(edit);
        InvalidateRect(hwnd, ptr::null(), 0);

        let mut msg: MSG = std::mem::zeroed();
        while !st.done && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            if is_click_outside(hwnd, st.edit_hwnd, &msg) {
                st.done = true;
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                break;
            }
            if msg.message == WM_KEYDOWN {
                if msg.wParam == VK_ESCAPE as usize {
                    st.done = true;
                    break;
                }
                if msg.wParam == VK_RETURN as usize {
                    if let Some(row) = st.visible_rows.get(st.selected) {
                        if !row.is_header {
                            st.result = clone_choice(&row.choice);
                        }
                    }
                    st.done = true;
                    break;
                }
                if msg.wParam == VK_DOWN as usize {
                    move_selection(&mut st, 1);
                    InvalidateRect(hwnd, ptr::null(), 0);
                    continue;
                }
                if msg.wParam == VK_UP as usize {
                    move_selection(&mut st, -1);
                    InvalidateRect(hwnd, ptr::null(), 0);
                    continue;
                }
            }
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if msg.message == WM_CHAR || (msg.message == WM_KEYDOWN && msg.wParam == 0x08) {
                let q = get_hwnd_text(st.edit_hwnd);
                rebuild_search_rows(&mut st, &q);
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }

        DestroyWindow(hwnd);
        DeleteObject(font);
        DeleteObject(edit_brush);
        st.result
    }
}

fn clone_choice(c: &TabSearchChoice) -> TabSearchChoice {
    match *c {
        TabSearchChoice::None => TabSearchChoice::None,
        TabSearchChoice::SwitchTab(i) => TabSearchChoice::SwitchTab(i),
        TabSearchChoice::ReopenClosed(i) => TabSearchChoice::ReopenClosed(i),
    }
}

fn rebuild_search_rows(st: &mut TabSearchState, query: &str) {
    let q = query.trim().to_lowercase();
    let matches = |r: &SearchRow| {
        q.is_empty()
            || r.title.to_lowercase().contains(&q)
            || r.subtitle.to_lowercase().contains(&q)
    };
    st.visible_rows.clear();
    let open: Vec<SearchRow> = st.all_open.iter().filter(|r| matches(r)).cloned().collect();
    if !open.is_empty() {
        st.visible_rows.push(SearchRow {
            is_header: true,
            title: format!("Open tabs ({})", open.len()),
            subtitle: String::new(),
            dot_color: None,
            dirty: false,
            pinned: false,
            locked: false,
            choice: TabSearchChoice::None,
        });
        st.visible_rows.extend(open);
    }
    let closed: Vec<SearchRow> = st.all_closed.iter().filter(|r| matches(r)).cloned().collect();
    if !closed.is_empty() {
        st.visible_rows.push(SearchRow {
            is_header: true,
            title: format!("Recently closed ({})", closed.len()),
            subtitle: String::new(),
            dot_color: None,
            dirty: false,
            pinned: false,
            locked: false,
            choice: TabSearchChoice::None,
        });
        st.visible_rows.extend(closed);
    }
    st.scroll = 0;
    st.selected = st
        .visible_rows
        .iter()
        .position(|r| !r.is_header)
        .unwrap_or(0);
}

fn move_selection(st: &mut TabSearchState, dir: i32) {
    let len = st.visible_rows.len();
    if len == 0 {
        return;
    }
    let mut cur = st.selected as i32;
    for _ in 0..len {
        cur = (cur + dir).clamp(0, len as i32 - 1);
        if !st.visible_rows[cur as usize].is_header {
            st.selected = cur as usize;
            break;
        }
    }
    if st.selected < st.scroll {
        st.scroll = st.selected;
    } else if st.selected >= st.scroll + 8 {
        st.scroll = st.selected - 7;
    }
}

unsafe extern "system" fn tab_search_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if msg == WM_CREATE {
        let cs = lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        return 0;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TabSearchState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;
    match msg {
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let hdc = wparam as *mut std::ffi::c_void;
            SetTextColor(hdc, st.pal.text.colorref());
            windows_sys::Win32::Graphics::Gdi::SetBkColor(hdc, st.pal.input_bg.colorref());
            st.edit_brush as isize
        }
        WM_COMMAND => {
            let notif = (wparam >> 16) & 0xFFFF;
            if notif == 0x0300 /* EN_CHANGE */ {
                let q = get_hwnd_text(st.edit_hwnd);
                rebuild_search_rows(st, &q);
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as i16) as i32;
            if delta < 0 && st.scroll + 1 < st.visible_rows.len() {
                st.scroll += 1;
            } else if delta > 0 && st.scroll > 0 {
                st.scroll -= 1;
            }
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let memdc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(memdc, bmp);
            if let Some(gfx) = Gfx::from_hdc(memdc) {
                let s = |v: f32| scale_dpi_f(v, st.dpi);
                gfx.fill_rect(0.0, 0.0, w as f32, h as f32, st.pal.popup_bg, 255);
                gfx.stroke_round_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, s(8.0), s(8.0), s(8.0), s(8.0), st.pal.popup_border, 255, 1.0);

                // Search input shell
                gfx.fill_round_rect(s(12.0), s(12.0), w as f32 - s(24.0), s(34.0), s(6.0), s(6.0), s(6.0), s(6.0), st.pal.input_bg, 255);
                gfx.stroke_round_rect(s(12.5), s(12.5), w as f32 - s(25.0), s(33.0), s(6.0), s(6.0), s(6.0), s(6.0), st.pal.input_border, 255, 1.0);
                gfx.icon_search(s(25.0), s(29.0), s(5.5), st.pal.text_secondary, s(1.3));

                let mut y = s(54.0);
                st.row_rects.clear();
                for idx in st.scroll..st.visible_rows.len() {
                    let row = &st.visible_rows[idx];
                    if row.is_header {
                        if y + s(24.0) > h as f32 - s(8.0) {
                            break;
                        }
                        gfx.draw_text(
                            &row.title,
                            s(16.0),
                            y,
                            w as f32 - s(32.0),
                            s(22.0),
                            "Segoe UI",
                            s(11.0),
                            true,
                            st.pal.text_secondary,
                            235,
                            HAlign::Left,
                            false,
                        );
                        y += s(24.0);
                    } else {
                        let rh = s(42.0);
                        if y + rh > h as f32 - s(8.0) {
                            break;
                        }
                        let r = RectF::new(s(8.0), y, w as f32 - s(16.0), rh);
                        if idx == st.selected {
                            gfx.fill_round_rect(r.x, r.y, r.w, r.h, s(6.0), s(6.0), s(6.0), s(6.0), st.pal.popup_hover, 255);
                        }
                        let mut tx = r.x + s(12.0);
                        if let Some(dc) = row.dot_color {
                            gfx.fill_circle(tx + s(3.0), r.y + r.h * 0.5, s(4.2), dc, 255);
                            tx += s(14.0);
                        } else if row.pinned {
                            gfx.icon_pin(tx + s(4.0), r.y + r.h * 0.5, s(5.2), st.pal.accent, s(1.2));
                            tx += s(14.0);
                        } else {
                            gfx.icon_doc(tx + s(4.0), r.y + r.h * 0.5, s(5.8), st.pal.text_secondary, s(1.1));
                            tx += s(16.0);
                        }
                        let title_w = (r.x + r.w - s(24.0) - tx).max(40.0);
                        gfx.draw_text(
                            &row.title,
                            tx,
                            r.y + s(4.0),
                            title_w,
                            s(18.0),
                            "Segoe UI",
                            s(12.5),
                            idx == st.selected,
                            st.pal.text,
                            255,
                            HAlign::Left,
                            true,
                        );
                        gfx.draw_text(
                            &row.subtitle,
                            tx,
                            r.y + s(21.0),
                            title_w,
                            s(16.0),
                            "Segoe UI",
                            s(10.5),
                            false,
                            st.pal.text_secondary,
                            220,
                            HAlign::Left,
                            true,
                        );
                        if row.dirty {
                            gfx.fill_circle(r.x + r.w - s(14.0), r.y + r.h * 0.5, s(3.2), st.pal.accent, 255);
                        } else if row.locked {
                            gfx.icon_lock(r.x + r.w - s(14.0), r.y + r.h * 0.5, s(4.5), st.pal.text_secondary, s(1.1));
                        }
                        st.row_rects.push((idx, r));
                        y += rh + s(1.0);
                    }
                }
                if st.visible_rows.is_empty() {
                    gfx.draw_text(
                        "No matching tabs",
                        s(16.0),
                        s(90.0),
                        w as f32 - s(32.0),
                        s(28.0),
                        "Segoe UI",
                        s(12.5),
                        false,
                        st.pal.text_secondary,
                        255,
                        HAlign::Center,
                        false,
                    );
                }
            }
            BitBlt(hdc, 0, 0, w, h, memdc, 0, 0, SRCCOPY);
            SelectObject(memdc, old);
            DeleteObject(bmp);
            DeleteDC(memdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            for &(idx, ref r) in &st.row_rects {
                if r.contains(x, y) && st.selected != idx {
                    st.selected = idx;
                    InvalidateRect(hwnd, ptr::null(), 0);
                    break;
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            for &(idx, ref r) in &st.row_rects {
                if r.contains(x, y) {
                    st.result = clone_choice(&st.visible_rows[idx].choice);
                    st.done = true;
                    return 0;
                }
            }
            0
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xFFFF) != 0;
            if active {
                st.activated = true;
            } else if st.activated {
                let elapsed = windows_sys::Win32::System::SystemInformation::GetTickCount64()
                    .saturating_sub(st.opened_at);
                let other = lparam as HWND;
                if elapsed > 120 && other != st.edit_hwnd {
                    st.done = true;
                }
            }
            0
        }
        WM_CLOSE => {
            st.done = true;
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// =========================================================================
// 4. Windows 11-style Settings Modal
// =========================================================================

#[allow(dead_code)]
struct SettingsState {
    settings: Settings,
    pal: Palette,
    dpi: u32,
    rects: Vec<(u32, RectF)>,
    hover: u32,
    done: bool,
    open_font: bool,
    parent: HWND,
}

#[allow(dead_code)]
pub fn show_settings_dialog(
    parent: HWND,
    hinstance: HINSTANCE,
    settings: &mut Settings,
    dpi: u32,
) {
    let class = to_wide("CrunchPad_Settings");
    let pal = Palette::from_mode(settings.theme);
    unsafe {
        let wc = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(settings_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: windows_sys::Win32::UI::WindowsAndMessaging::LoadCursorW(
                ptr::null_mut(),
                windows_sys::Win32::UI::WindowsAndMessaging::IDC_ARROW,
            ),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);

        let mut pr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(parent, &mut pr);
        let w = scale_dpi(460, dpi);
        let h = scale_dpi(490, dpi);
        let x = pr.left + (pr.right - pr.left - w) / 2;
        let y = pr.top + (pr.bottom - pr.top - h) / 2;

        let mut st = Box::new(SettingsState {
            settings: settings.clone(),
            pal,
            dpi,
            rects: Vec::new(),
            hover: 0,
            done: false,
            open_font: false,
            parent,
        });

        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            to_wide("Settings").as_ptr(),
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            w,
            h,
            parent,
            ptr::null_mut(),
            hinstance,
            &mut *st as *mut _ as *const _,
        );
        enable_rounded_dark_window(hwnd, pal.dark);
        EnableWindow(parent, 0);
        ShowWindow(hwnd, SW_SHOW);
        InvalidateRect(hwnd, ptr::null(), 0);

        let mut msg: MSG = std::mem::zeroed();
        while !st.done && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE as usize {
                st.done = true;
                break;
            }
            if st.open_font {
                st.open_font = false;
                choose_font_dialog(hwnd, &mut st.settings);
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        *settings = st.settings.clone();
        EnableWindow(parent, 1);
        DestroyWindow(hwnd);
        SetFocus(parent);
    }
}

#[allow(dead_code)]
unsafe extern "system" fn settings_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if msg == WM_CREATE {
        let cs = lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        return 0;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let memdc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(memdc, bmp);
            if let Some(gfx) = Gfx::from_hdc(memdc) {
                let s = |v: f32| scale_dpi_f(v, st.dpi);
                gfx.fill_rect(0.0, 0.0, w as f32, h as f32, st.pal.popup_bg, 255);
                gfx.stroke_round_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, s(8.0), s(8.0), s(8.0), s(8.0), st.pal.popup_border, 255, 1.0);

                gfx.draw_text("Settings", s(22.0), s(14.0), s(200.0), s(30.0), "Segoe UI", s(20.0), true, st.pal.text, 255, HAlign::Left, false);

                st.rects.clear();
                let close_r = RectF::new(w as f32 - s(46.0), s(14.0), s(32.0), s(32.0));
                if st.hover == 99 {
                    gfx.fill_round_rect(close_r.x, close_r.y, close_r.w, close_r.h, s(6.0), s(6.0), s(6.0), s(6.0), st.pal.popup_hover, 255);
                }
                gfx.icon_close(close_r.x + close_r.w * 0.5, close_r.y + close_r.h * 0.5, s(5.0), st.pal.text_secondary, s(1.3));
                st.rects.push((99, close_r));

                let mut y = s(58.0);
                let row_w = w as f32 - s(44.0);
                let draw_card_row = |id: u32, y: f32, title: &str, subtitle: &str, right_val: &str, toggle: Option<bool>, rects: &mut Vec<(u32, RectF)>| {
                    let rh = s(52.0);
                    let r = RectF::new(s(22.0), y, row_w, rh);
                    gfx.fill_round_rect(r.x, r.y, r.w, r.h, s(6.0), s(6.0), s(6.0), s(6.0), if st.hover == id { st.pal.popup_hover } else { st.pal.input_bg }, 255);
                    gfx.stroke_round_rect(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, s(6.0), s(6.0), s(6.0), s(6.0), st.pal.border, 220, 1.0);
                    gfx.draw_text(title, r.x + s(14.0), r.y + s(8.0), r.w - s(130.0), s(18.0), "Segoe UI", s(13.0), true, st.pal.text, 255, HAlign::Left, false);
                    gfx.draw_text(subtitle, r.x + s(14.0), r.y + s(27.0), r.w - s(130.0), s(16.0), "Segoe UI", s(11.0), false, st.pal.text_secondary, 230, HAlign::Left, false);
                    if let Some(on) = toggle {
                        let tw = s(38.0);
                        let th = s(20.0);
                        let tx = r.x + r.w - tw - s(14.0);
                        let ty = r.y + (r.h - th) * 0.5;
                        if on {
                            gfx.fill_round_rect(tx, ty, tw, th, th * 0.5, th * 0.5, th * 0.5, th * 0.5, st.pal.accent, 255);
                            gfx.fill_circle(tx + tw - s(10.0), ty + th * 0.5, s(6.2), st.pal.accent_fg, 255);
                        } else {
                            gfx.stroke_round_rect(tx + 0.5, ty + 0.5, tw - 1.0, th - 1.0, th * 0.5, th * 0.5, th * 0.5, th * 0.5, st.pal.text_secondary, 255, 1.2);
                            gfx.fill_circle(tx + s(10.0), ty + th * 0.5, s(5.6), st.pal.text_secondary, 255);
                        }
                    } else {
                        gfx.draw_text(right_val, r.x + r.w - s(148.0), r.y, s(134.0), r.h, "Segoe UI", s(11.8), false, st.pal.accent, 255, HAlign::Right, true);
                    }
                    rects.push((id, r));
                    rh + s(8.0)
                };

                y += draw_card_row(1, y, "App theme", "Click to cycle System / Light / Dark", st.settings.theme.display_name(), None, &mut st.rects);
                let font_desc = format!("{}, {}pt", st.settings.font_name, st.settings.font_size);
                y += draw_card_row(2, y, "Font", "Editor typeface and default size", &font_desc, None, &mut st.rects);
                y += draw_card_row(3, y, "Word wrap", "Wrap long lines by default in new tabs", "", Some(st.settings.word_wrap_default), &mut st.rects);
                y += draw_card_row(4, y, "Restore session", "Reopen tabs, groups, and unsaved notes", "", Some(st.settings.restore_session), &mut st.rects);
                y += draw_card_row(5, y, "Line numbers", "Show line number gutter on the left", "", Some(st.settings.show_line_numbers), &mut st.rects);
                y += draw_card_row(6, y, "Always on top", "Keep CrunchPad above other windows", "", Some(st.settings.always_on_top), &mut st.rects);

                // Shortcuts hint card
                gfx.draw_text("Tab shortcuts:  Ctrl+Shift+T Reopen  •  Ctrl+Shift+D Duplicate  •  Ctrl+Shift+A Search  •  Ctrl+Alt+P Pin  •  Ctrl+Alt+G Group", s(22.0), y + s(4.0), row_w, s(32.0), "Segoe UI", s(10.5), false, st.pal.text_secondary, 220, HAlign::Left, false);
            }
            BitBlt(hdc, 0, 0, w, h, memdc, 0, 0, SRCCOPY);
            SelectObject(memdc, old);
            DeleteObject(bmp);
            DeleteDC(memdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            let nh = st.rects.iter().find(|(_, r)| r.contains(x, y)).map(|(id, _)| *id).unwrap_or(0);
            if nh != st.hover {
                st.hover = nh;
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            let hit = st.rects.iter().find(|(_, r)| r.contains(x, y)).map(|(id, _)| *id).unwrap_or(0);
            match hit {
                1 => {
                    st.settings.theme = match st.settings.theme {
                        ThemeMode::System => ThemeMode::Light,
                        ThemeMode::Light => ThemeMode::Dark,
                        ThemeMode::Dark => ThemeMode::System,
                    };
                    st.pal = Palette::from_mode(st.settings.theme);
                    enable_rounded_dark_window(hwnd, st.pal.dark);
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                2 => {
                    st.open_font = true;
                    // Post noop so loop immediately checks open_font
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hwnd, 0, 0, 0);
                }
                3 => {
                    st.settings.word_wrap_default = !st.settings.word_wrap_default;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                4 => {
                    st.settings.restore_session = !st.settings.restore_session;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                5 => {
                    st.settings.show_line_numbers = !st.settings.show_line_numbers;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                6 => {
                    st.settings.always_on_top = !st.settings.always_on_top;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                99 => st.done = true,
                _ => {}
            }
            let _ = st.parent;
            0
        }
        WM_CLOSE => {
            st.done = true;
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn get_hwnd_text(hwnd: HWND) -> String {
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

// Keep unused imports silenced safely if needed
#[allow(dead_code)]
fn _is_key_down(vk: i32) -> bool {
    unsafe { (GetKeyState(vk) as u16) & 0x8000 != 0 }
}

// =========================================================================
// 5. Interactive Table Grid Picker (up to 8x6, Word/Notepad style!)
// =========================================================================

struct TablePickerState {
    pal: Palette,
    dpi: u32,
    hover_r: usize,
    hover_c: usize,
    selected: Option<(usize, usize)>,
    md_btn: RectF,
    hover_md: bool,
    insert_md: bool,
    done: bool,
    activated: bool,
    opened_at: u64,
}

pub enum TablePickerChoice {
    None,
    Rtf(usize, usize),
    Markdown(usize, usize),
}

pub fn show_table_picker(
    parent: HWND,
    hinstance: HINSTANCE,
    anchor_x: i32,
    anchor_y: i32,
    pal: Palette,
    dpi: u32,
) -> TablePickerChoice {
    let class = to_wide("CrunchPad_TablePicker");
    unsafe {
        let wc = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(table_picker_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: windows_sys::Win32::UI::WindowsAndMessaging::LoadCursorW(
                ptr::null_mut(),
                windows_sys::Win32::UI::WindowsAndMessaging::IDC_ARROW,
            ),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);

        let w = scale_dpi(228, dpi);
        let h = scale_dpi(222, dpi);
        let mut pr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(parent, &mut pr);
        let x = anchor_x.min(pr.right - w - 8).max(pr.left + 8);
        let y = anchor_y.min(pr.bottom - h - 8).max(pr.top + 8);

        let mut st = Box::new(TablePickerState {
            pal,
            dpi,
            hover_r: 3,
            hover_c: 3,
            selected: None,
            md_btn: RectF::new(0.0, 0.0, 0.0, 0.0),
            hover_md: false,
            insert_md: false,
            done: false,
            activated: false,
            opened_at: windows_sys::Win32::System::SystemInformation::GetTickCount64(),
        });

        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            to_wide("Insert Table").as_ptr(),
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            w,
            h,
            parent,
            ptr::null_mut(),
            hinstance,
            &mut *st as *mut _ as *const _,
        );
        enable_rounded_dark_window(hwnd, pal.dark);
        ShowWindow(hwnd, SW_SHOW);
        windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, ptr::null(), 0);

        let mut msg: MSG = std::mem::zeroed();
        while !st.done && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            if is_click_outside(hwnd, ptr::null_mut(), &msg) {
                st.done = true;
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                break;
            }
            if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE as usize {
                st.done = true;
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        DestroyWindow(hwnd);
        match (st.selected, st.insert_md) {
            (Some((r, c)), true) => TablePickerChoice::Markdown(r, c),
            (Some((r, c)), false) => TablePickerChoice::Rtf(r, c),
            _ => TablePickerChoice::None,
        }
    }
}

unsafe extern "system" fn table_picker_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if msg == WM_CREATE {
        let cs = lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        return 0;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TablePickerState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;
    let s = |v: f32| scale_dpi_f(v, st.dpi);
    let cols = 8usize;
    let rows = 6usize;
    let cell = s(20.0);
    let cgap = s(4.0);
    let gx = s(18.0);
    let gy = s(36.0);

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let memdc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(memdc, bmp);
            if let Some(gfx) = Gfx::from_hdc(memdc) {
                gfx.fill_rect(0.0, 0.0, w as f32, h as f32, st.pal.popup_bg, 255);
                gfx.stroke_round_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, s(8.0), s(8.0), s(8.0), s(8.0), st.pal.popup_border, 255, 1.0);
                let hdr = format!("Insert table  ({} × {})", st.hover_c, st.hover_r);
                gfx.draw_text(&hdr, s(14.0), s(8.0), w as f32 - s(28.0), s(22.0), "Segoe UI", s(12.0), true, st.pal.text, 255, HAlign::Left, false);

                for r in 0..rows {
                    for c in 0..cols {
                        let x = gx + c as f32 * (cell + cgap);
                        let y = gy + r as f32 * (cell + cgap);
                        let active = r < st.hover_r && c < st.hover_c;
                        if active {
                            gfx.fill_round_rect(x, y, cell, cell, s(3.0), s(3.0), s(3.0), s(3.0), st.pal.accent, 85);
                            gfx.stroke_round_rect(x + 0.5, y + 0.5, cell - 1.0, cell - 1.0, s(3.0), s(3.0), s(3.0), s(3.0), st.pal.accent, 255, 1.2);
                        } else {
                            gfx.fill_round_rect(x, y, cell, cell, s(3.0), s(3.0), s(3.0), s(3.0), st.pal.input_bg, 255);
                            gfx.stroke_round_rect(x + 0.5, y + 0.5, cell - 1.0, cell - 1.0, s(3.0), s(3.0), s(3.0), s(3.0), st.pal.input_border, 190, 1.0);
                        }
                    }
                }

                st.md_btn = RectF::new(s(14.0), h as f32 - s(38.0), w as f32 - s(28.0), s(28.0));
                gfx.fill_round_rect(st.md_btn.x, st.md_btn.y, st.md_btn.w, st.md_btn.h, s(5.0), s(5.0), s(5.0), s(5.0), if st.hover_md { st.pal.popup_hover } else { st.pal.input_bg }, 255);
                gfx.stroke_round_rect(st.md_btn.x + 0.5, st.md_btn.y + 0.5, st.md_btn.w - 1.0, st.md_btn.h - 1.0, s(5.0), s(5.0), s(5.0), s(5.0), st.pal.input_border, 220, 1.0);
                gfx.draw_text("Insert Markdown table", st.md_btn.x, st.md_btn.y, st.md_btn.w, st.md_btn.h, "Segoe UI", s(11.2), false, st.pal.text, 255, HAlign::Center, false);
            }
            BitBlt(hdc, 0, 0, w, h, memdc, 0, 0, SRCCOPY);
            SelectObject(memdc, old);
            DeleteObject(bmp);
            DeleteDC(memdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            let hm = st.md_btn.contains(x, y);
            let mut changed = hm != st.hover_md;
            st.hover_md = hm;
            if x >= gx && y >= gy {
                let c = (((x - gx) / (cell + cgap)) as usize + 1).clamp(1, cols);
                let r = (((y - gy) / (cell + cgap)) as usize + 1).clamp(1, rows);
                if y < gy + rows as f32 * (cell + cgap) && (c != st.hover_c || r != st.hover_r) {
                    st.hover_c = c;
                    st.hover_r = r;
                    changed = true;
                }
            }
            if changed {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            if st.md_btn.contains(x, y) {
                st.selected = Some((st.hover_r.max(2), st.hover_c.max(2)));
                st.insert_md = true;
                st.done = true;
            } else if x >= gx && y >= gy && y < gy + rows as f32 * (cell + cgap) {
                st.selected = Some((st.hover_r, st.hover_c));
                st.insert_md = false;
                st.done = true;
            } else {
                st.done = true;
            }
            0
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xFFFF) != 0;
            if active {
                st.activated = true;
            } else if st.activated {
                let elapsed = windows_sys::Win32::System::SystemInformation::GetTickCount64()
                    .saturating_sub(st.opened_at);
                if elapsed > 120 {
                    st.done = true;
                }
            }
            0
        }
        WM_CLOSE => {
            st.done = true;
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
