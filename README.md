# CrunchPad

<p align="center">
  <img src="resources/icon.png" alt="CrunchPad icon" width="128" />
</p>

[![Listed on Rustyard](https://rustyard.store/badge.svg)](https://rustyard.store/apps/crunchpad/)

A fast, lightweight Windows 11 Notepad replacement built **100% in pure Rust** using native Win32, DWM, GDI+, and `RICHEDIT50W` — no Tauri, no Electron, no WebView. Compiles to a single ~950 KB native executable.

## Features

### Windows 11 Notepad Parity
- **Native custom DWM chrome** with tabs inside the title bar, rounded corners, drop shadow, and Windows 11 Snap Layouts support
- **System / Light / Dark themes** synced with Windows (`uxtheme` dark menus & dark scrollbars) + customizable accent color (Purple, Blue, Pink, Green, Orange, Cyan)
- **Menu & Formatting Toolbar** (toggleable in Settings):
  - `H1` Headings (Title, Subtitle, H1–H6, Body)
  - Lists (Bulleted, Numbered, Checklist)
  - **Bold**, *Italic*, ~~Strikethrough~~, Hyperlink
  - Interactive **8×6 Table picker** (bordered, header-shaded RTF tables or Markdown tables)
  - 6-color **Text Highlighter** marker
  - Clear formatting (`Ab`)
  - Live toolbar highlighting synced to caret selection
- **Floating Find & Replace bar** (`Ctrl+F` / `Ctrl+H`) with Match case, Wrap around, match count, and Replace all
- **Full-page Windows 11 Notepad Settings view** with smooth 60fps animated pill toggles, dropdowns, font picker, and accent swatches
- **Clickable Status bar**: `Ln/Col` (Go To Line), character/selection count, Zoom `%`, Line Ending (`CRLF`/`LF`/`CR`), and Encoding (`UTF-8`, `UTF-8 with BOM`, `UTF-16 LE`, `UTF-16 BE`, `ANSI`)
- **Automatic session restore** (preserves open tabs, unsaved buffers, rich formatting, groups, colors, collapsed state, pinned tabs, and closed-tab history in `%APPDATA%\CrunchPad\session.json`)
- Drag-and-drop files from Explorer, native Print dialog, Word wrap, optional Line numbers gutter, Always on top

### Brave-Style Tabs & Tab Groups
- **Colored Tab Groups**: create named groups in 9 Brave colors, inline group pills with connecting rails, click pill to collapse/expand, right-click for Name & Color editor, New tab in group, Duplicate group, Save all in group, Ungroup, or Close group
- **Reopen closed tab / closed group** (`Ctrl+Shift+T`) with persisted multi-level history stack
- **Duplicate tab** (`Ctrl+Shift+D`), **Pin / Unpin tab** (`Ctrl+Alt+P`), **Lock tab (Read-only)**, **Rename tab**
- **Tab Search / Quick Switcher** (`Ctrl+Shift+A` or the `⌄` button) searching open tabs & recently closed entries
- **Drag-to-reorder & drag-into-group**, middle-click to close, double-click empty tab bar to create a new tab, smooth horizontal scroll wheel, hover preview tooltips
- **Move tab to new window**, Copy file path, Reveal in File Explorer, Close others / right / left

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+N` / `Ctrl+W` | New tab / Close tab |
| `Ctrl+Shift+T` | Reopen closed tab or group |
| `Ctrl+Shift+D` | Duplicate tab |
| `Ctrl+Shift+A` | Search tabs & recently closed |
| `Ctrl+Alt+G` | Add tab to new group |
| `Ctrl+Alt+P` | Pin / Unpin tab |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Cycle tabs |
| `Ctrl+1`–`8` / `Ctrl+9` | Jump to tab / last tab |
| `Ctrl+B` / `Ctrl+I` / `Ctrl+Shift+X` | Bold / Italic / Strikethrough |
| `Ctrl+Shift+H` | Highlight selection |
| `Ctrl+K` / `Ctrl+Shift+L` | Insert link / Bullet list |
| `Ctrl+Alt+1`–`6` / `Ctrl+Alt+0` | Heading 1–6 / Normal body |
| `Ctrl+F` / `Ctrl+H` / `Ctrl+G` | Find / Replace / Go to line |
| `F3` / `Shift+F3` | Find next / previous |
| `Alt+Z` | Toggle word wrap |
| `Ctrl+MouseWheel` | Zoom in / out |

## Build

Requires Windows and Rust with the MSVC toolchain (`x86_64-pc-windows-msvc`):

```cmd
cargo build --release
```

If `link.exe` is not on `PATH`, run from a **Developer Command Prompt for VS** (or invoke `vcvars64.bat` first). The compiled binary is output to `target\release\crunchpad.exe`.

Run tests:

```cmd
cargo test
```
