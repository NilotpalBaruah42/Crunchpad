use crate::commands::*;
use crate::dialogs::{
    choose_font_dialog, open_file_dialog, print_text, prompt_save_changes, save_file_dialog,
    show_group_editor_dialog, show_tab_search_dialog, show_table_picker, show_text_prompt,
    GroupEditAction, SavePromptResult, TabSearchChoice, TablePickerChoice,
};
use crate::editor::{highlight_palette, highlight_swatch_bright, Editor, FormatState};
use crate::encoding::{count_lines, decode_bytes, decode_with_encoding, encode_text, Encoding, LineEnding};
use crate::find_bar::{FindBar, FindHit, ID_FIND_EDIT, ID_REPLACE_EDIT};
use crate::gfx::{Gfx, HAlign};
use crate::popup_menu::{menubar_height, show_popup_menu, statusbar_height, MenuItemSpec};
use crate::settings_page::{SettingsAction, SettingsPage};
use crate::state::{AppState, ClosedEntry, ClosedTab, Document, GroupColor, OpenFilesMode, Settings, ThemeMode};
use crate::tab_bar::{
    compute_drop_target, compute_layout, draw_title_bar, hit_test, titlebar_height, DragState,
    HitTarget, HoverState, RectF, TitleBarLayout,
};
use crate::theme::{
    apply_uxtheme_dark_mode, scale_dpi, scale_dpi_f, to_wide, Palette, Rgb,
};
use crate::tooltip::TooltipPopup;
use std::fs;
use std::path::Path;
use std::ptr;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateSolidBrush, DeleteDC, DeleteObject, EndPaint, FillRect, InvalidateRect, SelectObject,
    SetBkColor, SetTextColor, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL, VK_ESCAPE, VK_MENU, VK_SHIFT, VK_TAB,
};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, ShellExecuteW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, IsZoomed, KillTimer, LoadCursorW,
    LoadIconW, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, CREATESTRUCTW, CS_DBLCLKS,
    CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION,
    HTCLIENT, HTCLOSE, HTLEFT, HTMAXBUTTON, HTMINBUTTON, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDC_HAND, MB_ICONINFORMATION, MB_OK, SM_CXFRAME,
    SM_CXPADDEDBORDER, SM_CYFRAME, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, WM_ACTIVATE, WM_CLOSE,
    WM_COMMAND, WM_CREATE, WM_CTLCOLOREDIT, WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND,
    WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NOTIFY, WM_PAINT, WM_RBUTTONUP,
    WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WNDCLASSW, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW,
};

const ID_EDITOR: usize = 6001;
const TIMER_AUTOSAVE: usize = 1;
const TIMER_ANIM: usize = 2;
const EN_CHANGE: usize = 0x0300;
const EN_SELCHANGE_CODE: u32 = 0x0702;

const MENU_ITEMS: [&str; 3] = ["File", "Edit", "View"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuBarHit {
    None,
    Menu(usize),
    Settings,
    Fmt(FmtBtn),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmtBtn {
    Heading,
    List,
    Bold,
    Italic,
    Strike,
    Link,
    Table,
    Highlight,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusHit {
    None,
    LineCol,
    Zoom,
    LineEnding,
    Encoding,
}

pub struct AppWindow {
    pub hwnd: HWND,
    pub hinstance: HINSTANCE,
    pub state: AppState,
    pub pal: Palette,
    pub dpi: u32,
    pub editor: Editor,
    pub find_bar: FindBar,
    pub settings_page: SettingsPage,
    pub in_settings: bool,
    pub fmt_state: FormatState,
    pub fmt_rects: Vec<(FmtBtn, RectF)>,
    pub tab_layout: TitleBarLayout,
    pub tab_scroll: f32,
    pub tab_scroll_target: f32,
    pub anim_running: bool,
    pub hover: HoverState,
    pub pressed_caption: Option<HitTarget>,
    pub drag: Option<DragState>,
    pub menu_rects: [RectF; 3],
    pub gear_rect: RectF,
    pub menu_hover: MenuBarHit,
    pub status_rects: [RectF; 4],
    pub status_hover: StatusHit,
    pub status_flash: Option<String>,
    pub window_active: bool,
    pub tracking_mouse: bool,
    pub input_brush: *mut std::ffi::c_void,
    pub last_dirty_save: bool,
    pub tooltip_text: String,
    pub tooltip_rect: RectF,
    pub show_tooltip: bool,
    pub tooltip: TooltipPopup,
    pub popup_open: bool,
}

pub fn create_main_window(hinstance: HINSTANCE, initial_files: Vec<String>) -> HWND {
    let class_name = to_wide("CrunchPad_MainWindow");
    unsafe {
        let icon = LoadIconW(hinstance, 1usize as *const u16);
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(main_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: icon,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let mut state = AppState::load_session().unwrap_or_else(AppState::new);
        let pal = Palette::from_mode_accent(state.settings.theme, state.settings.accent);
        apply_uxtheme_dark_mode(pal.dark);

        let (x, y, w, h, maximized) = if let Some(ref b) = state.settings.window_bounds {
            if b.x > -10000 && b.y > -10000 && b.width >= 400 && b.height >= 260 {
                (b.x, b.y, b.width.max(560), b.height.max(380), b.maximized)
            } else {
                (150, 100, 1120, 720, false)
            }
        } else {
            (150, 100, 1120, 720, false)
        };

        for f in &initial_files {
            if Path::new(f).exists() {
                if let Ok(bytes) = fs::read(f) {
                    let (text, enc, eol) = decode_bytes(&bytes);
                    let id = state.alloc_id();
                    let name = Path::new(f)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Untitled")
                        .to_string();
                    let rtf = if f.to_lowercase().ends_with(".rtf") {
                        Some(String::from_utf8_lossy(&bytes).into_owned())
                    } else {
                        None
                    };
                    state.docs.push(Document {
                        id,
                        title: name,
                        path: Some(f.clone()),
                        text,
                        rtf,
                        encoding: enc,
                        line_ending: eol,
                        word_wrap: state.settings.word_wrap_default,
                        dirty: false,
                        pinned: false,
                        read_only: false,
                        group_id: None,
                        sel_start: 0,
                        sel_end: 0,
                        scroll_line: 0,
                    });
                    state.active_idx = state.docs.len() - 1;
                    state.add_recent_file(f);
                }
            }
        }

        let init_data = Box::new((hinstance, state, pal));
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            to_wide("CrunchPad").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            Box::into_raw(init_data) as *const _,
        );

        ShowWindow(hwnd, if maximized { SW_MAXIMIZE } else { SW_SHOW });
        hwnd
    }
}

unsafe extern "system" fn main_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if msg == WM_CREATE {
        let cs = lparam as *const CREATESTRUCTW;
        let init_ptr = (*cs).lpCreateParams as *mut (HINSTANCE, AppState, Palette);
        let (hinstance, state, pal) = *Box::from_raw(init_ptr);

        let dpi = GetDpiForWindow(hwnd).max(96);
        let editor = Editor::create(hwnd, hinstance, ID_EDITOR, editor_subclass_proc);
        let mut find_bar = FindBar::create(hwnd, hinstance);
        find_bar.update_font(dpi);
        find_bar.orig_find_proc = SetWindowLongPtrW(
            find_bar.find_hwnd,
            windows_sys::Win32::UI::WindowsAndMessaging::GWLP_WNDPROC,
            find_edit_subclass_proc as *const () as isize,
        );
        find_bar.orig_replace_proc = SetWindowLongPtrW(
            find_bar.replace_hwnd,
            windows_sys::Win32::UI::WindowsAndMessaging::GWLP_WNDPROC,
            find_edit_subclass_proc as *const () as isize,
        );
        let input_brush = CreateSolidBrush(pal.input_bg.colorref());
        let tab_layout = compute_layout(&state, 1000, dpi, 0.0, None);
        let settings_page = SettingsPage::new(&state.settings);
        let tooltip = TooltipPopup::create(hwnd, hinstance, pal, dpi);

        let app = Box::new(AppWindow {
            hwnd,
            hinstance,
            state,
            pal,
            dpi,
            editor,
            find_bar,
            settings_page,
            in_settings: false,
            fmt_state: FormatState::default(),
            fmt_rects: Vec::new(),
            tab_layout,
            tab_scroll: 0.0,
            tab_scroll_target: 0.0,
            anim_running: false,
            hover: HoverState::default(),
            pressed_caption: None,
            drag: None,
            menu_rects: [RectF::new(0.0, 0.0, 0.0, 0.0); 3],
            gear_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            menu_hover: MenuBarHit::None,
            status_rects: [RectF::new(0.0, 0.0, 0.0, 0.0); 4],
            status_hover: StatusHit::None,
            status_flash: None,
            window_active: true,
            tracking_mouse: false,
            input_brush,
            last_dirty_save: false,
            tooltip_text: String::new(),
            tooltip_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            show_tooltip: false,
            tooltip,
            popup_open: false,
        });

        // CRITICAL: Publish AppWindow pointer FIRST before sending any messages to child controls!
        let app_ptr = Box::into_raw(app);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, app_ptr as isize);

        let app_ref = &mut *app_ptr;
        app_ref.apply_dwm_frame();
        app_ref
            .editor
            .apply_theme_and_font(&app_ref.pal, &app_ref.state.settings, app_ref.dpi);
        app_ref.load_active_doc_into_editor();
        app_ref.apply_always_on_top();
        DragAcceptFiles(hwnd, 1);
        DragAcceptFiles(app_ref.editor.hwnd, 1);
        SetTimer(hwnd, TIMER_AUTOSAVE, 5000, None);

        SetWindowPos(
            hwnd,
            ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        return 0;
    }

    let app_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppWindow;
    if app_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *app_ptr;

    match msg {
        WM_NCCALCSIZE => {
            if wparam != 0 {
                if IsZoomed(hwnd) != 0 {
                    let params = lparam as *mut windows_sys::Win32::UI::WindowsAndMessaging::NCCALCSIZE_PARAMS;
                    let pad = GetSystemMetrics(SM_CXPADDEDBORDER);
                    let fx = GetSystemMetrics(SM_CXFRAME) + pad;
                    let fy = GetSystemMetrics(SM_CYFRAME) + pad;
                    (*params).rgrc[0].left += fx;
                    (*params).rgrc[0].top += fy;
                    (*params).rgrc[0].right -= fx;
                    (*params).rgrc[0].bottom -= fy;
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_GETMINMAXINFO => {
            let mmi = lparam as *mut windows_sys::Win32::UI::WindowsAndMessaging::MINMAXINFO;
            (*mmi).ptMinTrackSize.x = scale_dpi(540, app.dpi);
            (*mmi).ptMinTrackSize.y = scale_dpi(340, app.dpi);
            0
        }
        WM_NCHITTEST => app.handle_nchittest(lparam),
        WM_ACTIVATE => {
            app.window_active = (wparam & 0xFFFF) != 0;
            if !app.window_active {
                app.tooltip.hide();
            }
            InvalidateRect(hwnd, ptr::null(), 0);
            if app.window_active && !app.in_settings && !app.popup_open {
                app.editor.focus();
            }
            0
        }
        WM_SETTINGCHANGE => {
            if app.state.settings.theme == ThemeMode::System {
                app.refresh_theme();
            }
            0
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            app.dpi = new_dpi.max(96);
            app.find_bar.update_font(app.dpi);
            app.editor
                .apply_theme_and_font(&app.pal, &app.state.settings, app.dpi);
            let pr = lparam as *const RECT;
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                (*pr).left,
                (*pr).top,
                (*pr).right - (*pr).left,
                (*pr).bottom - (*pr).top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            app.relayout();
            0
        }
        WM_SIZE => {
            app.relayout();
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let hdc = wparam as *mut std::ffi::c_void;
            SetTextColor(hdc, app.pal.text.colorref());
            SetBkColor(hdc, app.pal.input_bg.colorref());
            app.input_brush as isize
        }
        WM_PAINT => {
            app.paint();
            0
        }
        WM_NCMOUSEMOVE => {
            let pt = screen_to_client(hwnd, lparam);
            app.handle_mouse_move(pt.x, pt.y, true);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCMOUSELEAVE => {
            if matches!(
                app.hover.target,
                HitTarget::Minimize | HitTarget::Maximize | HitTarget::Close
            ) {
                app.hover.target = HitTarget::None;
                app.pressed_caption = None;
                app.tooltip.hide();
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCLBUTTONDOWN => {
            let ht = wparam as isize;
            if ht == HTMINBUTTON as isize {
                app.pressed_caption = Some(HitTarget::Minimize);
                InvalidateRect(hwnd, ptr::null(), 0);
                return 0;
            } else if ht == HTMAXBUTTON as isize {
                app.pressed_caption = Some(HitTarget::Maximize);
                InvalidateRect(hwnd, ptr::null(), 0);
                return 0;
            } else if ht == HTCLOSE as isize {
                app.pressed_caption = Some(HitTarget::Close);
                InvalidateRect(hwnd, ptr::null(), 0);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCLBUTTONUP => {
            let ht = wparam as isize;
            let was = app.pressed_caption.take();
            InvalidateRect(hwnd, ptr::null(), 0);
            if ht == HTMINBUTTON as isize && was == Some(HitTarget::Minimize) {
                ShowWindow(hwnd, SW_MINIMIZE);
                return 0;
            } else if ht == HTMAXBUTTON as isize && was == Some(HitTarget::Maximize) {
                ShowWindow(
                    hwnd,
                    if IsZoomed(hwnd) != 0 {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
                return 0;
            } else if ht == HTCLOSE as isize && was == Some(HitTarget::Close) {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            if !app.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                app.tracking_mouse = true;
            }
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            app.handle_mouse_move(x, y, false);
            0
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            app.tracking_mouse = false;
            app.hover.target = HitTarget::None;
            app.menu_hover = MenuBarHit::None;
            app.status_hover = StatusHit::None;
            app.find_bar.hovered = FindHit::None;
            app.settings_page.hover_id = 0;
            app.show_tooltip = false;
            app.tooltip.hide();
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            app.handle_lbutton_down(x, y);
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            app.handle_lbutton_up(x, y);
            0
        }
        WM_LBUTTONDBLCLK => {
            if !app.in_settings {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if hit_test(&app.tab_layout, x as f32, y as f32, app.dpi) == HitTarget::Caption {
                    app.execute_command(CMD_FILE_NEW_TAB);
                }
            }
            0
        }
        WM_MBUTTONDOWN => {
            if !app.in_settings {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if let HitTarget::Tab(idx) | HitTarget::TabClose(idx) =
                    hit_test(&app.tab_layout, x as f32, y as f32, app.dpi)
                {
                    if !app.state.docs[idx].pinned {
                        app.close_tab(idx, true);
                    }
                }
            }
            0
        }
        WM_RBUTTONUP => {
            if !app.in_settings {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                app.handle_rbutton_up(x, y);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as i16) as i32;
            if app.in_settings {
                app.settings_page.scroll_by(if delta > 0 { -80.0 } else { 80.0 });
                app.start_anim();
                return 0;
            }
            let ctrl = (GetKeyState(VK_CONTROL as i32) as u16) & 0x8000 != 0;
            if ctrl {
                let step = if delta > 0 { 10 } else { -10 };
                app.set_zoom(app.state.settings.zoom_percent + step);
            } else {
                let shift = if delta > 0 { -90.0 } else { 90.0 };
                app.tab_scroll_target =
                    (app.tab_scroll_target + shift).clamp(0.0, app.tab_layout.max_scroll);
                app.start_anim();
            }
            0
        }
        WM_DROPFILES => {
            app.handle_drop_files(wparam as HDROP);
            0
        }
        WM_KEYDOWN => {
            if app.in_settings && wparam == VK_ESCAPE as usize {
                app.close_settings_page();
                return 0;
            }
            if app.handle_shortcut(wparam as u32) {
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as usize;
            let code = (wparam >> 16) & 0xFFFF;
            if id == ID_EDITOR && code == EN_CHANGE {
                if !app.editor.suppressing_change {
                    app.on_editor_changed();
                }
                return 0;
            }
            if id == ID_FIND_EDIT && code == EN_CHANGE {
                app.update_find_count();
                InvalidateRect(hwnd, ptr::null(), 0);
                return 0;
            }
            if id == ID_REPLACE_EDIT && code == EN_CHANGE {
                return 0;
            }
            app.execute_command(id as u32);
            0
        }
        WM_NOTIFY => {
            let nm = lparam as *const windows_sys::Win32::UI::Controls::NMHDR;
            if !nm.is_null() && (*nm).idFrom == ID_EDITOR && (*nm).code == EN_SELCHANGE_CODE {
                app.fmt_state = app.editor.query_format_state();
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_ANIM {
                let mut keep_going = false;
                if app.in_settings {
                    keep_going |= app.settings_page.tick(&app.state.settings);
                }
                if app.state.settings.smooth_animations {
                    let diff = app.tab_scroll_target - app.tab_scroll;
                    if diff.abs() < 0.4 {
                        app.tab_scroll = app.tab_scroll_target;
                    } else {
                        app.tab_scroll += diff * 0.25;
                        keep_going = true;
                    }
                } else {
                    app.tab_scroll = app.tab_scroll_target;
                }
                InvalidateRect(hwnd, ptr::null(), 0);
                if !keep_going {
                    KillTimer(hwnd, TIMER_ANIM);
                    app.anim_running = false;
                }
                return 0;
            }
            if wparam == TIMER_AUTOSAVE {
                if app.last_dirty_save {
                    if !app.in_settings {
                        app.sync_active_doc_from_editor();
                    }
                    app.capture_window_bounds();
                    app.state.save_session();
                    app.last_dirty_save = false;
                }
                if app.status_flash.is_some() {
                    app.status_flash = None;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_CLOSE => {
            if !app.in_settings {
                app.sync_active_doc_from_editor();
            }
            app.capture_window_bounds();
            if !app.state.settings.restore_session {
                let dirty_indices: Vec<usize> = app
                    .state
                    .docs
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| d.dirty)
                    .map(|(i, _)| i)
                    .collect();
                for idx in dirty_indices {
                    app.switch_to_tab(idx);
                    let title = app.state.active_doc().display_title();
                    match prompt_save_changes(hwnd, &title) {
                        SavePromptResult::Save => {
                            if !app.save_active(false) {
                                return 0;
                            }
                        }
                        SavePromptResult::DontSave => {}
                        SavePromptResult::Cancel => return 0,
                    }
                }
            }
            app.state.save_session();
            KillTimer(hwnd, TIMER_AUTOSAVE);
            KillTimer(hwnd, TIMER_ANIM);
            DestroyWindow(hwnd);
            0
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let boxed = Box::from_raw(app_ptr);
            if !boxed.input_brush.is_null() {
                DeleteObject(boxed.input_brush);
            }
            drop(boxed);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Subclassed RichEdit wndproc: ALWAYS reads `orig` from child `GWLP_USERDATA` so messages
/// sent during startup (like `EM_SETBKGNDCOLOR`!) are NEVER dropped!
unsafe extern "system" fn editor_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    let orig_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    let call_orig = |h: HWND, m: u32, w: WPARAM, l: LPARAM| -> isize {
        if orig_ptr != 0 {
            let orig: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> isize =
                std::mem::transmute(orig_ptr);
            CallWindowProcW(Some(orig), h, m, w, l)
        } else {
            DefWindowProcW(h, m, w, l)
        }
    };

    let parent = windows_sys::Win32::UI::WindowsAndMessaging::GetParent(hwnd);
    let app_ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *mut AppWindow;
    if app_ptr.is_null() {
        return call_orig(hwnd, msg, wparam, lparam);
    }
    let app = &mut *app_ptr;

    match msg {
        WM_KEYDOWN => {
            if app.handle_shortcut(wparam as u32) {
                return 0;
            }
        }
        0x0102 /* WM_CHAR */ => {
            let ctrl = (GetKeyState(VK_CONTROL as i32) as u16) & 0x8000 != 0;
            if ctrl && matches!(wparam, 0x02 | 0x06 | 0x07 | 0x08 | 0x09 | 0x0B | 0x0E | 0x0F | 0x10 | 0x13 | 0x14 | 0x17) {
                return 0;
            }
        }
        0x0104 /* WM_SYSKEYDOWN */ => {
            let alt = (GetKeyState(VK_MENU as i32) as u16) & 0x8000 != 0;
            if alt {
                match wparam as u8 {
                    b'F' => { app.open_menu_at(0); return 0; }
                    b'E' => { app.open_menu_at(1); return 0; }
                    b'V' => { app.open_menu_at(2); return 0; }
                    b'Z' => { app.execute_command(CMD_VIEW_WORD_WRAP); return 0; }
                    _ => {}
                }
            }
        }
        WM_MOUSEWHEEL => {
            let ctrl = (GetKeyState(VK_CONTROL as i32) as u16) & 0x8000 != 0;
            if ctrl {
                let delta = ((wparam >> 16) as i16) as i32;
                let step = if delta > 0 { 10 } else { -10 };
                app.set_zoom(app.state.settings.zoom_percent + step);
                return 0;
            }
            let res = call_orig(hwnd, msg, wparam, lparam);
            if app.state.settings.show_line_numbers || app.state.settings.highlight_active_line {
                InvalidateRect(parent, ptr::null(), 0);
            }
            return res;
        }
        0x0115 /* WM_VSCROLL */ => {
            let res = call_orig(hwnd, msg, wparam, lparam);
            if app.state.settings.show_line_numbers || app.state.settings.highlight_active_line {
                InvalidateRect(parent, ptr::null(), 0);
            }
            return res;
        }
        WM_RBUTTONUP => {
            let mut pt = POINT {
                x: (lparam & 0xFFFF) as i16 as i32,
                y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
            };
            ClientToScreen(hwnd, &mut pt);
            let mut items = vec![
                MenuItemSpec::action_enabled(CMD_EDIT_UNDO, "Undo", "Ctrl+Z", app.editor.can_undo()),
                MenuItemSpec::action_enabled(CMD_EDIT_REDO, "Redo", "Ctrl+Y", app.editor.can_redo()),
                MenuItemSpec::Separator,
                MenuItemSpec::action(CMD_EDIT_CUT, "Cut", "Ctrl+X"),
                MenuItemSpec::action(CMD_EDIT_COPY, "Copy", "Ctrl+C"),
                MenuItemSpec::action(CMD_EDIT_PASTE, "Paste", "Ctrl+V"),
                MenuItemSpec::action(CMD_EDIT_SELECT_ALL, "Select all", "Ctrl+A"),
                MenuItemSpec::Separator,
                MenuItemSpec::action(CMD_FMT_BOLD, "Bold", "Ctrl+B"),
                MenuItemSpec::action(CMD_FMT_ITALIC, "Italic", "Ctrl+I"),
                MenuItemSpec::action(
                    CMD_FMT_HIGHLIGHT_NONE + app.state.settings.active_highlight_idx as u32,
                    "Highlight",
                    "Ctrl+Shift+H",
                ),
                MenuItemSpec::action(CMD_FMT_CLEAR, "Clear formatting", ""),
            ];
            if app.editor.query_format_state().in_table || app.editor.has_any_table() {
                items.push(MenuItemSpec::Separator);
                items.push(MenuItemSpec::submenu(
                    "Table",
                    vec![
                        MenuItemSpec::action(CMD_TBL_ADD_ROW_BELOW, "Add row below", ""),
                        MenuItemSpec::action(CMD_TBL_ADD_ROW_ABOVE, "Add row above", ""),
                        MenuItemSpec::action(CMD_TBL_DEL_ROW, "Delete row", ""),
                        MenuItemSpec::Separator,
                        MenuItemSpec::action(CMD_TBL_ADD_COL_RIGHT, "Add column right", ""),
                        MenuItemSpec::action(CMD_TBL_ADD_COL_LEFT, "Add column left", ""),
                        MenuItemSpec::action(CMD_TBL_DEL_COL, "Delete column", ""),
                        MenuItemSpec::Separator,
                        MenuItemSpec::action(CMD_TBL_DELETE, "Delete entire table", ""),
                    ],
                ));
            }
            let cmd = show_popup_menu(parent, pt.x, pt.y, &items);
            if cmd != 0 {
                app.execute_command(cmd);
            }
            return 0;
        }
        WM_DROPFILES => {
            app.handle_drop_files(wparam as HDROP);
            return 0;
        }
        _ => {}
    }
    call_orig(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn find_edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    let parent = windows_sys::Win32::UI::WindowsAndMessaging::GetParent(hwnd);
    let app_ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *mut AppWindow;
    if app_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *app_ptr;
    let is_replace = hwnd == app.find_bar.replace_hwnd;
    let orig_ptr = if is_replace {
        app.find_bar.orig_replace_proc
    } else {
        app.find_bar.orig_find_proc
    };
    let orig: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> isize =
        std::mem::transmute(orig_ptr);

    if msg == WM_KEYDOWN {
        if wparam == VK_ESCAPE as usize {
            app.find_bar.close();
            app.relayout();
            app.editor.focus();
            InvalidateRect(parent, ptr::null(), 0);
            return 0;
        }
        if wparam == 0x0D {
            let shift = (GetKeyState(VK_SHIFT as i32) as u16) & 0x8000 != 0;
            if is_replace {
                app.replace_one();
            } else {
                app.find_step(!shift);
            }
            return 0;
        }
        if wparam == VK_TAB as usize && app.find_bar.show_replace {
            let target = if is_replace {
                app.find_bar.find_hwnd
            } else {
                app.find_bar.replace_hwnd
            };
            windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(target);
            return 0;
        }
    }
    CallWindowProcW(Some(orig), hwnd, msg, wparam, lparam)
}

impl AppWindow {
    fn start_anim(&mut self) {
        if !self.state.settings.smooth_animations {
            self.tab_scroll = self.tab_scroll_target;
            self.settings_page.sync_targets(&self.state.settings, true);
            unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            return;
        }
        if !self.anim_running {
            unsafe { SetTimer(self.hwnd, TIMER_ANIM, 16, None); }
            self.anim_running = true;
        }
    }

    fn apply_dwm_frame(&self) {
        unsafe {
            let dark_val: i32 = if self.pal.dark { 1 } else { 0 };
            DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark_val as *const _ as *const _,
                std::mem::size_of::<i32>() as u32,
            );
            let corner: i32 = 2; // DWMWCP_ROUND
            DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner as *const _ as *const _,
                std::mem::size_of::<i32>() as u32,
            );
            let margins = MARGINS {
                cxLeftWidth: 0,
                cxRightWidth: 0,
                cyTopHeight: 1,
                cyBottomHeight: 0,
            };
            DwmExtendFrameIntoClientArea(self.hwnd, &margins);
        }
    }

    fn apply_always_on_top(&self) {
        unsafe {
            SetWindowPos(
                self.hwnd,
                if self.state.settings.always_on_top {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                },
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn refresh_theme(&mut self) {
        self.pal = Palette::from_mode_accent(self.state.settings.theme, self.state.settings.accent);
        apply_uxtheme_dark_mode(self.pal.dark);
        self.apply_dwm_frame();
        unsafe {
            if !self.input_brush.is_null() {
                DeleteObject(self.input_brush);
            }
            self.input_brush = CreateSolidBrush(self.pal.input_bg.colorref());
        }
        self.editor
            .apply_theme_and_font(&self.pal, &self.state.settings, self.dpi);
        self.relayout();
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn open_settings_page(&mut self) {
        self.sync_active_doc_from_editor();
        self.in_settings = true;
        self.show_tooltip = false;
        self.tooltip.hide();
        self.settings_page.sync_targets(&self.state.settings, true);
        self.relayout();
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn close_settings_page(&mut self) {
        self.in_settings = false;
        self.relayout();
        self.editor.focus();
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn relayout(&mut self) {
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(self.hwnd, &mut rc); }
        let w = (rc.right - rc.left).max(100);
        let h = (rc.bottom - rc.top).max(100);

        self.tab_layout = compute_layout(&self.state, w, self.dpi, self.tab_scroll, None);
        self.tab_scroll_target = self.tab_scroll_target.clamp(0.0, self.tab_layout.max_scroll);
        self.tab_scroll = self.tab_scroll.clamp(0.0, self.tab_layout.max_scroll);

        if self.in_settings {
            self.editor.set_bounds(0, 0, 1, 1, false);
            unsafe {
                ShowWindow(self.find_bar.find_hwnd, 0);
                ShowWindow(self.find_bar.replace_hwnd, 0);
            }
            return;
        }

        let tb_h = titlebar_height(self.dpi);
        let mb_h = menubar_height(self.dpi);
        let sb_h = if self.state.settings.show_status_bar {
            statusbar_height(self.dpi)
        } else {
            0
        };
        let top_editor_y = tb_h + mb_h;
        let find_offset = if self.find_bar.visible {
            if self.find_bar.show_replace {
                scale_dpi(86, self.dpi)
            } else {
                scale_dpi(54, self.dpi)
            }
        } else {
            0
        };
        // Always leave a sleek 4px accent strip when highlight_active_line is on, or 54px for line numbers!
        let gutter_w = if self.state.settings.show_line_numbers {
            scale_dpi(54, self.dpi)
        } else if self.state.settings.highlight_active_line {
            scale_dpi(6, self.dpi)
        } else {
            0
        };

        self.find_bar.layout(w, top_editor_y, self.dpi);
        let ed_y = top_editor_y + find_offset;
        let ed_h = (h - ed_y - sb_h).max(10);
        self.editor.set_bounds(gutter_w, ed_y, w - gutter_w, ed_h, true);
    }

    fn handle_nchittest(&mut self, lparam: LPARAM) -> isize {
        let pt = screen_to_client(self.hwnd, lparam);
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(self.hwnd, &mut rc); }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        let maximized = unsafe { IsZoomed(self.hwnd) != 0 };
        let b = scale_dpi(6, self.dpi);

        if !maximized {
            let left = pt.x < b;
            let right = pt.x >= w - b;
            let top = pt.y < b;
            let bottom = pt.y >= h - b;
            if top && left { return HTTOPLEFT as isize; }
            if top && right { return HTTOPRIGHT as isize; }
            if bottom && left { return HTBOTTOMLEFT as isize; }
            if bottom && right { return HTBOTTOMRIGHT as isize; }
            if left { return HTLEFT as isize; }
            if right { return HTRIGHT as isize; }
            if top { return HTTOP as isize; }
            if bottom { return HTBOTTOM as isize; }
        }

        let tb_h = titlebar_height(self.dpi);
        if pt.y >= 0 && pt.y < tb_h {
            if self.in_settings {
                if self.tab_layout.close_rect.contains(pt.x as f32, pt.y as f32) {
                    return HTCLOSE as isize;
                }
                if self.tab_layout.max_rect.contains(pt.x as f32, pt.y as f32) {
                    return HTMAXBUTTON as isize;
                }
                if self.tab_layout.min_rect.contains(pt.x as f32, pt.y as f32) {
                    return HTMINBUTTON as isize;
                }
                if self.settings_page.back_rect.contains(pt.x as f32, pt.y as f32) {
                    return HTCLIENT as isize;
                }
                return HTCAPTION as isize;
            }
            match hit_test(&self.tab_layout, pt.x as f32, pt.y as f32, self.dpi) {
                HitTarget::Minimize => return HTMINBUTTON as isize,
                HitTarget::Maximize => return HTMAXBUTTON as isize,
                HitTarget::Close => return HTCLOSE as isize,
                HitTarget::Caption => return HTCAPTION as isize,
                _ => return HTCLIENT as isize,
            }
        }
        HTCLIENT as isize
    }

    fn paint(&mut self) {
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(self.hwnd, &mut rc);
            let w = (rc.right - rc.left).max(1);
            let h = (rc.bottom - rc.top).max(1);

            let memdc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(memdc, bmp);

            let bg_brush = CreateSolidBrush(self.pal.editor_bg.colorref());
            FillRect(memdc, &rc, bg_brush);
            DeleteObject(bg_brush);

            let maximized = IsZoomed(self.hwnd) != 0;
            let tb_h = titlebar_height(self.dpi);
            let mb_h = menubar_height(self.dpi);
            let sb_h = if self.state.settings.show_status_bar {
                statusbar_height(self.dpi)
            } else {
                0
            };

            if let Some(gfx) = Gfx::from_hdc(memdc) {
                self.tab_layout = compute_layout(
                    &self.state,
                    w,
                    self.dpi,
                    self.tab_scroll,
                    Some(&gfx),
                );

                if self.in_settings {
                    self.settings_page.draw(
                        &gfx,
                        &self.pal,
                        &self.state.settings,
                        w,
                        h,
                        tb_h,
                        self.dpi,
                    );
                    // Draw caption buttons cleanly over the Settings header bar
                    self.draw_caption_buttons_only(&gfx, maximized);
                } else {
                    draw_title_bar(
                        &gfx,
                        &self.state,
                        &self.tab_layout,
                        &self.pal,
                        w,
                        self.dpi,
                        self.window_active,
                        maximized,
                        self.hover,
                        self.pressed_caption,
                        self.drag,
                    );

                    self.draw_menu_and_format_bar(&gfx, w, tb_h, mb_h);

                    if self.find_bar.visible {
                        let top_y = tb_h + mb_h;
                        let bar_h = if self.find_bar.show_replace {
                            scale_dpi(86, self.dpi)
                        } else {
                            scale_dpi(54, self.dpi)
                        };
                        gfx.fill_rect(0.0, top_y as f32, w as f32, bar_h as f32, self.pal.editor_bg, 255);
                        self.find_bar.draw(&gfx, &self.pal, self.dpi);
                    }

                    // Active-line highlight bar / Line numbers gutter
                    let find_offset = if self.find_bar.visible {
                        if self.find_bar.show_replace {
                            scale_dpi(86, self.dpi)
                        } else {
                            scale_dpi(54, self.dpi)
                        }
                    } else {
                        0
                    };
                    let gy = tb_h + mb_h + find_offset;
                    let gh = (h - gy - sb_h).max(0);
                    let (caret_line, _) = self.editor.caret_line_col();
                    let dpi = self.dpi;
                    let s = |v: f32| scale_dpi_f(v, dpi);

                    if self.state.settings.show_line_numbers {
                        let gutter_w = scale_dpi(54, self.dpi);
                        gfx.fill_rect(0.0, gy as f32, gutter_w as f32, gh as f32, self.pal.gutter_bg, 255);
                        gfx.fill_rect(gutter_w as f32 - 1.0, gy as f32, 1.0, gh as f32, self.pal.border, 160);

                        let first_line = self.editor.get_first_visible_line();
                        let total_lines = self.editor.line_count();
                        let line_h = s(17.5) * (self.state.settings.zoom_percent as f32 / 100.0);
                        let mut li = first_line;
                        let mut y_off = 0.0f32;
                        while li < total_lines && y_off < gh as f32 {
                            let py = self.editor.pos_from_line(li);
                            let draw_y = if py >= 0 && py < gh {
                                gy as f32 + py as f32
                            } else {
                                gy as f32 + y_off + s(2.0)
                            };
                            let is_cur = li + 1 == caret_line;
                            if is_cur && self.state.settings.highlight_active_line {
                                gfx.fill_rect(0.0, draw_y, gutter_w as f32 - 1.0, line_h.max(s(16.0)), self.pal.accent, 38);
                                gfx.fill_rect(0.0, draw_y, s(3.0), line_h.max(s(16.0)), self.pal.accent, 255);
                            }
                            gfx.draw_text(
                                &(li + 1).to_string(),
                                0.0,
                                draw_y,
                                gutter_w as f32 - s(8.0),
                                line_h.max(s(16.0)),
                                &self.state.settings.font_name,
                                s(11.0),
                                is_cur,
                                if is_cur { self.pal.accent } else { self.pal.gutter_fg },
                                if is_cur { 255 } else { 200 },
                                HAlign::Right,
                                false,
                            );
                            li += 1;
                            y_off += line_h.max(s(16.0));
                        }
                    } else if self.state.settings.highlight_active_line {
                        let strip_w = scale_dpi(6, self.dpi);
                        gfx.fill_rect(0.0, gy as f32, strip_w as f32, gh as f32, self.pal.editor_bg, 255);
                        let py = self.editor.pos_from_line(caret_line - 1);
                        if py >= 0 && py < gh {
                            let line_h = s(18.0) * (self.state.settings.zoom_percent as f32 / 100.0);
                            gfx.fill_round_rect(
                                s(1.0),
                                gy as f32 + py as f32 + s(1.0),
                                s(3.5),
                                line_h.max(s(16.0)) - s(2.0),
                                s(1.5),
                                s(1.5),
                                s(1.5),
                                s(1.5),
                                self.pal.accent,
                                225,
                            );
                        }
                    }

                    if self.state.settings.show_status_bar {
                        self.draw_status_bar(&gfx, w, h - sb_h, sb_h);
                    }

                    if false && self.show_tooltip && !self.tooltip_text.is_empty() {
                        let tw = gfx
                            .measure_text_width(&self.tooltip_text, "Segoe UI", s(11.2), false)
                            .min(w as f32 - s(24.0))
                            + s(18.0);
                        let th = s(26.0);
                        let tx = self.tooltip_rect.x.clamp(s(8.0), (w as f32 - tw - s(8.0)).max(s(8.0)));
                        let ty = (tb_h as f32) + s(4.0);
                        gfx.fill_round_rect(tx + 1.0, ty + 2.0, tw, th, s(6.0), s(6.0), s(6.0), s(6.0), self.pal.shadow, 70);
                        gfx.fill_round_rect(tx, ty, tw, th, s(6.0), s(6.0), s(6.0), s(6.0), self.pal.popup_bg, 250);
                        gfx.stroke_round_rect(tx + 0.5, ty + 0.5, tw - 1.0, th - 1.0, s(6.0), s(6.0), s(6.0), s(6.0), self.pal.popup_border, 255, 1.0);
                        gfx.draw_text(&self.tooltip_text, tx + s(9.0), ty, tw - s(18.0), th, "Segoe UI", s(11.2), false, self.pal.text, 255, HAlign::Left, true);
                    }
                }
            }

            BitBlt(hdc, 0, 0, w, h, memdc, 0, 0, SRCCOPY);
            SelectObject(memdc, old);
            DeleteObject(bmp);
            DeleteDC(memdc);
            EndPaint(self.hwnd, &ps);
        }
    }

    fn draw_caption_buttons_only(&self, gfx: &Gfx, maximized: bool) {
        let s = |v: f32| scale_dpi_f(v, self.dpi);
        let draw_cap = |rect: RectF, target: HitTarget, is_close: bool| {
            let hovered = self.hover.target == target;
            let pressed = self.pressed_caption == Some(target);
            if is_close && (hovered || pressed) {
                gfx.fill_rect(rect.x, rect.y, rect.w, rect.h - 1.0, if pressed { Rgb::new(178, 36, 22) } else { self.pal.close_hover_bg }, 255);
            } else if hovered || pressed {
                gfx.fill_rect(rect.x, rect.y, rect.w, rect.h - 1.0, self.pal.caption_hover_bg, if pressed { 255 } else { 200 });
            }
            let icon_col = if is_close && (hovered || pressed) {
                self.pal.close_hover_fg
            } else if self.window_active {
                self.pal.text
            } else {
                self.pal.text_secondary
            };
            let cx = rect.x + rect.w * 0.5;
            let cy = rect.y + rect.h * 0.5;
            match target {
                HitTarget::Minimize => gfx.icon_minimize(cx, cy, s(5.0), icon_col, s(1.15)),
                HitTarget::Maximize => {
                    if maximized { gfx.icon_restore(cx, cy, s(4.8), icon_col, s(1.15)); }
                    else { gfx.icon_maximize(cx, cy, s(4.6), icon_col, s(1.15)); }
                }
                HitTarget::Close => gfx.icon_close(cx, cy, s(4.8), icon_col, s(1.15)),
                _ => {}
            }
        };
        draw_cap(self.tab_layout.min_rect, HitTarget::Minimize, false);
        draw_cap(self.tab_layout.max_rect, HitTarget::Maximize, false);
        draw_cap(self.tab_layout.close_rect, HitTarget::Close, true);
    }

    fn draw_menu_and_format_bar(&mut self, gfx: &Gfx, w: i32, tb_h: i32, mb_h: i32) {
        let s = |v: f32| scale_dpi_f(v, self.dpi);
        let y = tb_h as f32;
        let h = mb_h as f32;
        gfx.fill_rect(0.0, y, w as f32, h, self.pal.menubar_bg, 255);
        gfx.fill_rect(0.0, y + h - 1.0, w as f32, 1.0, self.pal.border, 255);

        // Left: File, Edit, View
        let mut x = s(8.0);
        for (i, label) in MENU_ITEMS.iter().enumerate() {
            let iw = s(44.0);
            let r = RectF::new(x, y + s(3.0), iw, h - s(6.0));
            self.menu_rects[i] = r;
            if self.menu_hover == MenuBarHit::Menu(i) {
                gfx.fill_round_rect(r.x, r.y, r.w, r.h, s(5.0), s(5.0), s(5.0), s(5.0), self.pal.menu_hover, 255);
            }
            gfx.draw_text(label, r.x, r.y, r.w, r.h, "Segoe UI", s(12.5), false, self.pal.text, 255, HAlign::Center, false);
            x += iw + s(2.0);
        }

        // Center: Exact Windows 11 Notepad Formatting Toolbar + Highlight marker!
        self.fmt_rects.clear();
        if self.state.settings.formatting_enabled && w >= scale_dpi(600, self.dpi) {
            let btn_h = h - s(8.0);
            let btn_y = y + s(4.0);
            let items: [(FmtBtn, f32); 9] = [
                (FmtBtn::Heading, s(48.0)),
                (FmtBtn::List, s(42.0)),
                (FmtBtn::Bold, s(30.0)),
                (FmtBtn::Italic, s(30.0)),
                (FmtBtn::Strike, s(30.0)),
                (FmtBtn::Link, s(30.0)),
                (FmtBtn::Table, s(42.0)),
                (FmtBtn::Highlight, s(34.0)),
                (FmtBtn::Clear, s(34.0)),
            ];
            let total_w: f32 = items.iter().map(|(_, bw)| *bw + s(3.0)).sum();
            let mut fx = ((w as f32 - total_w) * 0.5).max(x + s(16.0));
            let right_limit = w as f32 - s(52.0);

            let hl_swatch = highlight_swatch_bright(self.state.settings.active_highlight_idx);

            for (btn, bw) in items {
                if fx + bw > right_limit {
                    break;
                }
                let r = RectF::new(fx, btn_y, bw, btn_h);
                let is_hov = self.menu_hover == MenuBarHit::Fmt(btn);
                let is_active = match btn {
                    FmtBtn::Bold => self.fmt_state.bold,
                    FmtBtn::Italic => self.fmt_state.italic,
                    FmtBtn::Strike => self.fmt_state.strike,
                    FmtBtn::List => self.fmt_state.is_bullet || self.fmt_state.is_numbered,
                    FmtBtn::Highlight => self.fmt_state.highlighted,
                    FmtBtn::Table => self.fmt_state.in_table,
                    FmtBtn::Heading => self.fmt_state.heading_pt > self.state.settings.font_size + 1,
                    _ => false,
                };
                if is_active {
                    gfx.fill_round_rect(r.x, r.y, r.w, r.h, s(5.0), s(5.0), s(5.0), s(5.0), self.pal.accent, if self.pal.dark { 58 } else { 38 });
                    gfx.stroke_round_rect(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, s(5.0), s(5.0), s(5.0), s(5.0), self.pal.accent, 180, 1.0);
                } else if is_hov {
                    gfx.fill_round_rect(r.x, r.y, r.w, r.h, s(5.0), s(5.0), s(5.0), s(5.0), self.pal.menu_hover, 255);
                }
                let fg = if is_active { self.pal.accent } else { self.pal.text };
                let cx = r.x + r.w * 0.5;
                let cy = r.y + r.h * 0.5;

                match btn {
                    FmtBtn::Heading => {
                        let lbl = match self.fmt_state.heading_pt {
                            25..=40 => "T",
                            20..=24 => "H1",
                            17..=19 => "H2",
                            14..=16 => "H3",
                            _ => "H1",
                        };
                        gfx.draw_text(lbl, r.x + s(5.0), r.y, r.w - s(20.0), r.h, "Segoe UI", s(12.2), true, fg, 255, HAlign::Center, false);
                        gfx.icon_chevron_down(r.x + r.w - s(10.0), cy, s(3.2), self.pal.text_secondary, s(1.15));
                    }
                    FmtBtn::List => {
                        gfx.icon_list(r.x + s(13.0), cy, s(6.5), fg, s(1.3));
                        gfx.icon_chevron_down(r.x + r.w - s(9.5), cy, s(3.2), self.pal.text_secondary, s(1.15));
                    }
                    FmtBtn::Bold => {
                        gfx.draw_text("B", r.x, r.y, r.w, r.h, "Segoe UI", s(13.5), true, fg, 255, HAlign::Center, false);
                    }
                    FmtBtn::Italic => {
                        gfx.draw_text("I", r.x, r.y, r.w, r.h, "Georgia", s(13.5), false, fg, 255, HAlign::Center, false);
                    }
                    FmtBtn::Strike => {
                        gfx.icon_strike(cx, cy, s(6.8), fg, s(1.25));
                    }
                    FmtBtn::Link => {
                        gfx.icon_link(cx, cy, s(6.8), fg, s(1.25));
                    }
                    FmtBtn::Table => {
                        gfx.icon_table(r.x + s(14.0), cy, s(6.6), fg, s(1.2));
                        gfx.icon_chevron_down(r.x + r.w - s(9.5), cy, s(3.2), self.pal.text_secondary, s(1.15));
                    }
                    FmtBtn::Highlight => {
                        gfx.icon_highlight(cx, cy, s(6.5), fg, hl_swatch, s(1.25));
                    }
                    FmtBtn::Clear => {
                        gfx.icon_clear_fmt(cx, cy, s(7.0), fg, s(1.2));
                    }
                }
                self.fmt_rects.push((btn, r));
                fx += bw + s(3.0);
            }
        }

        // Settings gear icon
        let gr = RectF::new(w as f32 - s(38.0), y + s(3.0), s(30.0), h - s(6.0));
        self.gear_rect = gr;
        if self.menu_hover == MenuBarHit::Settings {
            gfx.fill_round_rect(gr.x, gr.y, gr.w, gr.h, s(5.0), s(5.0), s(5.0), s(5.0), self.pal.menu_hover, 255);
        }
        gfx.icon_gear(gr.x + gr.w * 0.5, gr.y + gr.h * 0.5, s(6.2), self.pal.text_secondary, s(1.2));
    }

    fn draw_status_bar(&mut self, gfx: &Gfx, w: i32, y_i: i32, sb_h: i32) {
        let s = |v: f32| scale_dpi_f(v, self.dpi);
        let y = y_i as f32;
        let h = sb_h as f32;
        gfx.fill_rect(0.0, y, w as f32, h, self.pal.statusbar_bg, 255);
        gfx.fill_rect(0.0, y, w as f32, 1.0, self.pal.border, 255);

        let (line, col) = self.editor.caret_line_col();
        let (sel_chars, total_chars) = self.editor.char_stats();
        let lc_text = format!("Ln {}, Col {}", line, col);
        let char_text = if sel_chars > 0 {
            format!("{} of {} characters", sel_chars, total_chars)
        } else {
            format!("{} characters", total_chars)
        };
        let zoom_text = format!("{}%", self.state.settings.zoom_percent);
        let eol_text = self.state.active_doc().line_ending.display_name().to_string();
        let enc_text = self.state.active_doc().encoding.display_name().to_string();

        let lc_rect = RectF::new(s(12.0), y, s(96.0), h);
        self.status_rects[0] = lc_rect;
        if self.status_hover == StatusHit::LineCol {
            gfx.fill_rect(lc_rect.x - s(4.0), y + 1.0, lc_rect.w, h - 1.0, self.pal.menu_hover, 255);
        }
        gfx.draw_text(&lc_text, lc_rect.x, y, lc_rect.w, h, "Segoe UI", s(11.3), false, self.pal.text_secondary, 255, HAlign::Left, false);

        gfx.fill_rect(s(112.0), y + s(7.0), 1.0, h - s(14.0), self.pal.border, 255);
        gfx.draw_text(&char_text, s(124.0), y, s(156.0), h, "Segoe UI", s(11.3), false, self.pal.text_secondary, 255, HAlign::Left, true);

        if let Some(ref flash) = self.status_flash {
            gfx.draw_text(flash, s(288.0), y, (w as f32 - s(620.0)).max(0.0), h, "Segoe UI", s(11.2), false, self.pal.accent, 255, HAlign::Left, true);
        }

        let enc_w = s(104.0);
        let eol_w = s(112.0);
        let zoom_w = s(56.0);
        let enc_rect = RectF::new(w as f32 - enc_w - s(6.0), y, enc_w, h);
        let eol_rect = RectF::new(enc_rect.x - eol_w - s(2.0), y, eol_w, h);
        let zoom_rect = RectF::new(eol_rect.x - zoom_w - s(2.0), y, zoom_w, h);
        self.status_rects[1] = zoom_rect;
        self.status_rects[2] = eol_rect;
        self.status_rects[3] = enc_rect;

        let draw_seg = |r: RectF, text: &str, hit: StatusHit| {
            if self.status_hover == hit {
                gfx.fill_rect(r.x, y + 1.0, r.w, h - 1.0, self.pal.menu_hover, 255);
            }
            gfx.fill_rect(r.x - 1.0, y + s(7.0), 1.0, h - s(14.0), self.pal.border, 255);
            gfx.draw_text(text, r.x + s(6.0), y, r.w - s(12.0), h, "Segoe UI", s(11.3), false, self.pal.text_secondary, 255, HAlign::Center, true);
        };
        draw_seg(zoom_rect, &zoom_text, StatusHit::Zoom);
        draw_seg(eol_rect, &eol_text, StatusHit::LineEnding);
        draw_seg(enc_rect, &enc_text, StatusHit::Encoding);
    }

    fn handle_mouse_move(&mut self, x: i32, y: i32, _nonclient: bool) {
        let fx = x as f32;
        let fy = y as f32;
        let mut dirty = false;

        if self.in_settings {
            let new_hov = if fy < titlebar_height(self.dpi) as f32 {
                if self.tab_layout.close_rect.contains(fx, fy) { HitTarget::Close }
                else if self.tab_layout.max_rect.contains(fx, fy) { HitTarget::Maximize }
                else if self.tab_layout.min_rect.contains(fx, fy) { HitTarget::Minimize }
                else { HitTarget::None }
            } else {
                HitTarget::None
            };
            if new_hov != self.hover.target {
                self.hover.target = new_hov;
                dirty = true;
            }
            if self.settings_page.hit_test_hover(fx, fy) {
                dirty = true;
            }
            if self.settings_page.hover_id != 0 {
                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetCursor(LoadCursorW(ptr::null_mut(), IDC_HAND)); }
            }
            if self.settings_page.hover_id == 999 {
                self.show_tip_at("Back to editor (Esc)", self.settings_page.back_rect);
            } else {
                self.tooltip.hide();
            }
            if dirty { unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); } }
            return;
        }

        if let Some(ref mut d) = self.drag {
            d.current_x = x;
            if !d.active && (x - d.start_x).abs() > scale_dpi(6, self.dpi) {
                d.active = true;
            }
            unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            return;
        }

        let tb_h = titlebar_height(self.dpi) as f32;
        let mb_h = menubar_height(self.dpi) as f32;

        let new_hover = if fy < tb_h {
            hit_test(&self.tab_layout, fx, fy, self.dpi)
        } else {
            HitTarget::None
        };
        if new_hover != self.hover.target {
            self.hover.target = new_hover;
            dirty = true;
            if self.state.settings.tab_hover_preview {
                if let HitTarget::Tab(idx) = new_hover {
                    if let Some(doc) = self.state.docs.get(idx) {
                        let lines = count_lines(&doc.text);
                        let loc = doc.path.as_deref().unwrap_or("Unsaved");
                        let grp = doc
                            .group_id
                            .and_then(|gid| self.state.find_group(gid))
                            .map(|g| format!("  •  [{}]", g.name))
                            .unwrap_or_default();
                        self.tooltip_text = format!(
                            "{}  •  {} lines  •  {} {}{}",
                            loc,
                            lines,
                            doc.encoding.display_name(),
                            doc.line_ending.short_name(),
                            grp
                        );
                        self.tooltip_rect = RectF::new(fx, fy, 0.0, 0.0);
                        self.show_tooltip = true;
                    }
                } else {
                    self.show_tooltip = false;
        self.tooltip.hide();
                }
            }
        }

        let new_mh = if fy >= tb_h && fy < tb_h + mb_h {
            if self.gear_rect.contains(fx, fy) {
                MenuBarHit::Settings
            } else if let Some(&(btn, _)) = self.fmt_rects.iter().find(|(_, r)| r.contains(fx, fy)) {
                MenuBarHit::Fmt(btn)
            } else {
                let mut found = MenuBarHit::None;
                for (i, r) in self.menu_rects.iter().enumerate() {
                    if r.contains(fx, fy) {
                        found = MenuBarHit::Menu(i);
                        break;
                    }
                }
                found
            }
        } else {
            MenuBarHit::None
        };
        if new_mh != self.menu_hover {
            self.menu_hover = new_mh;
            dirty = true;
        }

        let new_fh = self.find_bar.hit_test(fx, fy);
        if new_fh != self.find_bar.hovered {
            self.find_bar.hovered = new_fh;
            dirty = true;
        }

        let new_sh = if self.state.settings.show_status_bar {
            if self.status_rects[0].contains(fx, fy) { StatusHit::LineCol }
            else if self.status_rects[1].contains(fx, fy) { StatusHit::Zoom }
            else if self.status_rects[2].contains(fx, fy) { StatusHit::LineEnding }
            else if self.status_rects[3].contains(fx, fy) { StatusHit::Encoding }
            else { StatusHit::None }
        } else {
            StatusHit::None
        };
        if new_sh != self.status_hover {
            self.status_hover = new_sh;
            dirty = true;
        }

        let pointer = matches!(
            new_hover,
            HitTarget::NewTab | HitTarget::TabSearch | HitTarget::GroupChip(_) | HitTarget::TabClose(_)
        ) || new_mh != MenuBarHit::None
            || new_sh != StatusHit::None
            || new_fh != FindHit::None;
        if pointer {
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetCursor(LoadCursorW(ptr::null_mut(), IDC_HAND)); }
        }

        // Floating unclipped tooltips for all header, formatting toolbar, and tab bar buttons!
        match new_mh {
            MenuBarHit::Settings => self.show_tip_at("Settings", self.gear_rect),
            MenuBarHit::Fmt(btn) => {
                if let Some(&(_, r)) = self.fmt_rects.iter().find(|(b, _)| *b == btn) {
                    let tip = match btn {
                        FmtBtn::Heading => "Heading style (Ctrl+Alt+1–6)",
                        FmtBtn::List => "Lists (Ctrl+Shift+L)",
                        FmtBtn::Bold => "Bold (Ctrl+B)",
                        FmtBtn::Italic => "Italic (Ctrl+I)",
                        FmtBtn::Strike => "Strikethrough (Ctrl+Shift+X)",
                        FmtBtn::Link => "Insert link (Ctrl+K)",
                        FmtBtn::Table => if self.fmt_state.in_table { "Table options" } else { "Table" },
                        FmtBtn::Highlight => "Highlight text (Ctrl+Shift+H)",
                        FmtBtn::Clear => "Clear formatting",
                    };
                    self.show_tip_at(tip, r);
                }
            }
            MenuBarHit::Menu(i) => {
                let tip = match i {
                    0 => "File menu (Alt+F)",
                    1 => "Edit menu (Alt+E)",
                    _ => "View menu (Alt+V)",
                };
                self.show_tip_at(tip, self.menu_rects[i]);
            }
            MenuBarHit::None => match new_hover {
                HitTarget::NewTab => self.show_tip_at("New tab (Ctrl+N)", self.tab_layout.plus_rect),
                HitTarget::TabSearch => self.show_tip_at("Search tabs (Ctrl+Shift+A)", self.tab_layout.search_rect),
                HitTarget::Minimize => self.show_tip_at("Minimize", self.tab_layout.min_rect),
                HitTarget::Maximize => {
                    let maximized = unsafe { IsZoomed(self.hwnd) != 0 };
                    self.show_tip_at(if maximized { "Restore" } else { "Maximize" }, self.tab_layout.max_rect);
                }
                HitTarget::Close => self.show_tip_at("Close", self.tab_layout.close_rect),
                HitTarget::GroupChip(gid) => {
                    if let Some(chip) = self.tab_layout.group_chips.iter().find(|c| c.group_id == gid) {
                        let name = self.state.find_group(gid).map(|g| g.name.as_str()).unwrap_or("Group");
                        self.show_tip_at(&format!("{} — click to toggle, right-click to edit", name), chip.rect);
                    }
                }
                HitTarget::TabClose(idx) => {
                    if let Some(t) = self.tab_layout.tabs.iter().find(|t| t.doc_idx == idx) {
                        if let Some(cr) = t.close_rect {
                            self.show_tip_at("Close tab (Ctrl+W)", cr);
                        }
                    }
                }
                HitTarget::Tab(idx) if self.state.settings.tab_hover_preview => {
                    if let Some(t) = self.tab_layout.tabs.iter().find(|t| t.doc_idx == idx) {
                        if !self.tooltip_text.is_empty() {
                            self.show_tip_at(&self.tooltip_text.clone(), t.rect);
                        }
                    }
                }
                _ => self.tooltip.hide(),
            },
        }

        if dirty { unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); } }
    }

    fn show_tip_at(&mut self, text: &str, r: RectF) {
        let mut pt = POINT {
            x: (r.x + r.w * 0.5).round() as i32,
            y: (r.y + r.h).round() as i32 + scale_dpi(6, self.dpi),
        };
        unsafe { ClientToScreen(self.hwnd, &mut pt); }
        self.tooltip.show(text, pt.x, pt.y, self.pal, self.dpi);
    }

    fn handle_lbutton_down(&mut self, x: i32, y: i32) {
        let fx = x as f32;
        let fy = y as f32;

        if self.in_settings {
            let act = self.settings_page.click(fx, fy);
            self.handle_settings_action(act);
            return;
        }

        self.show_tooltip = false;
        self.tooltip.hide();

        match hit_test(&self.tab_layout, fx, fy, self.dpi) {
            HitTarget::NewTab => { self.execute_command(CMD_FILE_NEW_TAB); return; }
            HitTarget::TabSearch => { self.open_tab_search(); return; }
            HitTarget::GroupChip(gid) => {
                if let Some(g) = self.state.find_group_mut(gid) {
                    g.collapsed = !g.collapsed;
                }
                self.relayout();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                return;
            }
            HitTarget::TabClose(idx) => { self.close_tab(idx, true); return; }
            HitTarget::Tab(idx) => {
                self.switch_to_tab(idx);
                if !self.state.docs[idx].pinned {
                    self.drag = Some(DragState {
                        doc_idx: idx,
                        start_x: x,
                        current_x: x,
                        active: false,
                    });
                    unsafe { SetCapture(self.hwnd); }
                }
                return;
            }
            _ => {}
        }

        if self.gear_rect.contains(fx, fy) {
            self.open_settings_page();
            return;
        }

        if let Some(&(btn, r)) = self.fmt_rects.iter().find(|(_, r)| r.contains(fx, fy)) {
            self.handle_format_button(btn, r);
            return;
        }

        for (i, r) in self.menu_rects.iter().enumerate() {
            if r.contains(fx, fy) {
                let mut pt = POINT { x: r.x as i32, y: (r.y + r.h + 2.0) as i32 };
                unsafe { ClientToScreen(self.hwnd, &mut pt); }
                self.open_menu_bar_popup(i, pt.x, pt.y);
                return;
            }
        }

        match self.find_bar.hit_test(fx, fy) {
            FindHit::ToggleReplace => {
                self.find_bar.show_replace = !self.find_bar.show_replace;
                self.relayout();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                return;
            }
            FindHit::Prev => { self.find_step(false); return; }
            FindHit::Next => { self.find_step(true); return; }
            FindHit::MatchCase => {
                self.find_bar.match_case = !self.find_bar.match_case;
                self.update_find_count();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                return;
            }
            FindHit::Wrap => {
                self.find_bar.wrap_around = !self.find_bar.wrap_around;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                return;
            }
            FindHit::Close => {
                self.find_bar.close();
                self.relayout();
                self.editor.focus();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                return;
            }
            FindHit::ReplaceOne => { self.replace_one(); return; }
            FindHit::ReplaceAll => { self.replace_all(); return; }
            FindHit::None => {}
        }

        if self.state.settings.show_status_bar {
            if self.status_rects[0].contains(fx, fy) { self.execute_command(CMD_EDIT_GOTO); }
            else if self.status_rects[1].contains(fx, fy) { self.open_zoom_menu(x, y); }
            else if self.status_rects[2].contains(fx, fy) { self.open_eol_menu(x, y); }
            else if self.status_rects[3].contains(fx, fy) { self.open_encoding_menu(x, y); }
        }
    }

    fn handle_settings_action(&mut self, act: SettingsAction) {
        match act {
            SettingsAction::None => {}
            SettingsAction::Back => self.close_settings_page(),
            SettingsAction::ThemeDropdown(x, y) => {
                let mut pt = POINT { x: x as i32, y: y as i32 };
                unsafe { ClientToScreen(self.hwnd, &mut pt); }
                let cur = self.state.settings.theme;
                let items = vec![
                    MenuItemSpec::action_checked(CMD_VIEW_THEME_SYSTEM, "Use system setting", "", cur == ThemeMode::System),
                    MenuItemSpec::action_checked(CMD_VIEW_THEME_LIGHT, "Light", "", cur == ThemeMode::Light),
                    MenuItemSpec::action_checked(CMD_VIEW_THEME_DARK, "Dark", "", cur == ThemeMode::Dark),
                ];
                let cmd = show_popup_menu(self.hwnd, pt.x, pt.y, &items);
                if cmd != 0 { self.execute_command(cmd); }
            }
            SettingsAction::SetAccent(ac) => {
                self.state.settings.accent = ac;
                self.refresh_theme();
                self.last_dirty_save = true;
            }
            SettingsAction::OpenFontPicker => {
                if choose_font_dialog(self.hwnd, &mut self.state.settings) {
                    self.editor.apply_theme_and_font(&self.pal, &self.state.settings, self.dpi);
                    self.last_dirty_save = true;
                    unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                }
            }
            SettingsAction::ToggleWordWrap => {
                self.state.settings.word_wrap_default = !self.state.settings.word_wrap_default;
                let w = self.state.settings.word_wrap_default;
                self.state.active_doc_mut().word_wrap = w;
                self.editor.set_word_wrap(w);
                self.start_anim();
                self.last_dirty_save = true;
            }
            SettingsAction::ToggleFormatting => {
                self.state.settings.formatting_enabled = !self.state.settings.formatting_enabled;
                self.start_anim();
                self.last_dirty_save = true;
            }
            SettingsAction::OpenFilesDropdown(x, y) => {
                let mut pt = POINT { x: x as i32, y: y as i32 };
                unsafe { ClientToScreen(self.hwnd, &mut pt); }
                let cur = self.state.settings.open_files_mode;
                let items = vec![
                    MenuItemSpec::action_checked(1, "Open in a new tab", "", cur == OpenFilesMode::NewTab),
                    MenuItemSpec::action_checked(2, "Open in a new window", "", cur == OpenFilesMode::NewWindow),
                ];
                match show_popup_menu(self.hwnd, pt.x, pt.y, &items) {
                    1 => self.state.settings.open_files_mode = OpenFilesMode::NewTab,
                    2 => self.state.settings.open_files_mode = OpenFilesMode::NewWindow,
                    _ => {}
                }
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            SettingsAction::StartModeDropdown(x, y) => {
                let mut pt = POINT { x: x as i32, y: y as i32 };
                unsafe { ClientToScreen(self.hwnd, &mut pt); }
                let cur = self.state.settings.restore_session;
                let items = vec![
                    MenuItemSpec::action_checked(1, "Restore previous session", "", cur),
                    MenuItemSpec::action_checked(2, "Start new session", "", !cur),
                ];
                match show_popup_menu(self.hwnd, pt.x, pt.y, &items) {
                    1 => self.state.settings.restore_session = true,
                    2 => self.state.settings.restore_session = false,
                    _ => {}
                }
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            SettingsAction::ToggleRecentFiles => {
                self.state.settings.show_recent_files = !self.state.settings.show_recent_files;
                self.start_anim();
                self.last_dirty_save = true;
            }
            SettingsAction::ToggleLineNumbers => {
                self.state.settings.show_line_numbers = !self.state.settings.show_line_numbers;
                self.start_anim();
                self.last_dirty_save = true;
            }
            SettingsAction::ToggleAlwaysOnTop => {
                self.state.settings.always_on_top = !self.state.settings.always_on_top;
                self.apply_always_on_top();
                self.start_anim();
                self.last_dirty_save = true;
            }
            SettingsAction::ToggleTabHover => {
                self.state.settings.tab_hover_preview = !self.state.settings.tab_hover_preview;
                self.start_anim();
                self.last_dirty_save = true;
            }
            SettingsAction::ToggleSmoothAnim => {
                self.state.settings.smooth_animations = !self.state.settings.smooth_animations;
                self.settings_page.sync_targets(&self.state.settings, true);
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            SettingsAction::ToggleHighlightLine => {
                self.state.settings.highlight_active_line = !self.state.settings.highlight_active_line;
                self.start_anim();
                self.last_dirty_save = true;
            }
            SettingsAction::ShowShortcuts => {
                let msg = to_wide(
                    "Tab & Group Shortcuts:\n\
                    Ctrl+N  New tab\n\
                    Ctrl+W  Close tab\n\
                    Ctrl+Shift+T  Reopen closed tab / group\n\
                    Ctrl+Shift+D  Duplicate tab\n\
                    Ctrl+Shift+A  Search tabs\n\
                    Ctrl+Alt+G  New tab group\n\
                    Ctrl+Alt+P  Pin / Unpin tab\n\n\
                    Formatting Shortcuts:\n\
                    Ctrl+B  Bold\n\
                    Ctrl+I  Italic\n\
                    Ctrl+Shift+X  Strikethrough\n\
                    Ctrl+K  Insert link\n\
                    Ctrl+Shift+H  Highlight selection\n\
                    Ctrl+Shift+L  Bullet list\n\
                    Ctrl+Alt+1..6  Heading 1–6  (Ctrl+Alt+0 Normal)"
                );
                let cap = to_wide("CrunchPad Keyboard Shortcuts");
                unsafe { MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONINFORMATION); }
            }
            SettingsAction::OpenDataFolder => {
                if let Some(p) = AppState::session_path() {
                    if let Some(dir) = p.parent() {
                        let _ = fs::create_dir_all(dir);
                        let exe = to_wide("explorer.exe");
                        let arg = to_wide(&dir.to_string_lossy());
                        unsafe { ShellExecuteW(self.hwnd, ptr::null(), exe.as_ptr(), arg.as_ptr(), ptr::null(), SW_SHOW); }
                    }
                }
            }
            SettingsAction::ResetDefaults => {
                let bounds = self.state.settings.window_bounds.clone();
                let recent = self.state.settings.recent_files.clone();
                self.state.settings = Settings::default();
                self.state.settings.window_bounds = bounds;
                self.state.settings.recent_files = recent;
                self.refresh_theme();
                self.apply_always_on_top();
                self.settings_page.sync_targets(&self.state.settings, false);
                self.start_anim();
                self.last_dirty_save = true;
            }
        }
    }

    fn handle_format_button(&mut self, btn: FmtBtn, r: RectF) {
        self.tooltip.hide();
        let mut pt = POINT { x: r.x as i32, y: (r.y + r.h + 2.0) as i32 };
        unsafe { ClientToScreen(self.hwnd, &mut pt); }

        match btn {
            FmtBtn::Heading => {
                let items = vec![
                    MenuItemSpec::action(CMD_FMT_HEADING_TITLE, "Title  (26pt)", ""),
                    MenuItemSpec::action(CMD_FMT_HEADING_SUBTITLE, "Subtitle  (18pt)", ""),
                    MenuItemSpec::Separator,
                    MenuItemSpec::action(CMD_FMT_H1, "Heading 1", "Ctrl+Alt+1"),
                    MenuItemSpec::action(CMD_FMT_H2, "Heading 2", "Ctrl+Alt+2"),
                    MenuItemSpec::action(CMD_FMT_H3, "Heading 3", "Ctrl+Alt+3"),
                    MenuItemSpec::action(CMD_FMT_H4, "Heading 4", "Ctrl+Alt+4"),
                    MenuItemSpec::action(CMD_FMT_H5, "Heading 5", "Ctrl+Alt+5"),
                    MenuItemSpec::action(CMD_FMT_H6, "Heading 6", "Ctrl+Alt+6"),
                    MenuItemSpec::Separator,
                    MenuItemSpec::action(CMD_FMT_HEADING_NORMAL, "Body (Normal)", "Ctrl+Alt+0"),
                ];
                let cmd = show_popup_menu(self.hwnd, pt.x, pt.y, &items);
                if cmd != 0 { self.execute_command(cmd); }
            }
            FmtBtn::List => {
                let items = vec![
                    MenuItemSpec::action_checked(CMD_FMT_LIST_BULLET, "Bulleted list", "Ctrl+Shift+L", self.fmt_state.is_bullet),
                    MenuItemSpec::action_checked(CMD_FMT_LIST_NUMBER, "Numbered list", "", self.fmt_state.is_numbered),
                    MenuItemSpec::action(CMD_FMT_LIST_CHECK, "Checklist item  ☐", ""),
                ];
                let cmd = show_popup_menu(self.hwnd, pt.x, pt.y, &items);
                if cmd != 0 { self.execute_command(cmd); }
            }
            FmtBtn::Bold => self.execute_command(CMD_FMT_BOLD),
            FmtBtn::Italic => self.execute_command(CMD_FMT_ITALIC),
            FmtBtn::Strike => self.execute_command(CMD_FMT_STRIKE),
            FmtBtn::Link => self.execute_command(CMD_FMT_LINK),
            FmtBtn::Table => {
                self.tooltip.hide();
                if self.fmt_state.in_table || self.editor.has_any_table() {
                    let items = vec![
                        MenuItemSpec::action(CMD_TBL_INSERT_NEW, "Insert new table...", ""),
                        MenuItemSpec::Separator,
                        MenuItemSpec::action(CMD_TBL_ADD_ROW_BELOW, "Add row below", ""),
                        MenuItemSpec::action(CMD_TBL_ADD_ROW_ABOVE, "Add row above", ""),
                        MenuItemSpec::action(CMD_TBL_DEL_ROW, "Delete row", ""),
                        MenuItemSpec::Separator,
                        MenuItemSpec::action(CMD_TBL_ADD_COL_RIGHT, "Add column right", ""),
                        MenuItemSpec::action(CMD_TBL_ADD_COL_LEFT, "Add column left", ""),
                        MenuItemSpec::action(CMD_TBL_DEL_COL, "Delete column", ""),
                        MenuItemSpec::Separator,
                        MenuItemSpec::action(CMD_TBL_DELETE, "Delete entire table", ""),
                    ];
                    let cmd = show_popup_menu(self.hwnd, pt.x, pt.y, &items);
                    if cmd == CMD_TBL_INSERT_NEW {
                        self.open_table_picker_at(pt.x, pt.y);
                    } else if cmd != 0 {
                        self.execute_command(cmd);
                    }
                } else {
                    self.open_table_picker_at(pt.x, pt.y);
                }
            }
            FmtBtn::Highlight => {
                let hl_list = highlight_palette(self.pal.dark);
                let mut items: Vec<MenuItemSpec> = hl_list
                    .iter()
                    .map(|&(idx, name, col)| {
                        MenuItemSpec::action_dot(
                            CMD_FMT_HIGHLIGHT_NONE + idx as u32,
                            name,
                            col,
                            self.state.settings.active_highlight_idx == idx,
                        )
                    })
                    .collect();
                items.push(MenuItemSpec::Separator);
                items.push(MenuItemSpec::action(CMD_FMT_HIGHLIGHT_NONE, "Remove highlight", ""));
                let cmd = show_popup_menu(self.hwnd, pt.x, pt.y, &items);
                if cmd != 0 { self.execute_command(cmd); }
            }
            FmtBtn::Clear => self.execute_command(CMD_FMT_CLEAR),
        }
    }

    fn handle_lbutton_up(&mut self, x: i32, _y: i32) {
        if let Some(drag) = self.drag.take() {
            unsafe { ReleaseCapture(); }
            if drag.active {
                let (target_idx, group_change) =
                    compute_drop_target(&self.state, &self.tab_layout, drag.doc_idx, x as f32);
                if drag.doc_idx < self.state.docs.len() {
                    let active_id = self.state.active_doc().id;
                    let mut doc = self.state.docs.remove(drag.doc_idx);
                    if let Some(new_gid) = group_change {
                        doc.group_id = new_gid;
                    }
                    let insert_at = target_idx.min(self.state.docs.len());
                    self.state.docs.insert(insert_at, doc);
                    self.state.normalize_order();
                    self.state.active_idx = self
                        .state
                        .docs
                        .iter()
                        .position(|d| d.id == active_id)
                        .unwrap_or(0);
                    self.last_dirty_save = true;
                }
            }
            self.relayout();
            unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
        }
    }

    fn handle_rbutton_up(&mut self, x: i32, y: i32) {
        let mut pt = POINT { x, y };
        unsafe { ClientToScreen(self.hwnd, &mut pt); }

        match hit_test(&self.tab_layout, x as f32, y as f32, self.dpi) {
            HitTarget::GroupChip(gid) => self.open_group_context_menu(gid, pt.x, pt.y),
            HitTarget::Tab(idx) | HitTarget::TabClose(idx) => self.open_tab_context_menu(idx, pt.x, pt.y),
            HitTarget::Caption => {
                let items = vec![
                    MenuItemSpec::action(CMD_FILE_NEW_TAB, "New tab", "Ctrl+N"),
                    MenuItemSpec::action_enabled(
                        CMD_TAB_REOPEN_CLOSED,
                        "Reopen closed tab",
                        "Ctrl+Shift+T",
                        !self.state.closed_stack.is_empty(),
                    ),
                    MenuItemSpec::action(CMD_TAB_SEARCH, "Search tabs...", "Ctrl+Shift+A"),
                ];
                let cmd = show_popup_menu(self.hwnd, pt.x, pt.y, &items);
                if cmd != 0 { self.execute_command(cmd); }
            }
            _ => {}
        }
    }

    fn open_menu_at(&mut self, idx: usize) {
        if idx < 3 {
            let r = self.menu_rects[idx];
            let mut pt = POINT { x: r.x as i32, y: (r.y + r.h + 2.0) as i32 };
            unsafe { ClientToScreen(self.hwnd, &mut pt); }
            self.open_menu_bar_popup(idx, pt.x, pt.y);
        }
    }

    fn open_menu_bar_popup(&mut self, menu_idx: usize, sx: i32, sy: i32) {
        let items = match menu_idx {
            0 => {
                let mut recent_items: Vec<MenuItemSpec> = if self.state.settings.show_recent_files {
                    self.state
                        .settings
                        .recent_files
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            let name = Path::new(p).file_name().and_then(|n| n.to_str()).unwrap_or(p);
                            MenuItemSpec::action(CMD_RECENT_BASE + i as u32, &format!("{}  —  {}", name, p), "")
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                if recent_items.is_empty() {
                    recent_items.push(MenuItemSpec::action_enabled(0, "(No recent files)", "", false));
                } else {
                    recent_items.push(MenuItemSpec::Separator);
                    recent_items.push(MenuItemSpec::action(CMD_RECENT_CLEAR, "Clear recent list", ""));
                }

                vec![
                    MenuItemSpec::action(CMD_FILE_NEW_TAB, "New tab", "Ctrl+N"),
                    MenuItemSpec::action(CMD_FILE_NEW_WINDOW, "New window", "Ctrl+Shift+N"),
                    MenuItemSpec::action(CMD_FILE_OPEN, "Open...", "Ctrl+O"),
                    MenuItemSpec::submenu("Open recent", recent_items),
                    MenuItemSpec::Separator,
                    MenuItemSpec::action(CMD_FILE_SAVE, "Save", "Ctrl+S"),
                    MenuItemSpec::action(CMD_FILE_SAVE_AS, "Save as...", "Ctrl+Shift+S"),
                    MenuItemSpec::action(CMD_FILE_SAVE_ALL, "Save all", "Ctrl+Alt+S"),
                    MenuItemSpec::action_enabled(CMD_FILE_RELOAD, "Reload from disk", "", self.state.active_doc().path.is_some()),
                    MenuItemSpec::Separator,
                    MenuItemSpec::action(CMD_FILE_PRINT, "Print...", "Ctrl+P"),
                    MenuItemSpec::Separator,
                    MenuItemSpec::action(CMD_FILE_CLOSE_TAB, "Close tab", "Ctrl+W"),
                    MenuItemSpec::action_enabled(CMD_TAB_REOPEN_CLOSED, "Reopen closed tab", "Ctrl+Shift+T", !self.state.closed_stack.is_empty()),
                    MenuItemSpec::action(CMD_FILE_CLOSE_WINDOW, "Close window", "Ctrl+Shift+W"),
                    MenuItemSpec::action(CMD_FILE_EXIT, "Exit", ""),
                ]
            }
            1 => vec![
                MenuItemSpec::action_enabled(CMD_EDIT_UNDO, "Undo", "Ctrl+Z", self.editor.can_undo()),
                MenuItemSpec::action_enabled(CMD_EDIT_REDO, "Redo", "Ctrl+Y", self.editor.can_redo()),
                MenuItemSpec::Separator,
                MenuItemSpec::action(CMD_EDIT_CUT, "Cut", "Ctrl+X"),
                MenuItemSpec::action(CMD_EDIT_COPY, "Copy", "Ctrl+C"),
                MenuItemSpec::action(CMD_EDIT_PASTE, "Paste", "Ctrl+V"),
                MenuItemSpec::action(CMD_EDIT_DELETE, "Delete", "Del"),
                MenuItemSpec::Separator,
                MenuItemSpec::action(CMD_EDIT_FIND, "Find", "Ctrl+F"),
                MenuItemSpec::action(CMD_EDIT_FIND_NEXT, "Find next", "F3"),
                MenuItemSpec::action(CMD_EDIT_FIND_PREV, "Find previous", "Shift+F3"),
                MenuItemSpec::action(CMD_EDIT_REPLACE, "Replace", "Ctrl+H"),
                MenuItemSpec::action(CMD_EDIT_GOTO, "Go to", "Ctrl+G"),
                MenuItemSpec::Separator,
                MenuItemSpec::action(CMD_EDIT_SELECT_ALL, "Select all", "Ctrl+A"),
                MenuItemSpec::action(CMD_EDIT_TIME_DATE, "Time/Date", "F5"),
                MenuItemSpec::Separator,
                MenuItemSpec::action(CMD_EDIT_FONT, "Font...", ""),
            ],
            _ => {
                let doc = self.state.active_doc();
                vec![
                    MenuItemSpec::submenu(
                        "Zoom",
                        vec![
                            MenuItemSpec::action(CMD_VIEW_ZOOM_IN, "Zoom in", "Ctrl+="),
                            MenuItemSpec::action(CMD_VIEW_ZOOM_OUT, "Zoom out", "Ctrl+-"),
                            MenuItemSpec::action(CMD_VIEW_ZOOM_RESET, "Restore default zoom", "Ctrl+0"),
                        ],
                    ),
                    MenuItemSpec::submenu(
                        "Theme",
                        vec![
                            MenuItemSpec::action_checked(CMD_VIEW_THEME_SYSTEM, "Use system setting", "", self.state.settings.theme == ThemeMode::System),
                            MenuItemSpec::action_checked(CMD_VIEW_THEME_LIGHT, "Light", "", self.state.settings.theme == ThemeMode::Light),
                            MenuItemSpec::action_checked(CMD_VIEW_THEME_DARK, "Dark", "", self.state.settings.theme == ThemeMode::Dark),
                        ],
                    ),
                    MenuItemSpec::Separator,
                    MenuItemSpec::action_checked(CMD_VIEW_STATUS_BAR, "Status bar", "", self.state.settings.show_status_bar),
                    MenuItemSpec::action_checked(CMD_VIEW_WORD_WRAP, "Word wrap", "Alt+Z", doc.word_wrap),
                    MenuItemSpec::action_checked(CMD_VIEW_LINE_NUMBERS, "Line numbers", "", self.state.settings.show_line_numbers),
                    MenuItemSpec::action_checked(CMD_VIEW_ALWAYS_ON_TOP, "Always on top", "", self.state.settings.always_on_top),
                    MenuItemSpec::Separator,
                    MenuItemSpec::action(CMD_TAB_SEARCH, "Search tabs...", "Ctrl+Shift+A"),
                    MenuItemSpec::action(CMD_TAB_ADD_NEW_GROUP, "New tab group...", "Ctrl+Alt+G"),
                    MenuItemSpec::action(CMD_SETTINGS, "Settings", ""),
                ]
            }
        };
        let cmd = show_popup_menu(self.hwnd, sx, sy, &items);
        if cmd != 0 { self.execute_command(cmd); }
    }

    fn open_tab_context_menu(&mut self, idx: usize, sx: i32, sy: i32) {
        self.switch_to_tab(idx);
        let doc = &self.state.docs[idx];
        let mut group_sub = vec![MenuItemSpec::action(CMD_TAB_ADD_NEW_GROUP, "New group...", "Ctrl+Alt+G")];
        if !self.state.groups.is_empty() {
            group_sub.push(MenuItemSpec::Separator);
            for (gi, g) in self.state.groups.iter().enumerate().take(90) {
                let (cr, cg, cb) = g.color.rgb(self.pal.dark);
                let name = if g.name.is_empty() { "Unnamed group" } else { &g.name };
                group_sub.push(MenuItemSpec::action_dot(CMD_TAB_ADD_TO_GROUP_BASE + gi as u32, name, Rgb::new(cr, cg, cb), doc.group_id == Some(g.id)));
            }
        }
        let mut closed_sub = Vec::new();
        for (rev_i, entry) in self.state.closed_stack.iter().rev().take(12).enumerate() {
            let label = match entry {
                ClosedEntry::Tab(ct) => ct.doc.display_title(),
                ClosedEntry::Group { group, tabs } => format!("Group: {} ({} tabs)", group.name, tabs.len()),
            };
            closed_sub.push(MenuItemSpec::action(CMD_REOPEN_SPECIFIC_BASE + rev_i as u32, &label, ""));
        }
        let mut items = vec![
            MenuItemSpec::action(CMD_FILE_NEW_TAB, "New tab", "Ctrl+N"),
            MenuItemSpec::action(CMD_TAB_DUPLICATE, "Duplicate", "Ctrl+Shift+D"),
            MenuItemSpec::action_checked(CMD_TAB_PIN_TOGGLE, if doc.pinned { "Unpin tab" } else { "Pin tab" }, "Ctrl+Alt+P", doc.pinned),
            MenuItemSpec::action_checked(CMD_TAB_LOCK_TOGGLE, "Lock tab (Read-only)", "", doc.read_only),
            MenuItemSpec::action(CMD_TAB_RENAME_CUSTOM, "Rename tab...", ""),
            MenuItemSpec::Separator,
            MenuItemSpec::submenu("Add tab to group", group_sub),
        ];
        if doc.group_id.is_some() {
            items.push(MenuItemSpec::action(CMD_TAB_REMOVE_FROM_GROUP, "Remove from group", ""));
        }
        items.push(MenuItemSpec::Separator);
        items.push(MenuItemSpec::action_enabled(CMD_TAB_REOPEN_CLOSED, "Reopen closed tab", "Ctrl+Shift+T", !self.state.closed_stack.is_empty()));
        if !closed_sub.is_empty() {
            items.push(MenuItemSpec::submenu("Recently closed", closed_sub));
        }
        items.push(MenuItemSpec::action(CMD_TAB_SEARCH, "Search tabs...", "Ctrl+Shift+A"));
        items.push(MenuItemSpec::action(CMD_TAB_MOVE_NEW_WINDOW, "Move tab to new window", ""));
        if doc.path.is_some() {
            items.push(MenuItemSpec::Separator);
            items.push(MenuItemSpec::action(CMD_TAB_COPY_PATH, "Copy file path", ""));
            items.push(MenuItemSpec::action(CMD_TAB_REVEAL_EXPLORER, "Reveal in File Explorer", ""));
        }
        items.push(MenuItemSpec::Separator);
        items.push(MenuItemSpec::action_enabled(CMD_FILE_CLOSE_TAB, "Close tab", "Ctrl+W", !doc.pinned));
        items.push(MenuItemSpec::action(CMD_TAB_CLOSE_OTHERS, "Close other tabs", ""));
        items.push(MenuItemSpec::action(CMD_TAB_CLOSE_RIGHT, "Close tabs to the right", ""));
        items.push(MenuItemSpec::action(CMD_TAB_CLOSE_LEFT, "Close tabs to the left", ""));

        let cmd = show_popup_menu(self.hwnd, sx, sy, &items);
        if cmd != 0 { self.execute_command(cmd); }
    }

    fn open_group_context_menu(&mut self, gid: u64, sx: i32, sy: i32) {
        let Some(g) = self.state.find_group(gid) else { return; };
        let collapsed = g.collapsed;
        let cur_color = g.color;
        let color_sub: Vec<MenuItemSpec> = GroupColor::all()
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let (r, gg, b) = c.rgb(self.pal.dark);
                MenuItemSpec::action_dot(CMD_GROUP_COLOR_BASE + i as u32, c.name(), Rgb::new(r, gg, b), *c == cur_color)
            })
            .collect();
        let items = vec![
            MenuItemSpec::action(CMD_GROUP_EDIT, "Name & color...", ""),
            MenuItemSpec::submenu("Group color", color_sub),
            MenuItemSpec::Separator,
            MenuItemSpec::action(CMD_GROUP_NEW_TAB, "New tab in group", ""),
            MenuItemSpec::action(CMD_GROUP_TOGGLE_COLLAPSE, if collapsed { "Expand group" } else { "Collapse group" }, ""),
            MenuItemSpec::action(CMD_GROUP_DUPLICATE_ALL, "Duplicate group", ""),
            MenuItemSpec::action(CMD_GROUP_SAVE_ALL, "Save all in group", ""),
            MenuItemSpec::Separator,
            MenuItemSpec::action(CMD_GROUP_UNGROUP, "Ungroup", ""),
            MenuItemSpec::action(CMD_GROUP_CLOSE, "Close group", ""),
        ];
        match show_popup_menu(self.hwnd, sx, sy, &items) {
            CMD_GROUP_EDIT => self.edit_group_popover(gid, sx, sy),
            CMD_GROUP_NEW_TAB => {
                self.sync_active_doc_from_editor();
                let id = self.state.alloc_id();
                let mut d = Document::new_untitled(id, self.state.settings.word_wrap_default);
                d.group_id = Some(gid);
                if let Some(g) = self.state.find_group_mut(gid) { g.collapsed = false; }
                let insert_pos = self.state.docs.iter().rposition(|doc| doc.group_id == Some(gid)).map(|p| p + 1).unwrap_or(self.state.docs.len());
                self.state.docs.insert(insert_pos, d);
                self.state.active_idx = insert_pos;
                self.load_active_doc_into_editor();
                self.relayout();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_GROUP_TOGGLE_COLLAPSE => {
                if let Some(gr) = self.state.find_group_mut(gid) { gr.collapsed = !gr.collapsed; }
                self.relayout();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_GROUP_DUPLICATE_ALL => {
                self.sync_active_doc_from_editor();
                let new_gid = self.state.create_group(
                    format!("{} (Copy)", self.state.find_group(gid).map(|g| g.name.as_str()).unwrap_or("Group")),
                    self.state.find_group(gid).map(|g| g.color),
                );
                let clones: Vec<Document> = self.state.docs.iter().filter(|d| d.group_id == Some(gid)).cloned().collect();
                for mut c in clones {
                    c.id = self.state.alloc_id();
                    c.path = None;
                    c.dirty = !c.text.is_empty();
                    c.group_id = Some(new_gid);
                    self.state.docs.push(c);
                }
                self.state.normalize_order();
                self.relayout();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_GROUP_SAVE_ALL => {
                self.sync_active_doc_from_editor();
                let idxs: Vec<usize> = self.state.docs.iter().enumerate().filter(|(_, d)| d.group_id == Some(gid) && d.dirty).map(|(i, _)| i).collect();
                let prev = self.state.active_idx;
                for i in idxs { self.switch_to_tab(i); self.save_active(false); }
                self.switch_to_tab(prev);
            }
            CMD_GROUP_UNGROUP => {
                for d in &mut self.state.docs { if d.group_id == Some(gid) { d.group_id = None; } }
                self.state.groups.retain(|gr| gr.id != gid);
                self.relayout();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_GROUP_CLOSE => self.close_group(gid),
            c if (CMD_GROUP_COLOR_BASE..CMD_GROUP_COLOR_BASE + 9).contains(&c) => {
                let ci = (c - CMD_GROUP_COLOR_BASE) as usize;
                if let Some(gr) = self.state.find_group_mut(gid) { gr.color = GroupColor::all()[ci]; }
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            _ => {}
        }
    }

    fn edit_group_popover(&mut self, gid: u64, anchor_x: i32, anchor_y: i32) {
        let Some(g) = self.state.find_group(gid) else { return; };
        let (name, color) = (g.name.clone(), g.color);
        self.popup_open = true;
        let act = show_group_editor_dialog(self.hwnd, self.hinstance, &name, color, false, anchor_x, anchor_y, self.pal, self.dpi);
        self.popup_open = false;
        match act {
            GroupEditAction::Save { name, color } => {
                if let Some(gr) = self.state.find_group_mut(gid) { gr.name = name; gr.color = color; }
                self.last_dirty_save = true;
                self.relayout();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            GroupEditAction::Ungroup => {
                for d in &mut self.state.docs { if d.group_id == Some(gid) { d.group_id = None; } }
                self.state.groups.retain(|gr| gr.id != gid);
                self.relayout();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            GroupEditAction::CloseGroup => self.close_group(gid),
            GroupEditAction::Cancel => {}
        }
    }

    fn close_group(&mut self, gid: u64) {
        self.sync_active_doc_from_editor();
        let Some(group) = self.state.find_group(gid).cloned() else { return; };
        let mut closed_tabs = Vec::new();
        let mut i = 0;
        while i < self.state.docs.len() {
            if self.state.docs[i].group_id == Some(gid) {
                let d = self.state.docs.remove(i);
                closed_tabs.push(ClosedTab { doc: d, original_index: i, group_snapshot: Some(group.clone()) });
            } else {
                i += 1;
            }
        }
        self.state.groups.retain(|gr| gr.id != gid);
        if !closed_tabs.is_empty() {
            let n = closed_tabs.len();
            self.state.push_closed(ClosedEntry::Group { group, tabs: closed_tabs });
            self.flash_status(&format!("Closed group ({} tabs) — Ctrl+Shift+T to reopen", n));
        }
        if self.state.docs.is_empty() {
            let new_id = self.state.alloc_id();
            let wrap = self.state.settings.word_wrap_default;
            self.state.docs.push(Document::new_untitled(new_id, wrap));
            self.state.active_idx = 0;
        } else {
            self.state.active_idx = self.state.active_idx.min(self.state.docs.len() - 1);
        }
        self.load_active_doc_into_editor();
        self.relayout();
        self.last_dirty_save = true;
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn open_zoom_menu(&mut self, x: i32, y: i32) {
        let mut pt = POINT { x, y };
        unsafe { ClientToScreen(self.hwnd, &mut pt); }
        let items = vec![
            MenuItemSpec::action(CMD_VIEW_ZOOM_IN, "Zoom in", "Ctrl+="),
            MenuItemSpec::action(CMD_VIEW_ZOOM_OUT, "Zoom out", "Ctrl+-"),
            MenuItemSpec::action(CMD_VIEW_ZOOM_RESET, "Restore default zoom (100%)", "Ctrl+0"),
        ];
        let cmd = show_popup_menu(self.hwnd, pt.x, pt.y - 90, &items);
        if cmd != 0 { self.execute_command(cmd); }
    }

    fn open_eol_menu(&mut self, x: i32, y: i32) {
        let mut pt = POINT { x, y };
        unsafe { ClientToScreen(self.hwnd, &mut pt); }
        let cur = self.state.active_doc().line_ending;
        let items = vec![
            MenuItemSpec::action_checked(CMD_EOL_CRLF, "Windows (CRLF)", "", cur == LineEnding::Crlf),
            MenuItemSpec::action_checked(CMD_EOL_LF, "Unix (LF)", "", cur == LineEnding::Lf),
            MenuItemSpec::action_checked(CMD_EOL_CR, "Macintosh (CR)", "", cur == LineEnding::Cr),
        ];
        let cmd = show_popup_menu(self.hwnd, pt.x, pt.y - 90, &items);
        if cmd != 0 { self.execute_command(cmd); }
    }

    fn open_encoding_menu(&mut self, x: i32, y: i32) {
        let mut pt = POINT { x, y };
        unsafe { ClientToScreen(self.hwnd, &mut pt); }
        let cur = self.state.active_doc().encoding;
        let has_path = self.state.active_doc().path.is_some();
        let reopen_sub: Vec<MenuItemSpec> = Encoding::all()
            .iter()
            .enumerate()
            .map(|(i, e)| MenuItemSpec::action_enabled(CMD_ENC_REOPEN_BASE + i as u32, e.display_name(), "", has_path))
            .collect();
        let items = vec![
            MenuItemSpec::action_checked(CMD_ENC_UTF8, "Save as UTF-8", "", cur == Encoding::Utf8),
            MenuItemSpec::action_checked(CMD_ENC_UTF8_BOM, "Save as UTF-8 with BOM", "", cur == Encoding::Utf8Bom),
            MenuItemSpec::action_checked(CMD_ENC_UTF16_LE, "Save as UTF-16 LE", "", cur == Encoding::Utf16Le),
            MenuItemSpec::action_checked(CMD_ENC_UTF16_BE, "Save as UTF-16 BE", "", cur == Encoding::Utf16Be),
            MenuItemSpec::action_checked(CMD_ENC_ANSI, "Save as ANSI", "", cur == Encoding::Ansi),
            MenuItemSpec::Separator,
            MenuItemSpec::submenu("Reopen with encoding", reopen_sub),
        ];
        let cmd = show_popup_menu(self.hwnd, pt.x, pt.y - 165, &items);
        if cmd != 0 { self.execute_command(cmd); }
    }

    fn open_tab_search(&mut self) {
        self.tooltip.hide();
        self.sync_active_doc_from_editor();
        let mut pt = POINT {
            x: self.tab_layout.search_rect.x as i32 - scale_dpi(120, self.dpi),
            y: titlebar_height(self.dpi) + scale_dpi(4, self.dpi),
        };
        unsafe { ClientToScreen(self.hwnd, &mut pt); }
        self.popup_open = true;
        let choice = show_tab_search_dialog(self.hwnd, self.hinstance, &self.state, pt.x, pt.y, self.pal, self.dpi);
        self.popup_open = false;
        match choice {
            TabSearchChoice::SwitchTab(idx) => {
                if let Some(gid) = self.state.docs.get(idx).and_then(|d| d.group_id) {
                    if let Some(g) = self.state.find_group_mut(gid) { g.collapsed = false; }
                }
                self.switch_to_tab(idx);
            }
            TabSearchChoice::ReopenClosed(rev_i) => {
                let len = self.state.closed_stack.len();
                if rev_i < len {
                    let entry = self.state.closed_stack.remove(len - 1 - rev_i);
                    self.restore_closed_entry(entry);
                }
            }
            TabSearchChoice::None => {}
        }
    }

    fn handle_shortcut(&mut self, vk: u32) -> bool {
        let ctrl = unsafe { (GetKeyState(VK_CONTROL as i32) as u16) & 0x8000 != 0 };
        let shift = unsafe { (GetKeyState(VK_SHIFT as i32) as u16) & 0x8000 != 0 };
        let alt = unsafe { (GetKeyState(VK_MENU as i32) as u16) & 0x8000 != 0 };

        if vk == VK_ESCAPE as u32 {
            if self.in_settings { self.close_settings_page(); return true; }
            if self.find_bar.visible {
                self.find_bar.close();
                self.relayout();
                self.editor.focus();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                return true;
            }
        }
        if vk == 0x72 { self.execute_command(if shift { CMD_EDIT_FIND_PREV } else { CMD_EDIT_FIND_NEXT }); return true; }
        if vk == 0x74 { self.execute_command(CMD_EDIT_TIME_DATE); return true; }
        if alt && !ctrl && vk == b'Z' as u32 { self.execute_command(CMD_VIEW_WORD_WRAP); return true; }
        if ctrl && alt {
            match vk as u8 {
                b'P' => { self.execute_command(CMD_TAB_PIN_TOGGLE); return true; }
                b'G' => { self.execute_command(CMD_TAB_ADD_NEW_GROUP); return true; }
                b'S' => { self.execute_command(CMD_FILE_SAVE_ALL); return true; }
                b'0' => { self.execute_command(CMD_FMT_HEADING_NORMAL); return true; }
                b'1' => { self.execute_command(CMD_FMT_H1); return true; }
                b'2' => { self.execute_command(CMD_FMT_H2); return true; }
                b'3' => { self.execute_command(CMD_FMT_H3); return true; }
                b'4' => { self.execute_command(CMD_FMT_H4); return true; }
                b'5' => { self.execute_command(CMD_FMT_H5); return true; }
                b'6' => { self.execute_command(CMD_FMT_H6); return true; }
                _ => {}
            }
        }
        if ctrl && !alt {
            if vk == VK_TAB as u32 {
                let n = self.state.docs.len();
                if n > 1 {
                    let next = if shift { (self.state.active_idx + n - 1) % n } else { (self.state.active_idx + 1) % n };
                    self.switch_to_tab(next);
                }
                return true;
            }
            if (b'1'..=b'8').contains(&(vk as u8)) && !shift {
                let idx = (vk as u8 - b'1') as usize;
                if idx < self.state.docs.len() { self.switch_to_tab(idx); }
                return true;
            }
            if vk == b'9' as u32 && !shift {
                self.switch_to_tab(self.state.docs.len().saturating_sub(1));
                return true;
            }
            match (shift, vk) {
                (false, v) if v == b'B' as u32 => { self.execute_command(CMD_FMT_BOLD); return true; }
                (false, v) if v == b'I' as u32 => { self.execute_command(CMD_FMT_ITALIC); return true; }
                (true, v) if v == b'X' as u32 => { self.execute_command(CMD_FMT_STRIKE); return true; }
                (false, v) if v == b'K' as u32 => { self.execute_command(CMD_FMT_LINK); return true; }
                (true, v) if v == b'H' as u32 => {
                    let idx = self.state.settings.active_highlight_idx;
                    self.execute_command(CMD_FMT_HIGHLIGHT_NONE + idx as u32);
                    return true;
                }
                (true, v) if v == b'L' as u32 => { self.execute_command(CMD_FMT_LIST_BULLET); return true; }
                (false, v) if v == b'N' as u32 => { self.execute_command(CMD_FILE_NEW_TAB); return true; }
                (true, v) if v == b'N' as u32 => { self.execute_command(CMD_FILE_NEW_WINDOW); return true; }
                (false, v) if v == b'O' as u32 => { self.execute_command(CMD_FILE_OPEN); return true; }
                (false, v) if v == b'S' as u32 => { self.execute_command(CMD_FILE_SAVE); return true; }
                (true, v) if v == b'S' as u32 => { self.execute_command(CMD_FILE_SAVE_AS); return true; }
                (false, v) if v == b'P' as u32 => { self.execute_command(CMD_FILE_PRINT); return true; }
                (false, v) if v == b'W' as u32 => { self.execute_command(CMD_FILE_CLOSE_TAB); return true; }
                (true, v) if v == b'W' as u32 => { self.execute_command(CMD_FILE_CLOSE_WINDOW); return true; }
                (true, v) if v == b'T' as u32 => { self.execute_command(CMD_TAB_REOPEN_CLOSED); return true; }
                (true, v) if v == b'D' as u32 => { self.execute_command(CMD_TAB_DUPLICATE); return true; }
                (true, v) if v == b'A' as u32 => { self.execute_command(CMD_TAB_SEARCH); return true; }
                (false, v) if v == b'F' as u32 => { self.execute_command(CMD_EDIT_FIND); return true; }
                (false, v) if v == b'H' as u32 => { self.execute_command(CMD_EDIT_REPLACE); return true; }
                (false, v) if v == b'G' as u32 => { self.execute_command(CMD_EDIT_GOTO); return true; }
                (true, v) if v == b'Z' as u32 => { self.execute_command(CMD_EDIT_REDO); return true; }
                (false, v) if v == b'Y' as u32 => { self.execute_command(CMD_EDIT_REDO); return true; }
                (_, 0xBB) | (_, 0x6B) => { self.execute_command(CMD_VIEW_ZOOM_IN); return true; }
                (_, 0xBD) | (_, 0x6D) => { self.execute_command(CMD_VIEW_ZOOM_OUT); return true; }
                (false, v) if v == b'0' as u32 => { self.execute_command(CMD_VIEW_ZOOM_RESET); return true; }
                _ => {}
            }
        }
        false
    }

    fn open_table_picker_at(&mut self, sx: i32, sy: i32) {
        self.popup_open = true;
        let choice = show_table_picker(self.hwnd, self.hinstance, sx, sy, self.pal, self.dpi);
        self.popup_open = false;
        match choice {
            TablePickerChoice::Rtf(rows, cols) => {
                self.editor.insert_table_rtf(rows, cols, &self.pal);
                self.on_editor_changed();
                self.flash_status(&format!("Inserted {}×{} table", cols, rows));
            }
            TablePickerChoice::Markdown(rows, cols) => {
                self.editor.insert_table_markdown(rows, cols);
                self.on_editor_changed();
                self.flash_status(&format!("Inserted {}×{} Markdown table", cols, rows));
            }
            TablePickerChoice::None => {}
        }
    }

    fn execute_table_op(&mut self, op: crate::table_ops::TableOp, label: &str) {
        if self.editor.apply_table_op(op, &self.pal, &self.state.settings, self.dpi) {
            self.on_fmt_change();
            self.flash_status(label);
        }
    }

    pub fn execute_command(&mut self, cmd: u32) {
        match cmd {
            // Table manipulation commands
            CMD_TBL_ADD_ROW_BELOW => self.execute_table_op(crate::table_ops::TableOp::AddRowBelow, "Added row below"),
            CMD_TBL_ADD_ROW_ABOVE => self.execute_table_op(crate::table_ops::TableOp::AddRowAbove, "Added row above"),
            CMD_TBL_DEL_ROW => self.execute_table_op(crate::table_ops::TableOp::DeleteRow, "Deleted row"),
            CMD_TBL_ADD_COL_RIGHT => self.execute_table_op(crate::table_ops::TableOp::AddColRight, "Added column right"),
            CMD_TBL_ADD_COL_LEFT => self.execute_table_op(crate::table_ops::TableOp::AddColLeft, "Added column left"),
            CMD_TBL_DEL_COL => self.execute_table_op(crate::table_ops::TableOp::DeleteCol, "Deleted column"),
            CMD_TBL_DELETE => self.execute_table_op(crate::table_ops::TableOp::DeleteTable, "Deleted table"),
            // Formatting commands
            CMD_FMT_BOLD => { self.editor.toggle_bold(); self.on_fmt_change(); }
            CMD_FMT_ITALIC => { self.editor.toggle_italic(); self.on_fmt_change(); }
            CMD_FMT_STRIKE => { self.editor.toggle_strike(); self.on_fmt_change(); }
            CMD_FMT_HEADING_TITLE => { self.editor.apply_heading(26, true, false, self.pal.editor_fg); self.on_fmt_change(); }
            CMD_FMT_HEADING_SUBTITLE => { self.editor.apply_heading(18, false, true, self.pal.text_secondary); self.on_fmt_change(); }
            CMD_FMT_H1 => { self.editor.apply_heading(22, true, false, self.pal.editor_fg); self.on_fmt_change(); }
            CMD_FMT_H2 => { self.editor.apply_heading(18, true, false, self.pal.editor_fg); self.on_fmt_change(); }
            CMD_FMT_H3 => { self.editor.apply_heading(15, true, false, self.pal.editor_fg); self.on_fmt_change(); }
            CMD_FMT_H4 => { self.editor.apply_heading(13, true, false, self.pal.editor_fg); self.on_fmt_change(); }
            CMD_FMT_H5 => { self.editor.apply_heading(12, true, false, self.pal.editor_fg); self.on_fmt_change(); }
            CMD_FMT_H6 => { self.editor.apply_heading(11, true, false, self.pal.text_secondary); self.on_fmt_change(); }
            CMD_FMT_HEADING_NORMAL => {
                let sz = self.state.settings.font_size;
                self.editor.apply_heading(sz, self.state.settings.font_bold, self.state.settings.font_italic, self.pal.editor_fg);
                self.on_fmt_change();
            }
            CMD_FMT_LIST_BULLET => { self.editor.apply_list(false); self.on_fmt_change(); }
            CMD_FMT_LIST_NUMBER => { self.editor.apply_list(true); self.on_fmt_change(); }
            CMD_FMT_LIST_CHECK => { self.editor.insert_checklist_item(); self.on_fmt_change(); }
            CMD_FMT_LINK => {
                let sel = self.get_selected_text_short().unwrap_or_default();
                if let Some(url) = show_text_prompt(self.hwnd, self.hinstance, "Insert link", "URL (e.g. https://example.com):", "https://", self.pal, self.dpi) {
                    let u = url.trim();
                    if !u.is_empty() {
                        self.editor.insert_link(&sel, u, self.pal.accent);
                        self.on_fmt_change();
                    }
                }
            }
            CMD_FMT_CLEAR => {
                self.editor.clear_formatting(&self.pal, &self.state.settings);
                self.on_fmt_change();
                self.flash_status("Cleared formatting");
            }
            CMD_FMT_HIGHLIGHT_NONE => {
                self.editor.apply_highlight(None);
                self.on_fmt_change();
            }
            c if (CMD_FMT_HIGHLIGHT_YELLOW..=CMD_FMT_HIGHLIGHT_PURPLE).contains(&c) => {
                let idx = (c - CMD_FMT_HIGHLIGHT_NONE) as u8;
                self.state.settings.active_highlight_idx = idx;
                let pal_list = highlight_palette(self.pal.dark);
                if let Some(&(_, name, col)) = pal_list.iter().find(|&&(i, _, _)| i == idx) {
                    self.editor.apply_highlight(Some(col));
                    self.on_fmt_change();
                    self.flash_status(&format!("Highlighted ({})", name));
                }
            }

            CMD_FILE_NEW_TAB => {
                self.sync_active_doc_from_editor();
                let new_id = self.state.alloc_id();
                let wrap = self.state.settings.word_wrap_default;
                self.state.docs.push(Document::new_untitled(new_id, wrap));
                self.state.active_idx = self.state.docs.len() - 1;
                self.load_active_doc_into_editor();
                self.relayout();
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_FILE_NEW_WINDOW => self.spawn_new_window(None),
            CMD_FILE_OPEN => {
                let paths = open_file_dialog(self.hwnd);
                for p in paths {
                    if self.state.settings.open_files_mode == OpenFilesMode::NewWindow {
                        self.spawn_new_window(Some(&p));
                    } else {
                        self.open_path(&p);
                    }
                }
            }
            CMD_FILE_SAVE => { self.save_active(false); }
            CMD_FILE_SAVE_AS => { self.save_active(true); }
            CMD_FILE_SAVE_ALL => {
                self.sync_active_doc_from_editor();
                let prev = self.state.active_idx;
                let dirty_idxs: Vec<usize> = self.state.docs.iter().enumerate().filter(|(_, d)| d.dirty).map(|(i, _)| i).collect();
                for i in dirty_idxs { self.switch_to_tab(i); self.save_active(false); }
                self.switch_to_tab(prev);
            }
            CMD_FILE_RELOAD => {
                if let Some(p) = self.state.active_doc().path.clone() {
                    if let Ok(bytes) = fs::read(&p) {
                        let (txt, enc, eol) = decode_bytes(&bytes);
                        let d = self.state.active_doc_mut();
                        d.text = txt;
                        d.rtf = if p.to_lowercase().ends_with(".rtf") { Some(String::from_utf8_lossy(&bytes).into_owned()) } else { None };
                        d.encoding = enc;
                        d.line_ending = eol;
                        d.dirty = false;
                        self.load_active_doc_into_editor();
                        self.flash_status("Reloaded from disk");
                    }
                }
            }
            CMD_FILE_PRINT => {
                self.sync_active_doc_from_editor();
                let d = self.state.active_doc().clone();
                print_text(self.hwnd, &d.display_title(), &d.text, &self.state.settings);
            }
            CMD_FILE_CLOSE_TAB => self.close_tab(self.state.active_idx, true),
            CMD_FILE_CLOSE_WINDOW | CMD_FILE_EXIT => unsafe { PostMessageW(self.hwnd, WM_CLOSE, 0, 0); },
            CMD_RECENT_CLEAR => { self.state.settings.recent_files.clear(); self.last_dirty_save = true; }
            c if (CMD_RECENT_BASE..CMD_RECENT_BASE + 20).contains(&c) => {
                let i = (c - CMD_RECENT_BASE) as usize;
                if let Some(p) = self.state.settings.recent_files.get(i).cloned() { self.open_path(&p); }
            }

            CMD_EDIT_UNDO => { self.editor.undo(); self.on_fmt_change(); }
            CMD_EDIT_REDO => { self.editor.redo(); self.on_fmt_change(); }
            CMD_EDIT_CUT => self.editor.cut(),
            CMD_EDIT_COPY => self.editor.copy(),
            CMD_EDIT_PASTE => self.editor.paste(),
            CMD_EDIT_DELETE => self.editor.delete_sel(),
            CMD_EDIT_SELECT_ALL => self.editor.select_all(),
            CMD_EDIT_TIME_DATE => {
                let dt = unsafe {
                    let mut st = std::mem::zeroed();
                    GetLocalTime(&mut st);
                    let hour12 = if st.wHour == 0 { 12 } else if st.wHour > 12 { st.wHour - 12 } else { st.wHour };
                    let ampm = if st.wHour < 12 { "AM" } else { "PM" };
                    format!("{}:{:02} {} {}/{}/{}", hour12, st.wMinute, ampm, st.wMonth, st.wDay, st.wYear)
                };
                self.editor.replace_sel(&dt, true);
            }
            CMD_EDIT_FIND => {
                let sel = self.get_selected_text_short();
                self.find_bar.open(false, sel.as_deref());
                self.relayout();
                self.update_find_count();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_EDIT_REPLACE => {
                let sel = self.get_selected_text_short();
                self.find_bar.open(true, sel.as_deref());
                self.relayout();
                self.update_find_count();
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_EDIT_FIND_NEXT => {
                if !self.find_bar.visible { self.execute_command(CMD_EDIT_FIND); } else { self.find_step(true); }
            }
            CMD_EDIT_FIND_PREV => {
                if !self.find_bar.visible { self.execute_command(CMD_EDIT_FIND); } else { self.find_step(false); }
            }
            CMD_EDIT_GOTO => {
                let (cur_line, _) = self.editor.caret_line_col();
                if let Some(val) = show_text_prompt(self.hwnd, self.hinstance, "Go to line", &format!("Line number (1 - {}):", self.editor.line_count()), &cur_line.to_string(), self.pal, self.dpi) {
                    if let Ok(line) = val.trim().parse::<i32>() {
                        self.editor.goto_line(line);
                        self.editor.focus();
                    }
                }
            }
            CMD_EDIT_FONT => {
                if choose_font_dialog(self.hwnd, &mut self.state.settings) {
                    self.editor.apply_theme_and_font(&self.pal, &self.state.settings, self.dpi);
                    self.last_dirty_save = true;
                    unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                }
            }

            CMD_VIEW_ZOOM_IN => self.set_zoom(self.state.settings.zoom_percent + 10),
            CMD_VIEW_ZOOM_OUT => self.set_zoom(self.state.settings.zoom_percent - 10),
            CMD_VIEW_ZOOM_RESET => self.set_zoom(100),
            CMD_VIEW_STATUS_BAR => {
                self.state.settings.show_status_bar = !self.state.settings.show_status_bar;
                self.relayout();
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_VIEW_WORD_WRAP => {
                let next = !self.state.active_doc().word_wrap;
                self.state.active_doc_mut().word_wrap = next;
                self.state.settings.word_wrap_default = next;
                self.editor.set_word_wrap(next);
                self.last_dirty_save = true;
            }
            CMD_VIEW_LINE_NUMBERS => {
                self.state.settings.show_line_numbers = !self.state.settings.show_line_numbers;
                self.relayout();
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_VIEW_ALWAYS_ON_TOP => {
                self.state.settings.always_on_top = !self.state.settings.always_on_top;
                self.apply_always_on_top();
                self.last_dirty_save = true;
            }
            CMD_VIEW_THEME_SYSTEM => { self.state.settings.theme = ThemeMode::System; self.refresh_theme(); self.last_dirty_save = true; }
            CMD_VIEW_THEME_LIGHT => { self.state.settings.theme = ThemeMode::Light; self.refresh_theme(); self.last_dirty_save = true; }
            CMD_VIEW_THEME_DARK => { self.state.settings.theme = ThemeMode::Dark; self.refresh_theme(); self.last_dirty_save = true; }
            CMD_SETTINGS => self.open_settings_page(),
            CMD_SETTINGS_BACK => self.close_settings_page(),

            CMD_TAB_REOPEN_CLOSED => {
                if let Some(entry) = self.state.closed_stack.pop() { self.restore_closed_entry(entry); }
            }
            c if (CMD_REOPEN_SPECIFIC_BASE..CMD_REOPEN_SPECIFIC_BASE + 50).contains(&c) => {
                let rev_i = (c - CMD_REOPEN_SPECIFIC_BASE) as usize;
                let len = self.state.closed_stack.len();
                if rev_i < len {
                    let entry = self.state.closed_stack.remove(len - 1 - rev_i);
                    self.restore_closed_entry(entry);
                }
            }
            CMD_TAB_DUPLICATE => {
                self.sync_active_doc_from_editor();
                let mut dup = self.state.active_doc().clone();
                dup.id = self.state.alloc_id();
                if dup.path.is_none() && dup.title != "Untitled" {
                    dup.title = format!("{} (Copy)", dup.title);
                }
                dup.path = None;
                dup.read_only = false;
                dup.dirty = !dup.text.is_empty();
                let insert_at = (self.state.active_idx + 1).min(self.state.docs.len());
                self.state.docs.insert(insert_at, dup);
                self.state.active_idx = insert_at;
                self.state.normalize_order();
                self.load_active_doc_into_editor();
                self.relayout();
                self.flash_status("Duplicated tab");
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_TAB_PIN_TOGGLE => {
                let cur_pin = self.state.active_doc().pinned;
                self.state.active_doc_mut().pinned = !cur_pin;
                if !cur_pin { self.state.active_doc_mut().group_id = None; }
                self.state.normalize_order();
                self.relayout();
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_TAB_LOCK_TOGGLE => {
                let ro = !self.state.active_doc().read_only;
                self.state.active_doc_mut().read_only = ro;
                self.editor.set_read_only(ro);
                self.flash_status(if ro { "Tab locked (Read-only)" } else { "Tab unlocked" });
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_TAB_RENAME_CUSTOM => {
                let cur = self.state.active_doc().display_title();
                if let Some(new_name) = show_text_prompt(self.hwnd, self.hinstance, "Rename tab", "Custom tab label:", &cur, self.pal, self.dpi) {
                    let trimmed = new_name.trim();
                    if !trimmed.is_empty() {
                        self.state.active_doc_mut().title = trimmed.to_string();
                        self.last_dirty_save = true;
                        self.relayout();
                        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                    }
                }
            }
            CMD_TAB_ADD_NEW_GROUP => {
                let default_col = self.state.next_group_color();
                let mut pt = POINT { x: scale_dpi(180, self.dpi), y: titlebar_height(self.dpi) + 6 };
                unsafe { ClientToScreen(self.hwnd, &mut pt); }
                self.popup_open = true;
                let act = show_group_editor_dialog(self.hwnd, self.hinstance, "Notes", default_col, true, pt.x, pt.y, self.pal, self.dpi);
                self.popup_open = false;
                if let GroupEditAction::Save { name, color } = act {
                    let gid = self.state.create_group(name, Some(color));
                    let doc = self.state.active_doc_mut();
                    doc.pinned = false;
                    doc.group_id = Some(gid);
                    self.state.normalize_order();
                    self.relayout();
                    self.last_dirty_save = true;
                    unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                }
            }
            c if (CMD_TAB_ADD_TO_GROUP_BASE..CMD_TAB_ADD_TO_GROUP_BASE + 100).contains(&c) => {
                let gi = (c - CMD_TAB_ADD_TO_GROUP_BASE) as usize;
                if let Some(gid) = self.state.groups.get(gi).map(|g| g.id) {
                    let doc = self.state.active_doc_mut();
                    doc.pinned = false;
                    doc.group_id = Some(gid);
                    if let Some(gr) = self.state.find_group_mut(gid) { gr.collapsed = false; }
                    self.state.normalize_order();
                    self.relayout();
                    self.last_dirty_save = true;
                    unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                }
            }
            CMD_TAB_REMOVE_FROM_GROUP => {
                self.state.active_doc_mut().group_id = None;
                self.state.normalize_order();
                self.relayout();
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            CMD_TAB_SEARCH => self.open_tab_search(),
            CMD_TAB_CLOSE_OTHERS => {
                let keep_id = self.state.active_doc().id;
                let to_close: Vec<usize> = self.state.docs.iter().enumerate().filter(|(_, d)| d.id != keep_id && !d.pinned).map(|(i, _)| i).collect();
                for i in to_close.into_iter().rev() { self.close_tab(i, true); }
            }
            CMD_TAB_CLOSE_RIGHT => {
                let start = self.state.active_idx + 1;
                let to_close: Vec<usize> = (start..self.state.docs.len()).filter(|&i| !self.state.docs[i].pinned).collect();
                for i in to_close.into_iter().rev() { self.close_tab(i, true); }
            }
            CMD_TAB_CLOSE_LEFT => {
                let end = self.state.active_idx;
                let to_close: Vec<usize> = (0..end).filter(|&i| !self.state.docs[i].pinned).collect();
                for i in to_close.into_iter().rev() { self.close_tab(i, true); }
            }
            CMD_TAB_MOVE_NEW_WINDOW => {
                self.sync_active_doc_from_editor();
                if let Some(p) = self.state.active_doc().path.clone() {
                    self.spawn_new_window(Some(&p));
                    self.close_tab(self.state.active_idx, false);
                } else {
                    self.flash_status("Save tab first to move to a new window");
                }
            }
            CMD_TAB_COPY_PATH => {
                if let Some(p) = self.state.active_doc().path.clone() {
                    copy_to_clipboard(self.hwnd, &p);
                    self.flash_status("Copied file path");
                }
            }
            CMD_TAB_REVEAL_EXPLORER => {
                if let Some(p) = self.state.active_doc().path.clone() {
                    let args = to_wide(&format!("/select,\"{}\"", p));
                    let exe = to_wide("explorer.exe");
                    unsafe { ShellExecuteW(self.hwnd, ptr::null(), exe.as_ptr(), args.as_ptr(), ptr::null(), SW_SHOW); }
                }
            }
            CMD_EOL_CRLF => self.set_line_ending(LineEnding::Crlf),
            CMD_EOL_LF => self.set_line_ending(LineEnding::Lf),
            CMD_EOL_CR => self.set_line_ending(LineEnding::Cr),
            CMD_ENC_UTF8 => self.set_encoding(Encoding::Utf8),
            CMD_ENC_UTF8_BOM => self.set_encoding(Encoding::Utf8Bom),
            CMD_ENC_UTF16_LE => self.set_encoding(Encoding::Utf16Le),
            CMD_ENC_UTF16_BE => self.set_encoding(Encoding::Utf16Be),
            CMD_ENC_ANSI => self.set_encoding(Encoding::Ansi),
            c if (CMD_ENC_REOPEN_BASE..CMD_ENC_REOPEN_BASE + 5).contains(&c) => {
                let enc = Encoding::all()[(c - CMD_ENC_REOPEN_BASE) as usize];
                if let Some(p) = self.state.active_doc().path.clone() {
                    if let Ok(bytes) = fs::read(&p) {
                        let (txt, eol) = decode_with_encoding(&bytes, enc);
                        let d = self.state.active_doc_mut();
                        d.text = txt;
                        d.rtf = None;
                        d.encoding = enc;
                        d.line_ending = eol;
                        d.dirty = false;
                        self.load_active_doc_into_editor();
                        self.flash_status(&format!("Reopened as {}", enc.display_name()));
                    }
                }
            }
            _ => {}
        }
    }

    fn on_fmt_change(&mut self) {
        self.fmt_state = self.editor.query_format_state();
        self.state.active_doc_mut().dirty = true;
        self.last_dirty_save = true;
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn set_zoom(&mut self, percent: i32) {
        let clamped = percent.clamp(10, 500);
        self.state.settings.zoom_percent = clamped;
        self.editor.set_zoom(clamped);
        self.last_dirty_save = true;
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn set_line_ending(&mut self, eol: LineEnding) {
        self.state.active_doc_mut().line_ending = eol;
        self.state.active_doc_mut().dirty = true;
        self.last_dirty_save = true;
        self.flash_status(&format!("Line ending: {}", eol.display_name()));
    }

    fn set_encoding(&mut self, enc: Encoding) {
        self.state.active_doc_mut().encoding = enc;
        self.state.active_doc_mut().dirty = true;
        self.last_dirty_save = true;
        self.flash_status(&format!("Encoding: {}", enc.display_name()));
    }

    fn flash_status(&mut self, msg: &str) {
        self.status_flash = Some(msg.to_string());
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn on_editor_changed(&mut self) {
        let should_preview_title = {
            let doc = self.state.active_doc();
            doc.path.is_none() && doc.title == "Untitled"
        };
        if should_preview_title {
            let full = self.editor.get_text();
            self.state.active_doc_mut().text = full;
            self.update_window_title();
        }
        let doc = self.state.active_doc_mut();
        doc.dirty = true;
        self.last_dirty_save = true;
        if self.find_bar.visible { self.update_find_count(); }
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn sync_active_doc_from_editor(&mut self) {
        let text = self.editor.get_text();
        let rtf = self.editor.get_rtf();
        let sel = self.editor.get_sel();
        let scroll_line = self.editor.get_first_visible_line();
        let d = self.state.active_doc_mut();
        d.text = text;
        d.rtf = Some(rtf);
        d.sel_start = sel.cp_min;
        d.sel_end = sel.cp_max;
        d.scroll_line = scroll_line;
    }

    fn load_active_doc_into_editor(&mut self) {
        let doc = self.state.active_doc().clone();
        if let Some(ref rtf) = doc.rtf {
            if rtf.starts_with("{\\rtf") {
                self.editor.set_rtf(rtf);
            } else {
                self.editor.set_text(&doc.text);
            }
        } else {
            self.editor.set_text(&doc.text);
        }
        self.editor.apply_theme_and_font(&self.pal, &self.state.settings, self.dpi);
        self.editor.set_word_wrap(doc.word_wrap);
        self.editor.set_read_only(doc.read_only);
        self.editor.set_zoom(self.state.settings.zoom_percent);
        self.editor.set_sel(doc.sel_start, doc.sel_end);
        self.editor.set_first_visible_line(doc.scroll_line);
        self.fmt_state = self.editor.query_format_state();
        self.update_window_title();
    }

    fn update_window_title(&self) {
        let t = format!("{} - CrunchPad", self.state.active_doc().display_title());
        unsafe { SetWindowTextW(self.hwnd, to_wide(&t).as_ptr()); }
    }

    fn switch_to_tab(&mut self, idx: usize) {
        if idx >= self.state.docs.len() || idx == self.state.active_idx {
            self.editor.focus();
            return;
        }
        self.sync_active_doc_from_editor();
        self.state.active_idx = idx;
        self.load_active_doc_into_editor();
        self.editor.focus();
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn close_tab(&mut self, idx: usize, prompt: bool) {
        if idx >= self.state.docs.len() { return; }
        if idx == self.state.active_idx { self.sync_active_doc_from_editor(); }
        if prompt && self.state.docs[idx].dirty {
            self.switch_to_tab(idx);
            let title = self.state.docs[idx].display_title();
            match prompt_save_changes(self.hwnd, &title) {
                SavePromptResult::Save => { if !self.save_active(false) { return; } }
                SavePromptResult::DontSave => {}
                SavePromptResult::Cancel => return,
            }
        }
        let doc = self.state.docs.remove(idx);
        let group_snap = doc.group_id.and_then(|gid| self.state.find_group(gid).cloned());
        self.state.push_closed(ClosedEntry::Tab(ClosedTab { doc, original_index: idx, group_snapshot: group_snap }));
        self.state.normalize_order();
        if self.state.active_idx >= self.state.docs.len() {
            self.state.active_idx = self.state.docs.len().saturating_sub(1);
        }
        self.load_active_doc_into_editor();
        self.relayout();
        self.last_dirty_save = true;
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn restore_closed_entry(&mut self, entry: ClosedEntry) {
        self.sync_active_doc_from_editor();
        match entry {
            ClosedEntry::Tab(mut ct) => {
                if let Some(gs) = ct.group_snapshot {
                    if !self.state.groups.iter().any(|g| g.id == gs.id) { self.state.groups.push(gs); }
                }
                ct.doc.id = self.state.alloc_id();
                let pos = ct.original_index.min(self.state.docs.len());
                self.state.docs.insert(pos, ct.doc);
                self.state.active_idx = pos;
            }
            ClosedEntry::Group { group, tabs } => {
                let mut g = group;
                g.collapsed = false;
                let gid = g.id;
                if !self.state.groups.iter().any(|ex| ex.id == gid) { self.state.groups.push(g); }
                let start_pos = self.state.docs.len();
                for mut ct in tabs {
                    ct.doc.id = self.state.alloc_id();
                    ct.doc.group_id = Some(gid);
                    self.state.docs.push(ct.doc);
                }
                self.state.active_idx = start_pos.min(self.state.docs.len().saturating_sub(1));
            }
        }
        self.state.normalize_order();
        self.load_active_doc_into_editor();
        self.relayout();
        self.last_dirty_save = true;
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn open_path(&mut self, path: &str) {
        let lower = path.to_lowercase();
        if let Some(pos) = self.state.docs.iter().position(|d| d.path.as_ref().map_or(false, |p| p.to_lowercase() == lower)) {
            self.switch_to_tab(pos);
            return;
        }
        match fs::read(path) {
            Ok(bytes) => {
                let (text, enc, eol) = decode_bytes(&bytes);
                let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("Untitled").to_string();
                let rtf = if lower.ends_with(".rtf") { Some(String::from_utf8_lossy(&bytes).into_owned()) } else { None };
                self.sync_active_doc_from_editor();
                let replace_empty = self.state.docs.len() == 1 && !self.state.docs[0].dirty && self.state.docs[0].path.is_none() && self.state.docs[0].text.is_empty();
                let doc = Document {
                    id: self.state.alloc_id(),
                    title: name,
                    path: Some(path.to_string()),
                    text,
                    rtf,
                    encoding: enc,
                    line_ending: eol,
                    word_wrap: self.state.settings.word_wrap_default,
                    dirty: false,
                    pinned: false,
                    read_only: false,
                    group_id: None,
                    sel_start: 0,
                    sel_end: 0,
                    scroll_line: 0,
                };
                if replace_empty {
                    self.state.docs[0] = doc;
                    self.state.active_idx = 0;
                } else {
                    self.state.docs.push(doc);
                    self.state.active_idx = self.state.docs.len() - 1;
                }
                self.state.add_recent_file(path);
                self.load_active_doc_into_editor();
                self.relayout();
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
            }
            Err(e) => self.flash_status(&format!("Open failed: {}", e)),
        }
    }

    fn save_active(&mut self, force_save_as: bool) -> bool {
        self.sync_active_doc_from_editor();
        let target_path = if force_save_as || self.state.active_doc().path.is_none() {
            let suggested = self.state.active_doc().display_title();
            match save_file_dialog(self.hwnd, &suggested) {
                Some(p) => p,
                None => return false,
            }
        } else {
            self.state.active_doc().path.clone().unwrap()
        };

        let bytes = if target_path.to_lowercase().ends_with(".rtf") {
            self.editor.get_rtf().into_bytes()
        } else {
            let d = self.state.active_doc();
            encode_text(&d.text, d.encoding, d.line_ending)
        };
        match fs::write(&target_path, bytes) {
            Ok(_) => {
                let name = Path::new(&target_path).file_name().and_then(|n| n.to_str()).unwrap_or("Untitled").to_string();
                let d = self.state.active_doc_mut();
                d.path = Some(target_path.clone());
                d.title = name;
                d.dirty = false;
                self.state.add_recent_file(&target_path);
                self.update_window_title();
                self.flash_status("Saved");
                self.last_dirty_save = true;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
                true
            }
            Err(e) => { self.flash_status(&format!("Save failed: {}", e)); false }
        }
    }

    fn handle_drop_files(&mut self, hdrop: HDROP) {
        unsafe {
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, ptr::null_mut(), 0);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, ptr::null_mut(), 0);
                if len > 0 {
                    let mut buf = vec![0u16; len as usize + 1];
                    DragQueryFileW(hdrop, i, buf.as_mut_ptr(), buf.len() as u32);
                    let path = String::from_utf16_lossy(&buf[..len as usize]);
                    self.open_path(&path);
                }
            }
            DragFinish(hdrop);
        }
    }

    fn find_step(&mut self, forward: bool) {
        let q = self.find_bar.get_query();
        if q.is_empty() { return; }
        let (found, total) = self.editor.find_next(&q, forward, self.find_bar.match_case, self.find_bar.wrap_around);
        match found {
            Some((cur, tot)) => { self.find_bar.status_text = format!("{} of {}", cur, tot); self.find_bar.not_found = false; }
            None => {
                self.find_bar.status_text = if total == 0 { "No matches".to_string() } else { "Reached edge".to_string() };
                self.find_bar.not_found = total == 0;
            }
        }
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn update_find_count(&mut self) {
        let q = self.find_bar.get_query();
        if q.is_empty() {
            self.find_bar.status_text.clear();
            self.find_bar.not_found = false;
            return;
        }
        let (cur, tot) = self.editor.count_matches(&q, self.find_bar.match_case);
        if tot == 0 {
            self.find_bar.status_text = "No matches".to_string();
            self.find_bar.not_found = true;
        } else {
            self.find_bar.status_text = if cur > 0 { format!("{} of {}", cur, tot) } else { format!("{} matches", tot) };
            self.find_bar.not_found = false;
        }
    }

    fn replace_one(&mut self) {
        let q = self.find_bar.get_query();
        let rep = self.find_bar.get_replacement();
        if q.is_empty() { return; }
        if let Some(sel) = self.get_selected_text_short() {
            let matched = if self.find_bar.match_case { sel == q } else { sel.to_lowercase() == q.to_lowercase() };
            if matched { self.editor.replace_sel(&rep, true); }
        }
        self.find_step(true);
    }

    fn replace_all(&mut self) {
        let q = self.find_bar.get_query();
        let rep = self.find_bar.get_replacement();
        let n = self.editor.replace_all(&q, &rep, self.find_bar.match_case);
        self.find_bar.status_text = format!("Replaced {}", n);
        self.find_bar.not_found = n == 0;
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    fn get_selected_text_short(&self) -> Option<String> {
        let cr = self.editor.get_sel();
        if cr.cp_max <= cr.cp_min || cr.cp_max - cr.cp_min > 256 { return None; }
        let text = self.editor.get_text().replace("\r\n", "\r");
        let units: Vec<u16> = text.encode_utf16().collect();
        let s = (cr.cp_min.max(0) as usize).min(units.len());
        let e = (cr.cp_max.max(0) as usize).min(units.len());
        if e > s { Some(String::from_utf16_lossy(&units[s..e])) } else { None }
    }

    fn capture_window_bounds(&mut self) {
        unsafe {
            // Never overwrite valid window bounds with minimized (-32000, -32000) coordinates!
            if windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(self.hwnd) != 0 {
                return;
            }
            let maximized = IsZoomed(self.hwnd) != 0;
            if !maximized {
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetWindowRect(self.hwnd, &mut rc);
                if rc.left > -10000 && rc.top > -10000 && (rc.right - rc.left) >= 400 && (rc.bottom - rc.top) >= 260 {
                    self.state.settings.window_bounds = Some(crate::state::WindowBounds {
                        x: rc.left,
                        y: rc.top,
                        width: rc.right - rc.left,
                        height: rc.bottom - rc.top,
                        maximized: false,
                    });
                }
            } else if let Some(ref mut b) = self.state.settings.window_bounds {
                b.maximized = true;
            }
        }
    }

    fn spawn_new_window(&self, file_arg: Option<&str>) {
        if let Ok(exe) = std::env::current_exe() {
            let mut cmd = std::process::Command::new(exe);
            if let Some(p) = file_arg { cmd.arg(p); }
            let _ = cmd.spawn();
        }
    }
}

fn screen_to_client(hwnd: HWND, lparam: LPARAM) -> POINT {
    let mut pt = POINT {
        x: (lparam & 0xFFFF) as i16 as i32,
        y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
    };
    unsafe { windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt); }
    pt
}

fn copy_to_clipboard(hwnd: HWND, text: &str) {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    unsafe {
        if OpenClipboard(hwnd) == 0 { return; }
        EmptyClipboard();
        let wide = to_wide(text);
        let hmem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        if !hmem.is_null() {
            let dst = GlobalLock(hmem) as *mut u16;
            if !dst.is_null() {
                ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                GlobalUnlock(hmem);
                SetClipboardData(13, hmem);
            }
        }
        CloseClipboard();
    }
}
