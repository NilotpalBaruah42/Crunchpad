// Pure-Rust RTF table manipulation helpers for RichEdit tables (\trowd ... \row).
// Gives CrunchPad real Word/Notepad-style Add/Delete Row, Add/Delete Column, and Delete Table!

use crate::theme::Rgb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableOp {
    AddRowBelow,
    AddRowAbove,
    DeleteRow,
    AddColRight,
    AddColLeft,
    DeleteCol,
    DeleteTable,
}

#[derive(Debug, Clone)]
pub struct TableInfo {
    pub start: usize, // byte offset of first \trowd
    pub end: usize,   // byte offset right after last \row
    pub rows: Vec<RowSpan>,
    pub col_count: usize,
}

#[derive(Debug, Clone)]
pub struct RowSpan {
    pub cells: Vec<String>, // raw RTF text content of each cell (without trailing \cell)
}

/// Find the byte span `(start, end)` of every `\trowd ... \row` table inside an RTF string.
pub fn find_tables(rtf: &str) -> Vec<TableInfo> {
    let mut rows: Vec<(usize, usize)> = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = rtf[pos..].find("\\trowd") {
        let rs = pos + rel;
        // Make sure it's the control word \trowd (not a longer word)
        let after = rs + 6;
        if after < rtf.len() {
            let next_b = rtf.as_bytes()[after];
            if next_b.is_ascii_alphabetic() {
                pos = after;
                continue;
            }
        }
        // Find matching \row (not \rowsomething)
        let mut search = after;
        let mut found_end = None;
        while let Some(rrel) = rtf[search..].find("\\row") {
            let rpos = search + rrel;
            let rafter = rpos + 4;
            let is_exact = rafter >= rtf.len() || !rtf.as_bytes()[rafter].is_ascii_alphabetic();
            if is_exact {
                found_end = Some(rafter);
                break;
            }
            search = rafter;
        }
        if let Some(re) = found_end {
            rows.push((rs, re));
            pos = re;
        } else {
            break;
        }
    }

    if rows.is_empty() {
        return Vec::new();
    }

    // Group contiguous rows into tables (only whitespace / \r / \n between rows)
    let mut tables: Vec<TableInfo> = Vec::new();
    let mut group: Vec<(usize, usize)> = vec![rows[0]];
    for &(rs, re) in &rows[1..] {
        let prev_end = group.last().unwrap().1;
        let between = &rtf[prev_end..rs];
        if between.trim().is_empty() {
            group.push((rs, re));
        } else {
            tables.push(build_table_info(rtf, &group));
            group = vec![(rs, re)];
        }
    }
    tables.push(build_table_info(rtf, &group));
    tables
}

fn build_table_info(rtf: &str, row_spans: &[(usize, usize)]) -> TableInfo {
    let mut parsed_rows = Vec::with_capacity(row_spans.len());
    let mut max_cols = 0usize;
    for &(rs, re) in row_spans {
        let row_str = &rtf[rs..re];
        let cells = extract_row_cells(row_str);
        if cells.len() > max_cols {
            max_cols = cells.len();
        }
        parsed_rows.push(RowSpan {
            cells,
        });
    }
    TableInfo {
        start: row_spans.first().unwrap().0,
        end: row_spans.last().unwrap().1,
        rows: parsed_rows,
        col_count: max_cols.max(1),
    }
}

/// Extract the text inside each cell of a single `\trowd ... \row` RTF row.
fn extract_row_cells(row_rtf: &str) -> Vec<String> {
    // Cell data starts after the last \cellx<N> control word in the row definition
    let mut data_start = 0usize;
    let mut search = 0usize;
    while let Some(rel) = row_rtf[search..].find("\\cellx") {
        let p = search + rel + 6;
        let mut e = p;
        while e < row_rtf.len() && (row_rtf.as_bytes()[e].is_ascii_digit() || row_rtf.as_bytes()[e] == b'-') {
            e += 1;
        }
        if e < row_rtf.len() && row_rtf.as_bytes()[e] == b' ' {
            e += 1;
        }
        data_start = e;
        search = e;
    }

    let body = &row_rtf[data_start..];
    let mut cells = Vec::new();
    let mut cur = 0usize;
    while let Some(rel) = body[cur..].find("\\cell") {
        let p = cur + rel;
        let after = p + 5;
        // Skip \cellx if encountered
        let is_exact = after >= body.len() || !body.as_bytes()[after].is_ascii_alphabetic();
        if is_exact {
            let raw = &body[cur..p];
            // Strip leading \pard / \intbl / \cf1 / \f0 / \fs22 formatting prefix only when pure text
            cells.push(clean_cell_text(raw));
            cur = after;
        } else {
            cur = after;
        }
    }
    cells
}

fn clean_cell_text(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for prefix in ["\\pard", "\\intbl", "\\ql", "\\qc", "\\qr", "\\b0", "\\b", "\\i0", "\\i"] {
        while s.starts_with(prefix) {
            let rest = &s[prefix.len()..];
            if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
                break;
            }
            s = rest.trim_start().to_string();
        }
    }
    // Strip leading \cfN, \fN, \fsN tokens if present
    loop {
        if let Some(after) = strip_leading_ctrl_num(&s, "\\cf") {
            s = after.to_string();
        } else if let Some(after) = strip_leading_ctrl_num(&s, "\\f") {
            s = after.to_string();
        } else if let Some(after) = strip_leading_ctrl_num(&s, "\\fs") {
            s = after.to_string();
        } else {
            break;
        }
    }
    // Remove \b0 from end if we already stripped \b
    s = s.replace("\\b0", "").replace("\\b", "").trim().to_string();
    s
}

fn strip_leading_ctrl_num<'a>(s: &'a str, word: &str) -> Option<&'a str> {
    if !s.starts_with(word) {
        return None;
    }
    let bytes = s.as_bytes();
    let mut i = word.len();
    let start_digits = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start_digits {
        return None;
    }
    if i < bytes.len() && bytes[i].is_ascii_alphabetic() {
        return None;
    }
    Some(s[i..].trim_start())
}

/// Apply a structural edit (`AddRow`, `DeleteRow`, `AddCol`, `DeleteCol`, `DeleteTable`)
/// to table `table_idx` in `rtf`. Returns `Some(new_rtf)` on success!
pub fn apply_table_op(
    rtf: &str,
    table_idx: usize,
    row_idx: usize,
    col_idx: usize,
    op: TableOp,
    dark: bool,
    fg: Rgb,
) -> Option<String> {
    let tables = find_tables(rtf);
    let tbl = tables.get(table_idx)?;

    let before = &rtf[..tbl.start];
    let after = &rtf[tbl.end..];

    if op == TableOp::DeleteTable {
        let mut out = String::with_capacity(before.len() + after.len() + 32);
        out.push_str(before);
        out.push_str("\\pard\\par ");
        out.push_str(after);
        return Some(ensure_colortbl_and_clean(out, dark, fg));
    }

    // Build editable grid of cells
    let mut grid: Vec<Vec<String>> = tbl
        .rows
        .iter()
        .map(|r| {
            let mut row = r.cells.clone();
            row.resize(tbl.col_count, String::new());
            row
        })
        .collect();
    if grid.is_empty() {
        return None;
    }

    let r_i = row_idx.min(grid.len() - 1);
    let c_i = col_idx.min(tbl.col_count.saturating_sub(1));

    match op {
        TableOp::AddRowBelow => {
            grid.insert(r_i + 1, vec![String::new(); tbl.col_count]);
        }
        TableOp::AddRowAbove => {
            grid.insert(r_i, vec![String::new(); tbl.col_count]);
        }
        TableOp::DeleteRow => {
            if grid.len() <= 1 {
                let mut out = String::with_capacity(before.len() + after.len() + 32);
                out.push_str(before);
                out.push_str("\\pard\\par ");
                out.push_str(after);
                return Some(ensure_colortbl_and_clean(out, dark, fg));
            }
            grid.remove(r_i);
        }
        TableOp::AddColRight => {
            for (ri, row) in grid.iter_mut().enumerate() {
                let label = if ri == 0 {
                    format!("Column {}", row.len() + 1)
                } else {
                    String::new()
                };
                row.insert((c_i + 1).min(row.len()), label);
            }
        }
        TableOp::AddColLeft => {
            for (ri, row) in grid.iter_mut().enumerate() {
                let label = if ri == 0 {
                    "New col".to_string()
                } else {
                    String::new()
                };
                row.insert(c_i.min(row.len()), label);
            }
        }
        TableOp::DeleteCol => {
            let cur_cols = grid[0].len();
            if cur_cols <= 1 {
                let mut out = String::with_capacity(before.len() + after.len() + 32);
                out.push_str(before);
                out.push_str("\\pard\\par ");
                out.push_str(after);
                return Some(ensure_colortbl_and_clean(out, dark, fg));
            }
            for row in grid.iter_mut() {
                if c_i < row.len() {
                    row.remove(c_i);
                }
            }
        }
        TableOp::DeleteTable => unreachable!(),
    }

    // Re-serialize the table cleanly with \trleft0 and balanced column widths!
    let new_table_rtf = serialize_table_rows(&grid, 8640, dark, fg, true);
    let mut out = String::with_capacity(before.len() + new_table_rtf.len() + after.len() + 64);
    out.push_str(before);
    out.push_str(&new_table_rtf);
    out.push_str(after);
    Some(rebuild_rtf_with_colortbl(out, dark, fg))
}

/// Generate a standalone RTF table block (using colortbl indices 1=fg, 2=border, 3=header bg).
pub fn build_new_table_rtf(rows: usize, cols: usize, total_twips: usize, dark: bool, fg: Rgb) -> String {
    let rows = rows.clamp(1, 16);
    let cols = cols.clamp(1, 10);
    let mut grid = Vec::with_capacity(rows);
    for r in 0..rows {
        let mut row = Vec::with_capacity(cols);
        for c in 0..cols {
            if r == 0 {
                row.push(format!("Column {}", c + 1));
            } else {
                row.push(String::new());
            }
        }
        grid.push(row);
    }
    let brd = if dark {
        Rgb::new(98, 98, 108)
    } else {
        Rgb::new(186, 192, 204)
    };
    let hdr_bg = if dark {
        Rgb::new(56, 56, 66)
    } else {
        Rgb::new(234, 238, 245)
    };

    let mut rtf = format!(
        "{{\\rtf1\\ansi\\deff0{{\\colortbl;\\red{}\\green{}\\blue{};\\red{}\\green{}\\blue{};\\red{}\\green{}\\blue{};}}\\pard\\par ",
        fg.r, fg.g, fg.b,
        brd.r, brd.g, brd.b,
        hdr_bg.r, hdr_bg.g, hdr_bg.b
    );
    rtf.push_str(&serialize_table_rows(&grid, total_twips, dark, fg, false));
    rtf.push_str("\\pard\\par}");
    rtf
}

fn serialize_table_rows(
    grid: &[Vec<String>],
    total_twips: usize,
    _dark: bool,
    _fg: Rgb,
    header_idx_is_4: bool,
) -> String {
    let cols = grid.first().map(|r| r.len()).unwrap_or(1).max(1);
    let cell_w = (total_twips.max(cols * 900) / cols).max(950);
    let (fg_i, brd_i, hdr_i) = if header_idx_is_4 { (1, 2, 3) } else { (1, 2, 3) };

    let mut out = String::new();
    for (r, row) in grid.iter().enumerate() {
        out.push_str("\\trowd\\trgaph108\\trleft0");
        for c in 0..cols {
            let right = (c + 1) * cell_w;
            if r == 0 {
                out.push_str(&format!("\\clcbpat{}", hdr_i));
            }
            out.push_str(&format!(
                "\\clbrdrt\\brdrs\\brdrw15\\brdrcf{b}\\clbrdrl\\brdrs\\brdrw15\\brdrcf{b}\\clbrdrb\\brdrs\\brdrw15\\brdrcf{b}\\clbrdrr\\brdrs\\brdrw15\\brdrcf{b}\\cellx{x}",
                b = brd_i,
                x = right
            ));
        }
        for c in 0..cols {
            let txt = row.get(c).map(|s| s.as_str()).unwrap_or("");
            if r == 0 {
                out.push_str(&format!("\\pard\\intbl\\cf{}\\b {}\\b0\\cell", fg_i, txt));
            } else {
                out.push_str(&format!(
                    "\\pard\\intbl\\cf{} {}\\cell",
                    fg_i,
                    if txt.is_empty() { " " } else { txt }
                ));
            }
        }
        out.push_str("\\row");
    }
    out
}

fn ensure_colortbl_and_clean(mut rtf: String, dark: bool, fg: Rgb) -> String {
    rtf = rebuild_rtf_with_colortbl(rtf, dark, fg);
    rtf
}

/// Ensures indices 1=fg, 2=border, 3=header_bg always exist cleanly in `\colortbl`
/// so tables never lose their borders or turn invisible after editing!
fn rebuild_rtf_with_colortbl(rtf: String, dark: bool, fg: Rgb) -> String {
    let brd = if dark {
        Rgb::new(98, 98, 108)
    } else {
        Rgb::new(186, 192, 204)
    };
    let hdr_bg = if dark {
        Rgb::new(56, 56, 66)
    } else {
        Rgb::new(234, 238, 245)
    };
    let new_tbl = format!(
        "{{\\colortbl;\\red{}\\green{}\\blue{};\\red{}\\green{}\\blue{};\\red{}\\green{}\\blue{};}}",
        fg.r, fg.g, fg.b, brd.r, brd.g, brd.b, hdr_bg.r, hdr_bg.g, hdr_bg.b
    );
    if let Some(start) = rtf.find("{\\colortbl") {
        if let Some(rel_end) = rtf[start..].find('}') {
            let mut out = String::with_capacity(rtf.len() + 64);
            out.push_str(&rtf[..start]);
            out.push_str(&new_tbl);
            out.push_str(&rtf[start + rel_end + 1..]);
            return out;
        }
    }
    if let Some(pos) = rtf.find("\\pard") {
        let mut out = String::with_capacity(rtf.len() + new_tbl.len());
        out.push_str(&rtf[..pos]);
        out.push_str(&new_tbl);
        out.push_str(&rtf[pos..]);
        return out;
    }
    rtf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_add_delete_row_col_and_remove() {
        let fg = Rgb::new(255, 255, 255);
        let rtf = build_new_table_rtf(2, 3, 7200, true, fg);
        let tables = find_tables(&rtf);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].rows.len(), 2);
        assert_eq!(tables[0].col_count, 3);

        // Add row below
        let rtf2 = apply_table_op(&rtf, 0, 1, 0, TableOp::AddRowBelow, true, fg).unwrap();
        let t2 = find_tables(&rtf2);
        assert_eq!(t2[0].rows.len(), 3);
        assert_eq!(t2[0].col_count, 3);

        // Add col right
        let rtf3 = apply_table_op(&rtf2, 0, 0, 1, TableOp::AddColRight, true, fg).unwrap();
        let t3 = find_tables(&rtf3);
        assert_eq!(t3[0].col_count, 4);

        // Delete col
        let rtf4 = apply_table_op(&rtf3, 0, 0, 0, TableOp::DeleteCol, true, fg).unwrap();
        let t4 = find_tables(&rtf4);
        assert_eq!(t4[0].col_count, 3);

        // Delete row
        let rtf5 = apply_table_op(&rtf4, 0, 2, 0, TableOp::DeleteRow, true, fg).unwrap();
        let t5 = find_tables(&rtf5);
        assert_eq!(t5[0].rows.len(), 2);

        // Delete entire table
        let rtf6 = apply_table_op(&rtf5, 0, 0, 0, TableOp::DeleteTable, true, fg).unwrap();
        assert!(find_tables(&rtf6).is_empty());
    }
}
