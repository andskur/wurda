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
    unmapped: String,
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
        if !self.unmapped.contains(ch) {
            let mut pos = self.unmapped.len();
            for (idx, c) in self.unmapped.char_indices() {
                if ch < c {
                    pos = idx;
                    break;
                }
            }
            self.unmapped.insert(pos, ch);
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

fn map_char(ch: char, mode: ScriptMode, flags: &mut RenderFlags) -> Option<char> {
    match mode {
        ScriptMode::Early => {
            let rune = lookup(ch, EARLY_TABLE)?;
            if ch == 'A' {
                flags.set(FLAG_EARLY_CAP_A);
            }
            Some(rune)
        }
        ScriptMode::Viking(row) => {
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
        ScriptMode::Medieval(conv) => {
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
    }
}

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

fn render_line(
    line: &str,
    mode: ScriptMode,
    in_braces: &mut bool,
    flags: &mut RenderFlags,
    out: &mut String,
    byte_map: &mut Option<Vec<usize>>,
) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    if let Some(map) = byte_map.as_mut() {
        map.clear();
        map.resize(len + 1, out.len());
    }

    let mut paren_depth: usize = 0;
    let mut bracket_depth: usize = 0;
    let mut last_ch = out.chars().last();
    let mut i = 0;

    while let Some(ch) = line[i..].chars().next() {
        let before = out.len();
        let mut next_i = i + ch.len_utf8();

        if ch == '{' || ch == '}' {
            *in_braces = ch == '{';
        } else if !*in_braces && ch == '/' {
            flags.set(FLAG_OTHER_READINGS);
            let stop_paren = paren_depth > 0;
            let mut skip_brace = false;
            let mut p_skip: usize = 0;
            let mut b_skip: usize = 0;
            while let Some(c) = line[next_i..].chars().next() {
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
                            out.push(')');
                            last_ch = Some(')');
                            paren_depth -= 1;
                        }
                        '[' => b_skip += 1,
                        ']' if b_skip > 0 => b_skip -= 1,
                        ']' if bracket_depth > 0 => {
                            out.push(']');
                            last_ch = Some(']');
                            bracket_depth -= 1;
                        }
                        _ => {}
                    }
                }
                next_i += c.len_utf8();
            }
        } else if ch == '.' {
            while next_i < len && bytes[next_i] == b'.' {
                next_i += 1;
            }
            let emit = if next_i - i >= 2 {
                if !*in_braces {
                    flags.set(FLAG_LACUNA);
                }
                '…'
            } else {
                '.'
            };
            out.push(emit);
            last_ch = Some(emit);
        } else if ch == '¶' {
            while bytes[next_i..].starts_with("¶".as_bytes()) {
                next_i += '¶'.len_utf8();
            }
            let next_ch = line[next_i..].chars().next();
            let inside = last_ch.is_some_and(|c| !c.is_whitespace())
                && next_ch.is_some_and(|c| !c.is_whitespace());
            if !inside
                && next_ch.is_some_and(|c| !c.is_whitespace())
                && !out.is_empty()
                && out.as_bytes().last() != Some(&b' ')
            {
                out.push(' ');
                last_ch = Some(' ');
            }
        } else if matches!(ch, '^' | '|' | '`' | '´' | '°' | '¬')
            || (!*in_braces && matches!(ch, '<' | '>'))
        {
            // Stripped Rundata markup / cipher angle brackets.
        } else if ch.is_whitespace() {
            if !out.is_empty() && out.as_bytes().last() != Some(&b' ') {
                out.push(' ');
                last_ch = Some(' ');
            }
        } else if *in_braces {
            if ch.is_alphanumeric() {
                flags.set(FLAG_LATIN);
            }
            if ch == '÷' {
                flags.set(FLAG_OTHER_DIVIDER);
            }
            out.push(ch);
            last_ch = Some(ch);
        } else if ch == '(' || ch == '[' {
            if ch == '(' {
                paren_depth += 1;
            } else {
                bracket_depth += 1;
            }
            flags.set(FLAG_BRACKETS);
            out.push(ch);
            last_ch = Some(ch);
        } else if ch == ')' || ch == ']' {
            let open = if ch == ')' {
                paren_depth = paren_depth.saturating_sub(1);
                b'('
            } else {
                bracket_depth = bracket_depth.saturating_sub(1);
                b'['
            };
            if out.as_bytes().last() == Some(&open) {
                out.pop();
                last_ch = out.chars().last();
            } else {
                flags.set(FLAG_BRACKETS);
                out.push(ch);
                last_ch = Some(ch);
            }
        } else {
            let emit = match ch {
                '·' => '᛫',
                ':' => '᛬',
                '+' => '᛭',
                '-' => {
                    flags.set(FLAG_UNREADABLE);
                    '-'
                }
                '÷' => {
                    flags.set(FLAG_OTHER_DIVIDER);
                    '÷'
                }
                _ if ch.is_alphabetic() => map_char(ch, mode, flags).unwrap_or_else(|| {
                    flags.add_unmapped(ch);
                    '…'
                }),
                other => other,
            };
            out.push(emit);
            last_ch = Some(emit);
        }

        if let Some(m) = byte_map.as_mut() {
            m[i..next_i].fill(before);
        }
        i = next_i;
    }

    if let Some(map) = byte_map.as_mut() {
        map[len] = out.len();
    }
}

fn push_clause(out: &mut String, clause: &str) {
    if !out.is_empty() {
        out.push(' ');
    }
    out.push_str(clause);
}

fn push_char_list(out: &mut String, prefix: &str, chars: &str, suffix: &str) {
    if chars.is_empty() {
        return;
    }
    push_clause(out, prefix);
    for (idx, ch) in chars.chars().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        out.push(ch);
    }
    out.push_str(suffix);
}

fn build_note(ins: &PackedInscription, flags: &RenderFlags) -> String {
    let mut out = String::from("Rendered from the transliteration in ");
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
        out.push_str("medieval runes (");
        out.push_str(medieval_convention_from_signum(&ins.signum).label());
        out.push_str("); this is not a drawing of the inscription");
        out.push_str(variant_clause);
        out.push('.');
        if flags.has(FLAG_MAESHOWE_OE) {
            push_clause(
                &mut out,
                "In Maeshowe, ø has three strokes across ᚯ (not in Unicode).",
            );
        }
        if medieval_convention_unsettled(&ins.signum) {
            push_clause(
                &mut out,
                "Regional s/y shapes are unstated; Norwegian values shown.",
            );
        }
    } else {
        out.push_str("Elder Futhark; this is not a drawing of the object.");
    }

    for (bit, msg) in [
        (
            FLAG_EARLY_CAP_A,
            "Capital A is drawn as ᛡ; the source does not tell which early shape it is.",
        ),
        (FLAG_DOTTED, "Includes dotted runes from the source's key."),
        (
            FLAG_STAVELESS_EXTRA,
            "The staveless font has only the 16 base runes; dotted runes use standard shapes.",
        ),
        (FLAG_LACUNA, "… = damaged or missing."),
        (FLAG_UNREADABLE, "- = one unreadable rune."),
        (
            FLAG_BRACKETS,
            "Parentheses () mark uncertain runes and brackets [] mark restored readings.",
        ),
        (FLAG_LATIN, "Latin capitals kept as Latin."),
        (
            FLAG_OTHER_READINGS,
            "Only the first reading is shown; the source gives others.",
        ),
        (FLAG_OTHER_DIVIDER, "÷ = other carved divider."),
    ] {
        if flags.has(bit) {
            push_clause(&mut out, msg);
        }
    }
    let mut med = String::new();
    for (bit, ch) in [(BORROWED_C, 'c'), (BORROWED_P, 'p'), (BORROWED_AE, 'æ')] {
        if (flags.borrowed & bit) != 0 {
            med.push(ch);
        }
    }
    push_char_list(
        &mut out,
        "Viking Age key lacks ",
        &med,
        "; medieval standard shapes shown.",
    );
    if (flags.borrowed & BORROWED_W) != 0 {
        push_clause(&mut out, "Viking Age key lacks w; early ᚹ shown.");
    }
    push_char_list(
        &mut out,
        "No rune in the source's key for ",
        &flags.unmapped,
        " (shown as …).",
    );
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
    let mut per_token = if compute_spans {
        vec![(None, None); ins.tokens.len()]
    } else {
        Vec::new()
    };
    if !is_rundata_corpus(&ins.corpus) {
        let mut out = String::new();
        for sec in &ins.sections {
            for ln in &sec.lines {
                if let Some(r) = ln.runes.as_deref()
                    && !r.is_empty()
                {
                    if !out.is_empty() {
                        out.push_str(" / ");
                    }
                    out.push_str(r);
                }
            }
        }
        return RenderedInscriptionRunes {
            runes: (!out.is_empty()).then_some(out),
            runes_note: None,
            runes_reason: None,
            per_token,
        };
    }

    let mut flags = RenderFlags::default();
    let want_spans = compute_spans && ins.corpus == DEFAULT_V1_CORPUS_ID;
    let any_vg = ins.sections.iter().any(|s| s.variant_group.is_some());
    let mut out = String::new();
    let mut local_map = want_spans.then(Vec::new);
    let mut cursor: usize = 0;

    if ins.sections.is_empty() {
        let mut in_braces = false;
        let mode = script_mode_for_section(ins, &ins.dating.period);
        let mut no_map = None;
        render_line(
            &ins.transliteration,
            mode,
            &mut in_braces,
            &mut flags,
            &mut out,
            &mut no_map,
        );
        while out.ends_with(' ') {
            out.pop();
        }
    } else {
        for (idx, sec) in ins.sections.iter().enumerate() {
            if !keep_section(&ins.sections, idx, any_vg) {
                flags.set(FLAG_OTHER_READINGS);
                continue;
            }
            let mode = script_mode_for_section(ins, &sec.period);
            let mut in_braces = false;
            let saved = out.len();
            if saved > 0 {
                out.push_str(" / ");
            }
            let sec_start = out.len();

            for pl in &sec.lines {
                let line = pl.text.as_str();
                if out.len() > sec_start && !out.ends_with(' ') {
                    out.push(' ');
                }
                render_line(
                    line,
                    mode,
                    &mut in_braces,
                    &mut flags,
                    &mut out,
                    &mut local_map,
                );
                while out.len() > sec_start && out.ends_with(' ') {
                    out.pop();
                }
                if let Some(m) = local_map.as_ref() {
                    let src_idx = ins.transliteration[cursor..]
                        .find(line)
                        .map(|rel| {
                            let abs = cursor + rel;
                            cursor = abs + line.len();
                            abs
                        })
                        .or_else(|| ins.transliteration.find(line));
                    if let Some(ls) = src_idx {
                        let le = ls + line.len();
                        for (tidx, tok) in ins.tokens.iter().enumerate() {
                            let ts = tok.span_start as usize;
                            let te = tok.span_end as usize;
                            if ts >= ls && te <= le {
                                let os = m.get(ts - ls).copied().unwrap_or(0).min(out.len());
                                let oe = m.get(te - ls).copied().unwrap_or(os).min(out.len());
                                if oe > os && out.is_char_boundary(os) && out.is_char_boundary(oe) {
                                    let slice = out[os..oe].trim();
                                    if slice.chars().any(is_rune_letter) {
                                        let lead =
                                            out[os..oe].len() - out[os..oe].trim_start().len();
                                        let s = os + lead;
                                        let e = s + slice.len();
                                        per_token[tidx] = (
                                            Some(slice.to_owned()),
                                            Some(ErrorSpan { start: s, end: e }),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if out.len() <= sec_start || out[sec_start..].bytes().all(|b| b.is_ascii_whitespace()) {
                out.truncate(saved);
            }
        }
    }

    if !out.chars().any(is_rune_letter) {
        let reason = if flags.has(FLAG_LATIN) {
            "contains_latin_letters"
        } else {
            "no_certain_runes"
        };
        per_token.fill((None, None));
        return RenderedInscriptionRunes {
            runes: None,
            runes_note: None,
            runes_reason: Some(reason.to_owned()),
            per_token,
        };
    }

    RenderedInscriptionRunes {
        runes: Some(out),
        runes_note: Some(build_note(ins, &flags)),
        runes_reason: None,
        per_token,
    }
}
