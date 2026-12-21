//! Implementations of `Core::build_name` and `Core::name_elements`.

use std::collections::BTreeSet;

use wurda_alphabet::WriteRequest as AlphaWriteRequest;
use wurda_lexicon::{
    EntryView, Gender as LexGender, NameElementsData, NameEvidence, Pack, Pos as LexPos,
    SearchMode as LexSearchMode, SearchQuery, fold_term,
};
use wurda_morphology::{
    FirstElement as MorphFirstElement, Gender as MorphGender, NameRequest as MorphNameRequest,
    PartOfSpeech as MorphPos, PartOrigin as MorphPartOrigin, SecondElement as MorphSecondElement,
};

use crate::core::{CoreInner, default_pairing, default_pairing_for_language, map_pairing_ref};
use crate::errors::{ErrorCode, ErrorDetails, ErrorSpan, WurdaError};
use crate::inscriptions::PackedInscription;
use crate::labels::{InscriptionRef, Label, LabelKind};
use crate::limits::{
    DEFAULT_LANGUAGE, DEFAULT_PAIRING, DEFAULT_SCRIPT, MAX_ID_OR_LEMMA_CHARS, check_max_chars,
    is_entry_id, require_non_empty,
};
use crate::ops::{target_pack_indices, view_meta};
use crate::rundata_fmt::{format_compact_find_place, format_dating_en};
use crate::types::{
    AttestedNameCitation, Gender, InscriptionFindPlace, NameElementListItem, NameElementPartInfo,
    NameElementsResponse, NameEvidenceInfo, NameLabelKind, NamePartOrigin, NameRequest,
    NameResponse, NameRunesInfo, NameSecondElementListItem, NameWarningInfo, ParadigmForm,
    ParadigmRow, TraceStepInfo, WarningInfo,
};

fn normalize_element_input(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('*')
        .trim_matches('-')
        .trim()
        .to_lowercase()
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(s.len());
    for ch in first.to_uppercase() {
        out.push(ch);
    }
    out.push_str(chars.as_str());
    out
}

fn gloss_preview(view: &EntryView) -> String {
    view.record()
        .senses
        .first()
        .and_then(|s| s.glosses.first())
        .and_then(|g| view.pack().string(g.text))
        .unwrap_or_default()
}

fn lex_pos_to_morph(pos: LexPos) -> Option<MorphPos> {
    match pos {
        LexPos::Noun => Some(MorphPos::Noun),
        LexPos::Adj => Some(MorphPos::Adj),
        _ => None,
    }
}

fn lex_pos_label(pos: LexPos) -> &'static str {
    match pos {
        LexPos::Noun => "noun",
        LexPos::Propn => "proper noun",
        LexPos::Verb => "verb",
        LexPos::Adj => "adjective",
        LexPos::Adv => "adverb",
        LexPos::Pron => "pronoun",
        LexPos::Det => "determiner",
        LexPos::Num => "numeral",
        LexPos::Adp => "adposition",
        LexPos::Cconj => "conjunction",
        LexPos::Part => "particle",
        LexPos::Intj => "interjection",
        LexPos::X => "other/affix",
    }
}

fn lex_gender_to_morph(g: LexGender) -> MorphGender {
    match g {
        LexGender::Masc => MorphGender::Masc,
        LexGender::Fem => MorphGender::Fem,
        LexGender::Neut => MorphGender::Neut,
    }
}

fn morph_gender_to_sdk(g: MorphGender) -> Gender {
    match g {
        MorphGender::Masc => Gender::Masc,
        MorphGender::Fem => Gender::Fem,
        MorphGender::Neut => Gender::Neut,
    }
}

fn class_stem_label(class_id: &str, example_ending: &str) -> String {
    let stem_kind = match class_id {
        "noun.a.m" | "noun.a.n" | "adj.a" => "a-stem",
        "noun.ja.m" | "noun.ja.n" | "adj.ja" => "ja-stem",
        "noun.o.f" | "adj.o" => "ō-stem",
        "noun.jo.f" => "jō-stem",
        "noun.i.m" | "noun.i.f" | "noun.i.n" | "adj.i" => "i-stem",
        "noun.u.m" | "noun.u.f" | "noun.u.n" | "adj.u" => "u-stem",
        "noun.an.m" | "noun.an.n" | "adj.n" => "an-stem",
        "noun.on.f" => "ōn-stem",
        "noun.in.f" | "adj.in" => "īn-stem",
        "noun.z.n" => "z-stem",
        "noun.root.s" => "root noun",
        other => other,
    };
    format!(
        "{stem_kind} (like *{})",
        example_ending.trim_start_matches('-')
    )
}

fn map_evidence(inner: &CoreInner, evs: &[NameEvidence]) -> Vec<NameEvidenceInfo> {
    evs.iter()
        .map(|ev| match ev {
            NameEvidence::Entry { entry_id } => NameEvidenceInfo::Entry {
                entry_id: entry_id.clone(),
            },
            NameEvidence::Inscription {
                inscription,
                token_index,
            } => NameEvidenceInfo::Inscription {
                inscription_id: inscription.clone(),
                signum: inner
                    .inscriptions
                    .as_ref()
                    .and_then(|ip| ip.find(inscription))
                    .map(|ins| ins.signum.clone()),
                token_index: *token_index,
            },
        })
        .collect()
}

fn ambiguous_error(field: &str, query: &str, mut candidates: Vec<String>) -> WurdaError {
    candidates.sort();
    candidates.dedup();
    let list = candidates.join(", ");
    WurdaError::new(
        ErrorCode::InvalidInput,
        format!("ambiguous {field} element '{query}'; choose one entry ID: {list}"),
        ErrorDetails {
            field: Some(field.to_owned()),
            candidates: Some(candidates),
            ..ErrorDetails::default()
        },
    )
}

fn find_pack_with_name_elements<'a>(
    inner: &'a CoreInner,
    language: Option<&str>,
) -> Result<(&'a Pack, &'a NameElementsData, String), WurdaError> {
    let target_lang = language.unwrap_or(DEFAULT_LANGUAGE);
    let pack_indices = target_pack_indices(inner, Some(target_lang))?;
    let pack = &inner.packs[pack_indices[0]].pack;
    let Some(data) = pack.name_elements_data() else {
        return Err(WurdaError::not_available(
            "name_elements (requires lexicon pack format 2.1 with NAME_ELEMENTS section)",
            "format 2.1",
        ));
    };
    Ok((pack, data, target_lang.to_owned()))
}

fn find_lexicon_entries_by_lemma(pack: &Pack, query_norm: &str) -> Vec<EntryView> {
    let folded = fold_term(query_norm);
    let Ok(res) = pack.search(&SearchQuery {
        text: query_norm,
        language: None,
        mode: LexSearchMode::Headword,
        limit: 50,
        typos: false,
    }) else {
        return Vec::new();
    };
    let mut exact = Vec::new();
    let mut folded_hits = Vec::new();
    let mut seen = BTreeSet::new();
    for hit in res.hits {
        if !seen.insert(hit.entry.id.clone()) {
            continue;
        }
        if let Some(view) = pack.entry(&hit.entry.id) {
            let lem_low = view.lemma().trim_start_matches('*').to_lowercase();
            if lem_low == query_norm {
                exact.push(view);
            } else if fold_term(&lem_low) == folded {
                folded_hits.push(view);
            }
        }
    }
    if !exact.is_empty() {
        exact.sort_by(|a, b| a.id().cmp(b.id()));
        exact
    } else {
        folded_hits.sort_by(|a, b| a.id().cmp(b.id()));
        folded_hits
    }
}

fn resolve_first_entry(
    pack: &Pack,
    data: &NameElementsData,
    raw_input: &str,
) -> Result<(EntryView, Option<usize>), WurdaError> {
    let trimmed = require_non_empty("first", raw_input)?;
    check_max_chars("first", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    let norm = normalize_element_input(trimmed);
    if norm.is_empty() {
        return Err(WurdaError::invalid_input(
            Some("first"),
            "first element must not be empty",
        ));
    }

    let first_idx_by_id = |eid: &str| data.first_elements.iter().position(|el| el.entry_id == eid);

    // 1. Exact stable entry ID
    if is_entry_id(trimmed) {
        let view = pack
            .lookup(trimmed)
            .map_err(|e| WurdaError::from_pack_error(e, Some(trimmed)))?;
        let fi = first_idx_by_id(view.id());
        return Ok((view, fi));
    }

    // 2. Lemma alias (e.g. sigiz -> gem-pro/segaz-1)
    if let Some(alias) = data
        .lemma_aliases
        .iter()
        .find(|a| a.alias.to_lowercase() == norm || fold_term(&a.alias) == fold_term(&norm))
        && let Some(view) = pack.entry(&alias.target_entry_id)
    {
        let fi = first_idx_by_id(view.id());
        return Ok((view, fi));
    }

    // 3. Exact or folded lexicon headword lemma
    let candidates = find_lexicon_entries_by_lemma(pack, &norm);
    match candidates.len() {
        1 => {
            let view = candidates.into_iter().next().expect("one candidate");
            let fi = first_idx_by_id(view.id());
            return Ok((view, fi));
        }
        n if n > 1 => {
            let ids: Vec<String> = candidates.iter().map(|v| v.id().to_owned()).collect();
            return Err(ambiguous_error("first", trimmed, ids));
        }
        _ => {}
    }

    // 4. Bare attested compounding form (e.g. hlewa -> gem-pro/hlewaz-1)
    let mut form_matches: Vec<usize> = data
        .first_elements
        .iter()
        .enumerate()
        .filter(|(_, el)| {
            el.forms
                .iter()
                .any(|f| f.form.to_lowercase() == norm || fold_term(&f.form) == fold_term(&norm))
        })
        .map(|(i, _)| i)
        .collect();
    form_matches.sort_unstable();
    form_matches.dedup();
    match form_matches.len() {
        1 => {
            let fi = form_matches[0];
            let eid = &data.first_elements[fi].entry_id;
            let view = pack.entry(eid).ok_or_else(|| WurdaError::not_found(eid))?;
            Ok((view, Some(fi)))
        }
        n if n > 1 => {
            let ids = form_matches
                .into_iter()
                .map(|i| data.first_elements[i].entry_id.clone())
                .collect();
            Err(ambiguous_error("first", trimmed, ids))
        }
        _ => Err(WurdaError::new(
            ErrorCode::NotFound,
            format!("first element '{trimmed}' not found in lexicon or attested name elements"),
            ErrorDetails {
                field: Some("first".to_owned()),
                id: Some(trimmed.to_owned()),
                ..ErrorDetails::default()
            },
        )),
    }
}

fn resolve_second_index(data: &NameElementsData, raw_input: &str) -> Result<usize, WurdaError> {
    let trimmed = require_non_empty("second", raw_input)?;
    check_max_chars("second", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    let norm = normalize_element_input(trimmed);
    if norm.is_empty() {
        return Err(WurdaError::invalid_input(
            Some("second"),
            "second element must not be empty",
        ));
    }

    // 1. Exact stable entry ID
    if is_entry_id(trimmed) {
        if let Some(pos) = data
            .second_elements
            .iter()
            .position(|el| el.entry_id == trimmed)
        {
            return Ok(pos);
        }
        return Err(WurdaError::invalid_input(
            Some("second"),
            format!(
                "'{trimmed}' is not in the attested second-element list; run `wurda name --elements` to list valid endings"
            ),
        ));
    }

    // 2. Exact NFC lemma
    let exact_lemma: Vec<usize> = data
        .second_elements
        .iter()
        .enumerate()
        .filter(|(_, el)| el.lemma.to_lowercase() == norm)
        .map(|(i, _)| i)
        .collect();
    if exact_lemma.len() == 1 {
        return Ok(exact_lemma[0]);
    }
    if exact_lemma.len() > 1 {
        let ids = exact_lemma
            .into_iter()
            .map(|i| data.second_elements[i].entry_id.clone())
            .collect();
        return Err(ambiguous_error("second", trimmed, ids));
    }

    // 3. Exact NFC ending_form
    let exact_ending: Vec<usize> = data
        .second_elements
        .iter()
        .enumerate()
        .filter(|(_, el)| el.ending_form.to_lowercase() == norm)
        .map(|(i, _)| i)
        .collect();
    if exact_ending.len() == 1 {
        return Ok(exact_ending[0]);
    }
    if exact_ending.len() > 1 {
        let ids = exact_ending
            .into_iter()
            .map(|i| data.second_elements[i].entry_id.clone())
            .collect();
        return Err(ambiguous_error("second", trimmed, ids));
    }

    // 4. Folded lemma
    let folded = fold_term(&norm);
    let folded_lemma: Vec<usize> = data
        .second_elements
        .iter()
        .enumerate()
        .filter(|(_, el)| fold_term(&el.lemma.to_lowercase()) == folded)
        .map(|(i, _)| i)
        .collect();
    if folded_lemma.len() == 1 {
        return Ok(folded_lemma[0]);
    }
    if folded_lemma.len() > 1 {
        let ids = folded_lemma
            .into_iter()
            .map(|i| data.second_elements[i].entry_id.clone())
            .collect();
        return Err(ambiguous_error("second", trimmed, ids));
    }

    // 5. Folded ending_form
    let folded_ending: Vec<usize> = data
        .second_elements
        .iter()
        .enumerate()
        .filter(|(_, el)| fold_term(&el.ending_form.to_lowercase()) == folded)
        .map(|(i, _)| i)
        .collect();
    if folded_ending.len() == 1 {
        return Ok(folded_ending[0]);
    }
    if folded_ending.len() > 1 {
        let ids = folded_ending
            .into_iter()
            .map(|i| data.second_elements[i].entry_id.clone())
            .collect();
        return Err(ambiguous_error("second", trimmed, ids));
    }

    Err(WurdaError::invalid_input(
        Some("second"),
        format!(
            "'{trimmed}' is not in the attested second-element list; run `wurda name --elements` to list valid endings"
        ),
    ))
}

fn format_object_short(ins: &PackedInscription) -> Option<String> {
    let mat = ins
        .object
        .material_en
        .as_deref()
        .or(ins.object.material.as_deref());
    let obj_type = ins
        .object
        .object_type_en
        .as_deref()
        .or(ins.object.object_type.as_deref());
    match (mat, obj_type) {
        (Some(m), Some(t)) => {
            if t.to_lowercase().contains(&m.to_lowercase()) {
                Some(t.to_owned())
            } else {
                Some(format!("{m} {t}"))
            }
        }
        (Some(m), None) => Some(m.to_owned()),
        (None, Some(t)) => Some(t.to_owned()),
        (None, None) => None,
    }
}

fn format_place_short(signum: &str, ins: &PackedInscription) -> Option<String> {
    let fp = InscriptionFindPlace {
        place: ins.object.find_place.place.clone(),
        parish: ins.object.find_place.parish.clone(),
        district: ins.object.find_place.district.clone(),
        municipality: ins.object.find_place.municipality.clone(),
        country: ins.object.find_place.country.clone(),
    };
    format_compact_find_place(signum, &fp)
        .or_else(|| ins.object.find_place.parish.clone())
        .or_else(|| ins.object.find_place.municipality.clone())
}

fn find_known_wiktionary_entry(pack: &Pack, nominative: &str) -> Option<String> {
    let folded = fold_term(nominative);
    let res = pack
        .search(&SearchQuery {
            text: nominative,
            language: None,
            mode: LexSearchMode::Headword,
            limit: 20,
            typos: false,
        })
        .ok()?;
    let mut ids: Vec<String> = res
        .hits
        .into_iter()
        .filter(|h| h.entry.pos == LexPos::Propn && fold_term(&h.entry.lemma) == folded)
        .map(|h| h.entry.id)
        .collect();
    ids.sort();
    ids.into_iter().next()
}

pub(crate) fn build_name(inner: &CoreInner, req: &NameRequest) -> Result<NameResponse, WurdaError> {
    let (pack, data, language) = find_pack_with_name_elements(inner, req.language.as_deref())?;

    let (first_view, first_elem_idx) = resolve_first_entry(pack, data, &req.first)?;
    let second_elem_idx = resolve_second_index(data, &req.second)?;
    let second_el = &data.second_elements[second_elem_idx];
    let second_view = pack
        .entry(&second_el.entry_id)
        .ok_or_else(|| WurdaError::not_found(&second_el.entry_id))?;

    let first_pos_lex = first_view.record().pos;
    let (_, first_class) = view_meta(&first_view);
    let first_norm_input = normalize_element_input(&req.first);
    let selected_first_form_idx = first_elem_idx.map(|idx| {
        let forms = &data.first_elements[idx].forms;
        forms
            .iter()
            .position(|f| {
                f.form.to_lowercase() == first_norm_input
                    || fold_term(&f.form) == fold_term(&first_norm_input)
            })
            .unwrap_or(0)
    });
    let attested_stem = first_elem_idx.and_then(|idx| {
        selected_first_form_idx
            .and_then(|fi| data.first_elements[idx].forms.get(fi))
            .map(|f| f.form.as_str())
    });

    // For unattested (guessed) first elements, only nouns and adjectives are allowed.
    let first_morph_pos = if attested_stem.is_some() {
        lex_pos_to_morph(first_pos_lex).unwrap_or(MorphPos::Noun)
    } else {
        match lex_pos_to_morph(first_pos_lex) {
            Some(mp) => mp,
            None => {
                return Err(WurdaError::invalid_input(
                    Some("first"),
                    format!(
                        "only nouns and adjectives can be used as guessed first elements; '*{}' is a {}",
                        first_view.lemma(),
                        lex_pos_label(first_pos_lex)
                    ),
                ));
            }
        }
    };

    let (fem_lemma, fem_class) = match &second_el.female_ending {
        Some(fe) => (Some(fe.ending_form.as_str()), Some(fe.class.as_str())),
        None => (None, None),
    };

    let morph_req = MorphNameRequest {
        language: &language,
        first: MorphFirstElement {
            lemma: first_view.lemma(),
            pos: first_morph_pos,
            class: first_class.as_deref(),
            attested_stem,
        },
        second: MorphSecondElement {
            lemma: &second_el.ending_form,
            class: &second_el.class,
            gender: lex_gender_to_morph(second_el.gender),
            attested_female_lemma: fem_lemma,
            attested_female_class: fem_class,
        },
        female: req.female,
    };

    let built = inner.morphology.compound_name(&morph_req)?;

    let first_origin = match built.first_origin {
        MorphPartOrigin::Attested => NamePartOrigin::Attested,
        MorphPartOrigin::Rule {
            rule_id,
            weak_evidence,
        } => NamePartOrigin::Rule {
            rule_id,
            weak_evidence,
        },
    };
    let second_origin = match built.second_origin {
        MorphPartOrigin::Attested => NamePartOrigin::Attested,
        MorphPartOrigin::Rule {
            rule_id,
            weak_evidence,
        } => NamePartOrigin::Rule {
            rule_id,
            weak_evidence,
        },
    };

    // Match accepted inscription attestations (keep for inherently feminine endings under --female).
    let mut inscriptions = Vec::new();
    let mut wiktionary_entry_id = None;
    if !req.female || second_el.gender == LexGender::Fem {
        for att in &data.attested_names {
            if att.first_entry_id == first_view.id() && att.second_entry_id == second_el.entry_id {
                if wiktionary_entry_id.is_none() {
                    wiktionary_entry_id = att.wiktionary_entry_id.clone();
                }
                let packed_ins = inner
                    .inscriptions
                    .as_ref()
                    .and_then(|ip| ip.find(&att.inscription_id));
                let tok = packed_ins
                    .and_then(|ins| ins.tokens.iter().find(|t| t.index == att.token_index));
                let carved_form = tok
                    .and_then(|t| t.normalised.clone())
                    .unwrap_or_else(|| att.agreed_form.clone());
                let carved_runes = inner
                    .alphabet
                    .from_transliteration(DEFAULT_SCRIPT, &carved_form)
                    .ok()
                    .unwrap_or_else(|| att.wiktionary_runic.clone());
                let signum = packed_ins
                    .map(|ins| ins.signum.clone())
                    .unwrap_or_else(|| att.inscription_id.to_uppercase());
                let object = packed_ins.and_then(format_object_short);
                let find_place = packed_ins.and_then(|ins| format_place_short(&signum, ins));
                let dating = packed_ins.map(|ins| format_dating_en(&ins.dating.text));
                inscriptions.push(AttestedNameCitation {
                    inscription_id: att.inscription_id.clone(),
                    signum,
                    token_index: att.token_index,
                    object,
                    find_place,
                    dating,
                    carved_form,
                    carved_runes,
                    wiktionary_runic: att.wiktionary_runic.clone(),
                    wiktionary_entry_id: att.wiktionary_entry_id.clone(),
                });
            }
        }
    }

    if wiktionary_entry_id.is_none() {
        wiktionary_entry_id = find_known_wiktionary_entry(pack, &built.nominative);
    }

    let is_guessed = matches!(first_origin, NamePartOrigin::Rule { .. })
        || matches!(second_origin, NamePartOrigin::Rule { .. });
    let label = if is_guessed {
        NameLabelKind::Guessed
    } else if !inscriptions.is_empty() {
        NameLabelKind::Attested
    } else if wiktionary_entry_id.is_some() {
        NameLabelKind::Known
    } else {
        NameLabelKind::New
    };

    let carved_form = inscriptions.first().map(|c| c.carved_form.clone());
    let carved_runes = inscriptions.first().map(|c| c.carved_runes.clone());
    let inscriptions_attribution = if !inscriptions.is_empty() {
        inner
            .inscriptions
            .as_ref()
            .map(|ip| ip.meta().source.attribution.clone())
    } else {
        None
    };

    let pairing_id = match req.pairing.as_deref() {
        Some(p) => p,
        None => default_pairing_for_language(&inner.alphabet, &language)
            .or_else(|| default_pairing(&inner.alphabet))
            .unwrap_or(DEFAULT_PAIRING),
    };
    let rendered = inner.alphabet.write(&AlphaWriteRequest {
        text: &built.nominative,
        pairing: pairing_id,
        separator: None,
        direction: None,
        max_alternatives: 0,
        trace: true,
    })?;
    let runes = NameRunesInfo {
        text: rendered.text,
        transliteration: rendered.transliteration,
        pairing: map_pairing_ref(&rendered.pairing),
        rule_pack_version: rendered.rule_pack_version,
        trace: rendered
            .trace
            .into_iter()
            .map(|t| TraceStepInfo {
                stage: t.stage.into(),
                rule: t.rule,
                note: t.note,
                before: t.before,
                after: t.after,
                span: ErrorSpan {
                    start: t.span.start,
                    end: t.span.end,
                },
            })
            .collect(),
        warnings: rendered
            .warnings
            .into_iter()
            .map(|w| WarningInfo {
                kind: w.kind.into(),
                message: w.message,
                subject: w.subject,
                span: w.span.map(|s| ErrorSpan {
                    start: s.start,
                    end: s.end,
                }),
            })
            .collect(),
    };

    let first_evidence = first_elem_idx
        .and_then(|idx| {
            selected_first_form_idx
                .and_then(|fi| data.first_elements[idx].forms.get(fi))
                .map(|f| map_evidence(inner, &f.evidence))
        })
        .unwrap_or_default();
    let mut first_stem_variants = built.first_stem_variants;
    if let Some(idx) = first_elem_idx {
        let sel = selected_first_form_idx.unwrap_or(0);
        for (fi, form) in data.first_elements[idx].forms.iter().enumerate() {
            if fi != sel
                && form.form != built.first_stem
                && !first_stem_variants.contains(&form.form)
            {
                first_stem_variants.push(form.form.clone());
            }
        }
    }
    let second_evidence = map_evidence(inner, &second_el.evidence);

    let checked_against = inner
        .inscriptions
        .as_ref()
        .map(|ip| ip.meta().data_version.clone());
    let paradigm = built
        .paradigm
        .rows
        .into_iter()
        .map(|row| ParadigmRow {
            slot: row.slot.to_string(),
            forms: row
                .forms
                .into_iter()
                .map(|f| {
                    let f_low = f.text.to_lowercase();
                    let matching_refs: Vec<InscriptionRef> = inscriptions
                        .iter()
                        .filter(|c| c.carved_form.to_lowercase() == f_low)
                        .map(|c| InscriptionRef {
                            id: c.inscription_id.clone(),
                            reading_id: None,
                        })
                        .collect();
                    let form_label = if !matching_refs.is_empty() {
                        Label {
                            kind: LabelKind::Attested,
                            inscriptions: matching_refs,
                            checked_against: checked_against.clone(),
                        }
                    } else {
                        Label {
                            kind: LabelKind::Reconstructed,
                            inscriptions: Vec::new(),
                            checked_against: checked_against.clone(),
                        }
                    };
                    ParadigmForm {
                        form: f.text,
                        origin: crate::types::FormOrigin::Generated,
                        rune_keys: Vec::new(),
                        label: form_label,
                    }
                })
                .collect(),
        })
        .collect();

    let warnings = built
        .warnings
        .into_iter()
        .map(|w| NameWarningInfo {
            part: w.part,
            rule_id: w.rule_id,
            message: w.message,
        })
        .collect();

    let class_label = class_stem_label(&built.class, &built.second_lemma);
    let display_name = capitalize_first(&built.nominative);

    Ok(NameResponse {
        name: display_name,
        nominative: built.nominative,
        language,
        class: built.class,
        class_label,
        gender: morph_gender_to_sdk(built.gender),
        label,
        wiktionary_entry_id,
        inscriptions,
        carved_form,
        carved_runes,
        first: NameElementPartInfo {
            entry_id: first_view.id().to_owned(),
            lemma: first_view.lemma().to_owned(),
            form: built.first_stem,
            variants: first_stem_variants,
            gloss_preview: gloss_preview(&first_view),
            origin: first_origin,
            evidence: first_evidence,
        },
        second: NameElementPartInfo {
            entry_id: second_el.entry_id.clone(),
            lemma: second_el.lemma.clone(),
            form: built.second_lemma,
            variants: Vec::new(),
            gloss_preview: gloss_preview(&second_view),
            origin: second_origin,
            evidence: second_evidence,
        },
        warnings,
        runes,
        paradigm,
        inscriptions_attribution,
    })
}

pub(crate) fn name_elements(
    inner: &CoreInner,
    language: Option<&str>,
) -> Result<NameElementsResponse, WurdaError> {
    let (pack, data, lang) = find_pack_with_name_elements(inner, language)?;

    let mut first_elements: Vec<NameElementListItem> = data
        .first_elements
        .iter()
        .map(|el| {
            let gloss = pack
                .entry(&el.entry_id)
                .map(|v| gloss_preview(&v))
                .unwrap_or_default();
            let forms: Vec<String> = el.forms.iter().map(|f| f.form.clone()).collect();
            let all_ev: Vec<NameEvidence> = el
                .forms
                .iter()
                .flat_map(|f| f.evidence.iter().cloned())
                .collect();
            NameElementListItem {
                entry_id: el.entry_id.clone(),
                lemma: el.lemma.clone(),
                forms,
                gloss_preview: gloss,
                evidence: map_evidence(inner, &all_ev),
            }
        })
        .collect();
    first_elements.sort_by(|a, b| {
        fold_term(&a.lemma)
            .cmp(&fold_term(&b.lemma))
            .then_with(|| a.entry_id.cmp(&b.entry_id))
    });

    let mut second_elements: Vec<NameSecondElementListItem> = data
        .second_elements
        .iter()
        .map(|el| {
            let gloss = pack
                .entry(&el.entry_id)
                .map(|v| gloss_preview(&v))
                .unwrap_or_default();
            NameSecondElementListItem {
                entry_id: el.entry_id.clone(),
                lemma: el.lemma.clone(),
                ending_form: el.ending_form.clone(),
                class: el.class.clone(),
                gender: el.gender.into(),
                female_ending: el.female_ending.as_ref().map(|fe| fe.ending_form.clone()),
                gloss_preview: gloss,
                evidence: map_evidence(inner, &el.evidence),
            }
        })
        .collect();
    second_elements.sort_by(|a, b| {
        fold_term(&a.ending_form)
            .cmp(&fold_term(&b.ending_form))
            .then_with(|| a.entry_id.cmp(&b.entry_id))
    });

    let has_ins_ev = first_elements
        .iter()
        .flat_map(|e| e.evidence.iter())
        .chain(second_elements.iter().flat_map(|e| e.evidence.iter()))
        .any(|ev| matches!(ev, NameEvidenceInfo::Inscription { .. }));
    let inscriptions_attribution = if has_ins_ev {
        inner
            .inscriptions
            .as_ref()
            .map(|ip| ip.meta().source.attribution.clone())
    } else {
        None
    };

    Ok(NameElementsResponse {
        language: lang,
        dump_date: data.dump_date.clone(),
        inscriptions_release: data.inscriptions_release.clone(),
        first_elements,
        second_elements,
        inscriptions_attribution,
    })
}
