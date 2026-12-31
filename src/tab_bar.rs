use crate::gfx::{Gfx, HAlign};
use crate::state::AppState;
use crate::theme::{scale_dpi_f, Palette, Rgb};

#[derive(Debug, Clone, Copy)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Debug, Clone)]
pub struct GroupChipLayout {
    pub group_id: u64,
    pub rect: RectF,
    pub line_start_x: f32,
    pub line_end_x: f32,
}

#[derive(Debug, Clone)]
pub struct TabLayout {
    pub doc_idx: usize,
    pub rect: RectF,
    pub close_rect: Option<RectF>,
    pub pinned: bool,
    pub group_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct TitleBarLayout {
    pub height: f32,
    pub tabs: Vec<TabLayout>,
    pub group_chips: Vec<GroupChipLayout>,
    pub plus_rect: RectF,
    pub search_rect: RectF,
    pub min_rect: RectF,
    pub max_rect: RectF,
    pub close_rect: RectF,
    pub strip_right_limit: f32,
    pub max_scroll: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    None,
    Caption,
    Minimize,
    Maximize,
    Close,
    NewTab,
    TabSearch,
    Tab(usize),
    TabClose(usize),
    GroupChip(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragState {
    pub doc_idx: usize,
    pub start_x: i32,
    pub current_x: i32,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoverState {
    pub target: HitTarget,
}

impl Default for HoverState {
    fn default() -> Self {
        Self {
            target: HitTarget::None,
        }
    }
}

pub fn titlebar_height(dpi: u32) -> i32 {
    scale_dpi_f(42.0, dpi).round() as i32
}

pub fn compute_layout(
    state: &AppState,
    width: i32,
    dpi: u32,
    scroll_offset: f32,
    gfx: Option<&Gfx>,
) -> TitleBarLayout {
    let w = width as f32;
    let h = titlebar_height(dpi) as f32;
    let s = |v: f32| scale_dpi_f(v, dpi);

    // Windows 11 caption buttons (46px wide each)
    let cap_w = s(46.0);
    let close_rect = RectF::new(w - cap_w, 0.0, cap_w, h);
    let max_rect = RectF::new(w - cap_w * 2.0, 0.0, cap_w, h);
    let min_rect = RectF::new(w - cap_w * 3.0, 0.0, cap_w, h);

    let logo_area = s(40.0);
    let plus_w = s(30.0);
    let search_w = s(28.0);
    let controls_w = plus_w + search_w + s(8.0);
    let drag_reserve = s(44.0);
    let strip_right_limit = (min_rect.x - drag_reserve).max(logo_area + controls_w);
    let avail_for_tabs = (strip_right_limit - logo_area - controls_w).max(s(80.0));

    let tab_top = s(7.0);
    let tab_h = h - tab_top;
    let pinned_w = s(40.0);
    let chip_h = s(24.0);
    let chip_y = tab_top + (tab_h - chip_h) * 0.5 - s(1.0);
    let chip_gap = s(4.0);
    let group_outer_gap = s(6.0);

    // First pass: measure fixed items (pinned tabs + group chips)
    let mut visible_unpinned = 0usize;
    let mut fixed_w = 0.0f32;
    let mut chip_widths: Vec<(u64, f32)> = Vec::new();
    let mut seen_groups: Vec<u64> = Vec::new();

    for (idx, doc) in state.docs.iter().enumerate() {
        if doc.pinned {
            fixed_w += pinned_w + s(2.0);
            continue;
        }
        if let Some(gid) = doc.group_id {
            if let Some(group) = state.find_group(gid) {
                if !seen_groups.contains(&gid) {
                    seen_groups.push(gid);
                    let label_w = if group.name.is_empty() {
                        s(8.0)
                    } else {
                        let base = match gfx {
                            Some(g) => g.measure_text_width(&group.name, "Segoe UI", s(11.5), true),
                            None => group.name.len() as f32 * s(6.8),
                        };
                        base + s(16.0)
                    };
                    let count_badge_w = if group.collapsed {
                        let cnt = state.docs.iter().filter(|d| d.group_id == Some(gid)).count();
                        if cnt > 0 {
                            s(18.0)
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    let cw = (label_w + count_badge_w).max(s(20.0));
                    chip_widths.push((gid, cw));
                    fixed_w += cw + chip_gap + group_outer_gap;
                }
                if group.collapsed && idx != state.active_idx {
                    continue;
                }
            }
        }
        visible_unpinned += 1;
    }

    let tab_w = if visible_unpinned == 0 {
        s(200.0)
    } else {
        let raw = (avail_for_tabs - fixed_w) / (visible_unpinned as f32);
        raw.clamp(s(92.0), s(212.0))
    };

    // Second pass: lay out chips & tabs
    let mut cursor_x = logo_area - scroll_offset;
    let mut tabs = Vec::new();
    let mut group_chips: Vec<GroupChipLayout> = Vec::new();
    let mut placed_groups: Vec<u64> = Vec::new();
    let mut content_end_unscrolled = logo_area;

    let chip_width_of = |gid: u64| -> f32 {
        chip_widths
            .iter()
            .find(|(id, _)| *id == gid)
            .map(|(_, w)| *w)
            .unwrap_or(s(22.0))
    };

    for (idx, doc) in state.docs.iter().enumerate() {
        if doc.pinned {
            let rect = RectF::new(cursor_x, tab_top, pinned_w, tab_h);
            tabs.push(TabLayout {
                doc_idx: idx,
                rect,
                close_rect: None,
                pinned: true,
                group_id: None,
            });
            cursor_x += pinned_w + s(2.0);
            content_end_unscrolled = cursor_x + scroll_offset;
            continue;
        }

        if let Some(gid) = doc.group_id {
            if let Some(group) = state.find_group(gid) {
                if !placed_groups.contains(&gid) {
                    placed_groups.push(gid);
                    if !tabs.is_empty() {
                        cursor_x += group_outer_gap * 0.6;
                    }
                    let cw = chip_width_of(gid);
                    let chip_rect = RectF::new(cursor_x, chip_y, cw, chip_h);
                    group_chips.push(GroupChipLayout {
                        group_id: gid,
                        rect: chip_rect,
                        line_start_x: chip_rect.x,
                        line_end_x: chip_rect.x + chip_rect.w,
                    });
                    cursor_x += cw + chip_gap;
                }
                if group.collapsed && idx != state.active_idx {
                    content_end_unscrolled = cursor_x + scroll_offset;
                    continue;
                }
            }
        } else if let Some(last_chip) = group_chips.last() {
            // Add subtle breathing space after leaving a group
            if tabs
                .last()
                .and_then(|t| t.group_id)
                .map_or(false, |lg| lg == last_chip.group_id)
            {
                cursor_x += group_outer_gap * 0.7;
            }
        }

        let rect = RectF::new(cursor_x, tab_top, tab_w, tab_h);
        let close_sz = s(22.0);
        let close_rect = RectF::new(
            rect.x + rect.w - close_sz - s(6.0),
            rect.y + (rect.h - close_sz) * 0.5,
            close_sz,
            close_sz,
        );
        tabs.push(TabLayout {
            doc_idx: idx,
            rect,
            close_rect: Some(close_rect),
            pinned: false,
            group_id: doc.group_id,
        });
        if let Some(gid) = doc.group_id {
            if let Some(chip) = group_chips.iter_mut().find(|c| c.group_id == gid) {
                chip.line_end_x = rect.x + rect.w;
            }
        }
        cursor_x += tab_w + s(1.0);
        content_end_unscrolled = cursor_x + scroll_offset;
    }

    let total_content_w = content_end_unscrolled - logo_area;
    let max_scroll = (total_content_w - avail_for_tabs).max(0.0);

    // Position '+' and tab-search '⌄' right after the last tab (clamped inside strip limit)
    let controls_x = cursor_x.min(strip_right_limit - controls_w) + s(4.0);
    let btn_h = s(26.0);
    let btn_y = tab_top + (tab_h - btn_h) * 0.5;
    let plus_rect = RectF::new(controls_x, btn_y, plus_w, btn_h);
    let search_rect = RectF::new(controls_x + plus_w + s(2.0), btn_y, search_w, btn_h);

    TitleBarLayout {
        height: h,
        tabs,
        group_chips,
        plus_rect,
        search_rect,
        min_rect,
        max_rect,
        close_rect,
        strip_right_limit,
        max_scroll,
    }
}

pub fn hit_test(layout: &TitleBarLayout, px: f32, py: f32, dpi: u32) -> HitTarget {
    if py < 0.0 || py >= layout.height {
        return HitTarget::None;
    }
    if layout.close_rect.contains(px, py) {
        return HitTarget::Close;
    }
    if layout.max_rect.contains(px, py) {
        return HitTarget::Maximize;
    }
    if layout.min_rect.contains(px, py) {
        return HitTarget::Minimize;
    }
    if layout.plus_rect.contains(px, py) {
        return HitTarget::NewTab;
    }
    if layout.search_rect.contains(px, py) {
        return HitTarget::TabSearch;
    }

    let logo_area = scale_dpi_f(40.0, dpi);
    if px >= logo_area && px < layout.strip_right_limit {
        for chip in &layout.group_chips {
            if chip.rect.contains(px, py) {
                return HitTarget::GroupChip(chip.group_id);
            }
        }
        // Check tabs (close button first)
        for tab in &layout.tabs {
            if tab.rect.contains(px, py) {
                if let Some(cr) = tab.close_rect {
                    if cr.contains(px, py) {
                        return HitTarget::TabClose(tab.doc_idx);
                    }
                }
                return HitTarget::Tab(tab.doc_idx);
            }
        }
    }

    HitTarget::Caption
}

pub fn draw_title_bar(
    gfx: &Gfx,
    state: &AppState,
    layout: &TitleBarLayout,
    pal: &Palette,
    width: i32,
    dpi: u32,
    window_active: bool,
    maximized: bool,
    hover: HoverState,
    pressed_caption: Option<HitTarget>,
    drag: Option<DragState>,
) {
    let s = |v: f32| scale_dpi_f(v, dpi);
    let w = width as f32;
    let bg = if window_active {
        pal.titlebar_bg
    } else {
        pal.titlebar_inactive_bg
    };

    // 1. Background fill
    gfx.fill_rect(0.0, 0.0, w, layout.height, bg, 255);

    // Subtle bottom hairline separator between titlebar and menu bar
    gfx.fill_rect(0.0, layout.height - 1.0, w, 1.0, pal.border, 255);

    // 2. App icon on left (exact Windows 11 Notepad placement)
    gfx.icon_notepad_logo(s(20.0), layout.height * 0.5 + s(1.0), s(9.5));

    // 3. Draw Brave-style tab group underline rails behind/beneath grouped tabs
    for chip in &layout.group_chips {
        let Some(group) = state.find_group(chip.group_id) else {
            continue;
        };
        let (gr, gg, gb) = group.color.rgb(pal.dark);
        let gcol = Rgb::new(gr, gg, gb);
        if !group.collapsed && chip.line_end_x > chip.line_start_x {
            let rail_x = chip.line_start_x.max(s(40.0));
            let rail_end = chip.line_end_x.min(layout.strip_right_limit);
            if rail_end > rail_x {
                // Crisp subtle colored rail hugging bottom edge of the grouped tab strip
                gfx.fill_round_rect(
                    rail_x,
                    layout.height - s(3.0),
                    rail_end - rail_x,
                    s(2.5),
                    s(1.2),
                    s(1.2),
                    s(1.2),
                    s(1.2),
                    gcol,
                    230,
                );
            }
        }
    }

    // 4. Draw tabs (skip inactive-vs-active ordering so active tab paints cleanly on top)
    let draw_tab = |tab: &TabLayout| {
        let Some(doc) = state.docs.get(tab.doc_idx) else {
            return;
        };
        // Skip tabs completely scrolled outside visible strip
        if tab.rect.x + tab.rect.w < s(38.0) || tab.rect.x > layout.strip_right_limit {
            return;
        }
        let is_active = tab.doc_idx == state.active_idx;
        let is_hovered = matches!(hover.target, HitTarget::Tab(i) | HitTarget::TabClose(i) if i == tab.doc_idx);
        let is_close_hovered = matches!(hover.target, HitTarget::TabClose(i) if i == tab.doc_idx);
        let is_dragged = drag.map_or(false, |d| d.active && d.doc_idx == tab.doc_idx);

        let r = s(8.0);
        let mut draw_x = tab.rect.x.max(s(38.0));
        let right_x = (tab.rect.x + tab.rect.w).min(layout.strip_right_limit);
        let draw_w = right_x - draw_x;
        if draw_w <= s(10.0) {
            return;
        }
        if is_dragged {
            if let Some(d) = drag {
                draw_x += (d.current_x - d.start_x) as f32 * 0.25;
            }
        }

        let group_color = doc
            .group_id
            .and_then(|gid| state.find_group(gid))
            .map(|g| {
                let (cr, cg, cb) = g.color.rgb(pal.dark);
                Rgb::new(cr, cg, cb)
            });

        if is_active {
            // Active tab seamlessly joins menu bar below!
            gfx.fill_round_rect(
                draw_x,
                tab.rect.y,
                draw_w,
                tab.rect.h + 1.0,
                r,
                r,
                0.0,
                0.0,
                pal.tab_active_bg,
                255,
            );
            // Delicate top+side border
            gfx.stroke_round_rect(
                draw_x + 0.5,
                tab.rect.y + 0.5,
                draw_w - 1.0,
                tab.rect.h + 4.0,
                r,
                r,
                0.0,
                0.0,
                pal.border,
                200,
                1.0,
            );
            // Erase bottom border inside active tab so it truly merges into menu bar
            gfx.fill_rect(
                draw_x + 1.0,
                layout.height - 2.0,
                draw_w - 2.0,
                3.0,
                pal.tab_active_bg,
                255,
            );
            // If grouped, draw crisp top/bottom accent line matching Brave
            if let Some(gc) = group_color {
                gfx.fill_round_rect(
                    draw_x + s(6.0),
                    layout.height - s(3.0),
                    draw_w - s(12.0),
                    s(2.5),
                    s(1.2),
                    s(1.2),
                    s(1.2),
                    s(1.2),
                    gc,
                    255,
                );
            }
        } else if is_hovered {
            gfx.fill_round_rect(
                draw_x + s(2.0),
                tab.rect.y + s(3.0),
                draw_w - s(4.0),
                tab.rect.h - s(6.0),
                s(6.0),
                s(6.0),
                s(6.0),
                s(6.0),
                pal.tab_hover_bg,
                255,
            );
        }

        if tab.pinned {
            let cx = draw_x + draw_w * 0.5;
            let cy = tab.rect.y + tab.rect.h * 0.5;
            let ic_col = if is_active {
                pal.accent
            } else {
                pal.tab_inactive_fg
            };
            if doc.dirty {
                // Show tiny dot badge on top-right of pinned tab
                gfx.fill_circle(cx + s(9.0), cy - s(7.0), s(3.0), pal.accent, 255);
            }
            if doc.read_only {
                gfx.icon_lock(cx, cy, s(6.2), ic_col, s(1.3));
            } else {
                gfx.icon_pin(cx, cy, s(6.5), ic_col, s(1.3));
            }
            return;
        }

        // Content inside unpinned tab
        let mut text_x = draw_x + s(11.0);
        let cy = tab.rect.y + tab.rect.h * 0.5;

        // Small colored group dot inside grouped tab (subtle Brave visual cue)
        if let Some(gc) = group_color {
            gfx.fill_circle(text_x + s(3.0), cy, s(3.2), gc, 235);
            text_x += s(11.0);
        }

        if doc.read_only {
            gfx.icon_lock(text_x + s(4.5), cy, s(5.0), pal.text_secondary, s(1.2));
            text_x += s(13.0);
        }

        let right_reserve = s(32.0);
        let text_w = (draw_x + draw_w - right_reserve - text_x).max(0.0);
        let title = doc.display_title();
        let text_col = if is_active {
            if window_active {
                pal.tab_active_fg
            } else {
                pal.text_secondary
            }
        } else {
            pal.tab_inactive_fg
        };
        gfx.draw_text(
            &title,
            text_x,
            tab.rect.y,
            text_w,
            tab.rect.h,
            "Segoe UI",
            s(12.2),
            is_active,
            text_col,
            255,
            HAlign::Left,
            true,
        );

        // Close button OR dirty dot (exact Windows 11 Notepad behavior!)
        if let Some(cr) = tab.close_rect {
            if cr.x + cr.w <= layout.strip_right_limit + 1.0 {
                let ccx = cr.x + cr.w * 0.5;
                let ccy = cr.y + cr.h * 0.5;
                if is_close_hovered {
                    gfx.fill_round_rect(
                        cr.x,
                        cr.y,
                        cr.w,
                        cr.h,
                        s(4.0),
                        s(4.0),
                        s(4.0),
                        s(4.0),
                        if pal.dark {
                            Rgb::new(66, 66, 66)
                        } else {
                            Rgb::new(210, 215, 224)
                        },
                        255,
                    );
                }
                if doc.dirty && !is_hovered && !is_close_hovered {
                    // Unsaved dot
                    gfx.fill_circle(ccx, ccy, s(3.2), pal.dirty_dot, 220);
                } else if is_active || is_hovered || is_close_hovered {
                    gfx.icon_close(
                        ccx,
                        ccy,
                        s(4.0),
                        if is_close_hovered {
                            pal.text
                        } else {
                            pal.text_secondary
                        },
                        s(1.25),
                    );
                }
            }
        }
    };

    // Draw inactive tabs & dividers first
    for (i, tab) in layout.tabs.iter().enumerate() {
        if tab.doc_idx == state.active_idx {
            continue;
        }
        draw_tab(tab);
        // Subtle separator right of inactive tab (unless next is active/hovered or same end)
        let next_is_active = layout
            .tabs
            .get(i + 1)
            .map_or(false, |t| t.doc_idx == state.active_idx);
        let cur_hovered =
            matches!(hover.target, HitTarget::Tab(d) | HitTarget::TabClose(d) if d == tab.doc_idx);
        let next_hovered = layout.tabs.get(i + 1).map_or(false, |t| {
            matches!(hover.target, HitTarget::Tab(d) | HitTarget::TabClose(d) if d == t.doc_idx)
        });
        if !next_is_active && !cur_hovered && !next_hovered && !tab.pinned {
            let sx = tab.rect.x + tab.rect.w;
            if sx > s(40.0) && sx < layout.strip_right_limit - s(4.0) {
                gfx.fill_rect(
                    sx,
                    tab.rect.y + s(9.0),
                    1.0,
                    tab.rect.h - s(18.0),
                    pal.tab_sep,
                    180,
                );
            }
        }
    }

    // Draw active tab on top
    if let Some(active_tab) = layout.tabs.iter().find(|t| t.doc_idx == state.active_idx) {
        draw_tab(active_tab);
    }

    // 5. Draw Brave Tab Group Pills
    for chip in &layout.group_chips {
        let Some(group) = state.find_group(chip.group_id) else {
            continue;
        };
        if chip.rect.x + chip.rect.w < s(38.0) || chip.rect.x > layout.strip_right_limit {
            continue;
        }
        let (gr, gg, gb) = group.color.rgb(pal.dark);
        let gcol = Rgb::new(gr, gg, gb);
        let is_hovered = matches!(hover.target, HitTarget::GroupChip(id) if id == chip.group_id);

        let rx = chip.rect.x.max(s(38.0));
        let rw = (chip.rect.x + chip.rect.w).min(layout.strip_right_limit) - rx;
        if rw < s(10.0) {
            continue;
        }

        if group.collapsed {
            // Outline + tinted fill when collapsed (classic Brave look!)
            gfx.fill_round_rect(
                rx,
                chip.rect.y,
                rw,
                chip.rect.h,
                s(6.0),
                s(6.0),
                s(6.0),
                s(6.0),
                gcol,
                if is_hovered { 80 } else { 52 },
            );
            gfx.stroke_round_rect(
                rx + 0.5,
                chip.rect.y + 0.5,
                rw - 1.0,
                chip.rect.h - 1.0,
                s(6.0),
                s(6.0),
                s(6.0),
                s(6.0),
                gcol,
                235,
                s(1.2),
            );
        } else {
            // Solid pill when expanded (high-contrast legible text!)
            gfx.fill_round_rect(
                rx,
                chip.rect.y,
                rw,
                chip.rect.h,
                s(6.0),
                s(6.0),
                s(6.0),
                s(6.0),
                gcol,
                if is_hovered { 235 } else { 255 },
            );
        }

        let label = if group.collapsed {
            let cnt = state
                .docs
                .iter()
                .filter(|d| d.group_id == Some(group.id))
                .count();
            if group.name.is_empty() {
                format!("{}", cnt)
            } else {
                format!("{}  {}", group.name, cnt)
            }
        } else {
            group.name.clone()
        };

        if !label.is_empty() {
            let lum = 0.299 * (gr as f32) + 0.587 * (gg as f32) + 0.114 * (gb as f32);
            let fg = if group.collapsed {
                if pal.dark {
                    Rgb::new(255, 255, 255)
                } else {
                    Rgb::new(24, 24, 24)
                }
            } else if lum > 150.0 {
                Rgb::new(18, 18, 18)
            } else {
                Rgb::new(255, 255, 255)
            };
            gfx.draw_text(
                &label,
                rx + s(6.0),
                chip.rect.y,
                rw - s(12.0),
                chip.rect.h,
                "Segoe UI",
                s(11.5),
                true,
                fg,
                255,
                HAlign::Center,
                true,
            );
        }
    }

    // 6. Drag insertion indicator
    if let Some(d) = drag {
        if d.active {
            let drop_x = find_drop_x(layout, d.current_x as f32);
            gfx.fill_round_rect(
                drop_x - s(1.5),
                s(8.0),
                s(3.0),
                layout.height - s(12.0),
                s(1.5),
                s(1.5),
                s(1.5),
                s(1.5),
                pal.accent,
                255,
            );
        }
    }

    // 7. '+' New Tab button
    let plus_hov = matches!(hover.target, HitTarget::NewTab);
    if plus_hov {
        gfx.fill_round_rect(
            layout.plus_rect.x,
            layout.plus_rect.y,
            layout.plus_rect.w,
            layout.plus_rect.h,
            s(5.0),
            s(5.0),
            s(5.0),
            s(5.0),
            pal.caption_hover_bg,
            255,
        );
    }
    gfx.icon_plus(
        layout.plus_rect.x + layout.plus_rect.w * 0.5,
        layout.plus_rect.y + layout.plus_rect.h * 0.5,
        s(5.2),
        if plus_hov {
            pal.text
        } else {
            pal.text_secondary
        },
        s(1.4),
    );

    // 8. '⌄' Brave-style Tab Search / Quick Switcher button
    let sr_hov = matches!(hover.target, HitTarget::TabSearch);
    if sr_hov {
        gfx.fill_round_rect(
            layout.search_rect.x,
            layout.search_rect.y,
            layout.search_rect.w,
            layout.search_rect.h,
            s(5.0),
            s(5.0),
            s(5.0),
            s(5.0),
            pal.caption_hover_bg,
            255,
        );
    }
    gfx.icon_chevron_down(
        layout.search_rect.x + layout.search_rect.w * 0.5,
        layout.search_rect.y + layout.search_rect.h * 0.5,
        s(4.2),
        if sr_hov {
            pal.text
        } else {
            pal.text_secondary
        },
        s(1.35),
    );

    // 9. Native-style Windows 11 Caption Buttons (Min / Max / Close)
    let draw_caption = |rect: RectF, target: HitTarget, is_close: bool| {
        let hovered = hover.target == target;
        let pressed = pressed_caption == Some(target);
        if is_close && (hovered || pressed) {
            gfx.fill_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h - 1.0,
                if pressed {
                    Rgb::new(178, 36, 22)
                } else {
                    pal.close_hover_bg
                },
                255,
            );
        } else if hovered || pressed {
            gfx.fill_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h - 1.0,
                pal.caption_hover_bg,
                if pressed { 255 } else { 200 },
            );
        }
        let icon_col = if is_close && (hovered || pressed) {
            pal.close_hover_fg
        } else if window_active {
            pal.text
        } else {
            pal.text_secondary
        };
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        match target {
            HitTarget::Minimize => gfx.icon_minimize(cx, cy, s(5.0), icon_col, s(1.15)),
            HitTarget::Maximize => {
                if maximized {
                    gfx.icon_restore(cx, cy, s(4.8), icon_col, s(1.15));
                } else {
                    gfx.icon_maximize(cx, cy, s(4.6), icon_col, s(1.15));
                }
            }
            HitTarget::Close => gfx.icon_close(cx, cy, s(4.8), icon_col, s(1.15)),
            _ => {}
        }
    };

    draw_caption(layout.min_rect, HitTarget::Minimize, false);
    draw_caption(layout.max_rect, HitTarget::Maximize, false);
    draw_caption(layout.close_rect, HitTarget::Close, true);
}

fn find_drop_x(layout: &TitleBarLayout, x: f32) -> f32 {
    for tab in &layout.tabs {
        if x < tab.rect.x + tab.rect.w * 0.5 {
            return tab.rect.x;
        }
    }
    layout
        .tabs
        .last()
        .map(|t| t.rect.x + t.rect.w)
        .unwrap_or(44.0)
}

/// Given pointer X when releasing a dragged tab, returns (target_doc_idx, optional new group_id)
pub fn compute_drop_target(
    state: &AppState,
    layout: &TitleBarLayout,
    drag_doc_idx: usize,
    drop_x: f32,
) -> (usize, Option<Option<u64>>) {
    // Check if dropped directly on a group chip
    for chip in &layout.group_chips {
        if drop_x >= chip.rect.x && drop_x <= chip.rect.x + chip.rect.w {
            if let Some(pos) = state.docs.iter().position(|d| d.group_id == Some(chip.group_id)) {
                return (pos, Some(Some(chip.group_id)));
            }
        }
    }

    for tab in &layout.tabs {
        if drop_x < tab.rect.x + tab.rect.w * 0.5 {
            let group_change = Some(tab.group_id);
            return (tab.doc_idx, group_change);
        }
    }

    let last_idx = state.docs.len().saturating_sub(1);
    let last_group = state.docs.get(last_idx).and_then(|d| d.group_id);
    if drag_doc_idx == last_idx {
        (last_idx, None)
    } else {
        (last_idx, Some(last_group))
    }
}
