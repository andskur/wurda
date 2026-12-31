//! Bindrune combination table, automatic joining, ZWJ stripping, and span expansion.
//!
//! The underlying counts live in `data/bindrunes.tsv` under ODbL 1.0 (Rundata,
//! Uppsala University, own counts), excluded from the MPL-2.0 code licence.
//! `build.rs` packs `data/bindrunes.tsv` into a compact columnar binary at build time.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use wurda_alphabet::{Alphabet, Glyph};

use crate::errors::{ErrorCode, ErrorDetails, WurdaError};
use crate::rundata_runes::is_rune_letter;

pub(crate) const ZWJ: char = '\u{200D}';
const ZWJ_BYTES: &[u8] = "\u{200D}".as_bytes();
const RUNE_BASE: u32 = 0x16A0;
const BINDRUNES_BIN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bindrunes.bin"));

const SOURCE_DATABASE: &str = "Samnordisk runtextdatabas (Rundata)";
const SOURCE_INSTITUTION: &str = "Uppsala University";
const SOURCE_LICENCE: &str = "ODbL 1.0";
const SOURCE_NOTE: &str = "Own counts from the 2014 text file of the Scandinavian Runic-text Database (Rundata, Uppsala University, ODbL).";

/// One bindrune combination counted in Rundata for a script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BindruneCombination {
    /// Unicode rune sequence without joiners.
    pub runes: String,
    /// Transliteration letters corresponding to `runes`.
    pub letters: String,
    /// Number of finds containing the combination (including uncertain readings).
    pub finds: u32,
    /// Whether the Wurda Runes font draws a combined shape when U+200D stands between the runes.
    pub drawn: bool,
}

/// Source and licence attribution for the bindrune combination list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BindrunesSource {
    /// Source database name.
    pub database: String,
    /// Publishing institution.
    pub institution: String,
    /// Data licence identifier.
    pub licence: String,
    /// Counting and inclusion note.
    pub note: String,
}

/// Response for [`crate::Core::bindrunes`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BindrunesResponse {
    /// Resolved script identifier.
    pub script: String,
    /// Attested bindrune combinations for the script (empty when the script has no data).
    pub combinations: Vec<BindruneCombination>,
    /// Source and licence attribution.
    pub source: BindrunesSource,
}

fn default_source() -> BindrunesSource {
    BindrunesSource {
        database: SOURCE_DATABASE.to_owned(),
        institution: SOURCE_INSTITUTION.to_owned(),
        licence: SOURCE_LICENCE.to_owned(),
        note: SOURCE_NOTE.to_owned(),
    }
}

/// Maps a script identifier to its canonical section key if supported.
pub(crate) fn table_script_for(script: &str) -> Option<&'static str> {
    match script {
        "elder-futhark" => Some("elder-futhark"),
        "younger-futhark" | "younger-futhark.long-branch" | "younger-futhark.short-twig" => {
            Some("younger-futhark")
        }
        "medieval-runes" => Some("medieval-runes"),
        _ => None,
    }
}

fn section_index(table_script: &str) -> Option<usize> {
    match table_script {
        "elder-futhark" => Some(0),
        "younger-futhark" => Some(1),
        "medieval-runes" => Some(2),
        _ => None,
    }
}

fn read_u8(bytes: &[u8], pos: &mut usize) -> Option<u8> {
    let b = *bytes.get(*pos)?;
    *pos += 1;
    Some(b)
}

fn read_varint(bytes: &[u8], pos: &mut usize) -> Option<u32> {
    let mut val = 0u32;
    let mut shift = 0u32;
    while let Some(b) = read_u8(bytes, pos) {
        if shift >= 32 {
            return None;
        }
        val |= u32::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            return Some(val);
        }
        shift = shift.checked_add(7)?;
    }
    None
}

fn lookup_letter<'a>(map: &'a [(u8, &'a str)], rb: u8) -> &'a str {
    for &(k, v) in map {
        if k == rb {
            return v;
        }
    }
    ""
}

type RowVisitor<'a> = dyn FnMut(&[u8], &[(u8, &str)], u32, bool, bool) + 'a;

#[inline(never)]
fn for_each_row(table_script: &str, want_letters: bool, f: &mut RowVisitor<'_>) {
    let Some(target_idx) = section_index(table_script) else {
        return;
    };
    let bytes = BINDRUNES_BIN;
    let mut pos = 0usize;
    let mut map_buf = [(0u8, ""); 32];
    for sec_idx in 0..3 {
        let Some(map_len_b) = read_u8(bytes, &mut pos) else {
            return;
        };
        let mut kept_map = 0usize;
        for _ in 0..usize::from(map_len_b) {
            let (Some(rb), Some(lb_len_b)) = (read_u8(bytes, &mut pos), read_u8(bytes, &mut pos))
            else {
                return;
            };
            let lb_len = usize::from(lb_len_b);
            let Some(lb_slice) = bytes.get(pos..pos + lb_len) else {
                return;
            };
            if sec_idx == target_idx
                && want_letters
                && let Some(slot) = map_buf.get_mut(kept_map)
                && let Ok(s) = std::str::from_utf8(lb_slice)
            {
                *slot = (rb, s);
                kept_map += 1;
            }
            pos += lb_len;
        }
        let (Some(c0), Some(c1)) = (read_u8(bytes, &mut pos), read_u8(bytes, &mut pos)) else {
            return;
        };
        let count = usize::from(u16::from_le_bytes([c0, c1]));
        let Some(meta_col) = bytes.get(pos..pos + count) else {
            return;
        };
        pos += count;
        let mut runes_bytes = 0usize;
        for &m in meta_col {
            runes_bytes += usize::from(m & 0x0F);
        }
        let Some(runes_col) = bytes.get(pos..pos + runes_bytes) else {
            return;
        };
        pos += runes_bytes;
        if sec_idx == target_idx {
            let map = map_buf.get(..kept_map).unwrap_or(&[]);
            let mut r_pos = 0usize;
            for &meta in meta_col {
                let r_len = usize::from(meta & 0x0F);
                let flag = meta >> 4;
                let auto = flag == 2;
                let drawn = flag >= 1;
                let (Some(runes), Some(finds)) = (
                    runes_col.get(r_pos..r_pos + r_len),
                    read_varint(bytes, &mut pos),
                ) else {
                    return;
                };
                r_pos += r_len;
                f(runes, map, finds, drawn, auto);
            }
            return;
        }
        for _ in 0..count {
            if read_varint(bytes, &mut pos).is_none() {
                return;
            }
        }
    }
}

fn unknown_script_err(script: &str) -> WurdaError {
    WurdaError::new(
        ErrorCode::UnknownScript,
        format!("unknown script '{script}'"),
        ErrorDetails {
            id: Some(script.to_owned()),
            ..ErrorDetails::default()
        },
    )
}

/// Returns the bindrune list for `script`. Known scripts without data return an empty list.
pub(crate) fn bindrunes_for_script(
    alpha: &Alphabet,
    script: &str,
) -> Result<BindrunesResponse, WurdaError> {
    let trimmed = script.trim();
    if trimmed.is_empty() {
        return Err(WurdaError::invalid_input(
            Some("script"),
            "script must not be empty",
        ));
    }
    if let Some(table_key) = table_script_for(trimmed) {
        let mut combinations = Vec::new();
        for_each_row(table_key, true, &mut |runes_b, map, finds, drawn, _auto| {
            let mut runes = String::with_capacity(runes_b.len() * 3);
            let mut letters = String::with_capacity(runes_b.len() * 2);
            for &rb in runes_b {
                if let Some(ch) = char::from_u32(RUNE_BASE + u32::from(rb)) {
                    runes.push(ch);
                }
                letters.push_str(lookup_letter(map, rb));
            }
            combinations.push(BindruneCombination {
                runes,
                letters,
                finds,
                drawn,
            });
        });
        return Ok(BindrunesResponse {
            script: table_key.to_owned(),
            combinations,
            source: default_source(),
        });
    }
    if alpha.scripts().iter().any(|s| s.id == trimmed) {
        return Ok(BindrunesResponse {
            script: trimmed.to_owned(),
            combinations: Vec::new(),
            source: default_source(),
        });
    }
    Err(unknown_script_err(trimmed))
}

/// Returns a compact JSON result payload for `bindrunes` without extra serde derive overhead.
#[cfg(feature = "bindings")]
#[inline(never)]
pub(crate) fn bindrunes_json(alpha: &Alphabet, script: &str) -> Result<String, WurdaError> {
    let trimmed = script.trim();
    if trimmed.is_empty() {
        return Err(WurdaError::invalid_input(
            Some("script"),
            "script must not be empty",
        ));
    }
    let resolved = if let Some(table_key) = table_script_for(trimmed) {
        Some(table_key)
    } else if alpha.scripts().iter().any(|s| s.id == trimmed) {
        None
    } else {
        return Err(unknown_script_err(trimmed));
    };
    let out_script = resolved.unwrap_or(trimmed);
    let mut out = String::from("{\"script\":\"");
    out.push_str(out_script);
    out.push_str("\",\"combinations\":[");
    if let Some(table_key) = resolved {
        let mut first = true;
        for_each_row(table_key, true, &mut |runes_b, map, finds, drawn, _auto| {
            if !first {
                out.push(',');
            }
            first = false;
            out.push_str("{\"runes\":\"");
            for &rb in runes_b {
                if let Some(ch) = char::from_u32(RUNE_BASE + u32::from(rb)) {
                    out.push(ch);
                }
            }
            out.push_str("\",\"letters\":\"");
            for &rb in runes_b {
                out.push_str(lookup_letter(map, rb));
            }
            out.push_str("\",\"finds\":");
            push_u32(&mut out, finds);
            out.push_str(if drawn {
                ",\"drawn\":true}"
            } else {
                ",\"drawn\":false}"
            });
        });
    }
    out.push_str("],\"source\":{\"database\":\"");
    out.push_str(SOURCE_DATABASE);
    out.push_str("\",\"institution\":\"");
    out.push_str(SOURCE_INSTITUTION);
    out.push_str("\",\"licence\":\"");
    out.push_str(SOURCE_LICENCE);
    out.push_str("\",\"note\":\"");
    out.push_str(SOURCE_NOTE);
    out.push_str("\"}}");
    Ok(out)
}

#[cfg(feature = "bindings")]
fn push_u32(out: &mut String, mut n: u32) {
    if n == 0 {
        out.push('0');
        return;
    }
    let mut buf = [0u8; 10];
    let mut i = buf.len();
    while n > 0 {
        i -= 1;
        if let Some(slot) = buf.get_mut(i) {
            *slot = b'0' + (n % 10) as u8;
        }
        n /= 10;
    }
    if let Some(slice) = buf.get(i..)
        && let Ok(s) = std::str::from_utf8(slice)
    {
        out.push_str(s);
    }
}

#[inline(never)]
fn is_auto_pair(table_script: &str, a: char, b: char) -> bool {
    let ca = a as u32;
    let cb = b as u32;
    if !(RUNE_BASE..=RUNE_BASE + 0xFF).contains(&ca)
        || !(RUNE_BASE..=RUNE_BASE + 0xFF).contains(&cb)
    {
        return false;
    }
    let ba = (ca - RUNE_BASE) as u8;
    let bb = (cb - RUNE_BASE) as u8;
    let mut found = false;
    for_each_row(
        table_script,
        false,
        &mut |runes_b, _map, _finds, _drawn, auto| {
            if !found && auto && runes_b == [ba, bb] {
                found = true;
            }
        },
    );
    found
}

/// Scans `text` left to right and joins non-overlapping adjacent `auto` rune pairs with U+200D.
/// When `glyph_ctx` is provided (`(input_text, glyphs)`), never joins across a word boundary
/// implied by whitespace in `input_text` (even when `Separator::None` omits spaces).
#[inline(never)]
pub(crate) fn join_bindrunes_streaming(
    table_script: &str,
    text: &str,
    glyph_ctx: Option<(&str, &[Glyph])>,
) -> (String, bool) {
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    let mut it = text.chars().peekable();
    let mut glyph_idx = 0usize;
    let mut prev_span_end: Option<usize> = None;

    let next_glyph_span = |ch: char, g_idx: &mut usize, ctx: Option<(&str, &[Glyph])>| {
        let (_input, glyphs) = ctx?;
        let mut i = *g_idx;
        while let Some(g) = glyphs.get(i) {
            i += 1;
            if g.char == Some(ch) {
                *g_idx = i;
                return Some((g.input_span.start, g.input_span.end));
            }
        }
        None
    };

    let has_word_break =
        |p_end: Option<usize>, cur_start: Option<usize>, ctx: Option<(&str, &[Glyph])>| {
            let (Some(pe), Some(cs), Some((input, _))) = (p_end, cur_start, ctx) else {
                return false;
            };
            cs >= pe
                && input
                    .get(pe..cs)
                    .is_some_and(|gap| gap.chars().any(char::is_whitespace))
        };

    while let Some(cur) = it.next() {
        let cur_span = next_glyph_span(cur, &mut glyph_idx, glyph_ctx);
        if is_rune_letter(cur)
            && let Some(&next) = it.peek()
            && is_rune_letter(next)
        {
            let saved_idx = glyph_idx;
            let next_span = next_glyph_span(next, &mut glyph_idx, glyph_ctx);
            let cur_end = cur_span.map(|s| s.1).or(prev_span_end);
            if !has_word_break(cur_end, next_span.map(|s| s.0), glyph_ctx)
                && is_auto_pair(table_script, cur, next)
            {
                let _ = it.next();
                out.push(cur);
                out.push(ZWJ);
                out.push(next);
                changed = true;
                prev_span_end = next_span.map(|s| s.1).or(cur_end);
                continue;
            }
            glyph_idx = saved_idx;
        }
        out.push(cur);
        if let Some((_, end)) = cur_span {
            prev_span_end = Some(end);
        }
    }
    (out, changed)
}

/// Removes U+200D zero width joiners from input text.
#[inline(never)]
pub(crate) fn strip_zwj(s: &str) -> Cow<'_, str> {
    if !s.contains(ZWJ) {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.replace(ZWJ, ""))
    }
}

/// Expands a UTF-8 byte span `[start, end)` so it never starts or ends inside a
/// `rune + U+200D + rune` bindrune sequence.
#[inline(never)]
pub fn expand_span_to_bindrunes(text: &str, mut start: usize, mut end: usize) -> (usize, usize) {
    let bytes = text.as_bytes();
    if start >= end
        || end > bytes.len()
        || !text.is_char_boundary(start)
        || !text.is_char_boundary(end)
    {
        return (start, end);
    }
    let zwj_len = ZWJ_BYTES.len();
    while start > 0 {
        let mut s = start;
        if bytes.get(s..).is_some_and(|b| b.starts_with(ZWJ_BYTES)) {
            // `start` sits right before ZWJ; step over the rune before `start`.
        } else if bytes.get(..s).is_some_and(|b| b.ends_with(ZWJ_BYTES)) {
            s -= zwj_len;
        } else {
            break;
        }
        if let Some(prev) = text.get(..s).and_then(|p| p.chars().next_back())
            && is_rune_letter(prev)
        {
            start = s - prev.len_utf8();
        } else {
            break;
        }
    }
    while end < bytes.len() {
        let mut e = end;
        if bytes.get(..e).is_some_and(|b| b.ends_with(ZWJ_BYTES)) {
            // `end` sits right after ZWJ; step over the rune after `end`.
        } else if bytes.get(e..).is_some_and(|b| b.starts_with(ZWJ_BYTES)) {
            e += zwj_len;
        } else {
            break;
        }
        if let Some(next) = text.get(e..).and_then(|p| p.chars().next())
            && is_rune_letter(next)
        {
            end = e + next.len_utf8();
        } else {
            break;
        }
    }
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::{expand_span_to_bindrunes, join_bindrunes_streaming, strip_zwj};

    #[test]
    fn join_medieval_sigurdr_ok_arnar() {
        let (out, changed) = join_bindrunes_streaming("medieval-runes", "ᛌᛁᚵᚢᚱᚧᚱ ᚮᚴ ᛆᚱᚿᛆᚱ", None);
        assert!(changed);
        assert_eq!(out, "ᛌᛁᚵᚢᚱᚧᚱ ᚮ\u{200D}ᚴ ᛆ\u{200D}ᚱᚿᛆ\u{200D}ᚱ");
    }

    #[test]
    fn join_non_overlapping_and_respects_dividers() {
        // ᛆᚱ is auto, ᚱᚿ is not; ᚿᚿ is auto so ᚿᚿᚿ joins first two only.
        let (out, changed) = join_bindrunes_streaming("medieval-runes", "ᚿᚿᚿ ᛆ᛫ᚱ", None);
        assert!(changed);
        assert_eq!(out, "ᚿ\u{200D}ᚿᚿ ᛆ᛫ᚱ");
    }

    #[test]
    fn expand_span_keeps_two_and_three_rune_bindrunes_whole() {
        let text = "ᚠ ᛆ\u{200D}ᚱ ᛏ\u{200D}ᚢ\u{200D}ᚱ ᛌ";
        let ar_start = text.find('ᛆ').unwrap();
        let ar_end = ar_start + "ᛆ\u{200D}ᚱ".len();
        assert_eq!(
            expand_span_to_bindrunes(text, ar_start, ar_start + 'ᛆ'.len_utf8()),
            (ar_start, ar_end)
        );
        assert_eq!(
            expand_span_to_bindrunes(text, ar_start + 'ᛆ'.len_utf8(), ar_end),
            (ar_start, ar_end)
        );
        assert_eq!(
            expand_span_to_bindrunes(text, ar_end - 'ᚱ'.len_utf8(), ar_end),
            (ar_start, ar_end)
        );

        let tur_start = text.find('ᛏ').unwrap();
        let tur_end = tur_start + "ᛏ\u{200D}ᚢ\u{200D}ᚱ".len();
        let mid_u_start = tur_start + "ᛏ\u{200D}".len();
        let mid_u_end = mid_u_start + 'ᚢ'.len_utf8();
        assert_eq!(
            expand_span_to_bindrunes(text, mid_u_start, mid_u_end),
            (tur_start, tur_end)
        );
    }

    #[test]
    fn strip_zwj_borrows_when_absent() {
        let plain = "ᛆᚱ";
        assert!(matches!(strip_zwj(plain), std::borrow::Cow::Borrowed(_)));
        assert_eq!(strip_zwj("ᛆ\u{200D}ᚱ").as_ref(), "ᛆᚱ");
    }
}
