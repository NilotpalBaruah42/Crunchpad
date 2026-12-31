// Command IDs used across menu bar, context menus, accelerators, and status bar popups.

// File menu
pub const CMD_FILE_NEW_TAB: u32 = 1001;
pub const CMD_FILE_NEW_WINDOW: u32 = 1002;
pub const CMD_FILE_OPEN: u32 = 1003;
pub const CMD_FILE_SAVE: u32 = 1004;
pub const CMD_FILE_SAVE_AS: u32 = 1005;
pub const CMD_FILE_SAVE_ALL: u32 = 1006;
pub const CMD_FILE_RELOAD: u32 = 1007;
#[allow(dead_code)]
pub const CMD_FILE_PAGE_SETUP: u32 = 1008;
pub const CMD_FILE_PRINT: u32 = 1009;
pub const CMD_FILE_CLOSE_TAB: u32 = 1010;
pub const CMD_FILE_CLOSE_WINDOW: u32 = 1011;
pub const CMD_FILE_EXIT: u32 = 1012;
pub const CMD_RECENT_CLEAR: u32 = 1019;
pub const CMD_RECENT_BASE: u32 = 1100; // 1100..1120

// Edit menu
pub const CMD_EDIT_UNDO: u32 = 2001;
pub const CMD_EDIT_REDO: u32 = 2002;
pub const CMD_EDIT_CUT: u32 = 2003;
pub const CMD_EDIT_COPY: u32 = 2004;
pub const CMD_EDIT_PASTE: u32 = 2005;
pub const CMD_EDIT_DELETE: u32 = 2006;
pub const CMD_EDIT_FIND: u32 = 2007;
pub const CMD_EDIT_FIND_NEXT: u32 = 2008;
pub const CMD_EDIT_FIND_PREV: u32 = 2009;
pub const CMD_EDIT_REPLACE: u32 = 2010;
pub const CMD_EDIT_GOTO: u32 = 2011;
pub const CMD_EDIT_SELECT_ALL: u32 = 2012;
pub const CMD_EDIT_TIME_DATE: u32 = 2013;
pub const CMD_EDIT_FONT: u32 = 2014;

// View menu
pub const CMD_VIEW_ZOOM_IN: u32 = 3001;
pub const CMD_VIEW_ZOOM_OUT: u32 = 3002;
pub const CMD_VIEW_ZOOM_RESET: u32 = 3003;
pub const CMD_VIEW_STATUS_BAR: u32 = 3004;
pub const CMD_VIEW_WORD_WRAP: u32 = 3005;
pub const CMD_VIEW_LINE_NUMBERS: u32 = 3006;
pub const CMD_VIEW_ALWAYS_ON_TOP: u32 = 3007;
pub const CMD_VIEW_THEME_SYSTEM: u32 = 3008;
pub const CMD_VIEW_THEME_LIGHT: u32 = 3009;
pub const CMD_VIEW_THEME_DARK: u32 = 3010;
pub const CMD_SETTINGS: u32 = 3020;

// Brave-style Tab commands
pub const CMD_TAB_REOPEN_CLOSED: u32 = 4001;
pub const CMD_TAB_DUPLICATE: u32 = 4002;
pub const CMD_TAB_PIN_TOGGLE: u32 = 4003;
pub const CMD_TAB_LOCK_TOGGLE: u32 = 4004;
pub const CMD_TAB_ADD_NEW_GROUP: u32 = 4005;
pub const CMD_TAB_REMOVE_FROM_GROUP: u32 = 4006;
pub const CMD_TAB_CLOSE_OTHERS: u32 = 4007;
pub const CMD_TAB_CLOSE_RIGHT: u32 = 4008;
pub const CMD_TAB_CLOSE_LEFT: u32 = 4009;
pub const CMD_TAB_MOVE_NEW_WINDOW: u32 = 4010;
pub const CMD_TAB_COPY_PATH: u32 = 4011;
pub const CMD_TAB_REVEAL_EXPLORER: u32 = 4012;
pub const CMD_TAB_SEARCH: u32 = 4013;
pub const CMD_TAB_RENAME_CUSTOM: u32 = 4014;
pub const CMD_TAB_ADD_TO_GROUP_BASE: u32 = 4100; // 4100..4199
pub const CMD_REOPEN_SPECIFIC_BASE: u32 = 4200; // 4200..4249

// Group context commands
pub const CMD_GROUP_EDIT: u32 = 4501;
pub const CMD_GROUP_NEW_TAB: u32 = 4502;
pub const CMD_GROUP_TOGGLE_COLLAPSE: u32 = 4503;
pub const CMD_GROUP_SAVE_ALL: u32 = 4504;
pub const CMD_GROUP_DUPLICATE_ALL: u32 = 4505;
pub const CMD_GROUP_UNGROUP: u32 = 4506;
pub const CMD_GROUP_CLOSE: u32 = 4507;
pub const CMD_GROUP_COLOR_BASE: u32 = 4600; // 4600..4608

// Line ending & Encoding commands
pub const CMD_EOL_CRLF: u32 = 5001;
pub const CMD_EOL_LF: u32 = 5002;
pub const CMD_EOL_CR: u32 = 5003;

pub const CMD_ENC_UTF8: u32 = 5010;
pub const CMD_ENC_UTF8_BOM: u32 = 5011;
pub const CMD_ENC_UTF16_LE: u32 = 5012;
pub const CMD_ENC_UTF16_BE: u32 = 5013;
pub const CMD_ENC_ANSI: u32 = 5014;
pub const CMD_ENC_REOPEN_BASE: u32 = 5020; // 5020..5024

// Formatting toolbar commands (Windows 11 Notepad parity + Highlight)
pub const CMD_FMT_HEADING_NORMAL: u32 = 6001;
pub const CMD_FMT_HEADING_TITLE: u32 = 6002;
pub const CMD_FMT_HEADING_SUBTITLE: u32 = 6003;
pub const CMD_FMT_H1: u32 = 6004;
pub const CMD_FMT_H2: u32 = 6005;
pub const CMD_FMT_H3: u32 = 6006;
pub const CMD_FMT_H4: u32 = 6007;
pub const CMD_FMT_H5: u32 = 6008;
pub const CMD_FMT_H6: u32 = 6009;
pub const CMD_FMT_LIST_BULLET: u32 = 6010;
pub const CMD_FMT_LIST_NUMBER: u32 = 6011;
pub const CMD_FMT_LIST_CHECK: u32 = 6012;
pub const CMD_FMT_BOLD: u32 = 6013;
pub const CMD_FMT_ITALIC: u32 = 6014;
pub const CMD_FMT_STRIKE: u32 = 6015;
pub const CMD_FMT_LINK: u32 = 6016;
pub const CMD_FMT_CLEAR: u32 = 6018;
pub const CMD_FMT_HIGHLIGHT_NONE: u32 = 6020;
pub const CMD_FMT_HIGHLIGHT_YELLOW: u32 = 6021;
pub const CMD_FMT_HIGHLIGHT_PURPLE: u32 = 6026;
pub const CMD_TBL_ADD_ROW_BELOW: u32 = 6040;
pub const CMD_TBL_ADD_ROW_ABOVE: u32 = 6041;
pub const CMD_TBL_DEL_ROW: u32 = 6042;
pub const CMD_TBL_ADD_COL_RIGHT: u32 = 6043;
pub const CMD_TBL_ADD_COL_LEFT: u32 = 6044;
pub const CMD_TBL_DEL_COL: u32 = 6045;
pub const CMD_TBL_DELETE: u32 = 6046;
pub const CMD_TBL_INSERT_NEW: u32 = 6047;
pub const CMD_SETTINGS_BACK: u32 = 6099;
