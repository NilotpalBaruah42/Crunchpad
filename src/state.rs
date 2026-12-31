use crate::encoding::{Encoding, LineEnding};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn display_name(self) -> &'static str {
        match self {
            ThemeMode::System => "Use system setting",
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
        }
    }
}

/// Iconic Brave / Chromium tab group palette
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupColor {
    Grey,
    Blue,
    Red,
    Yellow,
    Green,
    Pink,
    Purple,
    Cyan,
    Orange,
}

impl GroupColor {
    pub fn all() -> &'static [GroupColor] {
        &[
            GroupColor::Grey,
            GroupColor::Blue,
            GroupColor::Red,
            GroupColor::Yellow,
            GroupColor::Green,
            GroupColor::Pink,
            GroupColor::Purple,
            GroupColor::Cyan,
            GroupColor::Orange,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            GroupColor::Grey => "Grey",
            GroupColor::Blue => "Blue",
            GroupColor::Red => "Red",
            GroupColor::Yellow => "Yellow",
            GroupColor::Green => "Green",
            GroupColor::Pink => "Pink",
            GroupColor::Purple => "Purple",
            GroupColor::Cyan => "Cyan",
            GroupColor::Orange => "Orange",
        }
    }

    /// (R, G, B) color for dark mode pills
    pub fn rgb_dark(self) -> (u8, u8, u8) {
        match self {
            GroupColor::Grey => (154, 160, 166),
            GroupColor::Blue => (138, 180, 248),
            GroupColor::Red => (242, 139, 130),
            GroupColor::Yellow => (253, 214, 99),
            GroupColor::Green => (129, 201, 149),
            GroupColor::Pink => (255, 139, 203),
            GroupColor::Purple => (197, 138, 249),
            GroupColor::Cyan => (120, 217, 236),
            GroupColor::Orange => (252, 173, 112),
        }
    }

    /// (R, G, B) color for light mode pills
    pub fn rgb_light(self) -> (u8, u8, u8) {
        match self {
            GroupColor::Grey => (95, 99, 104),
            GroupColor::Blue => (26, 115, 232),
            GroupColor::Red => (217, 48, 37),
            GroupColor::Yellow => (227, 160, 8),
            GroupColor::Green => (24, 128, 56),
            GroupColor::Pink => (208, 24, 132),
            GroupColor::Purple => (147, 52, 230),
            GroupColor::Cyan => (0, 123, 131),
            GroupColor::Orange => (232, 113, 10),
        }
    }

    pub fn rgb(self, dark: bool) -> (u8, u8, u8) {
        if dark {
            self.rgb_dark()
        } else {
            self.rgb_light()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabGroup {
    pub id: u64,
    pub name: String,
    pub color: GroupColor,
    pub collapsed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentColor {
    Purple,
    Blue,
    Pink,
    Green,
    Orange,
    Cyan,
}

impl AccentColor {
    pub fn all() -> &'static [AccentColor] {
        &[
            AccentColor::Purple,
            AccentColor::Blue,
            AccentColor::Pink,
            AccentColor::Green,
            AccentColor::Orange,
            AccentColor::Cyan,
        ]
    }

    pub fn rgb(self, dark: bool) -> (u8, u8, u8) {
        if dark {
            match self {
                AccentColor::Purple => (208, 140, 224), // Matches Windows 11 Notepad purple toggle!
                AccentColor::Blue => (96, 205, 255),
                AccentColor::Pink => (255, 139, 203),
                AccentColor::Green => (129, 201, 149),
                AccentColor::Orange => (252, 173, 112),
                AccentColor::Cyan => (120, 217, 236),
            }
        } else {
            match self {
                AccentColor::Purple => (136, 62, 168),
                AccentColor::Blue => (0, 103, 192),
                AccentColor::Pink => (194, 24, 122),
                AccentColor::Green => (24, 128, 56),
                AccentColor::Orange => (210, 98, 8),
                AccentColor::Cyan => (0, 123, 131),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpenFilesMode {
    NewTab,
    NewWindow,
}

impl OpenFilesMode {
    pub fn display_name(self) -> &'static str {
        match self {
            OpenFilesMode::NewTab => "Open in a new tab",
            OpenFilesMode::NewWindow => "Open in a new window",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub id: u64,
    pub title: String,
    pub path: Option<String>,
    pub text: String,
    #[serde(default)]
    pub rtf: Option<String>,
    pub encoding: Encoding,
    pub line_ending: LineEnding,
    pub word_wrap: bool,
    pub dirty: bool,
    pub pinned: bool,
    pub read_only: bool,
    pub group_id: Option<u64>,
    pub sel_start: i32,
    pub sel_end: i32,
    pub scroll_line: i32,
}

impl Document {
    pub fn new_untitled(id: u64, word_wrap: bool) -> Self {
        Self {
            id,
            title: "Untitled".to_string(),
            path: None,
            text: String::new(),
            rtf: None,
            encoding: Encoding::Utf8,
            line_ending: LineEnding::Crlf,
            word_wrap,
            dirty: false,
            pinned: false,
            read_only: false,
            group_id: None,
            sel_start: 0,
            sel_end: 0,
            scroll_line: 0,
        }
    }

    pub fn display_title(&self) -> String {
        if let Some(ref p) = self.path {
            if let Some(name) = Path::new(p).file_name().and_then(|n| n.to_str()) {
                return name.to_string();
            }
        }
        let first_line = self
            .text
            .lines()
            .find(|l| !l.trim().is_empty())
            .map(|l| l.trim())
            .unwrap_or("");
        if self.title == "Untitled" && !first_line.is_empty() {
            // Like Windows 11 Notepad: tab title mirrors the start of the first non-empty line!
            let truncated: String = first_line.chars().take(28).collect();
            return truncated;
        }
        self.title.clone()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClosedTab {
    pub doc: Document,
    pub original_index: usize,
    pub group_snapshot: Option<TabGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClosedEntry {
    Tab(ClosedTab),
    Group {
        group: TabGroup,
        tabs: Vec<ClosedTab>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
    pub accent: AccentColor,
    pub font_name: String,
    pub font_size: i32, // in points
    pub font_bold: bool,
    pub font_italic: bool,
    pub zoom_percent: i32, // 10..=500
    pub word_wrap_default: bool,
    pub formatting_enabled: bool,
    pub open_files_mode: OpenFilesMode,
    pub show_recent_files: bool,
    pub show_status_bar: bool,
    pub show_line_numbers: bool,
    pub always_on_top: bool,
    pub restore_session: bool,
    pub tab_hover_preview: bool,
    pub smooth_animations: bool,
    pub highlight_active_line: bool,
    pub active_highlight_idx: u8, // 1..=6 (1=Yellow default)
    pub recent_files: Vec<String>,
    pub window_bounds: Option<WindowBounds>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            accent: AccentColor::Purple,
            font_name: "Consolas".to_string(),
            font_size: 11,
            font_bold: false,
            font_italic: false,
            zoom_percent: 100,
            word_wrap_default: true,
            formatting_enabled: true,
            open_files_mode: OpenFilesMode::NewTab,
            show_recent_files: true,
            show_status_bar: true,
            show_line_numbers: false,
            always_on_top: false,
            restore_session: true,
            tab_hover_preview: true,
            smooth_animations: true,
            highlight_active_line: true,
            active_highlight_idx: 1,
            recent_files: Vec::new(),
            window_bounds: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionData {
    pub docs: Vec<Document>,
    pub groups: Vec<TabGroup>,
    pub active_doc_id: Option<u64>,
    pub closed_stack: Vec<ClosedEntry>,
    pub next_id: u64,
    pub settings: Settings,
}

pub struct AppState {
    pub docs: Vec<Document>,
    pub groups: Vec<TabGroup>,
    pub active_idx: usize,
    pub closed_stack: Vec<ClosedEntry>,
    pub next_id: u64,
    pub settings: Settings,
}

impl AppState {
    pub fn new() -> Self {
        let mut s = Self {
            docs: Vec::new(),
            groups: Vec::new(),
            active_idx: 0,
            closed_stack: Vec::new(),
            next_id: 1,
            settings: Settings::default(),
        };
        let doc = Document::new_untitled(s.alloc_id(), s.settings.word_wrap_default);
        s.docs.push(doc);
        s
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn active_doc(&self) -> &Document {
        &self.docs[self.active_idx.min(self.docs.len().saturating_sub(1))]
    }

    pub fn active_doc_mut(&mut self) -> &mut Document {
        let idx = self.active_idx.min(self.docs.len().saturating_sub(1));
        &mut self.docs[idx]
    }

    pub fn find_group(&self, id: u64) -> Option<&TabGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn find_group_mut(&mut self, id: u64) -> Option<&mut TabGroup> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    pub fn next_group_color(&self) -> GroupColor {
        let palette = [
            GroupColor::Blue,
            GroupColor::Green,
            GroupColor::Purple,
            GroupColor::Orange,
            GroupColor::Red,
            GroupColor::Cyan,
            GroupColor::Pink,
            GroupColor::Yellow,
            GroupColor::Grey,
        ];
        palette[self.groups.len() % palette.len()]
    }

    pub fn create_group(&mut self, name: String, color: Option<GroupColor>) -> u64 {
        let id = self.alloc_id();
        let col = color.unwrap_or_else(|| self.next_group_color());
        self.groups.push(TabGroup {
            id,
            name,
            color: col,
            collapsed: false,
        });
        id
    }

    /// Move all tabs of a group so they stay contiguous, right after pinned tabs.
    /// Also guarantees pinned tabs always stay at the front of `docs`.
    pub fn normalize_order(&mut self) {
        let active_id = self.active_doc().id;

        // Partition pinned vs unpinned preserving relative order
        let mut pinned = Vec::new();
        let mut unpinned = Vec::new();
        for mut d in self.docs.drain(..) {
            if d.pinned {
                d.group_id = None; // Pinned tabs sit independently on the left like Brave
                pinned.push(d);
            } else {
                unpinned.push(d);
            }
        }

        // Keep each group's tabs contiguous at the position of its first member
        let mut ordered_unpinned = Vec::with_capacity(unpinned.len());
        let mut placed_groups = Vec::new();

        for i in 0..unpinned.len() {
            let gid = unpinned[i].group_id;
            if let Some(g) = gid {
                if !self.groups.iter().any(|gr| gr.id == g) {
                    unpinned[i].group_id = None;
                    ordered_unpinned.push(unpinned[i].clone());
                } else if !placed_groups.contains(&g) {
                    placed_groups.push(g);
                    for d in &unpinned {
                        if d.group_id == Some(g) {
                            ordered_unpinned.push(d.clone());
                        }
                    }
                }
            } else {
                ordered_unpinned.push(unpinned[i].clone());
            }
        }

        // Drop empty groups that have no members left
        self.groups
            .retain(|g| ordered_unpinned.iter().any(|d| d.group_id == Some(g.id)));

        self.docs = pinned;
        self.docs.extend(ordered_unpinned);

        if self.docs.is_empty() {
            let d = Document::new_untitled(self.alloc_id(), self.settings.word_wrap_default);
            self.docs.push(d);
            self.active_idx = 0;
        } else {
            self.active_idx = self
                .docs
                .iter()
                .position(|d| d.id == active_id)
                .unwrap_or(0);
        }
    }

    pub fn add_recent_file(&mut self, path: &str) {
        let lower = path.to_lowercase();
        self.settings
            .recent_files
            .retain(|p| p.to_lowercase() != lower);
        self.settings.recent_files.insert(0, path.to_string());
        if self.settings.recent_files.len() > 15 {
            self.settings.recent_files.truncate(15);
        }
    }

    pub fn push_closed(&mut self, entry: ClosedEntry) {
        self.closed_stack.push(entry);
        if self.closed_stack.len() > 50 {
            self.closed_stack.remove(0);
        }
    }

    pub fn session_path() -> Option<PathBuf> {
        let base = std::env::var_os("APPDATA")?;
        let dir = PathBuf::from(base).join("CrunchPad");
        Some(dir.join("session.json"))
    }

    pub fn save_session(&self) {
        let Some(path) = Self::session_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let data = if self.settings.restore_session {
            SessionData {
                docs: self.docs.clone(),
                groups: self.groups.clone(),
                active_doc_id: self.docs.get(self.active_idx).map(|d| d.id),
                closed_stack: self.closed_stack.clone(),
                next_id: self.next_id,
                settings: self.settings.clone(),
            }
        } else {
            SessionData {
                docs: Vec::new(),
                groups: Vec::new(),
                active_doc_id: None,
                closed_stack: self.closed_stack.clone(),
                next_id: self.next_id,
                settings: self.settings.clone(),
            }
        };
        if let Ok(json) = serde_json::to_string_pretty(&data) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }

    pub fn load_session() -> Option<Self> {
        let path = Self::session_path()?;
        let content = fs::read_to_string(path).ok()?;
        let data: SessionData = serde_json::from_str(&content).ok()?;
        let mut s = Self {
            docs: if data.settings.restore_session && !data.docs.is_empty() {
                data.docs
            } else {
                Vec::new()
            },
            groups: if data.settings.restore_session {
                data.groups
            } else {
                Vec::new()
            },
            active_idx: 0,
            closed_stack: data.closed_stack,
            next_id: data.next_id.max(1),
            settings: data.settings,
        };
        if s.docs.is_empty() {
            let d = Document::new_untitled(s.alloc_id(), s.settings.word_wrap_default);
            s.docs.push(d);
            s.active_idx = 0;
        } else if let Some(aid) = data.active_doc_id {
            s.active_idx = s.docs.iter().position(|d| d.id == aid).unwrap_or(0);
        }
        s.normalize_order();
        Some(s)
    }
}
