//! GTA V text tables (`.gxt2`) and OpenIV's text form of them (`.oxt`).
//!
//! Layout (little-endian): `"2TXG"`, entry count, `count × (label hash,
//! absolute offset)` sorted by hash, `"2TXG"` again, the file size, then the
//! NUL-terminated UTF-8 strings.
//!
//! The `.oxt` form is one line per entry inside `Version 2 30 { … }`:
//! `0x1234ABCD = text` (or `LABEL_NAME = text` when the name is known). The few
//! strings with real line breaks keep them as `\n` (and `\r`, `\\` for a
//! backslash), so converting back gives the identical file.

use rage_core::bytes::LeRead;
use rage_core::hash::joaat;

pub const MAGIC: &[u8; 4] = b"2TXG";

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Gxt2Error {
    #[error("invalid text table: {0}")]
    Invalid(String),
}

/// One string: the hash of its label and the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub hash: u32,
    pub text: String,
}

pub fn is_gxt2(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

fn u32_at(d: &[u8], at: usize) -> Result<u32, Gxt2Error> {
    d.u32_at(at).ok_or_else(|| Gxt2Error::Invalid(format!("offset {at:#x} beyond the end")))
}

pub fn parse(data: &[u8]) -> Result<Vec<Entry>, Gxt2Error> {
    if !is_gxt2(data) {
        return Err(Gxt2Error::Invalid("missing 2TXG header".into()));
    }
    let count = u32_at(data, 4)? as usize;
    if 8 + count.saturating_mul(8) > data.len() {
        return Err(Gxt2Error::Invalid(format!("{count} entries do not fit")));
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let hash = u32_at(data, 8 + i * 8)?;
        let offset = u32_at(data, 12 + i * 8)? as usize;
        let tail = data
            .get(offset..)
            .ok_or_else(|| Gxt2Error::Invalid(format!("string offset {offset:#x} beyond the end")))?;
        let end = tail.iter().position(|&b| b == 0).ok_or_else(|| Gxt2Error::Invalid("unterminated string".into()))?;
        out.push(Entry { hash, text: String::from_utf8_lossy(&tail[..end]).into_owned() });
    }
    Ok(out)
}

/// Writes a text table; entries are sorted by hash as the game expects.
pub fn write(entries: &[Entry]) -> Vec<u8> {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by_key(|e| e.hash);
    let strings_start = 8 + sorted.len() * 8 + 8;
    let mut strings = Vec::new();
    let mut table = Vec::with_capacity(sorted.len() * 8);
    for e in &sorted {
        table.extend(e.hash.to_le_bytes());
        table.extend(((strings_start + strings.len()) as u32).to_le_bytes());
        strings.extend(e.text.as_bytes());
        strings.push(0);
    }
    let mut out = Vec::with_capacity(strings_start + strings.len());
    out.extend(MAGIC);
    out.extend((sorted.len() as u32).to_le_bytes());
    out.extend(table);
    out.extend(MAGIC);
    out.extend(((strings_start + strings.len()) as u32).to_le_bytes());
    out.extend(strings);
    out
}

/// The OpenIV text form. `name` returns a label's name when it is known.
pub fn to_oxt(entries: &[Entry], name: impl Fn(u32) -> Option<String>) -> String {
    let mut out = String::from("Version 2 30\n{\n");
    for e in entries {
        let label = name(e.hash).unwrap_or_else(|| format!("0x{:08X}", e.hash));
        out.push_str(&format!("\t{label} = {}\n", escape(&e.text)));
    }
    out.push_str("}\n");
    out
}

/// Reads the OpenIV text form; labels are `0x…` hashes or names (hashed with joaat).
pub fn from_oxt(text: &str) -> Result<Vec<Entry>, Gxt2Error> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed == "{" || trimmed == "}" || trimmed.starts_with("Version ") {
            continue;
        }
        let (label, value) = line
            .split_once(" = ")
            .or_else(|| line.split_once('='))
            .ok_or_else(|| Gxt2Error::Invalid(format!("line {}: expected `label = text`", n + 1)))?;
        let label = label.trim();
        let hash = match label.strip_prefix("0x").or_else(|| label.strip_prefix("0X")) {
            Some(hex) => u32::from_str_radix(hex, 16)
                .map_err(|_| Gxt2Error::Invalid(format!("line {}: bad hash {label}", n + 1)))?,
            None if !label.is_empty() => joaat(label),
            None => return Err(Gxt2Error::Invalid(format!("line {}: empty label", n + 1))),
        };
        out.push(Entry { hash, text: unescape(value) });
    }
    Ok(out)
}

/// Makes a string fit on one line: `\` → `\\`, line feed → `\n`, carriage return → `\r`.
pub fn escape(text: &str) -> String {
    if !text.contains(['\\', '\n', '\r']) {
        return text.to_owned();
    }
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")
}

/// Reverses [`escape`]; other backslashes stay as they are.
pub fn unescape(text: &str) -> String {
    if !text.contains('\\') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.peek() {
                Some('n') => {
                    chars.next();
                    out.push('\n');
                    continue;
                }
                Some('r') => {
                    chars.next();
                    out.push('\r');
                    continue;
                }
                Some('\\') => {
                    chars.next();
                    out.push('\\');
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let entries = vec![
            Entry { hash: 0x48455968, text: "Defend your property".into() },
            Entry { hash: 0x401DCCA0, text: "Property defense failed.".into() },
            Entry { hash: 0xE2BD3506, text: "Übung ~r~gemacht~s~".into() },
        ];
        let data = write(&entries);
        assert_eq!(&data[..4], MAGIC);
        let back = parse(&data).unwrap();
        assert_eq!(back.len(), 3);
        assert_eq!(back[0].hash, 0x401DCCA0, "sorted by hash");
        assert_eq!(write(&back), data);

        let oxt = to_oxt(&back, |h| (h == 0x48455968).then(|| "MY_LABEL".to_owned()));
        assert!(oxt.starts_with("Version 2 30\n{\n\t0x401DCCA0 = Property defense failed.\n"), "{oxt}");
        let again = from_oxt(&oxt).unwrap();
        assert_eq!(again[1].hash, joaat("MY_LABEL"));
        // The test label's hash differs from the original; keep the original otherwise.
        assert_eq!(again[0], back[0]);
        assert_eq!(again[2], back[2]);
    }

    #[test]
    fn escapes_line_breaks() {
        for s in ["a\nb", "c:\\path\\n", "x\r\ny", "plain", "\\"] {
            let e = escape(s);
            assert!(!e.contains('\n'));
            assert_eq!(unescape(&e), s);
        }
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse(b"nope").is_err());
        assert!(from_oxt("Version 2 30\n{\n\tno equals sign\n}").is_err());
    }

    fn entries(list: &[(u32, &str)]) -> Vec<Entry> {
        list.iter().map(|&(hash, text)| Entry { hash, text: text.to_owned() }).collect()
    }

    fn message(r: Result<Vec<Entry>, Gxt2Error>) -> String {
        r.unwrap_err().to_string()
    }

    #[test]
    fn is_gxt2_looks_at_the_magic_only() {
        assert!(is_gxt2(b"2TXG"));
        assert!(!is_gxt2(b"2TX"));
        assert!(!is_gxt2(b"GXT2"));
    }

    #[test]
    fn write_lays_out_header_table_and_strings() {
        let data = write(&entries(&[(9, "b"), (3, "a")]));
        let mut expected = Vec::new();
        expected.extend(b"2TXG");
        expected.extend(2u32.to_le_bytes());
        expected.extend(3u32.to_le_bytes());
        expected.extend(32u32.to_le_bytes());
        expected.extend(9u32.to_le_bytes());
        expected.extend(34u32.to_le_bytes());
        expected.extend(b"2TXG");
        expected.extend(36u32.to_le_bytes());
        expected.extend(b"a\0b\0");
        assert_eq!(data, expected);
    }

    #[test]
    fn an_empty_table_round_trips() {
        let data = write(&[]);
        assert_eq!(data.len(), 16);
        assert!(parse(&data).unwrap().is_empty());
    }

    #[test]
    fn parse_rejects_missing_magic_and_a_missing_count() {
        assert_eq!(message(parse(b"abcd")), "invalid text table: missing 2TXG header");
        assert_eq!(message(parse(b"2TXG")), "invalid text table: offset 0x4 beyond the end");
    }

    #[test]
    fn parse_rejects_a_count_that_does_not_fit() {
        let mut data = write(&entries(&[(1, "a")]));
        data[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(message(parse(&data)), format!("invalid text table: {} entries do not fit", u32::MAX));
    }

    #[test]
    fn parse_rejects_offsets_past_the_end() {
        let mut data = write(&entries(&[(1, "a")]));
        data[12..16].copy_from_slice(&0x1000u32.to_le_bytes());
        assert_eq!(message(parse(&data)), "invalid text table: string offset 0x1000 beyond the end");
    }

    #[test]
    fn parse_rejects_an_unterminated_string() {
        let data = write(&entries(&[(1, "abc")]));
        assert_eq!(message(parse(&data[..data.len() - 1])), "invalid text table: unterminated string");
    }

    #[test]
    fn invalid_utf8_is_replaced() {
        let mut data = write(&entries(&[(1, "ab")]));
        let at = data.len() - 3;
        data[at] = 0xFF;
        assert_eq!(parse(&data).unwrap()[0].text, "\u{fffd}b");
    }

    #[test]
    fn from_oxt_accepts_both_separators_prefixes_and_a_bom() {
        let text = "\u{feff}Version 2 30\n{\n\t0x10 = a = b\n\t0X20=c\n\tNAME = d\n\n}\n";
        assert_eq!(from_oxt(text).unwrap(), entries(&[(0x10, "a = b"), (0x20, "c"), (joaat("NAME"), "d")]));
    }

    #[test]
    fn from_oxt_reports_the_line_of_each_mistake() {
        assert_eq!(message(from_oxt("{\n\tplain\n}")), "invalid text table: line 2: expected `label = text`");
        assert_eq!(message(from_oxt("0xQQ = a")), "invalid text table: line 1: bad hash 0xQQ");
        assert_eq!(message(from_oxt("{\n\t = a")), "invalid text table: line 2: empty label");
    }

    #[test]
    fn to_oxt_prints_names_where_known_and_escapes_text() {
        let list = entries(&[(1, "x\ny"), (2, "z")]);
        let oxt = to_oxt(&list, |h| (h == 2).then(|| "TWO".to_owned()));
        assert_eq!(oxt, "Version 2 30\n{\n\t0x00000001 = x\\ny\n\tTWO = z\n}\n");
        assert_eq!(from_oxt(&oxt).unwrap(), entries(&[(1, "x\ny"), (joaat("TWO"), "z")]));
    }

    #[test]
    fn unescape_keeps_unknown_and_trailing_backslashes() {
        assert_eq!(unescape("a\\qb"), "a\\qb");
        assert_eq!(unescape("end\\"), "end\\");
        assert_eq!(unescape("\\\\n"), "\\n");
        assert_eq!(escape("a\\nb"), "a\\\\nb");
        assert_eq!(escape("\r\n"), "\\r\\n");
    }
}
