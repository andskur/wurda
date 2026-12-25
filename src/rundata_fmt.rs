//! Shared plain-English formatters for Rundata 3.1 place and dating strings.

use crate::types::InscriptionFindPlace;

pub fn country_name(code: &str) -> &str {
    match code {
        "DK" => "Denmark",
        "SE" => "Sweden",
        "NO" => "Norway",
        "DE" => "Germany",
        other => other,
    }
}

pub fn swedish_province_from_signum(signum: &str) -> Option<&'static str> {
    let prefix = signum.split_whitespace().next()?;
    match prefix {
        "Bo" => Some("Bohuslän"),
        "D" => Some("Dalarna"),
        "Ds" => Some("Dalsland"),
        "G" => Some("Gotland"),
        "Hr" => Some("Härjedalen"),
        "Hs" => Some("Hälsingland"),
        "J" => Some("Jämtland"),
        "Lp" => Some("Lappland"),
        "M" => Some("Medelpad"),
        "Nä" => Some("Närke"),
        "Sm" => Some("Småland"),
        "Sö" => Some("Södermanland"),
        "U" => Some("Uppland"),
        "Vg" => Some("Västergötland"),
        "Vr" => Some("Värmland"),
        "Ån" => Some("Ångermanland"),
        "Ög" => Some("Östergötland"),
        "Öl" => Some("Öland"),
        _ => None,
    }
}

pub(crate) fn is_unknown_place(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.is_empty() || trimmed == "?" || trimmed == "?, Sverige"
}

pub fn format_compact_find_place(signum: &str, fp: &InscriptionFindPlace) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    if let Some(p) = fp.place.as_deref()
        && !is_unknown_place(p)
    {
        parts.push(p);
    }
    if let Some(prov) = swedish_province_from_signum(signum) {
        parts.push(prov);
    } else if let Some(d) = fp.district.as_deref()
        && !is_unknown_place(d)
    {
        let region = d
            .rsplit_once("hd, ")
            .map(|(_, rest)| rest.trim())
            .unwrap_or(d);
        if !region.is_empty() {
            parts.push(region);
        }
    }
    if let Some(c) = fp.country.as_deref() {
        parts.push(country_name(c));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

#[cfg(feature = "cli")]
pub fn format_detail_find_place(signum: &str, fp: &InscriptionFindPlace) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(p) = fp.place.as_deref()
        && !is_unknown_place(p)
    {
        parts.push(p.to_owned());
    }
    if let Some(p) = fp.parish.as_deref()
        && !is_unknown_place(p)
    {
        parts.push(p.to_owned());
    }
    if let Some(d) = fp.district.as_deref()
        && !is_unknown_place(d)
    {
        parts.push(d.to_owned());
    }
    if let Some(prov) = swedish_province_from_signum(signum)
        && !parts.iter().any(|p| p.contains(prov))
    {
        parts.push(prov.to_owned());
    }
    if let Some(c) = fp.country.as_deref() {
        parts.push(country_name(c).to_owned());
    }
    parts
}

pub fn format_dating_en(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains(" ; ") {
        return trimmed
            .split(" ; ")
            .map(format_dating_clause)
            .collect::<Vec<_>>()
            .join("; ");
    }
    if trimmed.starts_with('§') && trimmed.contains(", §") {
        return trimmed
            .split(", ")
            .map(|part| {
                if let Some((sec, rest)) = part.split_once('=') {
                    format!("{sec}: {}", format_dating_clause(rest))
                } else {
                    format_dating_clause(part)
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
    }
    format_dating_clause(trimmed)
}

fn format_dating_clause(clause: &str) -> String {
    let s = clause.trim();
    if s == "U eller sentida?" {
        return "Proto-Norse period or post-medieval?".to_owned();
    }
    let (period_label, rest) = if let Some(r) = s.strip_prefix("U/V") {
        ("Proto-Norse or Viking Age", r)
    } else if let Some(r) = s.strip_prefix("U?") {
        ("Proto-Norse period?", r)
    } else if s == "U" {
        ("Proto-Norse period", "")
    } else if let Some(r) = s.strip_prefix("U ") {
        ("Proto-Norse period", r)
    } else if let Some(r) = s.strip_prefix("V/M") {
        ("Viking Age or medieval period", r)
    } else if let Some(r) = s.strip_prefix("V?") {
        ("Viking Age?", r)
    } else if s == "V" {
        ("Viking Age", "")
    } else if let Some(r) = s.strip_prefix("V ") {
        ("Viking Age", r)
    } else if let Some(r) = s.strip_prefix("M?") {
        ("Medieval period?", r)
    } else if s == "M" {
        ("Medieval period", "")
    } else if let Some(r) = s.strip_prefix("M ") {
        ("Medieval period", r)
    } else {
        return format_dating_remainder(s);
    };

    let rest_trimmed = rest.trim();
    if rest_trimmed.is_empty() {
        return period_label.to_owned();
    }
    let formatted_rest = format_dating_remainder(rest_trimmed);
    if formatted_rest.starts_with('(') {
        format!("{period_label} {formatted_rest}")
    } else {
        format!("{period_label}, {formatted_rest}")
    }
}

/// Swedish words in Rundata's datings, longer phrases first.
const SWEDISH_DATING_WORDS: &[(&str, &str)] = &[
    (
        "ej yngre än mitten av ",
        "not later than the middle of the ",
    ),
    ("inte före ", "not before "),
    ("senare delen av ", "later part of the "),
    ("första delen av ", "first part of the "),
    ("arkeologisk datering", "archaeological dating"),
    ("numismatisk datering", "coin dating"),
    ("dendrokronologisk datering", "tree-ring dating"),
    ("typologisk datering", "typological dating"),
    ("eller något senare", "or somewhat later"),
    ("eventuellt ", "possibly "),
    ("ej senare än", "not later than"),
    ("Ej äldre än", "not older than"),
    ("tidigast ", "earliest "),
    ("senast ", "latest "),
    ("andra hälften av ", "second half of the "),
    ("senare hälften av ", "second half of the "),
    ("första hälften av ", "first half of the "),
    ("troligen ", "probably "),
    ("trol. ", "probably "),
    ("möjl. ", "possibly "),
    ("ev. ", "possibly "),
    ("omkr. ", "ca "),
    (" el. ", " or "),
    ("eller sentida", "or post-medieval"),
    ("senmedeltid", "late Middle Ages"),
    ("korstolen är från", "the choir stall is from"),
    ("äldre", "older"),
    ("yngre", "younger"),
    ("efter ", "after "),
    ("före ", "before "),
    ("augusti", "August"),
    ("oktober", "October"),
    ("november", "November"),
    ("april", "April"),
    ("eller ", "or "),
];

/// Writes out `s`, `m` and `b` before a century: the end, middle and beginning of it.
fn expand_part_of_century(text: &str) -> String {
    let words: Vec<&str> = text.split(' ').collect();
    let mut out = String::with_capacity(text.len() + 8);
    for (i, word) in words.iter().enumerate() {
        let before_century = words
            .get(i + 1)
            .is_some_and(|next| next.starts_with(|c: char| c.is_ascii_digit()));
        match *word {
            "s" if before_century => out.push_str("late "),
            "m" if before_century => out.push_str("mid-"),
            "b" if before_century => out.push_str("early "),
            _ => {
                out.push_str(word);
                if i + 1 < words.len() {
                    out.push(' ');
                }
            }
        }
    }
    out
}

fn format_dating_remainder(rest: &str) -> String {
    let s = rest
        .replace(
            "föremålet är från 600-t, inskriften kan vara urnordisk eller övergångsform",
            "object from 600s, inscription may be Proto-Norse or transitional",
        )
        .replace("oviss datering", "uncertain dating")
        .replace("osäker datering", "uncertain dating")
        .replace("ej äldre än", "not older than")
        .replace("något yngre än", "slightly younger than")
        .replace("s 400-t - b 500-t", "late 400s\u{2013}early 500s")
        .replace("m 500-t", "mid-500s")
        .replace(" - ca ", "\u{2013}ca ");
    let s = expand_part_of_century(
        &SWEDISH_DATING_WORDS
            .iter()
            .fold(s, |text, (sv, en)| text.replace(sv, en)),
    );

    // Replace century shorthand `<digits>-t` -> `<digits>s` (and `<c1>-<c2>-t` -> `<c1>s–<c2>s`),
    // plus numeric range hyphens like `160-375/400` with en dash.
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 4);
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '-'
            && i + 1 < chars.len()
            && chars[i + 1] == 't'
            && i > 0
            && chars[i - 1].is_ascii_digit()
            && (i + 2 == chars.len() || !chars[i + 2].is_alphabetic())
        {
            out.push('s');
            i += 2;
            continue;
        }
        if chars[i] == '-'
            && i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_digit()
            && chars[i + 1].is_ascii_digit()
        {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j + 1 < chars.len()
                && chars[j] == '-'
                && chars[j + 1] == 't'
                && (j + 2 == chars.len() || !chars[j + 2].is_alphabetic())
            {
                out.push('s');
            }
            out.push('\u{2013}');
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}
