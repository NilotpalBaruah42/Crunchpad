use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Ansi,
}

impl Encoding {
    pub fn display_name(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 with BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Ansi => "ANSI",
        }
    }

    pub fn all() -> &'static [Encoding] {
        &[
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
            Encoding::Ansi,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineEnding {
    Crlf,
    Lf,
    Cr,
}

impl LineEnding {
    pub fn display_name(self) -> &'static str {
        match self {
            LineEnding::Crlf => "Windows (CRLF)",
            LineEnding::Lf => "Unix (LF)",
            LineEnding::Cr => "Macintosh (CR)",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            LineEnding::Crlf => "CRLF",
            LineEnding::Lf => "LF",
            LineEnding::Cr => "CR",
        }
    }
}

/// Windows-1252 special mapping for bytes 0x80..=0x9F
const CP1252_EXTRA: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

pub fn decode_ansi(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len());
    for &b in bytes {
        if (0x80..=0x9F).contains(&b) {
            s.push(CP1252_EXTRA[(b - 0x80) as usize]);
        } else {
            s.push(b as char);
        }
    }
    s
}

pub fn encode_ansi(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        let code = ch as u32;
        if code <= 0x7F || (0xA0..=0xFF).contains(&code) {
            out.push(code as u8);
        } else if let Some(idx) = CP1252_EXTRA.iter().position(|&c| c == ch) {
            out.push(0x80 + idx as u8);
        } else {
            out.push(b'?');
        }
    }
    out
}

pub fn decode_bytes(bytes: &[u8]) -> (String, Encoding, LineEnding) {
    let (raw_text, encoding) = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (
            String::from_utf8_lossy(&bytes[3..]).into_owned(),
            Encoding::Utf8Bom,
        )
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        (String::from_utf16_lossy(&u16s), Encoding::Utf16Le)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        (String::from_utf16_lossy(&u16s), Encoding::Utf16Be)
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        (s.to_owned(), Encoding::Utf8)
    } else {
        (decode_ansi(bytes), Encoding::Ansi)
    };

    let line_ending = detect_line_ending(&raw_text);
    // Normalize internally to \r\n for Win32 RichEdit consistency
    let normalized = normalize_to_crlf(&raw_text);
    (normalized, encoding, line_ending)
}

pub fn decode_with_encoding(bytes: &[u8], encoding: Encoding) -> (String, LineEnding) {
    let raw_text = match encoding {
        Encoding::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        Encoding::Utf8Bom => {
            let slice = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                &bytes[3..]
            } else {
                bytes
            };
            String::from_utf8_lossy(slice).into_owned()
        }
        Encoding::Utf16Le => {
            let slice = if bytes.starts_with(&[0xFF, 0xFE]) {
                &bytes[2..]
            } else {
                bytes
            };
            let u16s: Vec<u16> = slice
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&u16s)
        }
        Encoding::Utf16Be => {
            let slice = if bytes.starts_with(&[0xFE, 0xFF]) {
                &bytes[2..]
            } else {
                bytes
            };
            let u16s: Vec<u16> = slice
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&u16s)
        }
        Encoding::Ansi => decode_ansi(bytes),
    };
    let line_ending = detect_line_ending(&raw_text);
    (normalize_to_crlf(&raw_text), line_ending)
}

pub fn encode_text(text_crlf: &str, encoding: Encoding, line_ending: LineEnding) -> Vec<u8> {
    let converted = convert_line_endings(text_crlf, line_ending);
    match encoding {
        Encoding::Utf8 => converted.into_bytes(),
        Encoding::Utf8Bom => {
            let mut out = Vec::with_capacity(3 + converted.len());
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            out.extend_from_slice(converted.as_bytes());
            out
        }
        Encoding::Utf16Le => {
            let mut out = Vec::with_capacity(2 + converted.len() * 2);
            out.extend_from_slice(&[0xFF, 0xFE]);
            for u in converted.encode_utf16() {
                out.extend_from_slice(&u.to_le_bytes());
            }
            out
        }
        Encoding::Utf16Be => {
            let mut out = Vec::with_capacity(2 + converted.len() * 2);
            out.extend_from_slice(&[0xFE, 0xFF]);
            for u in converted.encode_utf16() {
                out.extend_from_slice(&u.to_be_bytes());
            }
            out
        }
        Encoding::Ansi => encode_ansi(&converted),
    }
}

pub fn detect_line_ending(text: &str) -> LineEnding {
    let mut crlf = 0usize;
    let mut lf = 0usize;
    let mut cr = 0usize;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    crlf += 1;
                    i += 2;
                    continue;
                } else {
                    cr += 1;
                }
            }
            b'\n' => {
                lf += 1;
            }
            _ => {}
        }
        i += 1;
    }
    if crlf == 0 && lf == 0 && cr == 0 {
        return LineEnding::Crlf;
    }
    if crlf >= lf && crlf >= cr {
        LineEnding::Crlf
    } else if lf >= cr {
        LineEnding::Lf
    } else {
        LineEnding::Cr
    }
}

pub fn normalize_to_crlf(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str("\r\n");
            }
            '\n' => out.push_str("\r\n"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn normalize_to_lf(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            _ => out.push(ch),
        }
    }
    out
}

pub fn convert_line_endings(text: &str, target: LineEnding) -> String {
    let lf = normalize_to_lf(text);
    match target {
        LineEnding::Lf => lf,
        LineEnding::Crlf => lf.replace('\n', "\r\n"),
        LineEnding::Cr => lf.replace('\n', "\r"),
    }
}

/// Count characters the way Windows Notepad does (excluding \r in \r\n pairs)
pub fn count_chars(text_lf_or_crlf: &str) -> usize {
    let mut count = 0usize;
    for ch in text_lf_or_crlf.chars() {
        if ch != '\r' {
            count += 1;
        }
    }
    count
}

pub fn count_lines(text: &str) -> usize {
    if text.is_empty() {
        return 1;
    }
    let mut lines = 1usize;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            lines += 1;
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 2;
                continue;
            }
        } else if bytes[i] == b'\n' {
            lines += 1;
        }
        i += 1;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_roundtrip_and_eol() {
        let src = b"hello\nworld\n";
        let (txt, enc, eol) = decode_bytes(src);
        assert_eq!(enc, Encoding::Utf8);
        assert_eq!(eol, LineEnding::Lf);
        assert_eq!(txt, "hello\r\nworld\r\n");
        let saved = encode_text(&txt, enc, eol);
        assert_eq!(saved, src);
    }

    #[test]
    fn utf16_bom_roundtrip() {
        let orig = "CrunchPad \u{2728}\r\nline 2";
        let bytes = encode_text(orig, Encoding::Utf16Le, LineEnding::Crlf);
        let (decoded, enc, eol) = decode_bytes(&bytes);
        assert_eq!(enc, Encoding::Utf16Le);
        assert_eq!(eol, LineEnding::Crlf);
        assert_eq!(decoded, orig);
    }
}
