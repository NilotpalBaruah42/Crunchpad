use crate::theme::{to_wide, Rgb};
use std::ptr;
use windows_sys::Win32::Graphics::Gdi::HDC;
use windows_sys::Win32::Graphics::GdiPlus::{
    GdipAddPathArc, GdipClosePathFigure, GdipCreateFont, GdipCreateFontFamilyFromName,
    GdipCreateFromHDC, GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill,
    GdipCreateStringFormat, GdipDeleteBrush, GdipDeleteFont, GdipDeleteFontFamily,
    GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDeleteStringFormat, GdipDrawEllipse,
    GdipDrawLine, GdipDrawPath, GdipDrawString, GdipFillEllipse, GdipFillPath, GdipFillRectangle,
    GdipMeasureString, GdipSetPenEndCap, GdipSetPenLineCap197819, GdipSetPenLineJoin,
    GdipSetPenStartCap, GdipSetSmoothingMode, GdipSetStringFormatAlign,
    GdipSetStringFormatFlags, GdipSetStringFormatLineAlign, GdipSetStringFormatTrimming,
    GdipSetTextRenderingHint, GdiplusShutdown, GdiplusStartup, GdiplusStartupInput, GpBrush,
    GpFont, GpFontFamily, GpGraphics, GpPath, GpPen, GpSolidFill, GpStringFormat, RectF,
    SmoothingModeAntiAlias, StringAlignmentCenter, StringAlignmentFar, StringAlignmentNear,
    StringFormatFlagsNoWrap, StringTrimmingEllipsisCharacter, TextRenderingHintClearTypeGridFit,
    UnitPixel,
};

// GDI+ LineCap / LineJoin constants
const LINE_CAP_ROUND: i32 = 2;
const LINE_JOIN_ROUND: i32 = 2;
const DASH_CAP_FLAT: i32 = 0;

pub struct GdiPlusGuard {
    token: usize,
}

impl GdiPlusGuard {
    pub fn init() -> Self {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        unsafe {
            GdiplusStartup(&mut token, &input, ptr::null_mut());
        }
        Self { token }
    }
}

impl Drop for GdiPlusGuard {
    fn drop(&mut self) {
        if self.token != 0 {
            unsafe {
                GdiplusShutdown(self.token);
            }
        }
    }
}

pub struct Gfx {
    g: *mut GpGraphics,
}

#[derive(Debug, Clone, Copy)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

impl Gfx {
    pub fn from_hdc(hdc: HDC) -> Option<Self> {
        let mut g: *mut GpGraphics = ptr::null_mut();
        unsafe {
            if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
                return None;
            }
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(g, TextRenderingHintClearTypeGridFit);
        }
        Some(Self { g })
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: Rgb, alpha: u8) {
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(color.argb(alpha), &mut brush) == 0 && !brush.is_null() {
                GdipFillRectangle(self.g, brush as *mut GpBrush, x, y, w, h);
                GdipDeleteBrush(brush as *mut GpBrush);
            }
        }
    }

    pub fn fill_round_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r_tl: f32,
        r_tr: f32,
        r_br: f32,
        r_bl: f32,
        color: Rgb,
        alpha: u8,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let Some(path) = make_round_rect_path(x, y, w, h, r_tl, r_tr, r_br, r_bl) else {
                return;
            };
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(color.argb(alpha), &mut brush) == 0 && !brush.is_null() {
                GdipFillPath(self.g, brush as *mut GpBrush, path);
                GdipDeleteBrush(brush as *mut GpBrush);
            }
            GdipDeletePath(path);
        }
    }

    pub fn stroke_round_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r_tl: f32,
        r_tr: f32,
        r_br: f32,
        r_bl: f32,
        color: Rgb,
        alpha: u8,
        stroke_w: f32,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let Some(path) = make_round_rect_path(x, y, w, h, r_tl, r_tr, r_br, r_bl) else {
                return;
            };
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(color.argb(alpha), stroke_w, UnitPixel, &mut pen) == 0
                && !pen.is_null()
            {
                GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                GdipDrawPath(self.g, pen, path);
                GdipDeletePen(pen);
            }
            GdipDeletePath(path);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: Rgb, alpha: u8) {
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(color.argb(alpha), &mut brush) == 0 && !brush.is_null() {
                GdipFillEllipse(self.g, brush as *mut GpBrush, cx - r, cy - r, r * 2.0, r * 2.0);
                GdipDeleteBrush(brush as *mut GpBrush);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, color: Rgb, alpha: u8, stroke_w: f32) {
        unsafe {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(color.argb(alpha), stroke_w, UnitPixel, &mut pen) == 0
                && !pen.is_null()
            {
                GdipDrawEllipse(self.g, pen, cx - r, cy - r, r * 2.0, r * 2.0);
                GdipDeletePen(pen);
            }
        }
    }

    pub fn draw_line(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Rgb,
        alpha: u8,
        stroke_w: f32,
    ) {
        unsafe {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(color.argb(alpha), stroke_w, UnitPixel, &mut pen) == 0
                && !pen.is_null()
            {
                GdipSetPenStartCap(pen, LINE_CAP_ROUND);
                GdipSetPenEndCap(pen, LINE_CAP_ROUND);
                GdipSetPenLineCap197819(pen, LINE_CAP_ROUND, LINE_CAP_ROUND, DASH_CAP_FLAT);
                GdipDrawLine(self.g, pen, x1, y1, x2, y2);
                GdipDeletePen(pen);
            }
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        font_name: &str,
        size_px: f32,
        bold: bool,
        color: Rgb,
        alpha: u8,
        h_align: HAlign,
        ellipsis: bool,
    ) {
        if text.is_empty() || w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let (font, family) = match create_font(font_name, size_px, bold) {
                Some(pair) => pair,
                None => return,
            };
            let mut fmt: *mut GpStringFormat = ptr::null_mut();
            GdipCreateStringFormat(0, 0, &mut fmt);
            if !fmt.is_null() {
                let align = match h_align {
                    HAlign::Left => StringAlignmentNear,
                    HAlign::Center => StringAlignmentCenter,
                    HAlign::Right => StringAlignmentFar,
                };
                GdipSetStringFormatAlign(fmt, align);
                GdipSetStringFormatLineAlign(fmt, StringAlignmentCenter);
                GdipSetStringFormatFlags(fmt, StringFormatFlagsNoWrap);
                if ellipsis {
                    GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
                }
            }

            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(color.argb(alpha), &mut brush) == 0 && !brush.is_null() {
                let wide: Vec<u16> = text.encode_utf16().collect();
                let rect = RectF {
                    X: x,
                    Y: y,
                    Width: w,
                    Height: h,
                };
                GdipDrawString(
                    self.g,
                    wide.as_ptr(),
                    wide.len() as i32,
                    font,
                    &rect,
                    fmt,
                    brush as *mut GpBrush,
                );
                GdipDeleteBrush(brush as *mut GpBrush);
            }

            if !fmt.is_null() {
                GdipDeleteStringFormat(fmt);
            }
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
        }
    }

    pub fn measure_text_width(&self, text: &str, font_name: &str, size_px: f32, bold: bool) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        unsafe {
            let (font, family) = match create_font(font_name, size_px, bold) {
                Some(pair) => pair,
                None => return text.len() as f32 * size_px * 0.55,
            };
            let mut fmt: *mut GpStringFormat = ptr::null_mut();
            GdipCreateStringFormat(0, 0, &mut fmt);
            if !fmt.is_null() {
                GdipSetStringFormatFlags(fmt, StringFormatFlagsNoWrap);
            }
            let wide: Vec<u16> = text.encode_utf16().collect();
            let layout = RectF {
                X: 0.0,
                Y: 0.0,
                Width: 4000.0,
                Height: 200.0,
            };
            let mut out = RectF {
                X: 0.0,
                Y: 0.0,
                Width: 0.0,
                Height: 0.0,
            };
            let mut chars_fitted = 0;
            let mut lines_filled = 0;
            GdipMeasureString(
                self.g,
                wide.as_ptr(),
                wide.len() as i32,
                font,
                &layout,
                fmt,
                &mut out,
                &mut chars_fitted,
                &mut lines_filled,
            );
            if !fmt.is_null() {
                GdipDeleteStringFormat(fmt);
            }
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
            out.Width
        }
    }

    // --- Crisp Vector Icons ---

    pub fn icon_close(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_line(cx - r, cy - r, cx + r, cy + r, color, 255, stroke_w);
        self.draw_line(cx + r, cy - r, cx - r, cy + r, color, 255, stroke_w);
    }

    pub fn icon_plus(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_line(cx - r, cy, cx + r, cy, color, 255, stroke_w);
        self.draw_line(cx, cy - r, cx, cy + r, color, 255, stroke_w);
    }

    pub fn icon_minimize(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_line(cx - r, cy, cx + r, cy, color, 255, stroke_w);
    }

    pub fn icon_maximize(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.stroke_round_rect(
            cx - r,
            cy - r,
            r * 2.0,
            r * 2.0,
            1.0,
            1.0,
            1.0,
            1.0,
            color,
            255,
            stroke_w,
        );
    }

    pub fn icon_restore(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        let o = r * 0.35;
        let s = r * 1.65;
        // Front box
        self.stroke_round_rect(
            cx - r,
            cy - r + o * 1.15,
            s,
            s,
            1.0,
            1.0,
            1.0,
            1.0,
            color,
            255,
            stroke_w,
        );
        // Back box top + right arms
        self.draw_line(
            cx - r + o * 1.15,
            cy - r,
            cx + r,
            cy - r,
            color,
            255,
            stroke_w,
        );
        self.draw_line(
            cx + r,
            cy - r,
            cx + r,
            cy + r - o * 1.15,
            color,
            255,
            stroke_w,
        );
    }

    pub fn icon_chevron_down(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_line(cx - r, cy - r * 0.45, cx, cy + r * 0.5, color, 255, stroke_w);
        self.draw_line(cx, cy + r * 0.5, cx + r, cy - r * 0.45, color, 255, stroke_w);
    }

    pub fn icon_chevron_up(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_line(cx - r, cy + r * 0.45, cx, cy - r * 0.5, color, 255, stroke_w);
        self.draw_line(cx, cy - r * 0.5, cx + r, cy + r * 0.45, color, 255, stroke_w);
    }

    pub fn icon_gear(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.stroke_circle(cx, cy, r * 0.42, color, 255, stroke_w);
        self.stroke_circle(cx, cy, r * 0.80, color, 255, stroke_w * 0.9);
        for i in 0..8 {
            let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
            let (s, c) = ang.sin_cos();
            self.draw_line(
                cx + c * r * 0.78,
                cy + s * r * 0.78,
                cx + c * r * 1.05,
                cy + s * r * 1.05,
                color,
                255,
                stroke_w * 1.15,
            );
        }
    }

    pub fn icon_pin(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        // Minimal tilted pushpin icon
        self.draw_line(cx - r * 0.65, cy + r * 0.65, cx, cy, color, 255, stroke_w);
        self.draw_line(
            cx - r * 0.35,
            cy - r * 0.35,
            cx + r * 0.35,
            cy + r * 0.35,
            color,
            255,
            stroke_w * 1.25,
        );
        self.draw_line(
            cx + r * 0.05,
            cy - r * 0.75,
            cx + r * 0.75,
            cy - r * 0.05,
            color,
            255,
            stroke_w * 1.1,
        );
        self.draw_line(
            cx - r * 0.25,
            cy - r * 0.25,
            cx + r * 0.15,
            cy - r * 0.65,
            color,
            255,
            stroke_w,
        );
        self.draw_line(
            cx + r * 0.25,
            cy + r * 0.25,
            cx + r * 0.65,
            cy - r * 0.15,
            color,
            255,
            stroke_w,
        );
    }

    pub fn icon_lock(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.stroke_round_rect(
            cx - r * 0.68,
            cy - r * 0.10,
            r * 1.36,
            r * 1.05,
            r * 0.2,
            r * 0.2,
            r * 0.2,
            r * 0.2,
            color,
            255,
            stroke_w,
        );
        // Shackle
        self.draw_line(
            cx - r * 0.38,
            cy - r * 0.12,
            cx - r * 0.38,
            cy - r * 0.52,
            color,
            255,
            stroke_w,
        );
        self.draw_line(
            cx + r * 0.38,
            cy - r * 0.12,
            cx + r * 0.38,
            cy - r * 0.52,
            color,
            255,
            stroke_w,
        );
        self.draw_line(
            cx - r * 0.38,
            cy - r * 0.55,
            cx + r * 0.38,
            cy - r * 0.55,
            color,
            255,
            stroke_w,
        );
    }

    pub fn icon_doc(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        let x = cx - r * 0.62;
        let y = cy - r * 0.82;
        let w = r * 1.24;
        let h = r * 1.64;
        self.stroke_round_rect(x, y, w, h, 1.5, 1.5, 1.5, 1.5, color, 255, stroke_w);
        self.draw_line(x + w * 0.22, y + h * 0.32, x + w * 0.78, y + h * 0.32, color, 210, stroke_w * 0.85);
        self.draw_line(x + w * 0.22, y + h * 0.52, x + w * 0.78, y + h * 0.52, color, 210, stroke_w * 0.85);
        self.draw_line(x + w * 0.22, y + h * 0.72, x + w * 0.58, y + h * 0.72, color, 210, stroke_w * 0.85);
    }

    pub fn icon_notepad_logo(&self, cx: f32, cy: f32, r: f32) {
        // Matches CrunchPad's custom Rust-orange spiral notepad + dark gear icon!
        let dark = Rgb::new(28, 36, 46);
        let orange = Rgb::new(218, 78, 34);
        let paper = Rgb::new(244, 243, 238);
        // Subtle top gear crown
        self.fill_circle(cx, cy - r * 0.56, r * 0.52, dark, 255);
        self.fill_circle(cx, cy - r * 0.56, r * 0.24, paper, 255);
        // Outer notepad frame (dark border + orange cover)
        let x = cx - r * 0.80;
        let y = cy - r * 0.55;
        let w = r * 1.60;
        let h = r * 1.50;
        self.fill_round_rect(x, y, w, h, r * 0.26, r * 0.26, r * 0.26, r * 0.26, dark, 255);
        self.fill_round_rect(x + r * 0.12, y + r * 0.12, w - r * 0.24, h - r * 0.24, r * 0.18, r * 0.18, r * 0.18, r * 0.18, orange, 255);
        // Spiral rings along top
        for i in 0..3 {
            let rx = x + w * (0.28 + i as f32 * 0.22);
            self.fill_round_rect(rx - r * 0.07, y - r * 0.12, r * 0.14, r * 0.34, r * 0.07, r * 0.07, r * 0.07, r * 0.07, dark, 255);
        }
        // White paper sheet
        self.fill_round_rect(x + r * 0.22, y + r * 0.42, w - r * 0.44, h - r * 0.62, r * 0.10, r * 0.10, r * 0.10, r * 0.10, paper, 255);
        // Crisp notepad lines
        self.draw_line(x + r * 0.38, y + r * 0.68, x + w - r * 0.38, y + r * 0.68, dark, 220, r * 0.11);
        self.draw_line(x + r * 0.38, y + r * 0.94, x + w - r * 0.38, y + r * 0.94, dark, 220, r * 0.11);
        self.draw_line(x + r * 0.38, y + r * 1.18, x + w - r * 0.56, y + r * 1.18, dark, 220, r * 0.11);
    }

    pub fn icon_chevron_right(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_line(
            cx - r * 0.35,
            cy - r * 0.72,
            cx + r * 0.38,
            cy,
            color,
            255,
            stroke_w,
        );
        self.draw_line(
            cx + r * 0.38,
            cy,
            cx - r * 0.35,
            cy + r * 0.72,
            color,
            255,
            stroke_w,
        );
    }

    pub fn icon_search(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.stroke_circle(cx - r * 0.18, cy - r * 0.18, r * 0.62, color, 255, stroke_w);
        self.draw_line(cx + r * 0.28, cy + r * 0.28, cx + r * 0.82, cy + r * 0.82, color, 255, stroke_w);
    }

    pub fn icon_back(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_line(cx - r * 0.78, cy, cx + r * 0.78, cy, color, 255, stroke_w);
        self.draw_line(cx - r * 0.78, cy, cx - r * 0.15, cy - r * 0.65, color, 255, stroke_w);
        self.draw_line(cx - r * 0.78, cy, cx - r * 0.15, cy + r * 0.65, color, 255, stroke_w);
    }

    pub fn icon_list(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        for &dy in &[-0.55f32, 0.0, 0.55] {
            self.fill_circle(cx - r * 0.68, cy + r * dy, r * 0.16, color, 255);
            self.draw_line(
                cx - r * 0.22,
                cy + r * dy,
                cx + r * 0.85,
                cy + r * dy,
                color,
                255,
                stroke_w,
            );
        }
    }

    pub fn icon_link(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.stroke_round_rect(
            cx - r * 0.88,
            cy - r * 0.36,
            r * 0.98,
            r * 0.72,
            r * 0.36,
            r * 0.36,
            r * 0.36,
            r * 0.36,
            color,
            255,
            stroke_w,
        );
        self.stroke_round_rect(
            cx - r * 0.10,
            cy - r * 0.36,
            r * 0.98,
            r * 0.72,
            r * 0.36,
            r * 0.36,
            r * 0.36,
            r * 0.36,
            color,
            255,
            stroke_w,
        );
        self.draw_line(cx - r * 0.34, cy, cx + r * 0.34, cy, color, 255, stroke_w);
    }

    pub fn icon_table(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        let x = cx - r * 0.82;
        let y = cy - r * 0.72;
        let w = r * 1.64;
        let h = r * 1.44;
        self.stroke_round_rect(x, y, w, h, 1.5, 1.5, 1.5, 1.5, color, 255, stroke_w);
        self.draw_line(x, y + h * 0.38, x + w, y + h * 0.38, color, 255, stroke_w * 0.9);
        self.draw_line(x, y + h * 0.70, x + w, y + h * 0.70, color, 220, stroke_w * 0.85);
        self.draw_line(x + w * 0.5, y, x + w * 0.5, y + h, color, 255, stroke_w * 0.9);
    }

    pub fn icon_highlight(&self, cx: f32, cy: f32, r: f32, fg: Rgb, bar_color: Rgb, stroke_w: f32) {
        // Slanted highlighter marker nib + colored bar underneath
        self.draw_line(cx - r * 0.55, cy + r * 0.28, cx + r * 0.38, cy - r * 0.72, fg, 255, stroke_w);
        self.draw_line(cx - r * 0.12, cy + r * 0.45, cx + r * 0.68, cy - r * 0.42, fg, 255, stroke_w);
        self.draw_line(cx + r * 0.38, cy - r * 0.72, cx + r * 0.68, cy - r * 0.42, fg, 255, stroke_w);
        self.fill_round_rect(cx - r * 0.78, cy + r * 0.60, r * 1.56, r * 0.30, 1.0, 1.0, 1.0, 1.0, bar_color, 255);
    }

    pub fn icon_strike(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_text("S", cx - r, cy - r, r * 2.0, r * 2.0, "Segoe UI", r * 1.75, false, color, 255, HAlign::Center, false);
        self.draw_line(cx - r * 0.78, cy + r * 0.05, cx + r * 0.78, cy + r * 0.05, color, 255, stroke_w);
    }

    pub fn icon_clear_fmt(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_text("Ab", cx - r * 1.1, cy - r * 1.0, r * 2.0, r * 1.55, "Segoe UI", r * 1.25, false, color, 255, HAlign::Center, false);
        self.draw_line(cx - r * 0.55, cy + r * 0.68, cx + r * 0.65, cy + r * 0.25, color, 255, stroke_w);
    }

    pub fn icon_palette(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.stroke_circle(cx, cy, r * 0.85, color, 255, stroke_w);
        self.fill_circle(cx - r * 0.35, cy - r * 0.25, r * 0.16, color, 255);
        self.fill_circle(cx + r * 0.15, cy - r * 0.42, r * 0.16, color, 255);
        self.fill_circle(cx + r * 0.42, cy + r * 0.05, r * 0.16, color, 255);
    }

    pub fn icon_wrap(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_line(cx - r * 0.8, cy - r * 0.48, cx + r * 0.8, cy - r * 0.48, color, 255, stroke_w);
        self.draw_line(cx - r * 0.8, cy + r * 0.05, cx + r * 0.5, cy + r * 0.05, color, 255, stroke_w);
        self.draw_line(cx - r * 0.8, cy + r * 0.56, cx + r * 0.05, cy + r * 0.56, color, 255, stroke_w);
        self.draw_line(cx + r * 0.5, cy + r * 0.05, cx + r * 0.78, cy + r * 0.32, color, 255, stroke_w);
        self.draw_line(cx + r * 0.78, cy + r * 0.32, cx + r * 0.42, cy + r * 0.62, color, 255, stroke_w);
    }

    pub fn icon_clock(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.stroke_circle(cx, cy, r * 0.82, color, 255, stroke_w);
        self.draw_line(cx, cy - r * 0.46, cx, cy, color, 255, stroke_w);
        self.draw_line(cx, cy, cx + r * 0.42, cy + r * 0.18, color, 255, stroke_w);
    }

    pub fn icon_sparkle(&self, cx: f32, cy: f32, r: f32, color: Rgb, stroke_w: f32) {
        self.draw_line(cx, cy - r * 0.85, cx, cy + r * 0.85, color, 255, stroke_w);
        self.draw_line(cx - r * 0.85, cy, cx + r * 0.85, cy, color, 255, stroke_w);
        self.draw_line(cx - r * 0.42, cy - r * 0.42, cx + r * 0.42, cy + r * 0.42, color, 180, stroke_w * 0.8);
        self.draw_line(cx + r * 0.42, cy - r * 0.42, cx - r * 0.42, cy + r * 0.42, color, 180, stroke_w * 0.8);
    }
}

impl Drop for Gfx {
    fn drop(&mut self) {
        if !self.g.is_null() {
            unsafe {
                GdipDeleteGraphics(self.g);
            }
        }
    }
}

unsafe fn make_round_rect_path(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r_tl: f32,
    r_tr: f32,
    r_br: f32,
    r_bl: f32,
) -> Option<*mut GpPath> {
    let mut path: *mut GpPath = ptr::null_mut();
    if GdipCreatePath(0, &mut path) != 0 || path.is_null() {
        return None;
    }
    let max_r = (w.min(h) * 0.5).max(0.0);
    let tl = r_tl.min(max_r);
    let tr = r_tr.min(max_r);
    let br = r_br.min(max_r);
    let bl = r_bl.min(max_r);

    // Top-left corner
    if tl > 0.01 {
        GdipAddPathArc(path, x, y, tl * 2.0, tl * 2.0, 180.0, 90.0);
    } else {
        GdipAddPathArc(path, x, y, 0.01, 0.01, 180.0, 90.0);
    }
    // Top-right corner
    if tr > 0.01 {
        GdipAddPathArc(path, x + w - tr * 2.0, y, tr * 2.0, tr * 2.0, 270.0, 90.0);
    } else {
        GdipAddPathArc(path, x + w - 0.01, y, 0.01, 0.01, 270.0, 90.0);
    }
    // Bottom-right corner
    if br > 0.01 {
        GdipAddPathArc(
            path,
            x + w - br * 2.0,
            y + h - br * 2.0,
            br * 2.0,
            br * 2.0,
            0.0,
            90.0,
        );
    } else {
        GdipAddPathArc(path, x + w - 0.01, y + h - 0.01, 0.01, 0.01, 0.0, 90.0);
    }
    // Bottom-left corner
    if bl > 0.01 {
        GdipAddPathArc(path, x, y + h - bl * 2.0, bl * 2.0, bl * 2.0, 90.0, 90.0);
    } else {
        GdipAddPathArc(path, x, y + h - 0.01, 0.01, 0.01, 90.0, 90.0);
    }
    GdipClosePathFigure(path);
    Some(path)
}

unsafe fn create_font(
    font_name: &str,
    size_px: f32,
    bold: bool,
) -> Option<(*mut GpFont, *mut GpFontFamily)> {
    let wide = to_wide(font_name);
    let mut family: *mut GpFontFamily = ptr::null_mut();
    let status = GdipCreateFontFamilyFromName(wide.as_ptr(), ptr::null_mut(), &mut family);
    if status != 0 || family.is_null() {
        let fallback = to_wide("Segoe UI");
        if GdipCreateFontFamilyFromName(fallback.as_ptr(), ptr::null_mut(), &mut family) != 0
            || family.is_null()
        {
            return None;
        }
    }
    let style = if bold { 1 } else { 0 };
    let mut font: *mut GpFont = ptr::null_mut();
    if GdipCreateFont(family, size_px, style, UnitPixel, &mut font) != 0 || font.is_null() {
        GdipDeleteFontFamily(family);
        return None;
    }
    Some((font, family))
}
