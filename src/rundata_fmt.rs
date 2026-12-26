//! Shared plain-English formatters for Rundata 3.1 place and dating strings.

use crate::types::InscriptionFindPlace;

pub fn country_name(code: &str) -> &str {
    match code {
        "BY" => "Belarus",
        "DE" => "Germany",
        "DK" => "Denmark",
        "EE" => "Estonia",
        "FI" => "Finland",
        "FO" => "Faroe Islands",
        "FR" => "France",
        "GB" => "United Kingdom",
        "GL" => "Greenland",
        "IE" => "Ireland",
        "IM" => "Isle of Man",
        "IS" => "Iceland",
        "IT" => "Italy",
        "LV" => "Latvia",
        "NL" => "Netherlands",
        "NO" => "Norway",
        "PL" => "Poland",
        "RU" => "Russia",
        "SE" => "Sweden",
        "TR" => "Turkey",
        "UA" => "Ukraine",
        other => other,
    }
}

/// Regional Rundata transliteration convention for medieval inscriptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MedievalConvention {
    /// Norway, Greenland, Iceland, and Orkney outside Maeshowe (`s=ᛌ`, `c=ᛋ`, `y=ᛦ`, `Y=ᚤ`, `o=ᚮ`, `ø=ᚯ`).
    /// Also used for `FR`, `Sh`, `IM`, `IR`, `Sc`, and `E`, where Rundata does not state a convention.
    Norwegian,
    /// Maeshowe (Orkney `Or Barnes*`): `o=ᚮ` as elsewhere, `ô=ᚯ`, and `ø` is a three-stroke form of `ᚯ`
    /// (`bskr_rdm.pdf` pp. 3 and 5, read as images; drawn as `ᚯ` with a note under the runes).
    Maeshowe,
    /// Denmark, Sweden, Gotland, and other regions (`s=ᛋ`, `c=ᛌ`, `y=ᚤ`, `R`/`ʀ=ᛦ`).
    Standard,
}

impl MedievalConvention {
    pub fn label(self) -> &'static str {
        match self {
            Self::Norwegian => "Norwegian medieval convention",
            Self::Maeshowe => "Maeshowe (Orkney) medieval convention",
            Self::Standard => "standard Danish/Swedish medieval convention",
        }
    }
}

/// Returns `true` when Rundata does not explicitly specify whether Norwegian or
/// Danish/Swedish medieval rune shapes (`s`/`y`) were used for the signum prefix.
pub fn medieval_convention_unsettled(signum: &str) -> bool {
    let prefix = signum.split_whitespace().next().unwrap_or("");
    matches!(prefix, "FR" | "Sh" | "IM" | "IR" | "Sc" | "E")
}

/// Selects the Rundata medieval transliteration convention from the inscription signum.
/// Source: Rundata 3.1 `bskr_rdm.pdf` pp. 3-5.
/// Matches `scripts/eval_medieval_runes.py` in `wurda-inscriptions`.
pub fn medieval_convention_from_signum(signum: &str) -> MedievalConvention {
    let s = signum.trim();
    if s.starts_with("Or Barnes") {
        MedievalConvention::Maeshowe
    } else if s.starts_with("N ")
        || s.starts_with("GR ")
        || s.starts_with("IS ")
        || s.starts_with("Or ")
        || medieval_convention_unsettled(s)
    {
        MedievalConvention::Norwegian
    } else {
        MedievalConvention::Standard
    }
}

/// Maps regional Rundata medieval transliteration letters into `medieval-runes.standard`
/// (Norwegian base) before calling `from_transliteration_lenient`.
pub fn normalise_medieval_translit_for_alphabet(signum: &str, segment: &str) -> String {
    match medieval_convention_from_signum(signum) {
        MedievalConvention::Norwegian => segment.to_owned(),
        MedievalConvention::Maeshowe => segment
            .chars()
            .map(|ch| match ch {
                'ô' => 'ø',
                other => other,
            })
            .collect(),
        MedievalConvention::Standard => segment
            .chars()
            .map(|ch| match ch {
                's' => 'c',
                'c' => 's',
                'y' => 'Y',
                'R' | 'ʀ' => 'y',
                other => other,
            })
            .collect(),
    }
}

/// Coarse historical period identifier derived from an inscription corpus ID.
pub fn corpus_period(corpus: &str) -> Option<&'static str> {
    match corpus {
        "viking-age" => Some("viking-age"),
        "medieval" | "gotland-medieval" => Some("medieval"),
        "scandinavia" | "continental" => Some("proto-norse"),
        _ => None,
    }
}

/// Returns whether an inscription corpus matches a `--period` filter value.
pub fn period_filter_matches(corpus: &str, filter: &str) -> bool {
    let norm = filter.trim().to_ascii_lowercase().replace('_', "-");
    match norm.as_str() {
        "" => true,
        "viking" | "viking-age" | "viking age" => corpus == "viking-age",
        "medieval" | "middle-ages" | "middle ages" | "middle-age" => {
            corpus == "medieval" || corpus == "gotland-medieval"
        }
        "proto-norse" | "proto norse" => corpus == "scandinavia" || corpus == "continental",
        other => corpus.to_ascii_lowercase() == other,
    }
}

pub fn swedish_province_from_signum(signum: &str) -> Option<&'static str> {
    let prefix = signum.split_whitespace().next()?;
    match prefix {
        "Bo" => Some("Bohuslän"),
        "D" => Some("Dalarna"),
        "Ds" => Some("Dalsland"),
        "G" => Some("Gotland"),
        "Gs" => Some("Gästrikland"),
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
        "Vs" => Some("Västmanland"),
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
    } else if let Some(r) = s.strip_prefix("M, ") {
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
    (
        "utom D som är M troligen ",
        "except D, which is medieval, probably ",
    ),
    (
        "går ej att tidfästa närmare",
        "cannot be dated more closely",
    ),
    (
        "ev. sen efterbildning av runsten",
        "possibly late imitation of a runestone",
    ),
    ("funnet i ett 1300-talslager", "found in a 1300s layer"),
    ("eller något tidigare", "or somewhat earlier"),
    ("eller något senare", "or somewhat later"),
    ("eller lite senare", "or slightly later"),
    ("eller strax efter", "or shortly after"),
    ("eller ngt äldre", "or somewhat older"),
    ("eller ännu yngre", "or even younger"),
    ("eller möjligen M", "or possibly medieval"),
    ("Eller från nyare tid?", "Or from modern times?"),
    ("eller senare", "or later"),
    ("eller sentida", "or post-medieval"),
    ("senare delen av ", "later part of the "),
    ("första delen av ", "first part of the "),
    ("arkeologisk datering", "archaeological dating"),
    ("konsthistorisk datering", "art-historical dating"),
    ("numismatisk datering", "coin dating"),
    ("dendrokronologisk datering", "tree-ring dating"),
    ("dendrokronologi", "tree-ring dating"),
    ("dendrokr.", "tree-ring dating"),
    ("typologisk datering", "typological dating"),
    ("stratigr.", "stratigraphic"),
    ("stratig.", "stratigraphic"),
    ("runogr.", "runographic"),
    ("andra hälften av ", "second half of the "),
    ("senare hälften av ", "second half of the "),
    ("första hälften av ", "first half of the "),
    ("sista hälften av ", "second half of the "),
    ("2. hälften av ", "second half of the "),
    ("början av ", "early "),
    ("mitten av ", "mid-"),
    ("slutet av ", "late "),
    ("kristen efter-Jelling", "Christian after Jelling"),
    ("efter-Jelling", "after Jelling"),
    ("efter-jelling", "after Jelling"),
    ("för-Jelling", "pre-Jelling"),
    ("inte före ", "not before "),
    ("ej senare än", "not later than"),
    ("Ej äldre än", "not older than"),
    ("äldre än ", "older than "),
    ("tidigast ", "earliest "),
    ("senast ", "latest "),
    ("eventuellt ", "possibly "),
    ("troligen ", "probably "),
    ("troligen", "probably"),
    ("trol. ", "probably "),
    ("möjl. ", "possibly "),
    ("ev. ", "possibly "),
    ("ev ", "possibly "),
    ("omkr. ", "ca "),
    (" el. ", " or "),
    ("strax efter ", "shortly after "),
    ("samtidig med ", "contemporary with "),
    ("hög-senmedeltid", "High to Late Middle Ages"),
    ("hög/senmedeltid", "High or Late Middle Ages"),
    ("högmedeltid", "High Middle Ages"),
    ("sen medeltid", "late Middle Ages"),
    ("tidig medeltid", "early Middle Ages"),
    ("senmedeltid", "late Middle Ages"),
    ("eftermedeltida", "post-medieval"),
    ("sen vikingatid", "late Viking Age"),
    ("tidigvikingatida", "early Viking Age"),
    ("senromansk", "late Romanesque"),
    ("romansk", "Romanesque"),
    ("renässans", "Renaissance"),
    ("övergångstid", "transitional period"),
    ("tidig oornamenterad", "early unornamented"),
    ("oornerad", "unornamented"),
    ("tidigt ", "early "),
    ("periode ", "period "),
    ("korstolen är från", "the choir stall is from"),
    ("(myntet)", "(coin)"),
    ("(runinskriften)", "(runic inscription)"),
    ("efter år ", "after "),
    ("äldre", "older"),
    ("yngre", "younger"),
    ("efter ", "after "),
    ("före ", "before "),
    ("januari", "January"),
    ("februari", "February"),
    ("mars", "March"),
    ("april", "April"),
    ("maj", "May"),
    ("juni", "June"),
    ("juli", "July"),
    ("augusti", "August"),
    ("september", "September"),
    ("oktober", "October"),
    ("november", "November"),
    ("december", "December"),
    ("eller ", "or "),
    ("ung, ", "young, "),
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

    // Replace `<digits>-talets mitt` -> `mid-<digits>s`, `<digits>-talet` / `<digits>-tal`
    // and `<digits>-t` -> `<digits>s` (and `<c1>-<c2>-t` -> `<c1>s–<c2>s`),
    // plus numeric range hyphens like `160-375/400` with en dash.
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 4);
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '-' && i > 0 && chars[i - 1].is_ascii_digit() {
            let tail: String = chars[i..].iter().collect();
            if tail.starts_with("-talets mitt")
                && tail
                    .chars()
                    .nth("-talets mitt".chars().count())
                    .is_none_or(|c| !c.is_alphabetic())
            {
                let start = out
                    .rfind(|c: char| !c.is_ascii_digit())
                    .map_or(0, |idx| idx + 1);
                let digits = out[start..].to_owned();
                out.truncate(start);
                out.push_str("mid-");
                out.push_str(&digits);
                out.push('s');
                i += "-talets mitt".chars().count();
                continue;
            }
            for suffix in ["-talet", "-tal", "-t"] {
                let len = suffix.chars().count();
                if tail.starts_with(suffix)
                    && tail.chars().nth(len).is_none_or(|c| !c.is_alphabetic())
                {
                    out.push('s');
                    i += len;
                    break;
                }
            }
            if i >= chars.len() || chars[i] != '-' {
                continue;
            }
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
            let tail: String = chars[j..].iter().collect();
            for suffix in ["-talet", "-tal", "-t"] {
                let len = suffix.chars().count();
                if tail.starts_with(suffix)
                    && tail.chars().nth(len).is_none_or(|c| !c.is_alphabetic())
                {
                    out.push('s');
                    break;
                }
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

/// Canonical Swedish provinces mapped from Rundata signum prefixes (20 provinces).
pub const SWEDISH_PROVINCES: [(&str, &str); 20] = [
    ("Bo", "Bohuslän"),
    ("D", "Dalarna"),
    ("Ds", "Dalsland"),
    ("G", "Gotland"),
    ("Gs", "Gästrikland"),
    ("Hr", "Härjedalen"),
    ("Hs", "Hälsingland"),
    ("J", "Jämtland"),
    ("Lp", "Lappland"),
    ("M", "Medelpad"),
    ("Nä", "Närke"),
    ("Sm", "Småland"),
    ("Sö", "Södermanland"),
    ("U", "Uppland"),
    ("Vg", "Västergötland"),
    ("Vr", "Värmland"),
    ("Vs", "Västmanland"),
    ("Ån", "Ångermanland"),
    ("Ög", "Östergötland"),
    ("Öl", "Öland"),
];

fn fold_diacritics_ascii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars().flat_map(char::to_lowercase) {
        match ch {
            'å' | 'ä' | 'á' | 'à' | 'â' | 'ã' => out.push('a'),
            'ö' | 'ø' | 'ó' | 'ò' | 'ô' | 'õ' => out.push('o'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'ü' | 'ú' | 'ù' | 'û' => out.push('u'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'),
            'æ' => out.push_str("ae"),
            other => out.push(other),
        }
    }
    out
}

/// Returns true when an inscription matches a user-supplied region filter.
///
/// Supports Swedish province names, signum abbreviations (all 20 provinces),
/// ASCII-folded spellings, and the Jutland/Jylland alias in addition to
/// substring matching against find-place fields and `region_label`.
pub fn matches_region_filter(
    signum: &str,
    district: Option<&str>,
    municipality: Option<&str>,
    parish: Option<&str>,
    place: Option<&str>,
    region_label: Option<&str>,
    raw_query: &str,
) -> bool {
    let trimmed = raw_query.trim();
    if trimmed.is_empty() {
        return true;
    }
    let query_low = trimmed.to_lowercase();
    let query_folded = fold_diacritics_ascii(trimmed);

    // Jutland / Jylland alias.
    let queries: Vec<String> = if query_folded == "jutland" || query_folded == "jylland" {
        vec!["jutland".to_owned(), "jylland".to_owned()]
    } else {
        vec![query_folded.clone()]
    };

    // Match Swedish province by abbreviation or full name (exact/folded).
    let prov = swedish_province_from_signum(signum);
    if let Some(prov_name) = prov {
        let prov_folded = fold_diacritics_ascii(prov_name);
        if queries.iter().any(|q| prov_folded.contains(q)) {
            return true;
        }
        if let Some((prefix, _)) = SWEDISH_PROVINCES
            .iter()
            .find(|(_, name)| *name == prov_name)
            && (prefix.to_lowercase() == query_low || fold_diacritics_ascii(prefix) == query_folded)
        {
            return true;
        }
    }

    [district, municipality, parish, place, region_label]
        .into_iter()
        .flatten()
        .any(|val| {
            let val_low = val.to_lowercase();
            let val_folded = fold_diacritics_ascii(val);
            val_low.contains(&query_low) || queries.iter().any(|q| val_folded.contains(q))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swedish_provinces_include_all_twenty() {
        assert_eq!(SWEDISH_PROVINCES.len(), 20);
        assert_eq!(swedish_province_from_signum("Gs 11"), Some("Gästrikland"));
        assert_eq!(swedish_province_from_signum("Vs 15"), Some("Västmanland"));
        for (prefix, name) in SWEDISH_PROVINCES {
            assert_eq!(
                swedish_province_from_signum(&format!("{prefix} 1")),
                Some(name)
            );
        }
    }

    #[test]
    fn matches_region_filter_handles_provinces_folding_and_jutland() {
        assert!(matches_region_filter(
            "U 100", None, None, None, None, None, "Uppland"
        ));
        assert!(matches_region_filter(
            "U 100", None, None, None, None, None, "u"
        ));
        assert!(!matches_region_filter(
            "U 100", None, None, None, None, None, "Småland"
        ));

        assert!(matches_region_filter(
            "Gs 11",
            None,
            None,
            None,
            None,
            None,
            "Gästrikland"
        ));
        assert!(matches_region_filter(
            "Gs 11",
            None,
            None,
            None,
            None,
            None,
            "Gastrikland"
        ));
        assert!(matches_region_filter(
            "Gs 11", None, None, None, None, None, "Gs"
        ));

        assert!(matches_region_filter(
            "Vs 15",
            None,
            None,
            None,
            None,
            None,
            "Västmanland"
        ));
        assert!(matches_region_filter(
            "Vs 15",
            None,
            None,
            None,
            None,
            None,
            "Vastmanland"
        ));

        assert!(matches_region_filter(
            "DR 42",
            Some("Midtjylland"),
            None,
            None,
            None,
            None,
            "Jutland"
        ));
        assert!(matches_region_filter(
            "DR 42",
            Some("Midtjylland"),
            None,
            None,
            None,
            None,
            "Jylland"
        ));

        assert!(matches_region_filter(
            "DR 100",
            Some("North Jutland"),
            None,
            None,
            None,
            None,
            "Jylland"
        ));
        assert!(matches_region_filter(
            "DR 100",
            Some("North Jutland"),
            None,
            None,
            None,
            None,
            "jutland"
        ));
    }

    #[test]
    fn medieval_conventions_and_period_filters() {
        assert_eq!(
            medieval_convention_from_signum("N 149"),
            MedievalConvention::Norwegian
        );
        assert_eq!(
            medieval_convention_from_signum("GR 8"),
            MedievalConvention::Norwegian
        );
        assert_eq!(
            medieval_convention_from_signum("IS IR;147"),
            MedievalConvention::Norwegian
        );
        assert_eq!(
            medieval_convention_from_signum("Or Barnes20"),
            MedievalConvention::Maeshowe
        );
        assert_eq!(
            medieval_convention_from_signum("DR 147"),
            MedievalConvention::Standard
        );
        assert_eq!(
            medieval_convention_from_signum("Vg 94"),
            MedievalConvention::Standard
        );

        assert_eq!(
            normalise_medieval_translit_for_alphabet("N 149", "scyY"),
            "scyY"
        );
        assert_eq!(
            normalise_medieval_translit_for_alphabet("DR 147", "scyR"),
            "csYy"
        );
        assert_eq!(
            normalise_medieval_translit_for_alphabet("Or Barnes20", "oôø"),
            "oøø"
        );
        assert_eq!(
            medieval_convention_from_signum("FR 2"),
            MedievalConvention::Norwegian
        );
        assert!(medieval_convention_unsettled("FR 2"));
        assert!(medieval_convention_unsettled("IM MM144"));
        assert!(medieval_convention_unsettled("E 1"));
        assert!(!medieval_convention_unsettled("N 149"));
        assert!(!medieval_convention_unsettled("GR 1"));
        assert_eq!(country_name("FR"), "France");
        assert_eq!(country_name("IT"), "Italy");

        assert_eq!(corpus_period("viking-age"), Some("viking-age"));
        assert_eq!(corpus_period("medieval"), Some("medieval"));
        assert_eq!(corpus_period("gotland-medieval"), Some("medieval"));
        assert!(period_filter_matches("viking-age", "viking"));
        assert!(period_filter_matches("medieval", "middle-ages"));
        assert!(period_filter_matches("gotland-medieval", "medieval"));
        assert!(!period_filter_matches("viking-age", "medieval"));
        assert!(!period_filter_matches("medieval", "viking-age"));
    }
}
