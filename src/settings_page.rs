use crate::gfx::{Gfx, HAlign};
use crate::state::{AccentColor, Settings};
use crate::tab_bar::RectF;
use crate::theme::{scale_dpi_f, Palette, Rgb};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingsAction {
    None,
    Back,
    ThemeDropdown(f32, f32),
    SetAccent(AccentColor),
    OpenFontPicker,
    ToggleWordWrap,
    ToggleFormatting,
    OpenFilesDropdown(f32, f32),
    StartModeDropdown(f32, f32),
    ToggleRecentFiles,
    ToggleLineNumbers,
    ToggleAlwaysOnTop,
    ToggleTabHover,
    ToggleSmoothAnim,
    ToggleHighlightLine,
    ShowShortcuts,
    OpenDataFolder,
    ResetDefaults,
}

#[derive(Clone)]
struct HitRect {
    rect: RectF,
    action: SettingsAction,
    hover_id: u32,
}

pub struct SettingsPage {
    pub scroll_y: f32,
    pub target_scroll_y: f32,
    pub max_scroll_y: f32,
    pub hover_id: u32,
    pub back_rect: RectF,
    hits: Vec<HitRect>,
    /// Animated toggle positions [0.0 = Off, 1.0 = On]
    anim_word_wrap: f32,
    anim_formatting: f32,
    anim_recent: f32,
    anim_linenums: f32,
    anim_ontop: f32,
    anim_hoverprev: f32,
    anim_smooth: f32,
    anim_hline: f32,
}

impl SettingsPage {
    pub fn new(s: &Settings) -> Self {
        let f = |b: bool| if b { 1.0 } else { 0.0 };
        Self {
            scroll_y: 0.0,
            target_scroll_y: 0.0,
            max_scroll_y: 0.0,
            hover_id: 0,
            back_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            hits: Vec::new(),
            anim_word_wrap: f(s.word_wrap_default),
            anim_formatting: f(s.formatting_enabled),
            anim_recent: f(s.show_recent_files),
            anim_linenums: f(s.show_line_numbers),
            anim_ontop: f(s.always_on_top),
            anim_hoverprev: f(s.tab_hover_preview),
            anim_smooth: f(s.smooth_animations),
            anim_hline: f(s.highlight_active_line),
        }
    }

    pub fn sync_targets(&mut self, s: &Settings, instant: bool) {
        if instant || !s.smooth_animations {
            let f = |b: bool| if b { 1.0 } else { 0.0 };
            self.anim_word_wrap = f(s.word_wrap_default);
            self.anim_formatting = f(s.formatting_enabled);
            self.anim_recent = f(s.show_recent_files);
            self.anim_linenums = f(s.show_line_numbers);
            self.anim_ontop = f(s.always_on_top);
            self.anim_hoverprev = f(s.tab_hover_preview);
            self.anim_smooth = f(s.smooth_animations);
            self.anim_hline = f(s.highlight_active_line);
            self.scroll_y = self.target_scroll_y;
        }
    }

    /// Returns true while any animation is still moving (0% idle CPU!)
    pub fn tick(&mut self, s: &Settings) -> bool {
        if !s.smooth_animations {
            self.sync_targets(s, true);
            return false;
        }
        let mut active = false;
        let step = |cur: &mut f32, target: f32, speed: f32| -> bool {
            let diff = target - *cur;
            if diff.abs() < 0.005 {
                *cur = target;
                false
            } else {
                *cur += diff * speed;
                true
            }
        };
        let f = |b: bool| if b { 1.0 } else { 0.0 };
        active |= step(&mut self.anim_word_wrap, f(s.word_wrap_default), 0.28);
        active |= step(&mut self.anim_formatting, f(s.formatting_enabled), 0.28);
        active |= step(&mut self.anim_recent, f(s.show_recent_files), 0.28);
        active |= step(&mut self.anim_linenums, f(s.show_line_numbers), 0.28);
        active |= step(&mut self.anim_ontop, f(s.always_on_top), 0.28);
        active |= step(&mut self.anim_hoverprev, f(s.tab_hover_preview), 0.28);
        active |= step(&mut self.anim_smooth, f(s.smooth_animations), 0.28);
        active |= step(&mut self.anim_hline, f(s.highlight_active_line), 0.28);
        active |= step(&mut self.scroll_y, self.target_scroll_y, 0.24);
        active
    }

    pub fn scroll_by(&mut self, delta: f32) {
        self.target_scroll_y = (self.target_scroll_y + delta).clamp(0.0, self.max_scroll_y);
    }

    pub fn hit_test_hover(&mut self, px: f32, py: f32) -> bool {
        let nh = if self.back_rect.contains(px, py) {
            999
        } else {
            self.hits
                .iter()
                .rev()
                .find(|h| h.rect.contains(px, py))
                .map(|h| h.hover_id)
                .unwrap_or(0)
        };
        if nh != self.hover_id {
            self.hover_id = nh;
            true
        } else {
            false
        }
    }

    pub fn click(&self, px: f32, py: f32) -> SettingsAction {
        if self.back_rect.contains(px, py) {
            return SettingsAction::Back;
        }
        self.hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(px, py))
            .map(|h| h.action)
            .unwrap_or(SettingsAction::None)
    }

    pub fn draw(
        &mut self,
        gfx: &Gfx,
        pal: &Palette,
        settings: &Settings,
        w: i32,
        h: i32,
        tb_h: i32,
        dpi: u32,
    ) {
        let s = |v: f32| scale_dpi_f(v, dpi);
        let wf = w as f32;
        let hf = h as f32;
        let top_y = tb_h as f32;

        // Exact Windows 11 Notepad Settings dark/light surface
        let page_bg = if pal.dark {
            Rgb::new(32, 32, 32)
        } else {
            Rgb::new(243, 245, 249)
        };
        let card_bg = if pal.dark {
            Rgb::new(43, 43, 43)
        } else {
            Rgb::new(255, 255, 255)
        };
        let card_hover = if pal.dark {
            Rgb::new(50, 50, 50)
        } else {
            Rgb::new(248, 250, 253)
        };
        let card_border = if pal.dark {
            Rgb::new(56, 56, 56)
        } else {
            Rgb::new(224, 228, 234)
        };

        gfx.fill_rect(0.0, top_y, wf, hf - top_y, page_bg, 255);

        self.hits.clear();

        // Two-column layout like Windows 11 Notepad Settings!
        let outer_pad = s(42.0);
        let right_col_w = if wf >= s(900.0) { s(260.0) } else { 0.0 };
        let col_gap = if right_col_w > 0.0 { s(52.0) } else { 0.0 };
        let left_x = outer_pad;
        let left_w = (wf - outer_pad * 2.0 - right_col_w - col_gap)
            .min(s(880.0))
            .max(s(320.0));

        let mut y = top_y + s(22.0) - self.scroll_y;

        // Helper: section heading
        let draw_section = |gfx: &Gfx, title: &str, y: &mut f32| {
            if *y + s(32.0) >= top_y && *y <= hf {
                gfx.draw_text(
                    title,
                    left_x + s(2.0),
                    *y,
                    left_w,
                    s(26.0),
                    "Segoe UI",
                    s(14.5),
                    true,
                    pal.text,
                    255,
                    HAlign::Left,
                    false,
                );
            }
            *y += s(30.0);
        };

        // Helper: rounded card container
        let draw_card_base = |gfx: &Gfx,
                              hits: &mut Vec<HitRect>,
                              y: f32,
                              ch: f32,
                              hover_id: u32,
                              cur_hover: u32,
                              action: SettingsAction|
         -> RectF {
            let r = RectF::new(left_x, y, left_w, ch);
            if y + ch >= top_y && y <= hf {
                let is_hov = cur_hover == hover_id;
                gfx.fill_round_rect(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    s(7.0),
                    s(7.0),
                    s(7.0),
                    s(7.0),
                    if is_hov { card_hover } else { card_bg },
                    255,
                );
                gfx.stroke_round_rect(
                    r.x + 0.5,
                    r.y + 0.5,
                    r.w - 1.0,
                    r.h - 1.0,
                    s(7.0),
                    s(7.0),
                    s(7.0),
                    s(7.0),
                    if is_hov { pal.accent } else { card_border },
                    if is_hov { 140 } else { 255 },
                    1.0,
                );
                if !matches!(action, SettingsAction::None) {
                    hits.push(HitRect {
                        rect: r,
                        action,
                        hover_id,
                    });
                }
            }
            r
        };

        // Helper: Windows 11 pill toggle switch with smooth sliding thumb + "On"/"Off" label
        let draw_toggle = |gfx: &Gfx, r: RectF, t: f32, on: bool| {
            let tw = s(42.0);
            let th = s(22.0);
            let tx = r.x + r.w - tw - s(52.0);
            let ty = r.y + (r.h - th) * 0.5;
            let track_off = if pal.dark {
                Rgb::new(56, 56, 56)
            } else {
                Rgb::new(220, 224, 232)
            };
            let track_col = track_off.blend(pal.accent, t);
            gfx.fill_round_rect(
                tx,
                ty,
                tw,
                th,
                th * 0.5,
                th * 0.5,
                th * 0.5,
                th * 0.5,
                track_col,
                255,
            );
            if t < 0.95 {
                gfx.stroke_round_rect(
                    tx + 0.5,
                    ty + 0.5,
                    tw - 1.0,
                    th - 1.0,
                    th * 0.5,
                    th * 0.5,
                    th * 0.5,
                    th * 0.5,
                    pal.text_secondary,
                    ((1.0 - t) * 180.0) as u8,
                    1.1,
                );
            }
            let thumb_r = s(6.5) + t * s(1.0);
            let min_cx = tx + s(11.0);
            let max_cx = tx + tw - s(11.0);
            let thumb_cx = min_cx + (max_cx - min_cx) * t;
            let thumb_col = if pal.dark {
                Rgb::new(200, 200, 200).blend(Rgb::new(22, 22, 22), t)
            } else {
                Rgb::new(90, 96, 108).blend(Rgb::new(255, 255, 255), t)
            };
            gfx.fill_circle(thumb_cx, ty + th * 0.5, thumb_r, thumb_col, 255);

            gfx.draw_text(
                if on { "On" } else { "Off" },
                tx + tw + s(10.0),
                r.y,
                s(38.0),
                r.h,
                "Segoe UI",
                s(12.2),
                false,
                pal.text,
                255,
                HAlign::Left,
                false,
            );
        };

        let draw_dropdown_pill = |gfx: &Gfx, r: RectF, text: &str, pw: f32| {
            let ph = s(32.0);
            let px = r.x + r.w - pw - s(18.0);
            let py = r.y + (r.h - ph) * 0.5;
            gfx.fill_round_rect(
                px,
                py,
                pw,
                ph,
                s(5.0),
                s(5.0),
                s(5.0),
                s(5.0),
                if pal.dark {
                    Rgb::new(58, 58, 58)
                } else {
                    Rgb::new(244, 246, 250)
                },
                255,
            );
            gfx.stroke_round_rect(
                px + 0.5,
                py + 0.5,
                pw - 1.0,
                ph - 1.0,
                s(5.0),
                s(5.0),
                s(5.0),
                s(5.0),
                card_border,
                255,
                1.0,
            );
            gfx.draw_text(
                text,
                px + s(12.0),
                py,
                pw - s(34.0),
                ph,
                "Segoe UI",
                s(12.0),
                false,
                pal.text,
                255,
                HAlign::Left,
                true,
            );
            gfx.icon_chevron_down(px + pw - s(14.0), py + ph * 0.5, s(3.8), pal.text_secondary, s(1.2));
        };

        let draw_row_text = |gfx: &Gfx, r: RectF, title: &str, subtitle: &str| {
            let tx = r.x + s(50.0);
            let tw = (r.w - s(240.0)).max(s(120.0));
            if subtitle.is_empty() {
                gfx.draw_text(
                    title,
                    tx,
                    r.y,
                    tw,
                    r.h,
                    "Segoe UI",
                    s(13.2),
                    false,
                    pal.text,
                    255,
                    HAlign::Left,
                    false,
                );
            } else {
                gfx.draw_text(
                    title,
                    tx,
                    r.y + s(11.0),
                    tw,
                    s(20.0),
                    "Segoe UI",
                    s(13.2),
                    false,
                    pal.text,
                    255,
                    HAlign::Left,
                    false,
                );
                gfx.draw_text(
                    subtitle,
                    tx,
                    r.y + s(32.0),
                    tw,
                    s(18.0),
                    "Segoe UI",
                    s(11.2),
                    false,
                    pal.text_secondary,
                    230,
                    HAlign::Left,
                    true,
                );
            }
        };

        let card_h_sub = s(62.0);
        let card_h_sm = s(54.0);
        let gap = s(6.0);

        // --- Appearance ---
        draw_section(gfx, "Appearance", &mut y);
        let r = draw_card_base(
            gfx,
            &mut self.hits,
            y,
            card_h_sub,
            1,
            self.hover_id,
            SettingsAction::ThemeDropdown(left_x + left_w - s(208.0), y + card_h_sub - s(10.0)),
        );
        if y + card_h_sub >= top_y && y <= hf {
            gfx.icon_palette(r.x + s(26.0), r.y + r.h * 0.5, s(8.0), pal.text, s(1.3));
            draw_row_text(gfx, r, "App theme", "Select which app theme to display");
            draw_dropdown_pill(gfx, r, settings.theme.display_name(), s(188.0));
        }
        y += card_h_sub + gap;

        // Accent color swatches card
        let r = draw_card_base(
            gfx,
            &mut self.hits,
            y,
            card_h_sub,
            2,
            self.hover_id,
            SettingsAction::None,
        );
        if y + card_h_sub >= top_y && y <= hf {
            gfx.icon_sparkle(r.x + s(26.0), r.y + r.h * 0.5, s(7.5), pal.accent, s(1.35));
            draw_row_text(
                gfx,
                r,
                "Accent & highlight color",
                "Customize toggles, focus rings, and active highlights",
            );
            let accents = AccentColor::all();
            let mut sx = r.x + r.w - s(26.0) - (accents.len() as f32) * s(30.0);
            let sy = r.y + r.h * 0.5;
            for (i, &ac) in accents.iter().enumerate() {
                let (cr, cg, cb) = ac.rgb(pal.dark);
                let col = Rgb::new(cr, cg, cb);
                let cx = sx + s(13.0);
                let rad = s(9.5);
                if ac == settings.accent {
                    gfx.stroke_circle(cx, sy, rad + s(3.0), pal.text, 240, s(1.5));
                }
                gfx.fill_circle(cx, sy, rad, col, 255);
                self.hits.push(HitRect {
                    rect: RectF::new(cx - s(13.0), sy - s(13.0), s(26.0), s(26.0)),
                    action: SettingsAction::SetAccent(ac),
                    hover_id: 200 + i as u32,
                });
                sx += s(30.0);
            }
        }
        y += card_h_sub + s(18.0);

        // --- Text Formatting ---
        draw_section(gfx, "Text Formatting", &mut y);
        let r = draw_card_base(
            gfx,
            &mut self.hits,
            y,
            card_h_sub,
            3,
            self.hover_id,
            SettingsAction::OpenFontPicker,
        );
        if y + card_h_sub >= top_y && y <= hf {
            gfx.draw_text("AA", r.x + s(12.0), r.y, s(28.0), r.h, "Segoe UI", s(13.0), false, pal.text, 255, HAlign::Center, false);
            let font_desc = format!(
                "{}, {}pt{}",
                settings.font_name,
                settings.font_size,
                if settings.font_bold { " • Bold" } else { "" }
            );
            draw_row_text(gfx, r, "Font", &font_desc);
            gfx.draw_text("Change", r.x + r.w - s(92.0), r.y, s(56.0), r.h, "Segoe UI", s(12.0), false, pal.accent, 255, HAlign::Right, false);
            gfx.icon_chevron_right(r.x + r.w - s(24.0), r.y + r.h * 0.5, s(4.2), pal.text_secondary, s(1.2));
        }
        y += card_h_sub + gap;

        let r = draw_card_base(gfx, &mut self.hits, y, card_h_sub, 4, self.hover_id, SettingsAction::ToggleWordWrap);
        if y + card_h_sub >= top_y && y <= hf {
            gfx.icon_wrap(r.x + s(26.0), r.y + r.h * 0.5, s(7.5), pal.text, s(1.3));
            draw_row_text(gfx, r, "Word wrap", "Fit text within window by default");
            draw_toggle(gfx, r, self.anim_word_wrap, settings.word_wrap_default);
        }
        y += card_h_sub + gap;

        let r = draw_card_base(gfx, &mut self.hits, y, card_h_sub, 5, self.hover_id, SettingsAction::ToggleFormatting);
        if y + card_h_sub >= top_y && y <= hf {
            gfx.draw_text("B", r.x + s(12.0), r.y, s(28.0), r.h, "Segoe UI", s(15.0), true, pal.text, 255, HAlign::Center, false);
            draw_row_text(gfx, r, "Formatting", "Headings, lists, bold, italic, tables & highlight toolbar");
            draw_toggle(gfx, r, self.anim_formatting, settings.formatting_enabled);
        }
        y += card_h_sub + s(18.0);

        // --- Opening CrunchPad ---
        draw_section(gfx, "Opening CrunchPad", &mut y);
        let r = draw_card_base(
            gfx,
            &mut self.hits,
            y,
            card_h_sub,
            6,
            self.hover_id,
            SettingsAction::OpenFilesDropdown(left_x + left_w - s(208.0), y + card_h_sub - s(10.0)),
        );
        if y + card_h_sub >= top_y && y <= hf {
            gfx.icon_doc(r.x + s(26.0), r.y + r.h * 0.5, s(7.5), pal.text, s(1.25));
            draw_row_text(gfx, r, "Opening files", "Choose where your files are opened");
            draw_dropdown_pill(gfx, r, settings.open_files_mode.display_name(), s(188.0));
        }
        y += card_h_sub + gap;

        let start_label = if settings.restore_session {
            "Restore previous session"
        } else {
            "Start new session"
        };
        let r = draw_card_base(
            gfx,
            &mut self.hits,
            y,
            card_h_sm,
            7,
            self.hover_id,
            SettingsAction::StartModeDropdown(left_x + left_w - s(208.0), y + card_h_sm - s(10.0)),
        );
        if y + card_h_sm >= top_y && y <= hf {
            gfx.icon_doc(r.x + s(26.0), r.y + r.h * 0.5, s(7.0), pal.text, s(1.25));
            draw_row_text(gfx, r, "When CrunchPad starts", "");
            draw_dropdown_pill(gfx, r, start_label, s(188.0));
        }
        y += card_h_sm + gap;

        let r = draw_card_base(gfx, &mut self.hits, y, card_h_sm, 8, self.hover_id, SettingsAction::ToggleRecentFiles);
        if y + card_h_sm >= top_y && y <= hf {
            gfx.icon_clock(r.x + s(26.0), r.y + r.h * 0.5, s(7.2), pal.text, s(1.25));
            draw_row_text(gfx, r, "Recent Files", "");
            draw_toggle(gfx, r, self.anim_recent, settings.show_recent_files);
        }
        y += card_h_sm + s(18.0);

        // --- Editor, Tabs & Highlights ---
        draw_section(gfx, "Editor & Highlights", &mut y);
        let r = draw_card_base(gfx, &mut self.hits, y, card_h_sm, 9, self.hover_id, SettingsAction::ToggleSmoothAnim);
        if y + card_h_sm >= top_y && y <= hf {
            gfx.icon_sparkle(r.x + s(26.0), r.y + r.h * 0.5, s(7.2), pal.text, s(1.25));
            draw_row_text(gfx, r, "Smooth animations", "Fluid hover fades, sliding toggles & smooth scrolling");
            draw_toggle(gfx, r, self.anim_smooth, settings.smooth_animations);
        }
        y += card_h_sm + gap;

        let r = draw_card_base(gfx, &mut self.hits, y, card_h_sm, 10, self.hover_id, SettingsAction::ToggleHighlightLine);
        if y + card_h_sm >= top_y && y <= hf {
            gfx.icon_highlight(r.x + s(26.0), r.y + r.h * 0.5, s(7.0), pal.text, pal.accent, s(1.25));
            draw_row_text(gfx, r, "Highlight active line", "Subtle accent marker on the current editing line");
            draw_toggle(gfx, r, self.anim_hline, settings.highlight_active_line);
        }
        y += card_h_sm + gap;

        let r = draw_card_base(gfx, &mut self.hits, y, card_h_sm, 11, self.hover_id, SettingsAction::ToggleLineNumbers);
        if y + card_h_sm >= top_y && y <= hf {
            gfx.draw_text("#", r.x + s(12.0), r.y, s(28.0), r.h, "Consolas", s(15.0), true, pal.text, 255, HAlign::Center, false);
            draw_row_text(gfx, r, "Line numbers", "");
            draw_toggle(gfx, r, self.anim_linenums, settings.show_line_numbers);
        }
        y += card_h_sm + gap;

        let r = draw_card_base(gfx, &mut self.hits, y, card_h_sm, 12, self.hover_id, SettingsAction::ToggleTabHover);
        if y + card_h_sm >= top_y && y <= hf {
            gfx.icon_search(r.x + s(26.0), r.y + r.h * 0.5, s(7.0), pal.text, s(1.25));
            draw_row_text(gfx, r, "Tab hover preview", "");
            draw_toggle(gfx, r, self.anim_hoverprev, settings.tab_hover_preview);
        }
        y += card_h_sm + gap;

        let r = draw_card_base(gfx, &mut self.hits, y, card_h_sm, 13, self.hover_id, SettingsAction::ToggleAlwaysOnTop);
        if y + card_h_sm >= top_y && y <= hf {
            gfx.icon_pin(r.x + s(26.0), r.y + r.h * 0.5, s(7.0), pal.text, s(1.25));
            draw_row_text(gfx, r, "Always on top", "");
            draw_toggle(gfx, r, self.anim_ontop, settings.always_on_top);
        }
        y += card_h_sm + s(32.0);

        let content_h = (y + self.scroll_y) - top_y;
        let view_h = hf - top_y;
        self.max_scroll_y = (content_h - view_h).max(0.0);

        // --- Right column: About this app (exact match to Notepad screenshot!) ---
        if right_col_w > 0.0 {
            let rx = left_x + left_w + col_gap;
            let mut ry = top_y + s(26.0);
            gfx.draw_text("About this app", rx, ry, right_col_w, s(24.0), "Segoe UI", s(13.5), true, pal.text, 255, HAlign::Left, false);
            ry += s(26.0);
            gfx.draw_text(
                concat!("CrunchPad ", env!("CARGO_PKG_VERSION")),
                rx,
                ry,
                right_col_w,
                s(20.0),
                "Segoe UI",
                s(12.2),
                false,
                pal.text_secondary,
                255,
                HAlign::Left,
                false,
            );
            ry += s(19.0);
            gfx.draw_text("Pure Rust • Win32 • DWM • GDI+", rx, ry, right_col_w, s(20.0), "Segoe UI", s(11.6), false, pal.text_secondary, 220, HAlign::Left, false);
            ry += s(32.0);

            let links = [
                (50, "Keyboard shortcuts", SettingsAction::ShowShortcuts),
                (51, "Open session data folder", SettingsAction::OpenDataFolder),
                (52, "Reset default settings", SettingsAction::ResetDefaults),
            ];
            for (hid, label, act) in links {
                let lr = RectF::new(rx, ry, s(190.0), s(24.0));
                gfx.draw_text(
                    label,
                    lr.x,
                    lr.y,
                    lr.w,
                    lr.h,
                    "Segoe UI",
                    s(12.2),
                    self.hover_id == hid,
                    pal.accent,
                    if self.hover_id == hid { 255 } else { 225 },
                    HAlign::Left,
                    false,
                );
                self.hits.push(HitRect {
                    rect: lr,
                    action: act,
                    hover_id: hid,
                });
                ry += s(26.0);
            }

            ry += s(14.0);
            let draw_btn = |id: u32, y_pos: f32, label: &str, act: SettingsAction, hits: &mut Vec<HitRect>| {
                let br = RectF::new(rx, y_pos, s(132.0), s(32.0));
                let hov = self.hover_id == id;
                gfx.fill_round_rect(br.x, br.y, br.w, br.h, s(5.0), s(5.0), s(5.0), s(5.0), if hov { card_hover } else { card_bg }, 255);
                gfx.stroke_round_rect(br.x + 0.5, br.y + 0.5, br.w - 1.0, br.h - 1.0, s(5.0), s(5.0), s(5.0), s(5.0), card_border, 255, 1.0);
                gfx.draw_text(label, br.x, br.y, br.w, br.h, "Segoe UI", s(12.0), false, pal.text, 255, HAlign::Center, false);
                hits.push(HitRect {
                    rect: br,
                    action: act,
                    hover_id: id,
                });
            };
            draw_btn(53, ry, "Back to editor", SettingsAction::Back, &mut self.hits);
        }

        // Scrollbar thumb indicator on right edge
        if self.max_scroll_y > 1.0 {
            let track_h = view_h - s(16.0);
            let thumb_h = (track_h * (view_h / content_h)).max(s(36.0)).min(track_h);
            let frac = (self.scroll_y / self.max_scroll_y).clamp(0.0, 1.0);
            let thumb_y = top_y + s(8.0) + (track_h - thumb_h) * frac;
            gfx.fill_round_rect(wf - s(7.0), thumb_y, s(4.0), thumb_h, s(2.0), s(2.0), s(2.0), s(2.0), pal.text_secondary, 120);
        }

        // Top header bar (painted cleanly over scrolled cards!)
        let hdr_bg = if pal.dark {
            Rgb::new(32, 32, 32)
        } else {
            Rgb::new(235, 238, 243)
        };
        gfx.fill_rect(0.0, 0.0, wf, top_y, hdr_bg, 255);
        gfx.fill_rect(0.0, top_y - 1.0, wf, 1.0, pal.border, 255);

        // '←' Back arrow button + logo + "CrunchPad" title (exact Windows 11 Notepad header!)
        self.back_rect = RectF::new(s(6.0), s(5.0), s(36.0), top_y - s(10.0));
        if self.hover_id == 999 {
            gfx.fill_round_rect(
                self.back_rect.x,
                self.back_rect.y,
                self.back_rect.w,
                self.back_rect.h,
                s(5.0),
                s(5.0),
                s(5.0),
                s(5.0),
                pal.caption_hover_bg,
                255,
            );
        }
        gfx.icon_back(
            self.back_rect.x + self.back_rect.w * 0.5,
            self.back_rect.y + self.back_rect.h * 0.5,
            s(6.8),
            pal.text,
            s(1.3),
        );
        gfx.icon_notepad_logo(s(58.0), top_y * 0.5, s(8.8));
        gfx.draw_text(
            "CrunchPad",
            s(76.0),
            0.0,
            s(160.0),
            top_y,
            "Segoe UI",
            s(12.6),
            false,
            pal.text,
            255,
            HAlign::Left,
            false,
        );
    }
}
