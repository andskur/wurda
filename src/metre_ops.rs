//! Implementations of `Core::metre` and `Core::metres` wrapping `wurda-prosody`.

use std::collections::BTreeSet;

use wurda_prosody::{
    Assumption, DivisionMode, LineAnalysis, LineRole, MetreResult, MetreSummary, ProsodyOptions,
    RhymeKind, RhymePair, RuleOutcome, RuleStatus, StaveOccurrence, StressMark, UsageLabel,
    Verdict, VerseInput, VerseWord, WordPos,
};

use crate::core::CoreInner;
use crate::errors::{ErrorCode, ErrorDetails, WurdaError};
use crate::inscriptions::PackedInscription;
use crate::languages::language_settings;
use crate::limits::{
    DEFAULT_LANGUAGE, MAX_VERSE_CHARS, MAX_VERSE_LINES, MAX_VERSE_WORDS, check_max_chars,
};
use crate::ops;
use crate::prosody_ops::is_non_affix_lemma;
use crate::types::{
    AnalyseRequest, EntryRequest, EntryResponse, MetreAssumption, MetreCheckItem, MetreDivision,
    MetreInscriptionCitation, MetreLine, MetreLineRole, MetreListItem, MetreListResponse,
    MetreRequest, MetreResponse, MetreRhyme, MetreRuleOutcome, MetreRuleStatus, MetreSource,
    MetreSourceKind, MetreStave, MetreStressMark, MetreSuggestion, MetreUsage, MetreVerdict, Pos,
    RhymeKindInfo,
};

pub(crate) fn list_metres(inner: &CoreInner) -> MetreListResponse {
    let metres = inner
        .prosody
        .metres()
        .into_iter()
        .map(map_metre_summary)
        .collect();
    MetreListResponse {
        rule_pack_version: inner.prosody.rule_pack_version().to_owned(),
        metres,
    }
}

pub(crate) fn check_metre(
    inner: &CoreInner,
    req: &MetreRequest,
) -> Result<MetreResponse, WurdaError> {
    let has_text = req.text.is_some();
    let has_words = req.words.is_some();
    let has_ins = req.inscription.is_some();
    let count = usize::from(has_text) + usize::from(has_words) + usize::from(has_ins);
    if count != 1 {
        return Err(WurdaError::invalid_input(
            Some("input"),
            "provide exactly one of 'text', 'words', or 'inscription'",
        ));
    }
    if req.section.is_some() && !has_ins {
        return Err(WurdaError::invalid_input(
            Some("section"),
            "'section' can only be used together with 'inscription'",
        ));
    }

    crate::prosody_ops::require_prosody(req.language.as_deref())?;
    let language = req.language.as_deref().unwrap_or(DEFAULT_LANGUAGE);
    let mut not_found_words: Vec<String> = Vec::new();
    let mut seen_not_found = BTreeSet::new();
    let mut clash_words: Vec<String> = Vec::new();
    let mut seen_clashes = BTreeSet::new();

    let (raw_lines, line_breaks_given, source) = if let Some(text) = &req.text {
        check_max_chars("text", text, MAX_VERSE_CHARS)?;
        let (lines, breaks_given) = parse_plain_text(text);
        let src = MetreSource {
            kind: MetreSourceKind::Composition,
            label: "composition".to_owned(),
            inscription: None,
        };
        (lines, breaks_given, src)
    } else if let Some(words) = &req.words {
        if words.len() > MAX_VERSE_WORDS {
            return Err(WurdaError::input_too_long("words", MAX_VERSE_WORDS));
        }
        let mut lines: Vec<Vec<VerseWord>> = Vec::new();
        let mut current: Vec<VerseWord> = Vec::new();
        let mut any_break = false;
        let mut total_chars = 0usize;
        for (idx, w) in words.iter().enumerate() {
            let trimmed = w.form.trim();
            if trimmed.is_empty() {
                continue;
            }
            total_chars = total_chars.saturating_add(trimmed.chars().count());
            if total_chars > MAX_VERSE_CHARS {
                return Err(WurdaError::input_too_long("chars", MAX_VERSE_CHARS));
            }
            let resolved = if language_settings(language).verse_rules {
                if w.entry_id.is_some() || w.stress.is_some() {
                    resolve_word(
                        inner,
                        language,
                        trimmed,
                        w.entry_id.as_deref(),
                        &mut seen_not_found,
                        &mut not_found_words,
                    )
                } else if let Some(norm) = is_cited_unstressed(inner, language, trimmed) {
                    let clean = clean_verse_word(trimmed);
                    if check_unstressed_clash(
                        inner,
                        language,
                        clean,
                        &mut seen_not_found,
                        &mut not_found_words,
                    ) && seen_clashes.insert(norm)
                    {
                        clash_words.push(clean.to_owned());
                    }
                    None
                } else {
                    resolve_word(
                        inner,
                        language,
                        trimmed,
                        None,
                        &mut seen_not_found,
                        &mut not_found_words,
                    )
                }
            } else {
                None
            };
            current.push(VerseWord {
                text: trimmed.to_owned(),
                pos: resolved.as_ref().map(|r| r.pos),
                stress: w.stress.map(|s| match s {
                    MetreStressMark::Stressed => StressMark::Stressed,
                    MetreStressMark::Unstressed => StressMark::Unstressed,
                }),
                entry_id: w.entry_id.clone(),
                unstressed_prefix: resolved.and_then(|r| r.unstressed_prefix),
            });
            if w.line_break_after && idx + 1 < words.len() {
                any_break = true;
                lines.push(std::mem::take(&mut current));
                if lines.len() > MAX_VERSE_LINES {
                    return Err(WurdaError::input_too_long("lines", MAX_VERSE_LINES));
                }
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
        let src = MetreSource {
            kind: MetreSourceKind::Composition,
            label: "composition".to_owned(),
            inscription: None,
        };
        (lines, any_break, src)
    } else {
        let ins_query = req.inscription.as_deref().unwrap_or_default().trim();
        if ins_query.is_empty() {
            return Err(WurdaError::invalid_input(
                Some("inscription"),
                "field 'inscription' must not be empty",
            ));
        }
        if inner.inscriptions.is_empty() {
            return Err(WurdaError::not_available(
                "metre --inscription (requires an inscriptions pack)",
                "inscriptions pack",
            ));
        }
        let (pack, ins) = inner
            .find_inscription_first(ins_query)
            .ok_or_else(|| WurdaError::not_found(ins_query))?;
        let (reading_kind, reading_text) = pick_reading(ins);
        let sections = split_reading_sections(reading_text);
        let chosen_text = select_section(ins, &sections, req.section.as_deref())?;
        let section_norm = req.section.as_deref().map(normalize_section_label);
        let section_tokens: Vec<_> = ins
            .tokens
            .iter()
            .filter(|tok| match &section_norm {
                Some(sec) => normalize_section_label(&tok.section) == *sec,
                None => true,
            })
            .collect();
        let cleaned_words = clean_reading_words(&chosen_text);
        let mut vw: Vec<VerseWord> = Vec::with_capacity(cleaned_words.len());
        for (idx, w) in cleaned_words.iter().enumerate() {
            let mut pos = None;
            let mut entry_id = None;
            let mut prefix = None;
            let matched_tok = if section_tokens.len() == cleaned_words.len()
                && !section_tokens[idx].links.is_empty()
            {
                Some(section_tokens[idx])
            } else {
                let needle = w
                    .trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '*')
                    .to_lowercase();
                if needle.is_empty() {
                    None
                } else {
                    section_tokens.iter().copied().find(|tok| {
                        !tok.links.is_empty()
                            && (tok.normalised.as_deref().map(str::to_lowercase).as_deref()
                                == Some(needle.as_str())
                                || tok
                                    .links
                                    .iter()
                                    .any(|l| l.matched_form.to_lowercase() == needle))
                    })
                }
            };
            if let Some(tok) = matched_tok
                && let Some(link) = tok
                    .links
                    .iter()
                    .find(|l| l.kind == "direct")
                    .or_else(|| tok.links.first())
                && let Ok(EntryResponse::Found(detail)) = ops::entry(
                    inner,
                    &EntryRequest {
                        id_or_lemma: link.entry.clone(),
                        language: None,
                        with_runes: false,
                    },
                )
            {
                prefix = unstressed_prefix(inner, language, &detail.lemma, detail.pos);
                pos = Some(sdk_pos_to_verse(detail.pos));
                entry_id = Some(link.entry.clone());
            }
            vw.push(VerseWord {
                text: w.clone(),
                pos,
                stress: None,
                entry_id,
                unstressed_prefix: prefix,
            });
        }
        let src = MetreSource {
            kind: MetreSourceKind::Inscription,
            label: format!("inscription {}", ins.signum),
            inscription: Some(MetreInscriptionCitation {
                id: ins.id.clone(),
                signum: ins.signum.clone(),
                rundata_signum: ins.rundata_signum.clone(),
                section: req
                    .section
                    .as_deref()
                    .map(normalize_section_label)
                    .or_else(|| {
                        if sections.len() == 1 {
                            sections[0].0.clone()
                        } else {
                            None
                        }
                    }),
                reading_kind: reading_kind.to_owned(),
                attribution: pack.meta().source.attribution.clone(),
            }),
        };
        (vec![vw], false, src)
    };

    let mut total_words = 0usize;
    let mut lines: Vec<Vec<VerseWord>> = Vec::with_capacity(raw_lines.len());
    for line in raw_lines {
        total_words = total_words.saturating_add(line.len());
        if total_words > MAX_VERSE_WORDS {
            return Err(WurdaError::input_too_long("words", MAX_VERSE_WORDS));
        }
        lines.push(line);
    }
    if lines.len() > MAX_VERSE_LINES {
        return Err(WurdaError::input_too_long("lines", MAX_VERSE_LINES));
    }

    // For plain text or inscription readings, enrich unlinked words with lexicon POS when a pack is loaded.
    // Words in the cited unstressed list stay unset so the prosody rule list wins over homographs.
    if (has_text || has_ins)
        && language_settings(language).verse_rules
        && inner.lang_to_pack.contains_key(language)
    {
        for line in &mut lines {
            for vw in line.iter_mut() {
                if vw.pos.is_some() || vw.entry_id.is_some() || vw.stress.is_some() {
                    continue;
                }
                if let Some(norm) = is_cited_unstressed(inner, language, &vw.text) {
                    let clean = clean_verse_word(&vw.text);
                    if check_unstressed_clash(
                        inner,
                        language,
                        clean,
                        &mut seen_not_found,
                        &mut not_found_words,
                    ) && seen_clashes.insert(norm)
                    {
                        clash_words.push(clean.to_owned());
                    }
                    continue;
                }
                let resolved = resolve_word(
                    inner,
                    language,
                    &vw.text,
                    None,
                    &mut seen_not_found,
                    &mut not_found_words,
                );
                if let Some(word) = resolved {
                    vw.pos = Some(word.pos);
                    vw.unstressed_prefix = word.unstressed_prefix;
                }
            }
        }
    }

    let result = inner.prosody.check_verse(&VerseInput {
        language: language.to_owned(),
        lines,
        line_breaks_given,
        metre: req.metre.clone(),
    })?;

    let mut suggestions = Vec::new();
    if language_settings(language).verse_rules {
        suggestions = build_suggestions(language, &result.metres);
    }

    let mut metres: Vec<MetreCheckItem> = result.metres.into_iter().map(map_metre_result).collect();
    if !clash_words.is_empty() {
        for item in &mut metres {
            if item.lines.is_empty() {
                continue;
            }
            for word in &clash_words {
                item.assumptions.push(MetreAssumption {
                    line_index: None,
                    code: "unstressed_word_clash".to_owned(),
                    detail: format!(
                        "'{word}' was taken as normally unstressed; the dictionary also has a stressed word with this spelling, so mark it as stressed if you meant that word."
                    ),
                });
            }
        }
    }

    Ok(MetreResponse {
        source,
        language: result.language,
        rule_pack_version: result.rule_pack_version,
        not_found_words,
        suggestions,
        metres,
    })
}

fn parse_plain_text(text: &str) -> (Vec<Vec<VerseWord>>, bool) {
    let has_slash = text.contains(" / ");
    let has_newline = text.contains('\n') || text.contains('\r');
    let raw_segments: Vec<&str> = if has_slash || has_newline {
        text.lines()
            .flat_map(|line| line.split(" / "))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            Vec::new()
        } else {
            vec![trimmed]
        }
    };
    let breaks_given = has_slash || (has_newline && raw_segments.len() >= 2);
    let lines = raw_segments
        .into_iter()
        .map(|seg| {
            seg.split_whitespace()
                .map(|tok| VerseWord {
                    text: tok.to_owned(),
                    pos: None,
                    stress: None,
                    entry_id: None,
                    unstressed_prefix: None,
                })
                .collect::<Vec<_>>()
        })
        .filter(|l| !l.is_empty())
        .collect();
    (lines, breaks_given)
}

fn clean_verse_word(form: &str) -> &str {
    form.trim().trim_matches(|c: char| {
        !c.is_alphanumeric() && c != '-' && !('\u{0300}'..='\u{036F}').contains(&c)
    })
}

fn is_cited_unstressed(inner: &CoreInner, language: &str, form: &str) -> Option<String> {
    let clean = clean_verse_word(form);
    if clean.is_empty() {
        return None;
    }
    let norm = inner.prosody.normalise(language, clean).ok()?;
    let words = inner.unstressed_words.get(language)?;
    words.contains(&norm).then_some(norm)
}

fn is_stressed_pos(pos: Pos) -> bool {
    matches!(
        pos,
        Pos::Noun | Pos::Propn | Pos::Verb | Pos::Adj | Pos::Adv | Pos::Num
    )
}

fn is_affix_entry(lemma: &str, affix: Option<&str>) -> bool {
    affix.is_some() || lemma.starts_with('-') || lemma.ends_with('-')
}

fn check_unstressed_clash(
    inner: &CoreInner,
    language: &str,
    clean: &str,
    seen_not_found: &mut BTreeSet<String>,
    not_found_words: &mut Vec<String>,
) -> bool {
    if !inner.lang_to_pack.contains_key(language) || clean.is_empty() {
        return false;
    }
    let mut found_any = false;
    let mut has_stressed = false;

    match ops::entry(
        inner,
        &EntryRequest {
            id_or_lemma: clean.to_owned(),
            language: Some(language.to_owned()),
            with_runes: false,
        },
    ) {
        Ok(EntryResponse::Found(detail)) => {
            found_any = true;
            if !is_affix_entry(&detail.lemma, detail.affix.as_deref())
                && is_stressed_pos(detail.pos)
            {
                has_stressed = true;
            }
        }
        Ok(EntryResponse::Ambiguous(summaries)) => {
            found_any = true;
            if summaries
                .iter()
                .any(|s| !is_affix_entry(&s.lemma, None) && is_stressed_pos(s.pos))
            {
                has_stressed = true;
            }
        }
        Err(_) => {}
    }

    if let Ok(res) = ops::analyse(
        inner,
        &AnalyseRequest {
            form: clean.to_owned(),
            language: Some(language.to_owned()),
        },
    ) {
        for hit in &res.analyses {
            let Some(eid) = hit.entry_id.as_deref() else {
                continue;
            };
            if let Ok(EntryResponse::Found(detail)) = ops::entry(
                inner,
                &EntryRequest {
                    id_or_lemma: eid.to_owned(),
                    language: None,
                    with_runes: false,
                },
            ) {
                found_any = true;
                if !is_affix_entry(&detail.lemma, detail.affix.as_deref())
                    && is_stressed_pos(detail.pos)
                {
                    has_stressed = true;
                }
            }
        }
    }

    if !found_any {
        record_not_found(clean, seen_not_found, not_found_words);
    }
    has_stressed
}

/// What the lexicon says about one verse word.
struct ResolvedWord {
    pos: WordPos,
    unstressed_prefix: Option<String>,
}

fn resolved_word(inner: &CoreInner, language: &str, lemma: &str, pos: Pos) -> ResolvedWord {
    ResolvedWord {
        pos: sdk_pos_to_verse(pos),
        unstressed_prefix: unstressed_prefix(inner, language, lemma, pos),
    }
}

/// Unstressed prefix of a headword, when the rest of it is a headword too.
fn unstressed_prefix(inner: &CoreInner, language: &str, lemma: &str, pos: Pos) -> Option<String> {
    if !language_settings(language).verse_prefixes {
        return None;
    }
    let pack = &inner.packs[*inner.lang_to_pack.get(language)?].pack;
    inner
        .prosody
        .stressed_part(
            language,
            lemma,
            pos == Pos::Verb,
            ProsodyOptions::default(),
            |cand| is_non_affix_lemma(&inner.prosody, language, pack, cand),
        )
        .ok()??
        .skipped_prefix
}

fn resolve_word(
    inner: &CoreInner,
    language: &str,
    form: &str,
    entry_id: Option<&str>,
    seen_not_found: &mut BTreeSet<String>,
    not_found_words: &mut Vec<String>,
) -> Option<ResolvedWord> {
    if !inner.lang_to_pack.contains_key(language) {
        return None;
    }
    let clean = form.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '*');
    if clean.is_empty() {
        return None;
    }

    if let Some(id) = entry_id {
        if let Ok(EntryResponse::Found(detail)) = ops::entry(
            inner,
            &EntryRequest {
                id_or_lemma: id.to_owned(),
                language: None,
                with_runes: false,
            },
        ) {
            return Some(resolved_word(inner, language, &detail.lemma, detail.pos));
        }
        record_not_found(clean, seen_not_found, not_found_words);
        return None;
    }

    // 1. Try morphological/pack analysis on the surface form.
    if let Ok(res) = ops::analyse(
        inner,
        &AnalyseRequest {
            form: clean.to_owned(),
            language: Some(language.to_owned()),
        },
    ) && let Some(hit) = res.analyses.first()
        && let Some(eid) = hit.entry_id.as_deref()
        && let Ok(EntryResponse::Found(detail)) = ops::entry(
            inner,
            &EntryRequest {
                id_or_lemma: eid.to_owned(),
                language: None,
                with_runes: false,
            },
        )
    {
        return Some(resolved_word(inner, language, &detail.lemma, detail.pos));
    }

    // 2. Fall back to direct headword lookup.
    if let Ok(EntryResponse::Found(detail)) = ops::entry(
        inner,
        &EntryRequest {
            id_or_lemma: clean.to_owned(),
            language: Some(language.to_owned()),
            with_runes: false,
        },
    ) {
        return Some(resolved_word(inner, language, &detail.lemma, detail.pos));
    }

    record_not_found(clean, seen_not_found, not_found_words);
    None
}

fn record_not_found(word: &str, seen: &mut BTreeSet<String>, out: &mut Vec<String>) {
    let key = word.to_lowercase();
    if seen.insert(key) {
        out.push(word.to_owned());
    }
}

fn sdk_pos_to_verse(pos: Pos) -> WordPos {
    match pos {
        Pos::Noun => WordPos::Noun,
        Pos::Propn => WordPos::ProperNoun,
        Pos::Verb => WordPos::Verb,
        Pos::Adj => WordPos::Adjective,
        Pos::Adv => WordPos::Adverb,
        Pos::Pron | Pos::Det => WordPos::Pronoun,
        Pos::Num => WordPos::Numeral,
        Pos::Adp => WordPos::Preposition,
        Pos::Cconj => WordPos::Conjunction,
        Pos::Part => WordPos::Particle,
        Pos::Intj | Pos::X => WordPos::Other,
    }
}

fn pick_reading(ins: &PackedInscription) -> (&'static str, &str) {
    if let Some(r) = ins.readings.iter().find(|r| r.kind == "fornspr") {
        return ("fornspr", &r.text);
    }
    if let Some(r) = ins.readings.iter().find(|r| r.kind == "fvn") {
        return ("fvn", &r.text);
    }
    ("transliteration", &ins.transliteration)
}

fn split_reading_sections(text: &str) -> Vec<(Option<String>, String)> {
    let trimmed = text.trim();
    if !trimmed.contains('§') {
        return vec![(None, trimmed.to_owned())];
    }
    let mut out = Vec::new();
    let mut cur_label: Option<String> = None;
    let mut cur_buf = String::new();
    for part in trimmed.split('§') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if cur_label.is_none() && !trimmed.starts_with('§') && out.is_empty() && cur_buf.is_empty()
        {
            out.push((None, p.to_owned()));
            continue;
        }
        // Take the leading label token (e.g. "AP", "AQ", "A", "B", "C").
        let split_at = p
            .find(|c: char| c.is_whitespace() || c == '(')
            .unwrap_or(p.len());
        let label = format!("§{}", &p[..split_at]);
        let body = p[split_at..].trim().to_owned();
        if let Some(prev) = cur_label.take() {
            out.push((Some(prev), std::mem::take(&mut cur_buf)));
        }
        cur_label = Some(label);
        cur_buf = body;
    }
    if let Some(prev) = cur_label {
        out.push((Some(prev), cur_buf));
    }
    out
}

fn normalize_section_label(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('§').to_uppercase();
    format!("§{trimmed}")
}

fn has_alternative_readings(
    ins: &PackedInscription,
    sections: &[(Option<String>, String)],
) -> bool {
    if ins.sections.iter().any(|s| s.variant_group.is_some()) {
        return true;
    }
    let labels: Vec<&str> = sections.iter().filter_map(|(l, _)| l.as_deref()).collect();
    // Rundata marks parallel variant readings with trailing P/Q (e.g. §AP and §AQ).
    let mut bases = BTreeSet::new();
    for lbl in labels {
        let body = lbl.trim_start_matches('§');
        if body.len() >= 2 && (body.ends_with('P') || body.ends_with('Q')) {
            let base = &body[..body.len() - 1];
            if !bases.insert(base.to_owned()) {
                return true;
            }
        }
    }
    false
}

fn select_section(
    ins: &PackedInscription,
    sections: &[(Option<String>, String)],
    requested: Option<&str>,
) -> Result<String, WurdaError> {
    if let Some(req_sec) = requested {
        let needle = normalize_section_label(req_sec);
        if let Some((_, body)) = sections.iter().find(|(lbl, _)| {
            lbl.as_deref().map(normalize_section_label).as_deref() == Some(&needle)
        }) {
            return Ok(body.clone());
        }
        let available: Vec<String> = sections.iter().filter_map(|(l, _)| l.clone()).collect();
        return Err(WurdaError::new(
            ErrorCode::InvalidInput,
            format!(
                "section '{req_sec}' not found on '{}'; available sections: {}",
                ins.signum,
                available.join(", ")
            ),
            ErrorDetails {
                field: Some("section".to_owned()),
                candidates: Some(available),
                ..ErrorDetails::default()
            },
        ));
    }

    if has_alternative_readings(ins, sections) {
        let available: Vec<String> = sections.iter().filter_map(|(l, _)| l.clone()).collect();
        return Err(WurdaError::new(
            ErrorCode::InvalidInput,
            format!(
                "inscription '{}' has multiple alternative readings ({}); pass --section to choose one instead of joining them",
                ins.signum,
                available.join(", ")
            ),
            ErrorDetails {
                field: Some("section".to_owned()),
                candidates: Some(available),
                ..ErrorDetails::default()
            },
        ));
    }

    // No alternative variant readings: keep sections joined cleanly without markers.
    Ok(sections
        .iter()
        .map(|(_, body)| body.as_str())
        .collect::<Vec<_>>()
        .join(" "))
}

fn clean_reading_words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter_map(|raw| {
            if raw == "..." || raw == "…" || raw == "·" || raw == "··" || raw == "···" {
                return None;
            }
            let cleaned: String = raw
                .chars()
                .filter(|&c| {
                    !matches!(
                        c,
                        '"' | '\''
                            | '<'
                            | '>'
                            | '['
                            | ']'
                            | '('
                            | ')'
                            | ','
                            | '.'
                            | ':'
                            | ';'
                            | '!'
                            | '?'
                    )
                })
                .collect();
            if cleaned.is_empty() {
                None
            } else {
                Some(cleaned)
            }
        })
        .collect()
}

fn build_suggestions(language: &str, metres: &[MetreResult]) -> Vec<MetreSuggestion> {
    let lang_flag = if language == DEFAULT_LANGUAGE {
        String::new()
    } else {
        format!(" --lang {language}")
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    // Emit suggestions for the native period form first (germanic_long_line).
    let Some(long_line) = metres
        .iter()
        .find(|m| m.metre_id == "germanic_long_line")
        .or_else(|| metres.first())
    else {
        return out;
    };
    for (idx, line) in long_line.lines.iter().enumerate() {
        for rule in &line.rules {
            if rule.status != RuleStatus::Miss {
                continue;
            }
            if rule.rule == "alliteration" {
                let target_head = line.head_stave.clone().or_else(|| {
                    long_line
                        .lines
                        .get(idx + 1)
                        .and_then(|next| next.head_stave.clone())
                });
                let seed_word = line
                    .head_stave
                    .as_ref()
                    .and_then(|_| line.stressed_words.first())
                    .or_else(|| {
                        long_line
                            .lines
                            .get(idx + 1)
                            .and_then(|next| next.stressed_words.first())
                    })
                    .and_then(|&wi| {
                        if line.head_stave.is_some() {
                            line.words.get(wi)
                        } else {
                            long_line
                                .lines
                                .get(idx + 1)
                                .and_then(|next| next.words.get(wi))
                        }
                    })
                    .or_else(|| line.words.first())
                    .cloned();
                if let Some(word) = seed_word {
                    let cmd = format!("wurda alliterate {word}{lang_flag}");
                    if seen.insert((idx, cmd.clone())) {
                        let reason = match &target_head {
                            Some(st) => format!(
                                "Line {} is missing a stave matching '{st}'. Try: {cmd}",
                                idx + 1
                            ),
                            None => format!("Line {} is missing alliteration. Try: {cmd}", idx + 1),
                        };
                        out.push(MetreSuggestion {
                            line_index: idx,
                            stave: target_head,
                            missing_kind: "alliteration".to_owned(),
                            word: Some(word),
                            command: cmd,
                            reason,
                        });
                    }
                }
            } else if rule.rule == "rhyme"
                && let Some(word) = line.words.last().cloned()
            {
                let cmd = format!("wurda rhyme {word}{lang_flag}");
                if seen.insert((idx, cmd.clone())) {
                    out.push(MetreSuggestion {
                        line_index: idx,
                        stave: None,
                        missing_kind: "rhyme".to_owned(),
                        word: Some(word),
                        command: cmd.clone(),
                        reason: format!("Line {} is missing internal rhyme. Try: {cmd}", idx + 1),
                    });
                }
            }
        }
    }
    out
}

fn map_metre_summary(m: MetreSummary) -> MetreListItem {
    MetreListItem {
        id: m.id,
        name: m.name,
        description: m.description,
        period: m.period,
        native_languages: m.native_languages,
        stanza_lines: m.stanza_lines,
        sources: m.sources,
    }
}

fn map_metre_result(m: MetreResult) -> MetreCheckItem {
    MetreCheckItem {
        metre_id: m.metre_id,
        metre_name: m.metre_name,
        usage: match m.usage {
            UsageLabel::PeriodForm => MetreUsage::PeriodForm,
            UsageLabel::ModernUse => MetreUsage::ModernUse,
        },
        usage_note: m.usage_note,
        verdict: match m.verdict {
            Verdict::Fits => MetreVerdict::Fits,
            Verdict::Close => MetreVerdict::Close,
            Verdict::DoesNotFit => MetreVerdict::DoesNotFit,
            Verdict::CannotTell => MetreVerdict::CannotTell,
        },
        fragment: m.fragment,
        division: match m.division {
            DivisionMode::Given => MetreDivision::Given,
            DivisionMode::ChosenByWurda => MetreDivision::ChosenByWurda,
        },
        equally_good_divisions: m.equally_good_divisions,
        assumptions: m.assumptions.into_iter().map(map_assumption).collect(),
        lines: m.lines.into_iter().map(map_line).collect(),
    }
}

fn map_assumption(a: Assumption) -> MetreAssumption {
    MetreAssumption {
        line_index: a.line_index,
        code: a.code,
        detail: a.detail,
    }
}

fn map_line(l: LineAnalysis) -> MetreLine {
    MetreLine {
        index: l.index,
        role: match l.role {
            LineRole::OnVerse => MetreLineRole::OnVerse,
            LineRole::OffVerse => MetreLineRole::OffVerse,
            LineRole::FullLine => MetreLineRole::FullLine,
        },
        words: l.words,
        raw_syllables: l.raw_syllables,
        resolved_syllables: l.resolved_syllables,
        stressed_words: l.stressed_words,
        staves: l.staves.into_iter().map(map_stave).collect(),
        head_stave: l.head_stave,
        rhymes: l.rhymes.into_iter().map(map_rhyme).collect(),
        rules: l.rules.into_iter().map(map_rule).collect(),
    }
}

fn map_stave(s: StaveOccurrence) -> MetreStave {
    MetreStave {
        word_index: s.word_index,
        word: s.word,
        stave: s.stave,
        is_head_stave: s.is_head_stave,
        promoted: s.promoted,
    }
}

fn map_rhyme(r: RhymePair) -> MetreRhyme {
    MetreRhyme {
        kind: match r.kind {
            RhymeKind::Full => RhymeKindInfo::Full,
            RhymeKind::Half => RhymeKindInfo::Half,
        },
        first_word_index: r.first_word_index,
        first_word: r.first_word,
        first_syllable: r.first_syllable,
        first_segment: r.first_segment,
        second_word_index: r.second_word_index,
        second_word: r.second_word,
        second_syllable: r.second_syllable,
        second_segment: r.second_segment,
        second_is_penultimate: r.second_is_penultimate,
        used_vowel_equivalence: r.used_vowel_equivalence,
    }
}

fn map_rule(r: RuleOutcome) -> MetreRuleOutcome {
    MetreRuleOutcome {
        rule: r.rule,
        status: match r.status {
            RuleStatus::Pass => MetreRuleStatus::Pass,
            RuleStatus::Miss => MetreRuleStatus::Miss,
            RuleStatus::Unknown => MetreRuleStatus::Unknown,
        },
        reason_code: r.reason_code,
        detail: r.detail,
        source: r.source,
    }
}
