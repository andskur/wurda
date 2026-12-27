//! Unified line-based rune renderer for Rundata inscriptions (Early, Viking Age, Medieval).
//!
//! Letter values follow Samnordisk runtextdatabas 2014 (`srd2014.zip`, `bskr_rdm.pdf` pp. 3–5,
//! read as images). Kept solely for rendering inscriptions so `wurda-alphabet` Younger Futhark
//! rows remain strictly 16 runes.

use crate::errors::ErrorSpan;
use crate::inscriptions::{DEFAULT_V1_CORPUS_ID, PackedInscription, PackedSection};
use crate::rundata_fmt::{
    MedievalConvention, medieval_convention_from_signum, medieval_convention_unsettled,
};

const VIKING_AGE_CORPUS_ID: &str = "viking-age";
const MEDIEVAL_CORPUS_ID: &str = "medieval";
const GOTLAND_MEDIEVAL_CORPUS_ID: &str = "gotland-medieval";

const BORROWED_C: u8 = 1;
const BORROWED_P: u8 = 2;
const BORROWED_AE: u8 = 4;
const BORROWED_W: u8 = 8;

const FLAG_DOTTED: u16 = 1 << 0;
const FLAG_STAVELESS_EXTRA: u16 = 1 << 1;
const FLAG_EARLY_CAP_A: u16 = 1 << 2;
const FLAG_LACUNA: u16 = 1 << 3;
const FLAG_UNREADABLE: u16 = 1 << 4;
const FLAG_BRACKETS: u16 = 1 << 5;
const FLAG_LATIN: u16 = 1 << 6;
const FLAG_OTHER_READINGS: u16 = 1 << 7;
const FLAG_OTHER_DIVIDER: u16 = 1 << 8;
const FLAG_MAESHOWE_OE: u16 = 1 << 9;

pub(crate) fn is_medieval_corpus(corpus: &str) -> bool {
    corpus == MEDIEVAL_CORPUS_ID || corpus == GOTLAND_MEDIEVAL_CORPUS_ID
}

fn is_rundata_corpus(corpus: &str) -> bool {
    corpus == DEFAULT_V1_CORPUS_ID || corpus == VIKING_AGE_CORPUS_ID || is_medieval_corpus(corpus)
}

pub(crate) fn is_rune_letter(ch: char) -> bool {
    ('\u{16A0}'..='\u{16EA}').contains(&ch) || ('\u{16EE}'..='\u{16F8}').contains(&ch)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VikingRow {
    LongBranch,
    ShortTwig,
    Staveless,
}

impl VikingRow {
    fn from_ins(ins: &PackedInscription) -> Self {
        if ins.rune_variant.iter().any(|v| v == "staveless") {
            Self::Staveless
        } else if ins.rune_variant.iter().any(|v| v == "short-twig") {
            Self::ShortTwig
        } else {
            Self::LongBranch
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::LongBranch => "long-branch Younger Futhark",
            Self::ShortTwig => "short-twig Younger Futhark",
            Self::Staveless => "staveless Younger Futhark",
        }
    }
}

#[derive(Default)]
struct RenderFlags {
    bits: u16,
    borrowed: u8,
    unmapped: Vec<char>,
}

impl RenderFlags {
    #[inline]
    fn set(&mut self, bit: u16) {
        self.bits |= bit;
    }

    #[inline]
    fn has(&self, bit: u16) -> bool {
        (self.bits & bit) != 0
    }

    fn add_unmapped(&mut self, ch: char) {
        if !self.unmapped.contains(&ch) {
            self.unmapped.push(ch);
        }
    }
}

/// Output of rendering one inscription through the unified renderer.
pub(crate) struct RenderedInscriptionRunes {
    pub runes: Option<String>,
    pub runes_note: Option<String>,
    pub runes_reason: Option<String>,
    pub per_token: Vec<(Option<String>, Option<ErrorSpan>)>,
}

#[derive(Clone, Copy)]
enum ScriptMode {
    Early,
    Viking(VikingRow),
    Medieval(MedievalConvention),
}

/// Compact char-to-rune lookup over an interleaved `"kvkvk..."` string (half the WASM size of `&[(char, char)]`).
fn lookup(ch: char, table: &str) -> Option<char> {
    let mut it = table.chars();
    while let (Some(k), Some(v)) = (it.next(), it.next()) {
        if k == ch {
            return Some(v);
        }
    }
    None
}

// Each pair is (source char, Unicode Runic rune). All values lie in U+16A0..=U+16E7.
const VIKING_BASE_LB: &str = "fᚠuᚢþᚦoᚬąᚬrᚱkᚴhᚼnᚾiᛁaᛅsᛋtᛏbᛒmᛘlᛚRᛦʀᛦ";
const VIKING_EXTRA: &str = "eᛂgᚵyᚤdᛑðᚧAᛡDᛞEᛖGᚷHᚺMᛗOᛟpᛔæᛅcᛌwᚹ";
const MEDIEVAL_TABLE: &str = "fᚠuᚢþᚦoᚮôᚮrᚱkᚴhᚼnᚿiᛁaᛆAᛆsᛌtᛏbᛒmᛘlᛚyᛦRᛦʀᛦeᛂgᚵdᛑpᛔYᚤæᛅøᚯvᚡðᚧcᛋNᚾGᚶLᛛ";
const EARLY_TABLE: &str = "fᚠuᚢþᚦaᚨrᚱkᚲgᚷwᚹhᚺnᚾiᛁjᛃïᛇpᛈzᛉRᛉsᛊtᛏbᛒeᛖmᛗlᛚŋᛜñᛜoᛟdᛞAᛡ";

fn map_viking_char(ch: char, row: VikingRow, flags: &mut RenderFlags) -> Option<char> {
    if let Some(base) = lookup(ch, VIKING_BASE_LB) {
        if row == VikingRow::LongBranch {
            return Some(base);
        }
        return Some(match ch {
            'o' | 'ą' => 'ᚭ',
            'h' => 'ᚽ',
            'n' => 'ᚿ',
            'a' => 'ᛆ',
            's' => 'ᛌ',
            't' => 'ᛐ',
            'b' => 'ᛓ',
            'm' if row == VikingRow::ShortTwig => 'ᛙ',
            'R' | 'ʀ' if row == VikingRow::ShortTwig => 'ᛧ',
            _ => base,
        });
    }
    let rune = lookup(ch, VIKING_EXTRA)?;
    if matches!(ch, 'e' | 'g' | 'y' | 'd' | 'ð' | 'p') {
        flags.set(FLAG_DOTTED);
    }
    flags.borrowed |= match ch {
        'c' => BORROWED_C,
        'p' => BORROWED_P,
        'æ' => BORROWED_AE,
        'w' => BORROWED_W,
        _ => 0,
    };
    if row == VikingRow::Staveless {
        flags.set(FLAG_STAVELESS_EXTRA);
    }
    Some(rune)
}

fn map_medieval_char(ch: char, conv: MedievalConvention, flags: &mut RenderFlags) -> Option<char> {
    if conv == MedievalConvention::Maeshowe && ch == 'ø' {
        flags.set(FLAG_MAESHOWE_OE);
    }
    let norm = match (conv, ch) {
        (MedievalConvention::Maeshowe, 'ô') => 'ø',
        (MedievalConvention::Standard, 's') => 'c',
        (MedievalConvention::Standard, 'c') => 's',
        (MedievalConvention::Standard, 'y') => 'Y',
        (MedievalConvention::Standard, 'R' | 'ʀ') => 'y',
        (_, other) => other,
    };
    let rune = lookup(norm, MEDIEVAL_TABLE)?;
    if matches!(norm, 'e' | 'g' | 'd' | 'p' | 'Y' | 'v' | 'ð' | 'G' | 'L') {
        flags.set(FLAG_DOTTED);
    }
    Some(rune)
}

fn map_early_char(ch: char, flags: &mut RenderFlags) -> Option<char> {
    let rune = lookup(ch, EARLY_TABLE)?;
    if ch == 'A' {
        flags.set(FLAG_EARLY_CAP_A);
    }
    Some(rune)
}

/// Splits a section's label and `variant_group` into `(side_key, Option<variant_letter>)`.
/// Handles both `§PA`/`§QA` and `§BP`/`§BQ`, plus missing `variant_group` on `§R`/`§RA`/`§S`
/// when other sections of the inscription already declare a `variant_group`.
fn section_variant(sec: &PackedSection, any_vg: bool) -> (&str, Option<&str>) {
    let bare = sec.label.strip_prefix('§').unwrap_or(&sec.label);
    if let Some(vg) = sec.variant_group.as_deref() {
        let side = bare
            .strip_prefix(vg)
            .or_else(|| bare.strip_suffix(vg))
            .unwrap_or(bare);
        return (side, Some(vg));
    }
    if any_vg
        && let Some(first) = bare.chars().next()
        && matches!(first, 'P' | 'Q' | 'R' | 'S')
    {
        let n = first.len_utf8();
        return (&bare[n..], Some(&bare[..n]));
    }
    (bare, None)
}

fn keep_section(sections: &[PackedSection], idx: usize, any_vg: bool) -> bool {
    if !any_vg {
        return true;
    }
    let (side, Some(v)) = section_variant(&sections[idx], true) else {
        return true;
    };
    !sections.iter().any(|other| {
        let (os, ov) = section_variant(other, true);
        os == side && ov.is_some_and(|w| w < v)
    })
}

/// Renders a single line, appending to `out` and recording source-byte -> output-byte offsets
/// when `byte_map` is `Some`.
fn render_line(
    line: &str,
    mode: ScriptMode,
    in_braces: &mut bool,
    flags: &mut RenderFlags,
    out: &mut String,
    mut byte_map: Option<&mut Vec<usize>>,
) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    if let Some(ref mut map) = byte_map {
        map.clear();
        map.resize(len + 1, out.len());
    }

    let mut paren_depth: usize = 0;
    let mut bracket_depth: usize = 0;
    let mut last_ch: Option<char> = out.chars().last();
    let mut i = 0;

    let push_ch = |out: &mut String, last: &mut Option<char>, c: char| {
        out.push(c);
        *last = Some(c);
    };

    while let Some(ch) = line[i..].chars().next() {
        let ch_len = ch.len_utf8();
        let before = out.len();
        let mut next_i = i + ch_len;

        if ch == '{' || ch == '}' {
            *in_braces = ch == '{';
        } else if !*in_braces && ch == '/' {
            flags.set(FLAG_OTHER_READINGS);
            let stop_paren = paren_depth > 0;
            let mut skip_brace = false;
            let mut p_skip: usize = 0;
            let mut b_skip: usize = 0;
            while let Some(c) = line[next_i..].chars().next() {
                let cl = c.len_utf8();
                if c == '{' || c == '}' {
                    skip_brace = c == '{';
                } else if !skip_brace
                    && (c.is_whitespace() || (stop_paren && c == ')' && p_skip == 0))
                {
                    break;
                } else if !skip_brace {
                    match c {
                        '(' => p_skip += 1,
                        ')' if p_skip > 0 => p_skip -= 1,
                        ')' if paren_depth > 0 => {
                            push_ch(out, &mut last_ch, ')');
                            paren_depth -= 1;
                        }
                        '[' => b_skip += 1,
                        ']' if b_skip > 0 => b_skip -= 1,
                        ']' if bracket_depth > 0 => {
                            push_ch(out, &mut last_ch, ']');
                            bracket_depth -= 1;
                        }
                        _ => {}
                    }
                }
                next_i += cl;
            }
        } else if ch == '.' {
            while next_i < len && bytes[next_i] == b'.' {
                next_i += 1;
            }
            if next_i - i >= 2 {
                push_ch(out, &mut last_ch, '…');
                if !*in_braces {
                    flags.set(FLAG_LACUNA);
                }
            } else {
                push_ch(out, &mut last_ch, '.');
            }
        } else if ch == '¶' {
            while next_i < len && line[next_i..].starts_with('¶') {
                next_i += '¶'.len_utf8();
            }
            let next_ch = line[next_i..].chars().next();
            let inside = last_ch.is_some_and(|c| !c.is_whitespace())
                && next_ch.is_some_and(|c| !c.is_whitespace());
            if !inside
                && next_ch.is_some_and(|c| !c.is_whitespace())
                && !out.is_empty()
                && !out.ends_with(' ')
            {
                push_ch(out, &mut last_ch, ' ');
            }
        } else if matches!(ch, '^' | '|' | '`' | '´' | '°' | '¬')
            || (!*in_braces && matches!(ch, '<' | '>'))
        {
            // Stripped Rundata markup / cipher angle brackets.
        } else if ch.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') {
                push_ch(out, &mut last_ch, ' ');
            }
        } else if *in_braces {
            if ch.is_alphanumeric() {
                flags.set(FLAG_LATIN);
            }
            if ch == '÷' {
                flags.set(FLAG_OTHER_DIVIDER);
            }
            push_ch(out, &mut last_ch, ch);
        } else if ch == '(' || ch == '[' {
            if ch == '(' {
                paren_depth += 1;
            } else {
                bracket_depth += 1;
            }
            flags.set(FLAG_BRACKETS);
            push_ch(out, &mut last_ch, ch);
        } else if ch == ')' || ch == ']' {
            let open = if ch == ')' {
                paren_depth = paren_depth.saturating_sub(1);
                '('
            } else {
                bracket_depth = bracket_depth.saturating_sub(1);
                '['
            };
            if out.ends_with(open) {
                out.pop();
                last_ch = out.chars().last();
            } else {
                flags.set(FLAG_BRACKETS);
                push_ch(out, &mut last_ch, ch);
            }
        } else if ch == '·' {
            push_ch(out, &mut last_ch, '᛫');
        } else if ch == ':' {
            push_ch(out, &mut last_ch, '᛬');
        } else if ch == '+' {
            push_ch(out, &mut last_ch, '᛭');
        } else if ch == '-' {
            flags.set(FLAG_UNREADABLE);
            push_ch(out, &mut last_ch, '-');
        } else if ch == '÷' {
            flags.set(FLAG_OTHER_DIVIDER);
            push_ch(out, &mut last_ch, '÷');
        } else if ch.is_alphabetic() {
            let mapped = match mode {
                ScriptMode::Early => map_early_char(ch, flags),
                ScriptMode::Viking(row) => map_viking_char(ch, row, flags),
                ScriptMode::Medieval(conv) => map_medieval_char(ch, conv, flags),
            };
            if let Some(r) = mapped {
                push_ch(out, &mut last_ch, r);
            } else {
                flags.add_unmapped(ch);
                push_ch(out, &mut last_ch, '…');
            }
        } else {
            push_ch(out, &mut last_ch, ch);
        }

        if let Some(m) = byte_map.as_deref_mut() {
            for slot in &mut m[i..next_i] {
                *slot = before;
            }
        }
        i = next_i;
    }

    if let Some(map) = byte_map {
        map[len] = out.len();
    }
}

fn push_clause(out: &mut String, clause: &str) {
    if !out.is_empty() {
        out.push(' ');
    }
    out.push_str(clause);
}

fn build_note(ins: &PackedInscription, flags: &mut RenderFlags) -> String {
    let mut out = String::new();
    let base_prefix = "Rendered from the transliteration in ";
    out.push_str(base_prefix);
    let variant_clause = if ins.rune_variant.is_empty() {
        " (the source does not name a rune variant)"
    } else {
        ""
    };
    if ins.corpus == VIKING_AGE_CORPUS_ID {
        out.push_str(VikingRow::from_ins(ins).label());
        out.push_str("; this is not a drawing of the stone");
        out.push_str(variant_clause);
        out.push('.');
    } else if is_medieval_corpus(&ins.corpus) {
        let conv = medieval_convention_from_signum(&ins.signum);
        out.push_str("medieval runes (");
        out.push_str(conv.label());
        out.push_str("); this is not a drawing of the inscription");
        out.push_str(variant_clause);
        out.push('.');
        if flags.has(FLAG_MAESHOWE_OE) {
            push_clause(
                &mut out,
                "In Maeshowe inscriptions, the carved sign for ø is a special form of ᚯ with three strokes; Unicode has no separate character for it.",
            );
        }
        if medieval_convention_unsettled(&ins.signum) {
            push_clause(
                &mut out,
                "The source does not state whether Norwegian or Danish/Swedish rune shapes were used for s and y in this region; Norwegian values are shown.",
            );
        }
    } else {
        out.push_str("Elder Futhark; this is not a drawing of the object.");
    }

    for (bit, msg) in [
        (
            FLAG_EARLY_CAP_A,
            "Capital A is drawn as ᛡ; the source does not tell which of the two early shapes it is.",
        ),
        (FLAG_DOTTED, "Includes dotted runes from the source's key."),
        (
            FLAG_STAVELESS_EXTRA,
            "The staveless font has only the 16 base runes; dotted or extra runes fall back to standard runic shapes.",
        ),
    ] {
        if flags.has(bit) {
            push_clause(&mut out, msg);
        }
    }
    if (flags.borrowed & (BORROWED_C | BORROWED_P | BORROWED_AE)) != 0 {
        push_clause(&mut out, "Viking Age key has no sign for ");
        let mut first = true;
        for (bit, ch) in [(BORROWED_C, 'c'), (BORROWED_P, 'p'), (BORROWED_AE, 'æ')] {
            if (flags.borrowed & bit) != 0 {
                if !first {
                    out.push_str(", ");
                }
                out.push(ch);
                first = false;
            }
        }
        out.push_str("; medieval standard shapes are shown.");
    }
    if (flags.borrowed & BORROWED_W) != 0 {
        push_clause(
            &mut out,
            "Viking Age key has no sign for w; the early shape ᚹ is shown.",
        );
    }
    if !flags.unmapped.is_empty() {
        for a in 0..flags.unmapped.len() {
            for b in (a + 1)..flags.unmapped.len() {
                if flags.unmapped[b] < flags.unmapped[a] {
                    flags.unmapped.swap(a, b);
                }
            }
        }
        push_clause(&mut out, "No rune in the source's key for ");
        for (idx, &ch) in flags.unmapped.iter().enumerate() {
            if idx > 0 {
                out.push_str(", ");
            }
            out.push(ch);
        }
        out.push_str(" (shown as …).");
    }
    for (bit, msg) in [
        (FLAG_LACUNA, "… marks damaged or missing runes."),
        (FLAG_UNREADABLE, "- marks one unreadable rune."),
        (
            FLAG_BRACKETS,
            "Parentheses () mark uncertain runes and brackets [] mark restored readings.",
        ),
        (FLAG_LATIN, "Latin capitals were carved in Latin letters."),
        (
            FLAG_OTHER_READINGS,
            "Only the first reading is shown; the source gives others.",
        ),
        (FLAG_OTHER_DIVIDER, "÷ marks other carved dividers."),
    ] {
        if flags.has(bit) {
            push_clause(&mut out, msg);
        }
    }
    out
}

fn script_mode_for_section(ins: &PackedInscription, sec_period: &str) -> ScriptMode {
    if ins.corpus == VIKING_AGE_CORPUS_ID
        || (ins.corpus == DEFAULT_V1_CORPUS_ID && sec_period == "viking")
    {
        ScriptMode::Viking(VikingRow::from_ins(ins))
    } else if is_medieval_corpus(&ins.corpus) {
        ScriptMode::Medieval(medieval_convention_from_signum(&ins.signum))
    } else {
        ScriptMode::Early
    }
}

/// Renders an inscription's runes, note, empty reason, and optional token highlight spans.
/// Non-Rundata corpora (continental, old-english) join their pre-computed line runes with `" / "`
/// and leave `runes_note` and `runes_reason` as `None` so output stays byte-for-byte identical.
pub(crate) fn render_inscription(
    ins: &PackedInscription,
    compute_spans: bool,
) -> RenderedInscriptionRunes {
    if !is_rundata_corpus(&ins.corpus) {
        let parts: Vec<&str> = ins
            .sections
            .iter()
            .flat_map(|s| s.lines.iter())
            .filter_map(|l| l.runes.as_deref())
            .filter(|r| !r.is_empty())
            .collect();
        return RenderedInscriptionRunes {
            runes: (!parts.is_empty()).then(|| parts.join(" / ")),
            runes_note: None,
            runes_reason: None,
            per_token: if compute_spans {
                vec![(None, None); ins.tokens.len()]
            } else {
                Vec::new()
            },
        };
    }

    let mut flags = RenderFlags::default();
    let want_spans = compute_spans && ins.corpus == DEFAULT_V1_CORPUS_ID;
    let any_vg = ins.sections.iter().any(|s| s.variant_group.is_some());

    let mut out = String::new();
    let mut line_spans: Vec<(usize, usize, Vec<usize>)> = Vec::new();
    let mut cursor: usize = 0;

    let mut render_section = |sec_period: &str, lines: &[crate::inscriptions::PackedLine]| {
        let mode = script_mode_for_section(ins, sec_period);
        let mut in_braces = false;
        let mut sec_out = String::new();
        let mut sec_maps: Vec<(usize, usize, Vec<usize>)> = Vec::new();
        let base_off = out.len() + if out.is_empty() { 0 } else { 3 };

        for pl in lines {
            let line = pl.text.as_str();
            if !sec_out.is_empty() && !sec_out.ends_with(' ') {
                sec_out.push(' ');
            }
            let mut local_map = want_spans.then(Vec::new);
            render_line(
                line,
                mode,
                &mut in_braces,
                &mut flags,
                &mut sec_out,
                local_map.as_mut(),
            );
            while sec_out.ends_with(' ') {
                sec_out.pop();
            }
            if let Some(mut m) = local_map {
                let src_idx = ins.transliteration[cursor..]
                    .find(line)
                    .map(|rel| {
                        let abs = cursor + rel;
                        cursor = abs + line.len();
                        abs
                    })
                    .or_else(|| ins.transliteration.find(line));
                if let Some(src_start) = src_idx {
                    for slot in &mut m {
                        *slot = base_off + (*slot).min(sec_out.len());
                    }
                    sec_maps.push((src_start, line.len(), m));
                }
            }
        }

        if sec_out.chars().any(|c| !c.is_whitespace()) {
            if !out.is_empty() {
                out.push_str(" / ");
            }
            out.push_str(&sec_out);
            if want_spans {
                line_spans.extend(sec_maps);
            }
        }
    };

    let mut skipped_variant = false;
    if ins.sections.is_empty() {
        let mut in_braces = false;
        let mode = script_mode_for_section(ins, &ins.dating.period);
        render_line(
            &ins.transliteration,
            mode,
            &mut in_braces,
            &mut flags,
            &mut out,
            None,
        );
        while out.ends_with(' ') {
            out.pop();
        }
    } else {
        for (idx, sec) in ins.sections.iter().enumerate() {
            if !keep_section(&ins.sections, idx, any_vg) {
                skipped_variant = true;
                continue;
            }
            render_section(&sec.period, &sec.lines);
        }
    }
    if skipped_variant {
        flags.set(FLAG_OTHER_READINGS);
    }

    if !out.chars().any(is_rune_letter) {
        let reason = if flags.has(FLAG_LATIN) {
            "contains_latin_letters"
        } else {
            "no_certain_runes"
        };
        return RenderedInscriptionRunes {
            runes: None,
            runes_note: None,
            runes_reason: Some(reason.to_owned()),
            per_token: if compute_spans {
                vec![(None, None); ins.tokens.len()]
            } else {
                Vec::new()
            },
        };
    }

    let per_token = if want_spans {
        ins.tokens
            .iter()
            .map(|tok| {
                let ts = tok.span_start as usize;
                let te = tok.span_end as usize;
                let Some((ls, _, map)) = line_spans
                    .iter()
                    .find(|(ls, ll, _)| ts >= *ls && te <= ls + ll)
                else {
                    return (None, None);
                };
                let os = map.get(ts - ls).copied().unwrap_or(0).min(out.len());
                let oe = map.get(te - ls).copied().unwrap_or(os).min(out.len());
                if oe <= os || !out.is_char_boundary(os) || !out.is_char_boundary(oe) {
                    return (None, None);
                }
                let slice = &out[os..oe];
                let s = os + (slice.len() - slice.trim_start().len());
                let e = oe.saturating_sub(slice.len() - slice.trim_end().len());
                if e <= s || !out[s..e].chars().any(is_rune_letter) {
                    return (None, None);
                }
                (
                    Some(out[s..e].to_owned()),
                    Some(ErrorSpan { start: s, end: e }),
                )
            })
            .collect()
    } else if compute_spans {
        vec![(None, None); ins.tokens.len()]
    } else {
        Vec::new()
    };

    RenderedInscriptionRunes {
        runes: Some(out),
        runes_note: Some(build_note(ins, &mut flags)),
        runes_reason: None,
        per_token,
    }
}
