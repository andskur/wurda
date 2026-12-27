//! Implementations of all `Core` query, morphology, and runic operations.

use std::collections::{BTreeMap, BTreeSet};

use wurda_alphabet::{
    CandidateSource, HitKind as AlphaHitKind, ReadRequest as AlphaReadRequest, Rendering,
    WriteRequest as AlphaWriteRequest,
};
use wurda_lexicon::{
    EntryMetaRecord, EntryRef, EntryView, Gender as LexGender, HitKind as LexHitKind,
    MatchKind as LexMatchKind, OverrideKind as LexOverrideKind, Pack, PackError, Pos as LexPos,
    ResolvedSource as LexSource, RuneKeyRef, SearchMode as LexSearchMode, SearchQuery, SectionKind,
    TextFormsSection, fold_term, madr_compound_lemma_candidates, madr_compound_overrides,
};
use wurda_morphology::{
    AnalyseRequest as MorphAnalyseRequest, GenerateRequest as MorphGenerateRequest, MAX_ANALYSES,
    Origin as MorphOrigin, Override as MorphOverride, PrincipalParts, Row as MorphRow, tags,
};

use crate::adapter::PackLexiconAdapter;
use crate::core::{
    CoreInner, default_pairing, default_pairing_for_language, default_script, map_basis,
    map_inscription_source, map_pairing_ref,
};
use crate::errors::{ErrorCode, ErrorDetails, ErrorSpan, WurdaError};
use crate::inscriptions::{PackedInscription, PackedLinkSource, PackedToken, PackedTokenLink};
use crate::labels::{InscriptionRef, Label, LabelKind};
use crate::languages::{language_settings, with_pack_letters};
use crate::limits::{
    DEFAULT_LANGUAGE, DEFAULT_PAIRING, DEFAULT_SCRIPT, DEFAULT_SEARCH_LIMIT, MAX_ALTERNATIVES,
    MAX_ANALYSE_CHARS, MAX_ID_OR_LEMMA_CHARS, MAX_SEARCH_LIMIT, MAX_SEARCH_QUERY_CHARS,
    MAX_TRANSLIT_CHARS, check_max_chars, check_read_limits, check_write_text_limits, is_entry_id,
    require_non_empty,
};
use crate::regional;
use crate::text_ops::{
    expand_typed_letters, label_with_text, latin_query, occurrence, text_source,
};
use crate::types::{
    AlternativeInfo, AnalyseRequest, AnalyseResponse, AnalysisHit, AnalysisSource, Attestation,
    AttestationContext, AttestationKind, AttestationSource, AttestsDetailResponse, AttestsQuery,
    AttestsResponse, CandidateSourceKind, CarvedOnSample, CarvedOnSummary, CarvedSpellingCount,
    ComputedSpelling, Coordinates, CrossLinkDirection, CrossLinkInfo, DamageSpan, EntryDetail,
    EntryDetailWithContext, EntryEtymologySummary, EntryGloss, EntryRequest, EntryResponse,
    EntryResponseWithContext, EntrySense, EntrySummary, EtymologyLinkInfo, EtymologyResponse,
    EtymologyStepInfo, FormOrigin, Gender, GlyphInfo, InscriptionDatingInfo, InscriptionDetail,
    InscriptionDetailWithSpans, InscriptionFindPlace, InscriptionLineInfo, InscriptionObjectInfo,
    InscriptionReadingInfo, InscriptionSectionInfo, InscriptionSummary, InscriptionTokenInfo,
    InscriptionTokenLinkInfo, InscriptionTokenWithSpan, InscriptionsListResponse, ParadigmForm,
    ParadigmResponse, ParadigmRow, Pos, ReadCandidate, ReadRequest, ReadResponse, ReadWord,
    RuleToggleInfo, RunicSpellingInfo, SearchHit, SearchMatchKind, SearchMode, SearchRequest,
    SearchResponse, TraceStepInfo, TranslitRequest, TranslitResponse, VariantRendering,
    WarningInfo, WriteRequest, WriteResponse,
};

pub(crate) fn search(inner: &CoreInner, req: &SearchRequest) -> Result<SearchResponse, WurdaError> {
    if req.limit > MAX_SEARCH_LIMIT {
        return Err(WurdaError::input_too_long(
            "limit",
            usize::from(MAX_SEARCH_LIMIT),
        ));
    }
    let effective_limit = if req.limit == 0 {
        DEFAULT_SEARCH_LIMIT
    } else {
        req.limit
    };

    let pack_indices = target_pack_indices(inner, req.language.as_deref())?;
    let latin = latin_query(inner, req.language.as_deref(), req.query.trim());
    let trimmed = latin.as_ref();

    if req.attested_only {
        if !trimmed.is_empty() {
            check_max_chars("query", trimmed, MAX_SEARCH_QUERY_CHARS)?;
        }
        if inner.inscriptions.is_empty() {
            return Ok(SearchResponse {
                hits: Vec::new(),
                truncated: false,
            });
        }
        if trimmed.is_empty() {
            let mut hits = Vec::new();
            let mut all_ids = BTreeSet::new();
            for ip in &inner.inscriptions {
                for entry_id in ip.attested_entry_ids() {
                    all_ids.insert(entry_id);
                }
            }
            for entry_id in all_ids {
                for &idx in &pack_indices {
                    let pack = &inner.packs[idx].pack;
                    if let Some(view) = pack.entry(entry_id) {
                        let (gender, class) = view_meta(&view);
                        let gloss_preview = view
                            .record()
                            .senses
                            .first()
                            .and_then(|s| s.glosses.first())
                            .and_then(|g| pack.string(g.text))
                            .unwrap_or_default();
                        let label = label_for_entry(inner, entry_id);
                        hits.push(SearchHit {
                            entry_id: view.id().to_owned(),
                            language: view.lang().unwrap_or_default().to_owned(),
                            lemma: view.lemma().to_owned(),
                            pos: view.record().pos.into(),
                            gender,
                            class,
                            matched: SearchMatchKind::Headword,
                            score: 1000,
                            gloss_preview,
                            label,
                        });
                        break;
                    }
                }
            }
            hits.sort_by(|a, b| {
                a.lemma
                    .to_lowercase()
                    .cmp(&b.lemma.to_lowercase())
                    .then_with(|| a.entry_id.cmp(&b.entry_id))
            });
            let mut truncated = false;
            if hits.len() > usize::from(effective_limit) {
                truncated = true;
                hits.truncate(usize::from(effective_limit));
            }
            return Ok(SearchResponse { hits, truncated });
        }
    } else {
        require_non_empty("query", &req.query)?;
        check_max_chars("query", trimmed, MAX_SEARCH_QUERY_CHARS)?;
    }

    let lex_mode = match req.mode {
        SearchMode::Auto => LexSearchMode::Auto,
        SearchMode::Headword => LexSearchMode::Headword,
        SearchMode::Gloss => LexSearchMode::Gloss,
    };

    let query = SearchQuery {
        text: trimmed,
        language: req.language.as_deref(),
        mode: lex_mode,
        limit: if req.attested_only {
            MAX_SEARCH_LIMIT
        } else {
            effective_limit
        },
        typos: req.typos,
    };

    let mut hits = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut respelled_ids = BTreeSet::new();
    let mut companion_languages = BTreeSet::new();
    let mut truncated = false;
    for idx in pack_indices {
        let pack = &inner.packs[idx].pack;
        let is_companion = regional::related_language(pack).is_some();
        let pack_query = SearchQuery {
            language: if is_companion { None } else { query.language },
            ..query
        };
        if is_companion {
            companion_languages.extend(pack.meta().languages.iter().cloned());
        }
        let respelled = with_pack_letters(pack_language(pack), trimmed);
        let mut found = Vec::new();
        if let Some(text) = &respelled {
            let res = pack.search(&SearchQuery {
                text: text.as_str(),
                ..pack_query
            })?;
            truncated |= res.truncated;
            respelled_ids.extend(res.hits.iter().map(|hit| hit.entry.id.clone()));
            found.extend(res.hits);
        }
        let res = pack.search(&pack_query)?;
        truncated |= res.truncated;
        found.extend(res.hits);
        for hit in found {
            if req.attested_only && !inner.is_entry_attested_any(&hit.entry.id) {
                continue;
            }
            if respelled.is_some() && seen_ids.contains(&hit.entry.id) {
                continue;
            }
            let view = pack.entry(&hit.entry.id);
            let (gender, class) = view.as_ref().map(view_meta).unwrap_or((None, None));
            let label = match view.as_ref() {
                Some(v) => label_for_entry_view(inner, pack, v),
                None => label_for_entry(inner, &hit.entry.id),
            };
            seen_ids.insert(hit.entry.id.clone());
            hits.push(SearchHit {
                entry_id: hit.entry.id,
                language: hit.entry.lang,
                lemma: hit.entry.lemma,
                pos: hit.entry.pos.into(),
                gender,
                class,
                matched: map_match_kind(hit.matched),
                score: hit.score,
                gloss_preview: view
                    .as_ref()
                    .and_then(|v| english_for_edition_gloss(pack, v, &hit.gloss_preview))
                    .unwrap_or(hit.gloss_preview),
                label,
            });
        }

        if !req.attested_only && req.mode == SearchMode::Auto {
            let query_text = respelled.as_deref().unwrap_or(trimmed);
            for (view, slot) in ondemand_form_matches(inner, pack, query_text) {
                if !seen_ids.insert(view.id().to_owned()) {
                    continue;
                }
                let (gender, class) = view_meta(&view);
                let gloss_preview = view
                    .record()
                    .senses
                    .first()
                    .and_then(|s| s.glosses.first())
                    .and_then(|g| pack.string(g.text))
                    .unwrap_or_default();
                let label = label_for_entry_view(inner, pack, &view);
                hits.push(SearchHit {
                    entry_id: view.id().to_owned(),
                    language: view.lang().unwrap_or_default().to_owned(),
                    lemma: view.lemma().to_owned(),
                    pos: view.record().pos.into(),
                    gender,
                    class,
                    matched: SearchMatchKind::Form { slot },
                    score: 920,
                    gloss_preview,
                    label,
                });
            }
        }
    }

    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| {
                companion_languages
                    .contains(&a.language)
                    .cmp(&companion_languages.contains(&b.language))
            })
            .then_with(|| {
                let found_as_typed = |hit: &SearchHit| !respelled_ids.contains(&hit.entry_id);
                found_as_typed(a).cmp(&found_as_typed(b))
            })
            .then_with(|| a.lemma.chars().count().cmp(&b.lemma.chars().count()))
            .then_with(|| a.entry_id.cmp(&b.entry_id))
    });
    if hits.len() > usize::from(effective_limit) {
        truncated = true;
        hits.truncate(usize::from(effective_limit));
    }

    Ok(SearchResponse { hits, truncated })
}

pub(crate) fn entry(inner: &CoreInner, req: &EntryRequest) -> Result<EntryResponse, WurdaError> {
    let trimmed = require_non_empty("id_or_lemma", &req.id_or_lemma)?;
    check_max_chars("id_or_lemma", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    let pack_indices = target_pack_indices(inner, req.language.as_deref())?;
    let latin = latin_query(inner, req.language.as_deref(), trimmed);
    let trimmed = latin.as_ref();

    if trimmed.contains('/') {
        let (pack, view) = lookup_by_id(inner, &pack_indices, trimmed)?;
        let detail = build_entry_detail(inner, pack, &view, req.with_runes)?;
        return Ok(EntryResponse::Found(Box::new(detail)));
    }

    // Words of a pack that belongs beside another language answer only when that language has no
    // such headword, so a loaded companion pack never makes a known headword ambiguous.
    let mut matches: Vec<(&Pack, EntryRef)> = Vec::new();
    let mut companion_matches: Vec<(&Pack, EntryRef)> = Vec::new();
    for &idx in &pack_indices {
        let pack = &inner.packs[idx].pack;
        let mut refs = pack.by_lemma(trimmed);
        if refs.is_empty()
            && let Some(text) = with_pack_letters(pack_language(pack), trimmed)
        {
            refs = pack.by_lemma(&text);
        }
        let found = refs.into_iter().map(|r| (pack, r));
        if regional::related_language(pack).is_some() {
            companion_matches.extend(found);
        } else {
            matches.extend(found);
        }
    }
    if matches.is_empty() {
        matches = companion_matches;
    }
    if matches.is_empty() {
        let mut variant_companion: Vec<(&Pack, EntryRef)> = Vec::new();
        for &idx in &pack_indices {
            let pack = &inner.packs[idx].pack;
            let found = pack
                .by_lemma_variants(trimmed)
                .into_iter()
                .map(|r| (pack, r));
            if regional::related_language(pack).is_some() {
                variant_companion.extend(found);
            } else {
                matches.extend(found);
            }
        }
        if matches.is_empty() {
            matches = variant_companion;
        }
    }
    matches.sort_by(|a, b| {
        a.1.lemma
            .chars()
            .count()
            .cmp(&b.1.lemma.chars().count())
            .then_with(|| a.1.id.cmp(&b.1.id))
    });

    match matches.len() {
        0 => Err(WurdaError::not_found(trimmed)),
        1 => {
            let (pack, entry_ref) = &matches[0];
            let view = pack
                .lookup(&entry_ref.id)
                .map_err(|e| WurdaError::from_pack_error(e, Some(&entry_ref.id)))?;
            let detail = build_entry_detail(inner, pack, &view, req.with_runes)?;
            Ok(EntryResponse::Found(Box::new(detail)))
        }
        _ => Ok(EntryResponse::Ambiguous(
            matches
                .into_iter()
                .map(|(pack, r)| summary_from_ref(inner, pack, r))
                .collect(),
        )),
    }
}

pub(crate) fn etymology(
    inner: &CoreInner,
    id: &str,
    max_depth: u8,
) -> Result<EtymologyResponse, WurdaError> {
    let trimmed = require_non_empty("id", id)?;
    check_max_chars("id", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    let all_indices: Vec<usize> = (0..inner.packs.len()).collect();
    let (pack, view) = lookup_by_id(inner, &all_indices, trimmed)?;
    let walk = pack
        .walk_etymology(view.id(), max_depth)
        .map_err(|e| WurdaError::from_pack_error(e, Some(view.id())))?;
    let root_label = label_for_entry(inner, &walk.root.id);
    let root = summary_from_ref(inner, pack, walk.root);
    let steps = walk
        .steps
        .into_iter()
        .map(|s| EtymologyStepInfo {
            entry: summary_from_ref(inner, pack, s.entry),
            depth: s.depth,
            via_relation: s.via_relation.map(Into::into),
            text: s.text,
            links: s.links.into_iter().map(Into::into).collect(),
            descendants: s.descendants.iter().cloned().map(Into::into).collect(),
        })
        .collect();

    Ok(EtymologyResponse {
        root,
        steps,
        cognates: walk.cognates.into_iter().map(Into::into).collect(),
        descendants: walk.descendants.iter().cloned().map(Into::into).collect(),
        truncated: walk.truncated,
        cycle_detected: walk.cycle_detected,
        label: root_label,
    })
}

pub(crate) fn descendants(
    inner: &CoreInner,
    id: &str,
) -> Result<crate::descendants::DescendantsResponse, WurdaError> {
    let trimmed = require_non_empty("id", id)?;
    check_max_chars("id", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    let all_indices: Vec<usize> = (0..inner.packs.len()).collect();
    let (_pack, view) = lookup_by_id(inner, &all_indices, trimmed)?;
    let entry_id = view.id().to_owned();
    let raw: Vec<crate::types::DescendantInfo> = match _pack.etymology(view.id()) {
        Some(ev) => ev.descendants_tree()?.into_iter().map(Into::into).collect(),
        None => Vec::new(),
    };
    let nodes = crate::descendants::merge_descendants(&raw);
    let total_nodes = crate::descendants::count_merged_nodes(&nodes);
    let language_count = crate::descendants::count_merged_languages(&nodes);
    Ok(crate::descendants::DescendantsResponse {
        entry_id,
        nodes,
        total_nodes,
        language_count,
    })
}

pub(crate) fn paradigm(inner: &CoreInner, id: &str) -> Result<ParadigmResponse, WurdaError> {
    let trimmed = require_non_empty("id", id)?;
    check_max_chars("id", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    let all_indices: Vec<usize> = (0..inner.packs.len()).collect();
    let (pack, view) = lookup_by_id(inner, &all_indices, trimmed)?;
    let record = view.record();
    let entry_id = view.id().to_owned();
    let lemma = view.lemma().to_owned();
    let language = view.lang().unwrap_or_default().to_owned();
    let class = view.class();
    let gender = record.gender.as_ref().map(|g| g.value.into());
    let pos: Pos = record.pos.into();

    let entry_label = label_for_entry_view(inner, pack, &view);
    let no_table_reason =
        entry_meta_for_id(pack, &entry_id).and_then(|m| m.no_table_reason.clone());
    let class_rune_endings = language_settings(&language).class_rune_endings;
    let text_evidence = regional::text_evidence(pack, &view)?;
    let form_label = if text_evidence.is_some() {
        entry_label.clone()
    } else {
        label_checked(inner)
    };
    let mut grouped: BTreeMap<String, Vec<ParadigmForm>> = BTreeMap::new();
    let mut first_seen_order = Vec::new();
    let has_stored_forms = match pack.forms(view.id()) {
        Some(forms_view) if !forms_view.forms().rows.is_empty() => {
            for row in &forms_view.forms().rows {
                let slot = pack.string_result(row.slot)?;
                let form = pack.string_result(row.form)?;
                let rune_keys = row
                    .rune_keys
                    .iter()
                    .map(|&rk| pack.resolve_rune_key(rk))
                    .collect::<Result<Vec<_>, _>>()?;
                if !grouped.contains_key(&slot) {
                    first_seen_order.push(slot.clone());
                }
                let in_text = occurrence(pack, &view, &form);
                let runic_text = class_rune_endings
                    .then(|| class_rune_text(&form, &rune_keys))
                    .flatten();
                grouped.entry(slot).or_default().push(ParadigmForm {
                    label: label_with_text(form_label.clone(), in_text.as_ref()),
                    form,
                    runic_text,
                    origin: row.origin.into(),
                    rune_keys,
                    in_text,
                });
            }
            true
        }
        _ => false,
    };

    if !has_stored_forms {
        for (slot, form) in generate_ondemand_forms(inner, pack, &view, &form_label) {
            if !grouped.contains_key(&slot) {
                first_seen_order.push(slot.clone());
            }
            grouped.entry(slot).or_default().push(form);
        }
    }

    let other_forms: Vec<ParadigmForm> = entry_index_for_id(pack, &entry_id)
        .map_or(&[][..], |idx| pack.listed_forms(idx))
        .iter()
        .map(|form| {
            let in_text = occurrence(pack, &view, form);
            ParadigmForm {
                form: form.clone(),
                runic_text: None,
                origin: FormOrigin::Wiktionary,
                rune_keys: Vec::new(),
                label: label_with_text(form_label.clone(), in_text.as_ref()),
                in_text,
            }
        })
        .collect();

    let ordered_slots = order_paradigm_slots(&inner.morphology, record.pos, &first_seen_order);
    let rows = ordered_slots
        .into_iter()
        .filter_map(|slot| {
            grouped
                .remove(&slot)
                .map(|forms| ParadigmRow { slot, forms })
        })
        .collect::<Vec<ParadigmRow>>();
    let text = rows
        .iter()
        .flat_map(|row| &row.forms)
        .chain(&other_forms)
        .any(|form| form.in_text.is_some())
        .then(|| text_source(pack))
        .flatten();

    Ok(ParadigmResponse {
        entry_id,
        language,
        lemma,
        pos,
        gender,
        class,
        no_table_reason,
        rows,
        text_evidence,
        label: entry_label,
        other_forms,
        text,
    })
}

pub(crate) fn analyse(
    inner: &CoreInner,
    req: &AnalyseRequest,
) -> Result<AnalyseResponse, WurdaError> {
    let trimmed = require_non_empty("form", &req.form)?;
    check_max_chars("form", trimmed, MAX_ANALYSE_CHARS)?;
    let clean_form = trimmed.trim_start_matches('*');
    if clean_form.is_empty() {
        return Err(WurdaError::invalid_input(
            Some("form"),
            "field 'form' must not consist only of '*'",
        ));
    }

    let lang = req.language.as_deref().unwrap_or(DEFAULT_LANGUAGE);
    let latin = latin_query(inner, Some(lang), clean_form);
    let clean_form = latin.as_ref();
    let pack = inner
        .lang_to_pack
        .get(lang)
        .map(|&idx| &inner.packs[idx].pack);
    let has_tables = inner.morphology.classes(lang).is_ok();
    if pack.is_none() && !has_tables {
        return Err(WurdaError::unknown_language(lang));
    }

    let mut analyses = Vec::new();
    let mut seen = BTreeSet::new();

    let respelled = with_pack_letters(lang, clean_form);
    let pack_form = respelled.as_deref().unwrap_or(clean_form);
    if let Some(p) = pack {
        let typed = respelled.as_ref().map(|_| p.by_form(clean_form));
        let hits = p
            .by_form(pack_form)
            .into_iter()
            .chain(typed.into_iter().flatten())
            .map(|hit| (hit, 1_000_000));
        let compounds = p.by_compound_form(pack_form).into_iter();
        for (hit, score) in hits.chain(compounds.map(|hit| (hit, 950_000))) {
            if let LexHitKind::Form { slot, .. } = hit.kind {
                let view = p.entry(&hit.entry.id);
                let class = view.as_ref().and_then(|e| e.class());
                let in_text = view.as_ref().and_then(|v| occurrence(p, v, &hit.form));
                let label = match view.as_ref() {
                    Some(v) => label_for_entry_view(inner, p, v),
                    None => label_for_entry(inner, &hit.entry.id),
                };
                if seen.insert((
                    Some(hit.entry.id.clone()),
                    hit.entry.lemma.clone(),
                    slot.clone(),
                )) {
                    analyses.push(AnalysisHit {
                        label,
                        entry_id: Some(hit.entry.id),
                        lemma: hit.entry.lemma,
                        class,
                        slot,
                        source: AnalysisSource::Pack,
                        score,
                        undone_rules: Vec::new(),
                        in_text,
                    });
                }
            }
        }
        for (view, slot) in ondemand_form_matches(inner, p, pack_form) {
            let class = view.class();
            let id = view.id().to_owned();
            let lemma = view.lemma().to_owned();
            if seen.insert((Some(id.clone()), lemma.clone(), slot.clone())) {
                analyses.push(AnalysisHit {
                    label: label_for_entry_view(inner, p, &view),
                    entry_id: Some(id),
                    lemma,
                    class,
                    slot,
                    source: AnalysisSource::Analyser,
                    score: 900_000,
                    undone_rules: Vec::new(),
                    in_text: None,
                });
            }
        }
        if analyses.is_empty() {
            for hit in p.by_form_variants(clean_form) {
                if let LexHitKind::Form { slot, .. } = hit.kind {
                    let view = p.entry(&hit.entry.id);
                    let class = view.as_ref().and_then(|e| e.class());
                    let label = match view.as_ref() {
                        Some(v) => label_for_entry_view(inner, p, v),
                        None => label_for_entry(inner, &hit.entry.id),
                    };
                    if seen.insert((
                        Some(hit.entry.id.clone()),
                        hit.entry.lemma.clone(),
                        slot.clone(),
                    )) {
                        analyses.push(AnalysisHit {
                            label,
                            entry_id: Some(hit.entry.id),
                            lemma: hit.entry.lemma,
                            class,
                            slot,
                            source: AnalysisSource::Pack,
                            score: 925_000,
                            undone_rules: Vec::new(),
                            in_text: None,
                        });
                    }
                }
            }
        }
    }

    if analyses.is_empty() && has_tables {
        let morph_hits = inner.morphology.analyse(&MorphAnalyseRequest {
            language: lang,
            form: pack_form,
            max: MAX_ANALYSES,
        })?;
        for hit in morph_hits {
            let slot_str = hit.slot.to_string();
            let matching_entries: Vec<EntryRef> = pack
                .map(|p| {
                    p.by_lemma(&hit.lemma)
                        .into_iter()
                        .filter(|r| {
                            p.entry(&r.id)
                                .and_then(|v| v.class())
                                .is_some_and(|c| c == hit.class)
                        })
                        .collect()
                })
                .unwrap_or_default();

            if matching_entries.is_empty() {
                if seen.insert((None, hit.lemma.clone(), slot_str.clone())) {
                    analyses.push(AnalysisHit {
                        entry_id: None,
                        lemma: hit.lemma,
                        class: Some(hit.class),
                        slot: slot_str,
                        source: AnalysisSource::Guess,
                        score: hit.score,
                        undone_rules: hit.undone_rules,
                        label: label_checked(inner),
                        in_text: None,
                    });
                }
            } else {
                for entry_ref in matching_entries {
                    if seen.insert((
                        Some(entry_ref.id.clone()),
                        entry_ref.lemma.clone(),
                        slot_str.clone(),
                    )) {
                        analyses.push(AnalysisHit {
                            label: label_for_entry(inner, &entry_ref.id),
                            entry_id: Some(entry_ref.id),
                            lemma: entry_ref.lemma,
                            class: Some(hit.class.clone()),
                            slot: slot_str.clone(),
                            source: AnalysisSource::Analyser,
                            score: hit.score,
                            undone_rules: hit.undone_rules.clone(),
                            in_text: None,
                        });
                    }
                }
            }
        }
    }

    let before_companions = analyses.len();
    for idx in regional::companion_indices(inner, lang) {
        let companion = &inner.packs[idx].pack;
        for hit in companion.by_form(clean_form) {
            if let LexHitKind::Form { slot, .. } = hit.kind
                && let Some(view) = companion.entry(&hit.entry.id)
                && seen.insert((
                    Some(hit.entry.id.clone()),
                    hit.entry.lemma.clone(),
                    slot.clone(),
                ))
            {
                analyses.push(AnalysisHit {
                    label: label_for_entry_view(inner, companion, &view),
                    entry_id: Some(hit.entry.id),
                    lemma: hit.entry.lemma,
                    class: view.class(),
                    slot,
                    source: AnalysisSource::Pack,
                    score: 990_000,
                    undone_rules: Vec::new(),
                    in_text: None,
                });
            }
        }
    }
    // Guesses are only for forms that no pack has.
    if analyses.len() > before_companions {
        analyses.retain(|a| a.source != AnalysisSource::Guess);
    }

    analyses.sort_by(|a, b| {
        a.source
            .cmp(&b.source)
            .then_with(|| b.score.cmp(&a.score))
            .then_with(|| a.lemma.cmp(&b.lemma))
            .then_with(|| a.slot.cmp(&b.slot))
            .then_with(|| a.entry_id.cmp(&b.entry_id))
    });

    Ok(AnalyseResponse {
        form: clean_form.to_owned(),
        analyses,
    })
}

pub(crate) fn write(inner: &CoreInner, req: &WriteRequest) -> Result<WriteResponse, WurdaError> {
    let trimmed = require_non_empty("text_or_id", &req.text_or_id)?;
    check_write_text_limits(trimmed)?;
    if req.max_alternatives > MAX_ALTERNATIVES {
        return Err(WurdaError::input_too_long(
            "max_alternatives",
            usize::from(MAX_ALTERNATIVES),
        ));
    }

    // Set for a word of a text-form pack: its place, and its entries in the related language.
    let mut local: Option<(&TextFormsSection, BTreeSet<String>)> = None;
    let (runic_text, plain_text, entry_id, entry_lang) = if is_entry_id(trimmed) {
        let all_indices: Vec<usize> = (0..inner.packs.len()).collect();
        let (pack, view) = lookup_by_id(inner, &all_indices, trimmed)?;
        let lemma = view.lemma().to_owned();
        check_write_text_limits(&lemma)?;
        // Words of a companion pack follow the rune rules of the language they belong beside.
        let lang = regional::related_language(pack)
            .or_else(|| view.lang())
            .map(str::to_owned);
        let (r_text, p_text) = if let Some(section) = pack.text_forms() {
            if req.slot.is_some() {
                return Err(WurdaError::invalid_input(
                    Some("slot"),
                    format!(
                        "{} words are written in runes only as headwords",
                        section.language_name
                    ),
                ));
            }
            let runic = pack
                .text_forms_for(view.id())
                .and_then(|r| r.runic_text.clone())
                .ok_or_else(|| {
                    WurdaError::invalid_input(
                        Some("text_or_id"),
                        format!("no sourced rule writes all sounds of '{lemma}' in runes"),
                    )
                })?;
            local = Some((section, regional::related_ids_of(pack, section, &view)?));
            (runic.clone(), runic.replace('ʀ', "r"))
        } else if let Some(slot_req) = req.slot.as_deref() {
            let slot_trimmed = require_non_empty("slot", slot_req)?;
            let par = paradigm(inner, view.id())?;
            let row = par
                .rows
                .iter()
                .find(|r| r.slot == slot_trimmed)
                .ok_or_else(|| {
                    WurdaError::invalid_input(
                        Some("slot"),
                        format!(
                            "slot '{}' not found for entry '{}'",
                            slot_trimmed,
                            view.id()
                        ),
                    )
                })?;
            let first = row.forms.first().ok_or_else(|| {
                WurdaError::invalid_input(
                    Some("slot"),
                    format!("slot '{}' is empty for entry '{}'", slot_trimmed, view.id()),
                )
            })?;
            (
                first
                    .runic_text
                    .clone()
                    .unwrap_or_else(|| first.form.clone()),
                first.form.clone(),
            )
        } else if lang
            .as_deref()
            .is_some_and(|l| language_settings(l).class_rune_endings)
        {
            let rt = class_rune_lemma_text(inner, pack, &view).unwrap_or_else(|| lemma.clone());
            (rt, lemma)
        } else {
            (lemma.clone(), lemma)
        };
        (r_text, p_text, Some(view.id().to_owned()), lang)
    } else {
        if req.slot.is_some() {
            return Err(WurdaError::invalid_input(
                Some("slot"),
                "field 'slot' requires an entry ID in 'text_or_id'",
            ));
        }
        let lang = req.pairing.as_deref().and_then(|p| p.split('.').next());
        let latin = latin_query(inner, lang, trimmed);
        let text = match lang {
            Some(lang) => expand_typed_letters(inner, lang, &latin).into_owned(),
            None => latin.into_owned(),
        };
        (text.clone(), text, None, None)
    };

    let pairing_id = match req.pairing.as_deref() {
        Some(p) => p,
        None => match entry_lang.as_deref() {
            Some(lang) => default_pairing_for_language(&inner.alphabet, lang)
                .ok_or_else(|| WurdaError::unknown_language(lang))?,
            None => default_pairing(&inner.alphabet).unwrap_or(DEFAULT_PAIRING),
        },
    };
    let text = if pairing_id == MEDIEVAL_PAIRING {
        &plain_text
    } else {
        &runic_text
    };

    let alpha_req = AlphaWriteRequest {
        text,
        pairing: pairing_id,
        separator: req.separator,
        direction: req.direction,
        max_alternatives: req.max_alternatives,
        trace: req.trace,
    };
    let mut rendered = inner.alphabet.write(&alpha_req)?;
    if pairing_id == MEDIEVAL_PAIRING
        && let Some((section, _)) = &local
    {
        regional::use_local_medieval_letters(section, &mut rendered);
    }
    let mut label = match entry_id.as_deref() {
        Some(_) if let Some((section, related)) = &local => label_for_local_spelling(
            inner,
            section,
            related,
            pairing_id == MEDIEVAL_PAIRING,
            &rendered.transliteration,
        ),
        Some(id) if pairing_id == MEDIEVAL_PAIRING => {
            label_for_medieval_spelling(inner, id, &rendered.transliteration)
        }
        id => label_for_opt_spelling(inner, id, &rendered.transliteration),
    };
    if let Some(id) = entry_id.as_deref() {
        label = label_in_own_script(inner, id, pairing_id, label);
    }
    let mut response = map_rendering(rendered, entry_id, label);
    if req.pairing.is_none()
        && let Some(lang) = entry_lang.as_deref()
    {
        let words = VariantTexts {
            runic: &runic_text,
            plain: &plain_text,
            local: local.as_ref().map(|(section, _)| *section),
        };
        response.variants = write_variants(inner, lang, &words, req.separator, req.direction);
    }
    Ok(response)
}

/// Marks a headword as attested when a text written in this script has it: the Gothic Bible attests
/// a word in the Gothic alphabet, but not in runes.
fn label_in_own_script(inner: &CoreInner, entry_id: &str, pairing_id: &str, label: Label) -> Label {
    let script = pairing_id.split_once('.').map(|(_, script)| script);
    for loaded in &inner.packs {
        let Some(view) = loaded.pack.entry(entry_id) else {
            continue;
        };
        let own_script = view.lang().and_then(|l| language_settings(l).input_script);
        if own_script.is_none() || own_script != script {
            return label;
        }
        let in_text = occurrence(&loaded.pack, &view, view.lemma());
        return label_with_text(label, in_text.as_ref());
    }
    label
}

/// One word as the different scripts of a language write it.
struct VariantTexts<'a> {
    /// Spelling with the runes that depend on the inflection class, such as Old Norse `ʀ`.
    runic: &'a str,
    /// Normal spelling, which medieval runes follow.
    plain: &'a str,
    /// Text forms of the word's own place, if it comes from such a pack.
    local: Option<&'a TextFormsSection>,
}

/// Writes a word in every pairing that the settings list for the language.
fn write_variants(
    inner: &CoreInner,
    lang: &str,
    words: &VariantTexts,
    separator: Option<wurda_alphabet::Separator>,
    direction: Option<wurda_alphabet::Direction>,
) -> Vec<VariantRendering> {
    let scripts = inner.alphabet.scripts();
    language_settings(lang)
        .write_variants
        .iter()
        .filter_map(|&pairing_id| {
            let is_medieval = pairing_id == MEDIEVAL_PAIRING;
            let mut rendered = inner
                .alphabet
                .write(&AlphaWriteRequest {
                    text: if is_medieval {
                        words.plain
                    } else {
                        words.runic
                    },
                    pairing: pairing_id,
                    separator,
                    direction,
                    max_alternatives: 0,
                    trace: false,
                })
                .ok()?;
            if is_medieval && let Some(section) = words.local {
                regional::use_local_medieval_letters(section, &mut rendered);
            }
            let script_id = pairing_id
                .split_once('.')
                .map_or(pairing_id, |(_, s)| s)
                .to_owned();
            let script_name = scripts
                .iter()
                .find(|s| s.id == script_id)
                .map_or_else(|| script_id.clone(), |s| s.name.clone());
            Some(VariantRendering {
                pairing_id: pairing_id.to_owned(),
                script_id,
                script_name,
                text: rendered.text,
                transliteration: rendered.transliteration,
            })
        })
        .collect()
}

pub(crate) fn read(inner: &CoreInner, req: &ReadRequest) -> Result<ReadResponse, WurdaError> {
    let trimmed = require_non_empty("runes", &req.runes)?;
    let extra_seps: Vec<char> = inner
        .alphabet
        .scripts()
        .iter()
        .flat_map(|s| {
            s.separators
                .iter()
                .filter_map(|sep| sep.char.chars().next())
        })
        .collect();
    let max_candidates = check_read_limits(trimmed, req.max_candidates, &extra_seps)?;

    let adapter = PackLexiconAdapter {
        packs: &inner.packs,
        inscriptions: &inner.inscriptions,
        lang_to_pack: &inner.lang_to_pack,
        morphology: &inner.morphology,
    };
    let reading = inner.alphabet.read(
        &AlphaReadRequest {
            runes: trimmed,
            pairing: req.pairing.as_deref(),
            max_candidates,
        },
        Some(&adapter),
    )?;

    let words: Vec<ReadWord> = reading
        .words
        .into_iter()
        .map(|w| {
            let rk_str = w.rune_key.as_str().to_owned();
            let candidates = w
                .candidates
                .into_iter()
                .map(|c| {
                    let source = match c.source {
                        CandidateSource::RuneKey(AlphaHitKind::InscriptionReading) => {
                            CandidateSourceKind::RuneKeyInscription
                        }
                        CandidateSource::RuneKey(AlphaHitKind::Lemma) => {
                            CandidateSourceKind::RuneKeyLemma
                        }
                        CandidateSource::RuneKey(AlphaHitKind::Form) => {
                            CandidateSourceKind::RuneKeyForm
                        }
                        CandidateSource::Known => CandidateSourceKind::Known,
                        CandidateSource::Unknown => CandidateSourceKind::Unknown,
                    };
                    let label = match source {
                        CandidateSourceKind::RuneKeyInscription => {
                            label_for_rune_key_inscription(inner, &rk_str)
                        }
                        CandidateSourceKind::RuneKeyLemma => {
                            label_for_opt_lemma(inner, c.entry_id.as_deref(), &w.transliteration)
                        }
                        CandidateSourceKind::Known => {
                            if is_lemma_candidate(inner, c.entry_id.as_deref(), &c.text) {
                                label_for_opt_lemma(
                                    inner,
                                    c.entry_id.as_deref(),
                                    &w.transliteration,
                                )
                            } else {
                                label_checked(inner)
                            }
                        }
                        CandidateSourceKind::RuneKeyForm | CandidateSourceKind::Unknown => {
                            label_checked(inner)
                        }
                    };
                    let in_text = c.entry_id.as_deref().and_then(|id| {
                        inner.packs.iter().find_map(|loaded| {
                            let view = loaded.pack.entry(id)?;
                            occurrence(&loaded.pack, &view, &c.text)
                        })
                    });
                    ReadCandidate {
                        text: c.text,
                        entry_id: c.entry_id,
                        detail: c.detail,
                        source,
                        score: c.score,
                        assumptions: c.assumptions,
                        label: label_with_text(label, in_text.as_ref()),
                        in_text,
                    }
                })
                .collect();
            ReadWord {
                runes: w.runes,
                transliteration: w.transliteration,
                rune_key: w.rune_key.into(),
                candidates,
                truncated: w.truncated,
            }
        })
        .collect();

    let mut warnings = map_warnings(reading.warnings);
    if let Some(pref) = reading.pairing.as_ref()
        && let Some(phon) = inner
            .alphabet
            .phonology_profiles()
            .iter()
            .find(|p| p.id == pref.phonology.id)
        && language_settings(&phon.language).reads_without_words
        && !inner.lang_to_pack.contains_key(phon.language.as_str())
    {
        let name = crate::language_name(&phon.language).unwrap_or(&phon.language);
        warnings.push(WarningInfo {
            kind: crate::types::WarningKind::RuleNote,
            message: format!(
                "No {name} words are installed; showing transliteration and unverified expansions."
            ),
            subject: Some(phon.language.clone()),
            span: None,
        });
    }

    Ok(ReadResponse {
        transliteration: reading.transliteration,
        words,
        warnings,
        pairing: reading.pairing.as_ref().map(map_pairing_ref),
        rule_pack_version: reading.rule_pack_version,
        label: label_checked(inner),
    })
}

pub(crate) fn transliterate(
    inner: &CoreInner,
    req: &TranslitRequest,
) -> Result<TranslitResponse, WurdaError> {
    let trimmed = require_non_empty("text", &req.text)?;
    check_max_chars("text", trimmed, MAX_TRANSLIT_CHARS)?;
    let script_id = match req.script.as_deref() {
        Some(s) => s,
        None => default_script(&inner.alphabet).unwrap_or(DEFAULT_SCRIPT),
    };
    let output = if req.reverse {
        inner
            .alphabet
            .from_transliteration_lenient(script_id, trimmed)?
    } else {
        inner.alphabet.transliterate(script_id, trimmed)?
    };
    Ok(TranslitResponse {
        script: script_id.to_owned(),
        output,
        reverse: req.reverse,
        rule_pack_version: inner.alphabet.rule_pack_version().to_owned(),
    })
}

pub(crate) fn target_pack_indices(
    inner: &CoreInner,
    language: Option<&str>,
) -> Result<Vec<usize>, WurdaError> {
    match language {
        Some(lang) => inner
            .lang_to_pack
            .get(lang)
            .copied()
            .map(|idx| {
                let mut indices = vec![idx];
                indices.extend(regional::companion_indices(inner, lang));
                indices
            })
            .ok_or_else(|| WurdaError::unknown_language(lang)),
        None => Ok((0..inner.packs.len()).collect()),
    }
}

fn lookup_by_id<'a>(
    inner: &'a CoreInner,
    pack_indices: &[usize],
    id: &str,
) -> Result<(&'a Pack, EntryView), WurdaError> {
    let mut retired = false;
    for &idx in pack_indices {
        let pack = &inner.packs[idx].pack;
        match pack.lookup(id) {
            Ok(view) => return Ok((pack, view)),
            Err(PackError::NotFound) => continue,
            Err(PackError::Retired) => retired = true,
            Err(err) => return Err(err.into()),
        }
    }
    if retired {
        Err(WurdaError::retired(id))
    } else {
        Err(WurdaError::not_found(id))
    }
}

/// Senses of an entry with their glosses, sources and reviews.
pub(crate) fn entry_senses(
    inner: &CoreInner,
    pack: &Pack,
    view: &EntryView,
) -> Result<Vec<EntrySense>, WurdaError> {
    let record = view.record();
    let meta = entry_meta_for_id(pack, view.id());
    let mut senses = Vec::with_capacity(record.senses.len());
    for (s_idx, s) in record.senses.iter().enumerate() {
        let mut glosses = Vec::with_capacity(s.glosses.len());
        for g in &s.glosses {
            let glang = pack.string_result(g.lang)?;
            let gtext = pack.string_result(g.text)?;
            glosses.push(EntryGloss {
                lang: glang,
                text: gtext,
                source: pack.resolve_source_id(g.source)?.into(),
                review: pack.resolve_review_id(g.review)?.into(),
            });
        }
        let mut tags_vec = Vec::with_capacity(s.tags.len());
        for &tid in &s.tags {
            tags_vec.push(pack.string_result(tid)?);
        }
        let sense_label = meta
            .is_some_and(|m| m.reconstructed_senses.contains(&(s_idx as u16)))
            .then(|| label_checked(inner));
        senses.push(EntrySense {
            id: pack.string_result(s.id)?,
            glosses,
            tags: tags_vec,
            label: sense_label,
        });
    }
    Ok(senses)
}

fn build_entry_detail(
    inner: &CoreInner,
    pack: &Pack,
    view: &EntryView,
    with_runes: bool,
) -> Result<EntryDetail, WurdaError> {
    let record = view.record();
    let id = view.id().to_owned();
    let lemma = view.lemma().to_owned();
    let language = view.lang().unwrap_or_default().to_owned();
    let class = view.class();
    let affix = record.affix.map(|a| format!("{a:?}").to_lowercase());
    let gender = record.gender.as_ref().map(|g| g.value.into());

    let meta = entry_meta_for_id(pack, &id);
    let no_table_reason = meta.and_then(|m| m.no_table_reason.clone());
    let senses = entry_senses(inner, pack, view)?;

    let etymology = match pack.etymology(view.id()) {
        Some(ev) => EntryEtymologySummary {
            text: ev
                .etymology()
                .text
                .map(|sid| pack.string_result(sid))
                .transpose()?,
            links: ev.resolved_links()?.into_iter().map(Into::into).collect(),
            descendants: ev.descendants_tree()?.into_iter().map(Into::into).collect(),
        },
        None => EntryEtymologySummary {
            text: None,
            links: Vec::new(),
            descendants: Vec::new(),
        },
    };

    let cross_links = build_cross_links(inner, pack, &id, &etymology.links);
    let other_spellings = entry_index_for_id(pack, &id)
        .filter(|_| language_settings(&language).other_spellings)
        .map(|idx| pack.other_spellings(idx).to_vec())
        .unwrap_or_default();
    let text_evidence = regional::text_evidence(pack, view)?;
    let label = label_for_entry_view_with_meta(inner, pack, view, meta);
    let raw_attestations = attestations_for_entry_id(inner, &id);
    let is_dict_attested = meta.is_some_and(|m| m.dictionary_attested);
    let carved_on = if is_dict_attested && !raw_attestations.is_empty() {
        Some(build_carved_on_summary(
            inner,
            &id,
            &lemma,
            &language,
            &raw_attestations,
        ))
    } else {
        regional::carved_in_same_place(inner, pack, view, &etymology.links)
    };
    let regional =
        regional::regional_evidence(inner, &language, &id, &lemma, &raw_attestations, with_runes)?;
    let entry_attestations = if is_dict_attested {
        dedupe_and_sort_attestations(raw_attestations)
    } else {
        raw_attestations
    };

    let in_text = occurrence(pack, view, &lemma);

    let runes = if with_runes {
        if let Some(section) = pack.text_forms() {
            regional::lemma_runes(inner, pack, section, view)?
        } else if let Some(pairing_id) = default_pairing_for_language(&inner.alphabet, &language) {
            let write_text = if language_settings(&language).class_rune_endings {
                class_rune_lemma_text(inner, pack, view).unwrap_or_else(|| lemma.clone())
            } else {
                lemma.clone()
            };
            let rendered = inner
                .alphabet
                .write(&AlphaWriteRequest::new(&write_text, pairing_id))?;
            let mut rune_label = label_for_spelling(inner, &id, &rendered.transliteration);
            rune_label = label_in_own_script(inner, &id, pairing_id, rune_label);
            let mut rendering = map_rendering(rendered, Some(id.clone()), rune_label);
            if language_settings(&language).entry_variants {
                rendering.variants = write_variants(
                    inner,
                    &language,
                    &VariantTexts {
                        runic: &write_text,
                        plain: &lemma,
                        local: None,
                    },
                    None,
                    None,
                );
            }
            Some(rendering)
        } else {
            None
        }
    } else {
        None
    };

    let mut runic_spellings = Vec::new();
    for sp in pack.runic_spellings_for_id(&id) {
        runic_spellings.push(RunicSpellingInfo {
            runes: sp.runes.clone(),
            source: pack.resolve_source_id(sp.source)?.into(),
        });
    }

    let mut sources = Vec::with_capacity(record.sources.len());
    for &src in &record.sources {
        sources.push(pack.resolve_source_id(src)?.into());
    }
    let review = pack.resolve_review_id(record.review)?.into();

    Ok(EntryDetail {
        id,
        language,
        lemma,
        other_spellings,
        pos: record.pos.into(),
        affix,
        gender,
        class,
        no_table_reason,
        senses,
        etymology,
        cross_links,
        regional,
        text_evidence,
        runes,
        runic_spellings,
        sources,
        review,
        label,
        attestations: entry_attestations,
        in_text,
        carved_on,
    })
}

pub(crate) fn attests(
    inner: &CoreInner,
    id_or_lemma: &str,
    language: Option<&str>,
) -> Result<AttestsResponse, WurdaError> {
    let Some(first_ip) = inner.inscriptions.first() else {
        return Err(WurdaError::not_available(
            "attestations",
            "inscriptions pack not loaded",
        ));
    };
    let trimmed = id_or_lemma.trim();
    let resolved_lang = if is_entry_id(trimmed) && language.is_none() {
        None
    } else {
        Some(language.unwrap_or(DEFAULT_LANGUAGE).to_owned())
    };
    let res = entry(
        inner,
        &EntryRequest {
            id_or_lemma: id_or_lemma.to_owned(),
            language: resolved_lang,
            with_runes: false,
        },
    )?;
    let detail = match res {
        EntryResponse::Found(d) => *d,
        EntryResponse::Ambiguous(choices) => {
            let ids: Vec<String> = choices.into_iter().map(|c| c.id).collect();
            return Err(WurdaError {
                code: ErrorCode::InvalidInput,
                message: format!(
                    "ambiguous lemma '{}'; specify an entry ID ({})",
                    trimmed,
                    ids.join(", ")
                ),
                details: Box::new(ErrorDetails {
                    field: Some("lemma_or_id".to_owned()),
                    candidates: Some(ids),
                    ..ErrorDetails::default()
                }),
            });
        }
    };
    let gloss_preview = detail
        .senses
        .iter()
        .flat_map(|s| s.glosses.iter().map(|g| g.text.as_str()))
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("; ");
    let attestations = regional::attestations_of_word(inner, &detail.id)?;
    let mut sources: Vec<crate::types::InscriptionSourceInfo> = Vec::new();
    for att in &attestations {
        if let Some(src) = &att.source
            && !sources
                .iter()
                .any(|s| s.database == src.database && s.url == src.url)
        {
            sources.push(src.clone());
        }
    }
    if sources.is_empty() {
        sources = inner.all_inscription_sources();
    }
    let primary_source = sources
        .first()
        .cloned()
        .unwrap_or_else(|| map_inscription_source(&first_ip.meta().source));
    let base_res = AttestsResponse {
        entry_id: detail.id,
        lemma: detail.lemma,
        pos: detail.pos,
        gloss_preview,
        label: detail.label,
        attestations,
        source: primary_source,
        sources,
        total_inscriptions: None,
        viking_age_inscriptions: None,
        medieval_inscriptions: None,
        has_more: None,
        next_offset: None,
        count_note: None,
        carved_spellings: Vec::new(),
        computed_spelling: None,
    };
    Ok(base_res)
}

pub(crate) fn attestations(inner: &CoreInner, id: &str) -> Result<Vec<Attestation>, WurdaError> {
    let trimmed = require_non_empty("id", id)?;
    check_max_chars("id", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    if inner.inscriptions.is_empty() {
        return Err(WurdaError::not_available(
            "attestations",
            "inscriptions pack not loaded",
        ));
    }
    let resolved_id = if !inner.packs.is_empty() && trimmed.contains('/') {
        let all_indices: Vec<usize> = (0..inner.packs.len()).collect();
        let (_pack, view) = lookup_by_id(inner, &all_indices, trimmed)?;
        view.id().to_owned()
    } else {
        trimmed.to_owned()
    };
    regional::attestations_of_word(inner, &resolved_id)
}

fn build_inscription_detail(
    inner: &CoreInner,
    ip: &crate::inscriptions::InscriptionsPack,
    ins: &PackedInscription,
) -> InscriptionDetail {
    let tokens: Vec<InscriptionTokenInfo> = ins
        .tokens
        .iter()
        .map(|tok| {
            let runes = if ins.corpus == crate::inscriptions::DEFAULT_V1_CORPUS_ID {
                tok.normalised.as_deref().and_then(|norm| {
                    inner
                        .alphabet
                        .from_transliteration(DEFAULT_SCRIPT, norm)
                        .ok()
                })
            } else {
                None
            };
            let links = tok
                .links
                .iter()
                .map(|link| InscriptionTokenLinkInfo {
                    entry: link.entry.clone(),
                    kind: map_attestation_kind(&link.kind),
                    basis: link.basis.clone(),
                    matched_form: link.matched_form.clone(),
                    sources: link.sources.iter().map(map_attestation_source).collect(),
                })
                .collect();
            InscriptionTokenInfo {
                index: tok.index,
                section: tok.section.clone(),
                raw: tok.raw.clone(),
                normalised: tok.normalised.clone(),
                runes,
                links,
            }
        })
        .collect();
    let runes = render_inscription_display_runes(inner, ins);
    let runes_note = inscription_runes_note(ins, runes.as_deref());

    let sections = if ins.corpus == crate::inscriptions::DEFAULT_V1_CORPUS_ID {
        Vec::new()
    } else {
        map_inscription_sections(ins)
    };
    let corpus = Some(ins.corpus.clone());
    let corpus_label = Some(ins.corpus_label.clone());

    InscriptionDetail {
        id: ins.id.clone(),
        signum: ins.signum.clone(),
        rundata_signum: ins.rundata_signum.clone(),
        other_signa: ins.other_signa.clone(),
        object: map_inscription_object(&ins.object),
        dating: InscriptionDatingInfo {
            text: ins.dating.text.clone(),
            period: ins.dating.period.clone(),
            year_from: ins.dating.year_from,
            year_to: ins.dating.year_to,
        },
        transliteration: ins.transliteration.clone(),
        runes,
        readings: ins
            .readings
            .iter()
            .map(|r| InscriptionReadingInfo {
                kind: r.kind.clone(),
                language_label: r.language_label.clone(),
                text: r.text.clone(),
                source_file: r.source_file.clone(),
                source_signum: r.source_signum.clone(),
            })
            .collect(),
        tokens,
        source: map_inscription_source(&ip.meta().source),
        corpus,
        corpus_label,
        region_label: ins.region_label.clone(),
        source_id: (ins.corpus != crate::inscriptions::DEFAULT_V1_CORPUS_ID)
            .then(|| ins.source_id.clone())
            .flatten(),
        source_url: ins.source_url.clone(),
        title_en: ins.title_en.clone(),
        title_de: ins.title_de.clone(),
        certainty_note: ins.certainty_note.clone(),
        sections,
        additional_matches: Vec::new(),
        rune_variant: ins.rune_variant.clone(),
        rune_types_raw: ins.rune_types_raw.clone(),
        runes_note,
    }
}

pub(crate) fn inscription(
    inner: &CoreInner,
    id_or_signum: &str,
) -> Result<InscriptionDetail, WurdaError> {
    let trimmed = require_non_empty("id_or_signum", id_or_signum)?;
    check_max_chars("id_or_signum", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    if inner.inscriptions.is_empty() {
        return Err(WurdaError::not_available(
            "inscription",
            "inscriptions pack not loaded",
        ));
    }
    let hits = inner.find_inscriptions_all(trimmed);
    let Some((first_ip, first_ins)) = hits.first().copied() else {
        return Err(WurdaError::not_found(trimmed));
    };
    let mut detail = build_inscription_detail(inner, first_ip, first_ins);
    if hits.len() > 1 {
        detail.additional_matches = hits
            .into_iter()
            .skip(1)
            .map(|(ip, ins)| build_inscription_detail(inner, ip, ins))
            .collect();
    }
    Ok(detail)
}

pub(crate) fn label_checked(inner: &CoreInner) -> Label {
    match inner.primary_inscriptions_version() {
        Some(ver) => Label {
            kind: LabelKind::Reconstructed,
            inscriptions: Vec::new(),
            checked_against: Some(ver.to_owned()),
            dictionary_sources: Vec::new(),
        },
        None => Label::reconstructed(),
    }
}

/// Returns the position of entry `id` in the pack.
fn entry_index_for_id(pack: &Pack, id: &str) -> Option<u32> {
    let mut lo = 0u32;
    let mut hi = pack.entry_count();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let view = pack.entry_by_index(mid)?;
        match view.id().cmp(id) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => return Some(mid),
        }
    }
    None
}

pub(crate) fn entry_meta_for_id<'a>(pack: &'a Pack, id: &str) -> Option<&'a EntryMetaRecord> {
    if !pack
        .sections()
        .iter()
        .any(|s| s.kind == Some(SectionKind::EntryMeta))
    {
        return None;
    }
    pack.entry_meta(entry_index_for_id(pack, id)?)
}

fn dictionary_sources_for_view(pack: &Pack, view: &EntryView) -> Vec<String> {
    let mut out = Vec::new();
    for &src_id in &view.record().sources {
        let Ok(src) = pack.resolve_source_id(src_id) else {
            continue;
        };
        let label = match src {
            LexSource::Wiktionary { .. } => "English Wiktionary".to_owned(),
            LexSource::Work { work, .. } if work == "zoega-1910" => "Zoega (1910)".to_owned(),
            LexSource::Work { work, .. } if work == "clark-hall-1916" => {
                "Clark Hall (1916)".to_owned()
            }
            LexSource::Work { work, .. } if work == "pipping-1905" => {
                "Pipping (1905-1907)".to_owned()
            }
            LexSource::Work { work, .. } => work,
            LexSource::Inscription { inscription } => inscription,
        };
        if !out.contains(&label) {
            out.push(label);
        }
    }
    out
}

fn pack_language(pack: &Pack) -> &str {
    pack.meta().languages.first().map_or("", String::as_str)
}

pub(crate) fn label_for_entry_view(inner: &CoreInner, pack: &Pack, view: &EntryView) -> Label {
    let meta = entry_meta_for_id(pack, view.id());
    label_for_entry_view_with_meta(inner, pack, view, meta)
}

fn label_for_entry_view_with_meta(
    inner: &CoreInner,
    pack: &Pack,
    view: &EntryView,
    meta: Option<&EntryMetaRecord>,
) -> Label {
    let insc_label = label_for_entry(inner, view.id());
    if let Some(m) = meta
        && m.dictionary_attested
    {
        let sense_count = view.record().senses.len();
        let all_reconstructed = sense_count > 0
            && (0..sense_count).all(|i| m.reconstructed_senses.contains(&(i as u16)));
        if !all_reconstructed {
            let dictionary_sources = dictionary_sources_for_view(pack, view);
            if !dictionary_sources.is_empty() {
                return Label {
                    kind: LabelKind::Attested,
                    inscriptions: Vec::new(),
                    checked_against: insc_label.checked_against,
                    dictionary_sources,
                };
            }
        }
    }
    insc_label
}

fn build_cross_links(
    inner: &CoreInner,
    current_pack: &Pack,
    entry_id: &str,
    outgoing_links: &[EtymologyLinkInfo],
) -> Vec<CrossLinkInfo> {
    if inner.packs.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();

    for link in outgoing_links {
        let Some(target_id) = link.target_id.as_deref() else {
            continue;
        };
        for loaded in &inner.packs {
            if std::ptr::eq(&loaded.pack, current_pack) {
                continue;
            }
            if let Some(target_view) = loaded.pack.entry(target_id)
                && seen.insert((CrossLinkDirection::Outgoing, target_view.id().to_owned()))
            {
                let gloss_preview = first_gloss_preview(&loaded.pack, &target_view);
                out.push(CrossLinkInfo {
                    entry_id: target_view.id().to_owned(),
                    language: target_view.lang().unwrap_or_default().to_owned(),
                    lemma: target_view.lemma().to_owned(),
                    pos: target_view.record().pos.into(),
                    gloss_preview,
                    direction: CrossLinkDirection::Outgoing,
                    relation: Some(link.relation),
                });
            }
        }
    }

    for loaded in &inner.packs {
        // Words of a companion pack are listed with their places in `EntryDetail::regional`.
        if std::ptr::eq(&loaded.pack, current_pack)
            || regional::related_language(&loaded.pack).is_some()
        {
            continue;
        }
        for referrer in loaded.pack.cross_links_to(entry_id) {
            if !seen.insert((CrossLinkDirection::Incoming, referrer.id.clone())) {
                continue;
            }
            let Some(ref_view) = loaded.pack.entry(&referrer.id) else {
                continue;
            };
            let gloss_preview = first_gloss_preview(&loaded.pack, &ref_view);
            let relation = loaded.pack.etymology(&referrer.id).and_then(|ev| {
                ev.resolved_links().ok().and_then(|links| {
                    links
                        .into_iter()
                        .find(|l| l.target_id.as_deref() == Some(entry_id))
                        .map(|l| l.relation.into())
                })
            });
            out.push(CrossLinkInfo {
                entry_id: referrer.id,
                language: referrer.lang,
                lemma: referrer.lemma,
                pos: referrer.pos.into(),
                gloss_preview,
                direction: CrossLinkDirection::Incoming,
                relation,
            });
        }
    }

    out.sort_by(|a, b| {
        a.direction
            .cmp(&b.direction)
            .then_with(|| a.entry_id.cmp(&b.entry_id))
    });
    out
}

/// The English gloss of a sense whose matching gloss, `matched`, is in the language of the edition.
fn english_for_edition_gloss(pack: &Pack, view: &EntryView, matched: &str) -> Option<String> {
    pack.text_forms()?;
    let is_english = |g: &wurda_lexicon::Gloss| pack.string(g.lang).as_deref() == Some("en");
    let sense = view.record().senses.iter().find(|s| {
        s.glosses
            .iter()
            .any(|g| !is_english(g) && pack.string(g.text).as_deref() == Some(matched))
    })?;
    let english = sense.glosses.iter().find(|g| is_english(g))?;
    pack.string(english.text)
}

fn first_gloss_preview(pack: &Pack, view: &EntryView) -> String {
    view.record()
        .senses
        .first()
        .and_then(|s| s.glosses.first())
        .and_then(|g| pack.string(g.text))
        .unwrap_or_default()
}

fn build_morph_overrides(pack: &Pack, view: &EntryView) -> Vec<MorphOverride> {
    let lemma = view.lemma();
    if let Some(madr) = madr_compound_overrides(lemma) {
        let mut by_slot: BTreeMap<String, Vec<wurda_morphology::Form>> = BTreeMap::new();
        for (slot, form) in madr {
            by_slot
                .entry(slot.to_owned())
                .or_default()
                .push(wurda_morphology::Form {
                    text: form,
                    runic_text: None,
                    origin: MorphOrigin::Override,
                    rules: Vec::new(),
                });
        }
        let rows: Vec<MorphRow> = by_slot
            .into_iter()
            .filter_map(|(slot_str, forms)| {
                tags::Slot::parse(&slot_str)
                    .ok()
                    .map(|slot| MorphRow { slot, forms })
            })
            .collect();
        if !rows.is_empty() {
            return vec![MorphOverride::Full { rows }];
        }
    }

    let mut grouped_replace: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut full_rows: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut out = Vec::new();
    for ov in &view.record().overrides {
        let Ok(slot_str) = pack.string_result(ov.slot) else {
            continue;
        };
        let Ok(slot) = tags::Slot::parse(&slot_str) else {
            continue;
        };
        match ov.kind {
            LexOverrideKind::Form => {
                if let Some(fid) = ov.form
                    && let Ok(form) = pack.string_result(fid)
                {
                    grouped_replace.entry(slot_str).or_default().push(form);
                }
            }
            LexOverrideKind::Addition => {
                if let Some(fid) = ov.form
                    && let Ok(form) = pack.string_result(fid)
                {
                    out.push(MorphOverride::Add { slot, form });
                }
            }
            LexOverrideKind::FullTable => {
                if let Some(fid) = ov.form
                    && let Ok(form) = pack.string_result(fid)
                {
                    full_rows.entry(slot_str).or_default().push(form);
                }
            }
            LexOverrideKind::Defective => {
                out.push(MorphOverride::Defective { slot });
            }
        }
    }
    if !full_rows.is_empty() {
        let rows: Vec<MorphRow> = full_rows
            .into_iter()
            .filter_map(|(slot_str, forms)| {
                let slot = tags::Slot::parse(&slot_str).ok()?;
                let forms = forms
                    .into_iter()
                    .map(|text| wurda_morphology::Form {
                        text,
                        runic_text: None,
                        origin: MorphOrigin::Override,
                        rules: Vec::new(),
                    })
                    .collect();
                Some(MorphRow { slot, forms })
            })
            .collect();
        if !rows.is_empty() {
            out.push(MorphOverride::Full { rows });
        }
    }
    for (slot_str, forms) in grouped_replace {
        if let Ok(slot) = tags::Slot::parse(&slot_str) {
            out.push(MorphOverride::Forms { slot, forms });
        }
    }
    out
}

fn generate_morph_paradigm(
    inner: &CoreInner,
    pack: &Pack,
    view: &EntryView,
) -> Option<wurda_morphology::Paradigm> {
    let class = view.class()?;
    let lang = view.lang()?;
    let gender = view.record().gender.as_ref().map(|g| match g.value {
        LexGender::Masc => wurda_morphology::tags::Gender::Masc,
        LexGender::Fem => wurda_morphology::tags::Gender::Fem,
        LexGender::Neut => wurda_morphology::tags::Gender::Neut,
    });
    let stems_vec: Option<Vec<String>> = view.record().stems.as_ref().and_then(|s| {
        s.value
            .iter()
            .map(|&sid| pack.string(sid))
            .collect::<Option<Vec<_>>>()
    });
    let stems_pp = stems_vec.and_then(|v| match v.as_slice() {
        [a, b, c, d] => Some(PrincipalParts {
            present: a.clone(),
            past_sing: b.clone(),
            past_plur: c.clone(),
            past_participle: d.clone(),
        }),
        [a, b, c] => Some(PrincipalParts {
            present: a.clone(),
            past_sing: b.clone(),
            past_plur: c.clone(),
            past_participle: String::new(),
        }),
        _ => None,
    });
    let overrides = build_morph_overrides(pack, view);
    inner
        .morphology
        .generate(&MorphGenerateRequest {
            language: lang,
            lemma: view.lemma(),
            class: &class,
            gender,
            stems: stems_pp.as_ref(),
            overrides: &overrides,
        })
        .ok()
}

/// Resolves forms on demand when an entry stores no materialized rows in the pack.
///
/// Checks [`Pack::resolve_compound_forms`] first (inferred compound forms are computed on demand
/// from the last part's stored table and are not indexed in `FST_FORM`, so `search` and `analyse`
/// on an inflected compound form do not match the compound entry). Falls back to
/// [`generate_morph_paradigm`] for classed entries without stored forms.
fn generate_ondemand_forms(
    inner: &CoreInner,
    pack: &Pack,
    view: &EntryView,
    form_label: &Label,
) -> Vec<(String, ParadigmForm)> {
    let lang = view.lang().unwrap_or_default();
    let pairing_id = default_pairing_for_language(&inner.alphabet, lang);
    let compute_rune_keys = |spell: &str| -> Vec<String> {
        let mut rune_keys = Vec::new();
        if let Some(pid) = pairing_id
            && let Ok(rendered) = inner.alphabet.write(&AlphaWriteRequest::new(spell, pid))
        {
            let key_family = language_settings(lang)
                .rune_key_family
                .unwrap_or(rendered.pairing.orthography.id.as_str());
            let major = rendered
                .pairing
                .orthography
                .version
                .split('.')
                .next()
                .unwrap_or("1");
            rune_keys.push(format!("{key_family}@{major}:{}", rendered.transliteration));
        }
        rune_keys
    };

    let class_rune_endings = language_settings(lang).class_rune_endings;
    let entry_rune_keys = if class_rune_endings {
        rune_bodies(pack, &view.record().rune_keys)
    } else {
        Vec::new()
    };

    if let Ok(Some(compound_rows)) = pack.resolve_compound_forms(view)
        && !compound_rows.is_empty()
    {
        return compound_rows
            .into_iter()
            .map(|row| {
                // Younger Futhark transliterates the yr rune (ᛦ) as ASCII capital 'R'.
                // Use the entry's own rune keys when the form matches the headword so
                // headword and table form stay aligned even on geminate `rr -> R` stems.
                let derived_rt = if class_rune_endings {
                    class_rune_text(&row.form, &row.base_rune_keys).or_else(|| {
                        if row.form == view.lemma() {
                            class_rune_text(&row.form, &entry_rune_keys)
                        } else {
                            None
                        }
                    })
                } else {
                    None
                };
                let spell = derived_rt.as_deref().unwrap_or(row.form.as_str());
                let rune_keys = compute_rune_keys(spell);
                (
                    row.slot,
                    ParadigmForm {
                        form: row.form,
                        runic_text: derived_rt,
                        origin: row.origin.into(),
                        rune_keys,
                        label: form_label.clone(),
                        in_text: None,
                    },
                )
            })
            .collect();
    }

    let Some(paradigm) = generate_morph_paradigm(inner, pack, view) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in paradigm.rows {
        let slot = row.slot.to_string();
        for f in row.forms {
            let runic_text = if class_rune_endings {
                let morph_rt = f.runic_text.filter(|rt| rt != &f.text);
                if morph_rt.is_none() && f.text == view.lemma() {
                    class_rune_text(&f.text, &entry_rune_keys)
                } else {
                    morph_rt
                }
            } else {
                None
            };
            let spell = runic_text.as_deref().unwrap_or(&f.text);
            let rune_keys = compute_rune_keys(spell);
            let origin = match f.origin {
                MorphOrigin::Generated => FormOrigin::Generated,
                MorphOrigin::Override => FormOrigin::Overridden,
            };
            out.push((
                slot.clone(),
                ParadigmForm {
                    form: f.text,
                    runic_text,
                    origin,
                    rune_keys,
                    label: form_label.clone(),
                    in_text: None,
                },
            ));
        }
    }
    out
}

pub(crate) fn ondemand_form_matches(
    inner: &CoreInner,
    pack: &Pack,
    query: &str,
) -> Vec<(EntryView, String)> {
    let lang = match pack.meta().languages.first() {
        Some(l) if language_settings(l).forms_on_demand => l.as_str(),
        _ => return Vec::new(),
    };
    if inner.morphology.classes(lang).is_err() {
        return Vec::new();
    }
    let clean = query.trim().trim_start_matches('*');
    if clean.is_empty() {
        return Vec::new();
    }
    let folded_query = fold_term(clean);
    let mut candidate_lemmas: Vec<(String, Option<String>)> = Vec::new();
    if let Ok(hits) = inner.morphology.analyse(&MorphAnalyseRequest {
        language: lang,
        form: clean,
        max: MAX_ANALYSES,
    }) {
        for h in hits {
            candidate_lemmas.push((h.lemma, Some(h.class)));
        }
    }
    for cand in madr_compound_lemma_candidates(clean) {
        candidate_lemmas.push((cand, Some("noun.c1.m".to_owned())));
    }
    let mut seen_entries = BTreeSet::new();
    let mut out = Vec::new();
    for (cand_lemma, want_class) in candidate_lemmas {
        for entry_ref in pack.by_lemma(&cand_lemma) {
            if !seen_entries.insert(entry_ref.id.clone()) {
                continue;
            }
            if pack
                .forms(&entry_ref.id)
                .is_some_and(|fv| !fv.forms().rows.is_empty())
            {
                continue;
            }
            let Some(view) = pack.entry(&entry_ref.id) else {
                continue;
            };
            let entry_class = view.class();
            if want_class.is_some() && entry_class != want_class {
                continue;
            }
            if let Some(p) = generate_morph_paradigm(inner, pack, &view) {
                for row in p.rows {
                    if row.forms.iter().any(|f| fold_term(&f.text) == folded_query) {
                        out.push((view.clone(), row.slot.to_string()));
                    }
                }
            }
        }
    }
    out.extend(compound_form_matches(pack, clean));
    out
}

/// Finds compounds that share the stored table of their last part. The query is split at every
/// letter: the end has to be a stored form, and its word with the beginning has to be an entry.
pub(crate) fn compound_form_matches(pack: &Pack, query: &str) -> Vec<(EntryView, String)> {
    let folded_query = fold_term(query);
    let mut tried = BTreeSet::new();
    let mut out: Vec<(EntryView, String)> = Vec::new();
    for (at, _) in query.char_indices().skip(1) {
        let (start, end) = query.split_at(at);
        for hit in pack.by_form(end) {
            let lemma = format!("{start}{}", hit.entry.lemma);
            if !tried.insert(fold_term(&lemma)) {
                continue;
            }
            for entry_ref in pack.by_lemma(&lemma) {
                let Some(view) = pack.entry(&entry_ref.id) else {
                    continue;
                };
                let Ok(Some(rows)) = pack.resolve_compound_forms(&view) else {
                    continue;
                };
                for row in rows {
                    let is_new =
                        |(v, slot): &(EntryView, String)| v.id() != view.id() || *slot != row.slot;
                    if fold_term(&row.form) == folded_query && out.iter().all(is_new) {
                        out.push((view.clone(), row.slot));
                    }
                }
            }
        }
    }
    out
}

/// Rune key bodies of a form or entry, without their family.
fn rune_bodies(pack: &Pack, keys: &[RuneKeyRef]) -> Vec<String> {
    keys.iter()
        .filter_map(|key| pack.string(key.body))
        .collect()
}

/// Derives a runic spelling with `ʀ` for the yr rune `ᛦ` from a surface form and its rune keys
/// (`younger-futhark@1:ulfR` or only `ulfR`). `None` when no `r` of the form is a yr rune.
fn class_rune_text(form: &str, rune_keys: &[String]) -> Option<String> {
    let body = rune_keys
        .iter()
        .map(|key| key.split_once(':').map_or(key.as_str(), |(_, body)| body))
        .find(|body| body.contains('R'))?;
    let is_r = |c: char| matches!(c, 'r' | 'R' | 'ʀ');
    let chars: Vec<char> = form.chars().collect();
    let runs: Vec<&[char]> = chars.chunk_by(|a, b| is_r(*a) == is_r(*b)).collect();
    let keys: Vec<&str> = body
        .split(|c| !is_r(c))
        .filter(|run| !run.is_empty())
        .collect();
    if runs.iter().filter(|run| is_r(run[0])).count() != keys.len() {
        // The rune spelling dropped or joined an `r`: only the ending is certain.
        return form
            .strip_suffix('r')
            .filter(|_| body.ends_with('R'))
            .map(|stem| format!("{stem}ʀ"));
    }

    let mut keys = keys.into_iter();
    let mut out = String::with_capacity(form.len() + 2);
    for run in runs {
        let key = if is_r(run[0]) { keys.next() } else { None }.unwrap_or_default();
        // Runs of different length, such as `rr` for `R` or `rR`, are matched from the end.
        let same_length = key.len() == run.len();
        let all_yr = key.contains('R') && !key.contains('r');
        let from_end = key.bytes().rev().take_while(|&b| b == b'R').count();
        for (i, &c) in run.iter().enumerate() {
            let yr = if same_length {
                key.as_bytes()[i] == b'R'
            } else {
                all_yr || i + from_end >= run.len()
            };
            out.push(if yr { 'ʀ' } else { c });
        }
    }
    (out != form).then_some(out)
}

fn class_rune_lemma_text(inner: &CoreInner, pack: &Pack, view: &EntryView) -> Option<String> {
    let lemma = view.lemma();
    if let Some(fv) = pack.forms(view.id()) {
        for row in &fv.forms().rows {
            if pack.string(row.form).as_deref() == Some(lemma) {
                let rune_keys = rune_bodies(pack, &row.rune_keys);
                if let Some(rt) = class_rune_text(lemma, &rune_keys) {
                    return Some(rt);
                }
            }
        }
    }
    if let Ok(Some(compound_rows)) = pack.resolve_compound_forms(view) {
        for row in compound_rows {
            if row.form == lemma
                && let Some(rt) = class_rune_text(lemma, &row.base_rune_keys)
            {
                return Some(rt);
            }
        }
    }
    if let Some(p) = generate_morph_paradigm(inner, pack, view) {
        for row in p.rows {
            for f in row.forms {
                if f.text == lemma
                    && let Some(rt) = f.runic_text
                    && rt != lemma
                {
                    return Some(rt);
                }
            }
        }
    }
    class_rune_text(lemma, &rune_bodies(pack, &view.record().rune_keys))
}

/// Lowercases a transliteration, except `R`, which stands for another rune than `r`.
fn fold_transliteration(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            if c == 'R' {
                vec![c]
            } else {
                c.to_lowercase().collect()
            }
        })
        .collect()
}

/// Label of a spelling in the older runes. Medieval runes have signs of their own, so words carved
/// in them do not attest it.
pub(crate) fn label_for_spelling(
    inner: &CoreInner,
    entry_id: &str,
    transliteration: &str,
) -> Label {
    let target = fold_transliteration(transliteration);
    label_for_carved_word(inner, [entry_id], |ins, carved| {
        !is_medieval_corpus(&ins.corpus) && fold_transliteration(carved) == target
    })
}

/// Label of a word of a text-form pack: attested by the inscriptions of its own place where the
/// linked words of the related language are carved in this spelling.
pub(crate) fn label_for_local_spelling(
    inner: &CoreInner,
    section: &TextFormsSection,
    related_ids: &BTreeSet<String>,
    medieval: bool,
    transliteration: &str,
) -> Label {
    let target = fold_transliteration(transliteration);
    label_for_carved_word(
        inner,
        related_ids.iter().map(String::as_str),
        |ins, carved| {
            is_medieval_corpus(&ins.corpus) == medieval
                && regional::is_same_place(section, &ins.signum)
                && fold_transliteration(carved) == target
        },
    )
}

/// Label of a spelling in medieval runes. The regions are transliterated in different ways, so the
/// letters of the source are first turned into those of the rune rules.
fn label_for_medieval_spelling(inner: &CoreInner, entry_id: &str, transliteration: &str) -> Label {
    label_for_carved_word(inner, [entry_id], |ins, carved| {
        is_medieval_corpus(&ins.corpus)
            && crate::rundata_fmt::normalise_medieval_translit_for_alphabet(&ins.signum, carved)
                == transliteration
    })
}

/// Attested by the inscriptions where a linked word fits, otherwise reconstructed.
fn label_for_carved_word<'a>(
    inner: &CoreInner,
    entry_ids: impl IntoIterator<Item = &'a str>,
    fits: impl Fn(&PackedInscription, &str) -> bool,
) -> Label {
    let Some(ver) = inner.primary_inscriptions_version() else {
        return Label::reconstructed();
    };
    let ver = Some(ver.to_owned());
    let mut seen = BTreeSet::new();
    let mut refs = Vec::new();
    let links = entry_ids
        .into_iter()
        .flat_map(|id| inner.links_for_entry_all(id));
    for (_ip, ins, tok, link) in links {
        let matches = link.kind == "direct"
            && tok
                .normalised
                .as_deref()
                .is_some_and(|carved| fits(ins, carved));
        if matches && seen.insert(ins.id.as_str()) {
            refs.push(InscriptionRef {
                id: ins.id.clone(),
                reading_id: None,
            });
        }
    }
    if refs.is_empty() {
        Label {
            kind: LabelKind::Reconstructed,
            inscriptions: Vec::new(),
            checked_against: ver,
            dictionary_sources: Vec::new(),
        }
    } else {
        Label {
            kind: LabelKind::Attested,
            inscriptions: refs,
            checked_against: ver,
            dictionary_sources: Vec::new(),
        }
    }
}

fn label_for_opt_spelling(
    inner: &CoreInner,
    entry_id: Option<&str>,
    transliteration: &str,
) -> Label {
    match entry_id {
        Some(id) => label_for_spelling(inner, id, transliteration),
        None => label_checked(inner),
    }
}

fn label_for_opt_lemma(inner: &CoreInner, entry_id: Option<&str>, transliteration: &str) -> Label {
    let Some(id) = entry_id else {
        return label_checked(inner);
    };
    let spell_label = label_for_spelling(inner, id, transliteration);
    if spell_label.kind == LabelKind::Attested {
        return spell_label;
    }
    for loaded in &inner.packs {
        if let Some(view) = loaded.pack.entry(id) {
            let entry_label = label_for_entry_view(inner, &loaded.pack, &view);
            if entry_label.kind == LabelKind::Attested {
                return entry_label;
            }
        }
    }
    spell_label
}

fn is_lemma_candidate(inner: &CoreInner, entry_id: Option<&str>, candidate_text: &str) -> bool {
    let Some(id) = entry_id else {
        return false;
    };
    inner.packs.iter().any(|loaded| {
        loaded
            .pack
            .entry(id)
            .is_some_and(|view| view.lemma().trim_start_matches('*') == candidate_text)
    })
}

pub(crate) fn label_for_entry(inner: &CoreInner, entry_id: &str) -> Label {
    let Some(ver) = inner.primary_inscriptions_version() else {
        return Label::reconstructed();
    };
    let ver = Some(ver.to_owned());
    let links = inner.links_for_entry_all(entry_id);
    if links.is_empty() {
        return Label {
            kind: LabelKind::Reconstructed,
            inscriptions: Vec::new(),
            checked_against: ver,
            dictionary_sources: Vec::new(),
        };
    }
    let mut seen = BTreeSet::new();
    let mut refs = Vec::new();
    for (_ip, ins, _, _) in links {
        if seen.insert(ins.id.as_str()) {
            refs.push(InscriptionRef {
                id: ins.id.clone(),
                reading_id: None,
            });
        }
    }
    Label {
        kind: LabelKind::Attested,
        inscriptions: refs,
        checked_against: ver,
        dictionary_sources: Vec::new(),
    }
}

fn label_for_rune_key_inscription(inner: &CoreInner, rune_key: &str) -> Label {
    let Some(ver) = inner.primary_inscriptions_version() else {
        return Label::reconstructed();
    };
    let ver = Some(ver.to_owned());
    let hits = inner.by_rune_key_all(rune_key);
    if hits.is_empty() {
        return Label {
            kind: LabelKind::Reconstructed,
            inscriptions: Vec::new(),
            checked_against: ver,
            dictionary_sources: Vec::new(),
        };
    }
    let mut seen = BTreeSet::new();
    let mut refs = Vec::new();
    for (_ip, ins, _) in hits {
        if seen.insert(ins.id.as_str()) {
            refs.push(InscriptionRef {
                id: ins.id.clone(),
                reading_id: None,
            });
        }
    }
    Label {
        kind: LabelKind::Attested,
        inscriptions: refs,
        checked_against: ver,
        dictionary_sources: Vec::new(),
    }
}

pub(crate) fn entry_full(
    inner: &CoreInner,
    req: &EntryRequest,
) -> Result<EntryResponseWithContext, WurdaError> {
    match entry(inner, req)? {
        EntryResponse::Ambiguous(choices) => Ok(EntryResponseWithContext::Ambiguous(choices)),
        EntryResponse::Found(d) => {
            let d = *d;
            let raw_ctx = regional::contexts_of_word(inner, &d.id)?;
            let attestations = if d.carved_on.is_some() {
                dedupe_and_sort_attestation_contexts(raw_ctx)
            } else {
                raw_ctx
            };
            Ok(EntryResponseWithContext::Found(Box::new(
                EntryDetailWithContext {
                    id: d.id,
                    language: d.language,
                    lemma: d.lemma,
                    pos: d.pos,
                    affix: d.affix,
                    gender: d.gender,
                    class: d.class,
                    no_table_reason: d.no_table_reason,
                    senses: d.senses,
                    etymology: d.etymology,
                    cross_links: d.cross_links,
                    other_spellings: d.other_spellings,
                    regional: d.regional,
                    text_evidence: d.text_evidence,
                    runes: d.runes,
                    runic_spellings: d.runic_spellings,
                    sources: d.sources,
                    review: d.review,
                    label: d.label,
                    attestations,
                    in_text: d.in_text,
                    carved_on: d.carved_on,
                },
            )))
        }
    }
}

pub(crate) fn attests_full(
    inner: &CoreInner,
    id_or_lemma: &str,
    language: Option<&str>,
) -> Result<AttestsDetailResponse, WurdaError> {
    attests_full_query(inner, id_or_lemma, language, &AttestsQuery::default())
}

pub(crate) fn attests_full_query(
    inner: &CoreInner,
    id_or_lemma: &str,
    language: Option<&str>,
    query: &AttestsQuery,
) -> Result<AttestsDetailResponse, WurdaError> {
    let base = attests(inner, id_or_lemma, language)?;
    let all_ctx = regional::contexts_of_word(inner, &base.entry_id)?;
    let has_viking = all_ctx
        .iter()
        .any(|c| c.attestation.corpus.as_deref() == Some(VIKING_AGE_CORPUS_ID));
    let has_medieval = all_ctx.iter().any(|c| {
        c.attestation
            .corpus
            .as_deref()
            .is_some_and(is_medieval_corpus)
    });
    let has_periods = base
        .entry_id
        .split_once('/')
        .is_some_and(|(lang, _)| language_settings(lang).period_counts);
    let period_filter = query
        .period
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let has_query = query.country.is_some()
        || query.region.is_some()
        || period_filter.is_some()
        || query.limit.is_some()
        || query.offset.is_some();

    if !has_periods && !has_viking && !has_medieval && !has_query {
        return Ok(AttestsDetailResponse {
            entry_id: base.entry_id,
            lemma: base.lemma,
            pos: base.pos,
            gloss_preview: base.gloss_preview,
            label: base.label,
            attestations: all_ctx,
            source: base.source,
            sources: base.sources,
            total_inscriptions: None,
            viking_age_inscriptions: None,
            medieval_inscriptions: None,
            has_more: None,
            next_offset: None,
            count_note: None,
            carved_spellings: Vec::new(),
            computed_spelling: None,
        });
    }

    let raw_atts: Vec<Attestation> = all_ctx.iter().map(|c| c.attestation.clone()).collect();
    let lang_code = base.entry_id.split('/').next().unwrap_or("non");
    let computed_spelling = compute_default_spelling(inner, &base.entry_id, &base.lemma, lang_code);

    let country_filter = query
        .country
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let region_filter = query
        .region
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let is_geo_filtered = country_filter.is_some() || region_filter.is_some();
    let is_filtered = is_geo_filtered || period_filter.is_some();

    let mut deduped = dedupe_and_sort_attestation_contexts(all_ctx);
    if is_geo_filtered {
        deduped.retain(|ctx| {
            let Some((_ip, ins)) = inner
                .find_inscriptions_all(&ctx.attestation.inscription_id)
                .into_iter()
                .next()
            else {
                return false;
            };
            if let Some(ref c) = country_filter {
                let matches_c = ins
                    .object
                    .find_place
                    .country
                    .as_deref()
                    .is_some_and(|ic| ic.to_ascii_lowercase() == *c);
                if !matches_c {
                    return false;
                }
            }
            if let Some(ref r) = region_filter
                && !crate::rundata_fmt::matches_region_filter(
                    &ins.signum,
                    ins.object.find_place.district.as_deref(),
                    ins.object.find_place.municipality.as_deref(),
                    ins.object.find_place.parish.as_deref(),
                    ins.object.find_place.place.as_deref(),
                    ins.region_label.as_deref(),
                    r,
                )
            {
                return false;
            }
            true
        });
    }

    // Compute dual period counts on the country/region-filtered set before applying `period`.
    let viking_age_count = deduped
        .iter()
        .filter(|c| c.attestation.corpus.as_deref() == Some(VIKING_AGE_CORPUS_ID))
        .count() as u32;
    let medieval_count = deduped
        .iter()
        .filter(|c| {
            c.attestation
                .corpus
                .as_deref()
                .is_some_and(is_medieval_corpus)
        })
        .count() as u32;
    let show_period_counts = has_periods || has_viking || has_medieval;

    if let Some(ref pf) = period_filter {
        deduped.retain(|ctx| {
            ctx.attestation
                .corpus
                .as_deref()
                .is_some_and(|c| crate::rundata_fmt::period_filter_matches(c, pf))
        });
    }

    let carved_spellings = if is_filtered {
        let allowed_ids: BTreeSet<&str> = deduped
            .iter()
            .map(|c| c.attestation.inscription_id.as_str())
            .collect();
        let filtered_atts: Vec<Attestation> = raw_atts
            .into_iter()
            .filter(|a| allowed_ids.contains(a.inscription_id.as_str()))
            .collect();
        tally_carved_spellings(&filtered_atts, 20)
    } else {
        tally_carved_spellings(&raw_atts, 20)
    };
    let count_note = if is_filtered {
        "Count of matching linked inscriptions in the loaded corpus (filtered)."
    } else {
        "Count of linked inscriptions in the loaded corpus."
    };

    let total = deduped.len();
    let offset = query.offset.unwrap_or(0).min(total);
    let page: Vec<AttestationContext> = match query.limit {
        Some(lim) => deduped.into_iter().skip(offset).take(lim).collect(),
        None => deduped.into_iter().skip(offset).collect(),
    };
    let end = offset + page.len();
    let has_more = end < total;
    let next_offset = has_more.then_some(end);

    Ok(AttestsDetailResponse {
        entry_id: base.entry_id,
        lemma: base.lemma,
        pos: base.pos,
        gloss_preview: base.gloss_preview,
        label: base.label,
        attestations: page,
        source: base.source,
        sources: base.sources,
        total_inscriptions: Some(total as u32),
        viking_age_inscriptions: show_period_counts.then_some(viking_age_count),
        medieval_inscriptions: show_period_counts.then_some(medieval_count),
        has_more: Some(has_more),
        next_offset,
        count_note: Some(count_note.to_owned()),
        carved_spellings,
        computed_spelling,
    })
}

fn build_inscription_full(
    inner: &CoreInner,
    ip: &crate::inscriptions::InscriptionsPack,
    ins: &PackedInscription,
) -> InscriptionDetailWithSpans {
    let is_v1_corp = ins.corpus == crate::inscriptions::DEFAULT_V1_CORPUS_ID;
    let (rendered_runes, per_token) = if is_v1_corp {
        render_inscription_runes_and_spans(inner, ins)
    } else {
        (
            render_inscription_display_runes(inner, ins),
            vec![(None, None); ins.tokens.len()],
        )
    };
    let tokens: Vec<InscriptionTokenWithSpan> = ins
        .tokens
        .iter()
        .zip(per_token)
        .map(|(tok, (tok_runes, runes_span))| {
            let links = tok
                .links
                .iter()
                .map(|link| InscriptionTokenLinkInfo {
                    entry: link.entry.clone(),
                    kind: map_attestation_kind(&link.kind),
                    basis: link.basis.clone(),
                    matched_form: link.matched_form.clone(),
                    sources: link.sources.iter().map(map_attestation_source).collect(),
                })
                .collect();
            InscriptionTokenWithSpan {
                token: InscriptionTokenInfo {
                    index: tok.index,
                    section: tok.section.clone(),
                    raw: tok.raw.clone(),
                    normalised: tok.normalised.clone(),
                    runes: tok_runes,
                    links,
                },
                span: ErrorSpan {
                    start: tok.span_start as usize,
                    end: tok.span_end as usize,
                },
                runes_span,
            }
        })
        .collect();

    let sections = if is_v1_corp {
        Vec::new()
    } else {
        map_inscription_sections(ins)
    };
    let runes_note = inscription_runes_note(ins, rendered_runes.as_deref());
    let corpus = Some(ins.corpus.clone());
    let corpus_label = Some(ins.corpus_label.clone());

    InscriptionDetailWithSpans {
        id: ins.id.clone(),
        signum: ins.signum.clone(),
        rundata_signum: ins.rundata_signum.clone(),
        other_signa: ins.other_signa.clone(),
        object: map_inscription_object(&ins.object),
        dating: InscriptionDatingInfo {
            text: ins.dating.text.clone(),
            period: ins.dating.period.clone(),
            year_from: ins.dating.year_from,
            year_to: ins.dating.year_to,
        },
        transliteration: ins.transliteration.clone(),
        runes: rendered_runes,
        readings: ins
            .readings
            .iter()
            .map(|r| InscriptionReadingInfo {
                kind: r.kind.clone(),
                language_label: r.language_label.clone(),
                text: r.text.clone(),
                source_file: r.source_file.clone(),
                source_signum: r.source_signum.clone(),
            })
            .collect(),
        tokens,
        source: map_inscription_source(&ip.meta().source),
        corpus,
        corpus_label,
        region_label: ins.region_label.clone(),
        source_id: (!is_v1_corp).then(|| ins.source_id.clone()).flatten(),
        source_url: ins.source_url.clone(),
        title_en: ins.title_en.clone(),
        title_de: ins.title_de.clone(),
        certainty_note: ins.certainty_note.clone(),
        sections,
        additional_matches: Vec::new(),
        rune_variant: ins.rune_variant.clone(),
        rune_types_raw: ins.rune_types_raw.clone(),
        runes_note,
    }
}

pub(crate) fn inscription_full(
    inner: &CoreInner,
    id_or_signum: &str,
) -> Result<InscriptionDetailWithSpans, WurdaError> {
    let trimmed = require_non_empty("id_or_signum", id_or_signum)?;
    check_max_chars("id_or_signum", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    if inner.inscriptions.is_empty() {
        return Err(WurdaError::not_available(
            "inscription",
            "inscriptions pack not loaded",
        ));
    }
    let hits = inner.find_inscriptions_all(trimmed);
    let Some((first_ip, first_ins)) = hits.first().copied() else {
        return Err(WurdaError::not_found(trimmed));
    };
    let mut detail = build_inscription_full(inner, first_ip, first_ins);
    if hits.len() > 1 {
        detail.additional_matches = hits
            .into_iter()
            .skip(1)
            .map(|(ip, ins)| build_inscription_full(inner, ip, ins))
            .collect();
    }
    Ok(detail)
}

pub(crate) fn inscriptions(inner: &CoreInner) -> Result<InscriptionsListResponse, WurdaError> {
    let Some(first_ip) = inner.inscriptions.first() else {
        return Err(WurdaError::not_available(
            "inscriptions",
            "inscriptions pack not loaded",
        ));
    };
    let mut items = Vec::new();
    for ip in &inner.inscriptions {
        let ip_source = map_inscription_source(&ip.meta().source);
        for ins in ip.all() {
            let mut linked_entries = BTreeSet::new();
            for tok in &ins.tokens {
                for link in &tok.links {
                    linked_entries.insert(link.entry.as_str());
                }
            }
            let runes = render_inscription_display_runes(inner, ins);
            items.push(InscriptionSummary {
                id: ins.id.clone(),
                signum: ins.signum.clone(),
                find_place: map_find_place(&ins.object.find_place),
                object_type_sv: ins.object.object_type.clone(),
                object_type_en: ins.object.object_type_en.clone(),
                dating: InscriptionDatingInfo {
                    text: ins.dating.text.clone(),
                    period: ins.dating.period.clone(),
                    year_from: ins.dating.year_from,
                    year_to: ins.dating.year_to,
                },
                transliteration: ins.transliteration.clone(),
                runes,
                attests_count: linked_entries.len() as u32,
                rune_variant: ins.rune_variant.clone(),
                corpus: Some(ins.corpus.clone()),
                corpus_label: Some(ins.corpus_label.clone()),
                region_label: ins.region_label.clone(),
                source_url: ins.source_url.clone(),
                title_en: ins.title_en.clone(),
                title_de: ins.title_de.clone(),
                source: Some(ip_source.clone()),
            });
        }
    }
    Ok(InscriptionsListResponse {
        inscriptions: items,
        source: map_inscription_source(&first_ip.meta().source),
        sources: inner.all_inscription_sources(),
    })
}

fn map_inscription_sections(ins: &PackedInscription) -> Vec<InscriptionSectionInfo> {
    ins.sections
        .iter()
        .map(|s| InscriptionSectionInfo {
            label: s.label.clone(),
            variant_group: s.variant_group.clone(),
            period: s.period.clone(),
            lines: s
                .lines
                .iter()
                .map(|l| InscriptionLineInfo {
                    index: l.index,
                    text: l.text.clone(),
                    cleaned: l.cleaned.clone(),
                    runes: l.runes.clone(),
                    runes_basis: l.runes_basis.clone(),
                    runes_reason: l.runes_reason.clone(),
                    damage: l
                        .damage
                        .iter()
                        .map(|d| DamageSpan {
                            kind: d.kind.clone(),
                            start: d.start as usize,
                            end: d.end as usize,
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

const MEDIEVAL_PAIRING: &str = "non.medieval-runes";
const VIKING_AGE_CORPUS_ID: &str = "viking-age";
const MEDIEVAL_CORPUS_ID: &str = "medieval";
const GOTLAND_MEDIEVAL_CORPUS_ID: &str = "gotland-medieval";

fn is_medieval_corpus(corpus: &str) -> bool {
    corpus == MEDIEVAL_CORPUS_ID || corpus == GOTLAND_MEDIEVAL_CORPUS_ID
}

fn viking_age_script_id(ins: &PackedInscription) -> &'static str {
    if ins.rune_variant.iter().any(|v| v == "staveless") {
        "younger-futhark.staveless"
    } else if ins.rune_variant.iter().any(|v| v == "short-twig") {
        "younger-futhark.short-twig"
    } else {
        "younger-futhark.long-branch"
    }
}

fn inscription_runes_note(ins: &PackedInscription, rendered_runes: Option<&str>) -> Option<String> {
    rendered_runes?;
    let mut parts: Vec<String> = Vec::new();
    if ins.corpus == VIKING_AGE_CORPUS_ID {
        if ins.rune_variant.is_empty() {
            parts.push(
                "Rendered from the transliteration in long-branch Younger Futhark; this is not a drawing of the stone (the source does not name a rune variant).".to_owned(),
            );
        }
    } else if is_medieval_corpus(&ins.corpus) {
        let conv = crate::rundata_fmt::medieval_convention_from_signum(&ins.signum);
        let variant_clause = if ins.rune_variant.is_empty() {
            " (the source does not name a rune variant)"
        } else {
            ""
        };
        parts.push(format!(
            "Rendered from the transliteration in medieval runes ({}); this is not a drawing of the inscription{variant_clause}.",
            conv.label()
        ));
        if conv == crate::rundata_fmt::MedievalConvention::Maeshowe
            && ins.transliteration.contains('ø')
        {
            parts.push(
                "In Maeshowe inscriptions, the carved sign for ø is a special form of ᚯ with three strokes; Unicode has no separate character for it."
                    .to_owned(),
            );
        }
        if crate::rundata_fmt::medieval_convention_unsettled(&ins.signum) {
            parts.push(
                "The source does not state whether Norwegian or Danish/Swedish rune shapes were used for s and y in this region; Norwegian values are shown."
                    .to_owned(),
            );
        }
    } else {
        return None;
    }
    if rendered_runes.is_some_and(|r| r.contains('(') || r.contains('[')) {
        parts.push(
            "Parentheses () mark uncertain runes and brackets [] mark restored readings."
                .to_owned(),
        );
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// Strips Latin-capital brace spans `{ ... }` from one token while updating `in_braces`
/// across multi-word spans so no Latin capital is ever drawn as runes.
fn strip_brace_spans(raw: &str, in_braces: &mut bool) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '{' => *in_braces = true,
            '}' => *in_braces = false,
            _ if !*in_braces => out.push(ch),
            _ => {}
        }
    }
    out
}

fn render_medieval_token_runes(
    inner: &CoreInner,
    signum: &str,
    raw: &str,
    in_braces: &mut bool,
) -> Option<String> {
    let stripped = strip_brace_spans(raw, in_braces);
    let trimmed = stripped.trim();
    if trimmed.is_empty()
        || trimmed.contains("...")
        || trimmed.contains("--")
        || trimmed.contains('<')
    {
        return None;
    }
    let mut out = String::new();
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut String| -> bool {
        if buf.is_empty() {
            return true;
        }
        let raw_seg = std::mem::take(buf);
        let mapped = crate::rundata_fmt::normalise_medieval_translit_for_alphabet(signum, &raw_seg);
        if let Ok(runes) = inner
            .alphabet
            .from_transliteration_lenient("medieval-runes", &mapped)
            && !runes.is_empty()
        {
            out.push_str(&runes);
            true
        } else {
            false
        }
    };
    let mut saw_rune = false;
    for ch in trimmed.chars() {
        match ch {
            '(' | ')' | '[' | ']' => {
                if flush(&mut buf, &mut out) && !out.is_empty() {
                    saw_rune = true;
                }
                out.push(ch);
            }
            '^' | '?' => {}
            other => buf.push(other),
        }
    }
    if flush(&mut buf, &mut out) && !out.is_empty() {
        saw_rune = true;
    }
    while out.contains("()") || out.contains("[]") {
        out = out.replace("()", "").replace("[]", "");
    }
    let has_rune = out.chars().any(|c| ('\u{16A0}'..='\u{16F8}').contains(&c));
    (saw_rune && has_rune).then_some(out)
}

fn render_medieval_runes(inner: &CoreInner, ins: &PackedInscription) -> Option<String> {
    let mut parts = Vec::new();
    let mut in_braces = false;
    for tok in &ins.tokens {
        if let Some(runes) =
            render_medieval_token_runes(inner, &ins.signum, &tok.raw, &mut in_braces)
        {
            parts.push(runes);
        }
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

fn render_viking_age_token_runes(inner: &CoreInner, script_id: &str, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains("...")
        || trimmed.contains("--")
        || trimmed.contains('<')
    {
        return None;
    }
    let mut out = String::new();
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut String| -> bool {
        if buf.is_empty() {
            return true;
        }
        let segment = std::mem::take(buf);
        if let Ok(runes) = inner
            .alphabet
            .from_transliteration_lenient(script_id, &segment)
            && !runes.is_empty()
        {
            out.push_str(&runes);
            true
        } else {
            false
        }
    };
    let mut saw_rune = false;
    for ch in trimmed.chars() {
        match ch {
            '(' | ')' | '[' | ']' => {
                if flush(&mut buf, &mut out) && !out.is_empty() {
                    saw_rune = true;
                }
                out.push(ch);
            }
            '^' | '?' => {}
            other => buf.push(other),
        }
    }
    if flush(&mut buf, &mut out) && !out.is_empty() {
        saw_rune = true;
    }
    while out.contains("()") || out.contains("[]") {
        out = out.replace("()", "").replace("[]", "");
    }
    let has_rune = out.chars().any(|c| ('\u{16A0}'..='\u{16F8}').contains(&c));
    (saw_rune && has_rune).then_some(out)
}

fn render_viking_age_runes(inner: &CoreInner, ins: &PackedInscription) -> Option<String> {
    let script_id = viking_age_script_id(ins);
    let mut parts = Vec::new();
    for tok in &ins.tokens {
        if let Some(runes) = render_viking_age_token_runes(inner, script_id, &tok.raw) {
            parts.push(runes);
        }
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

fn render_inscription_display_runes(inner: &CoreInner, ins: &PackedInscription) -> Option<String> {
    if ins.corpus == crate::inscriptions::DEFAULT_V1_CORPUS_ID {
        let (runes, _) = render_inscription_runes_and_spans(inner, ins);
        return runes;
    }
    if ins.corpus == VIKING_AGE_CORPUS_ID {
        return render_viking_age_runes(inner, ins);
    }
    if is_medieval_corpus(&ins.corpus) {
        return render_medieval_runes(inner, ins);
    }
    let parts: Vec<&str> = ins
        .sections
        .iter()
        .flat_map(|s| s.lines.iter())
        .filter_map(|l| l.runes.as_deref())
        .filter(|r| !r.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(" / "))
}

fn attestation_sort_key(a: &Attestation) -> (u8, &str) {
    let rank = if a.kind == AttestationKind::Direct {
        0
    } else {
        1
    };
    (rank, a.inscription_id.as_str())
}

fn dedupe_and_sort_attestations(mut items: Vec<Attestation>) -> Vec<Attestation> {
    items.sort_by(|a, b| attestation_sort_key(a).cmp(&attestation_sort_key(b)));
    let mut seen = BTreeSet::new();
    items.retain(|a| seen.insert(a.inscription_id.clone()));
    items
}

fn dedupe_and_sort_attestation_contexts(
    mut items: Vec<AttestationContext>,
) -> Vec<AttestationContext> {
    items.sort_by(|a, b| {
        attestation_sort_key(&a.attestation).cmp(&attestation_sort_key(&b.attestation))
    });
    let mut seen = BTreeSet::new();
    items.retain(|a| seen.insert(a.attestation.inscription_id.clone()));
    items
}

fn tally_carved_spellings(items: &[Attestation], limit: usize) -> Vec<CarvedSpellingCount> {
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for a in items {
        let key = a
            .token_normalised
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&a.token_raw)
            .to_lowercase();
        if !key.is_empty() {
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let mut pairs: Vec<(String, u32)> = counts.into_iter().collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    pairs.truncate(limit);
    pairs
        .into_iter()
        .map(|(spelling, count)| CarvedSpellingCount {
            spelling,
            count,
            origin: "carved".to_owned(),
        })
        .collect()
}

fn compute_default_spelling(
    inner: &CoreInner,
    entry_id: &str,
    lemma: &str,
    language: &str,
) -> Option<ComputedSpelling> {
    let pairing_id = default_pairing_for_language(&inner.alphabet, language)?;
    let write_text = if language_settings(language).class_rune_endings {
        inner
            .packs
            .iter()
            .find_map(|lp| {
                lp.pack
                    .entry(entry_id)
                    .and_then(|v| class_rune_lemma_text(inner, &lp.pack, &v))
            })
            .unwrap_or_else(|| lemma.to_owned())
    } else {
        lemma.to_owned()
    };
    let rendered = inner
        .alphabet
        .write(&AlphaWriteRequest::new(&write_text, pairing_id))
        .ok()?;
    Some(ComputedSpelling {
        text: write_text,
        runes: rendered.text,
        pairing: pairing_id.to_owned(),
        origin: "computed".to_owned(),
    })
}

pub(crate) fn build_carved_on_summary(
    inner: &CoreInner,
    entry_id: &str,
    lemma: &str,
    language: &str,
    raw_attestations: &[Attestation],
) -> CarvedOnSummary {
    let carved_spellings = tally_carved_spellings(raw_attestations, 10);
    let computed_spelling = compute_default_spelling(inner, entry_id, lemma, language);
    let deduped = dedupe_and_sort_attestations(raw_attestations.to_vec());
    let count = deduped.len() as u32;
    let viking_age_count = deduped
        .iter()
        .filter(|a| a.corpus.as_deref() == Some(VIKING_AGE_CORPUS_ID))
        .count() as u32;
    let medieval_count = deduped
        .iter()
        .filter(|a| a.corpus.as_deref().is_some_and(is_medieval_corpus))
        .count() as u32;
    let show_period_counts =
        language_settings(language).period_counts || viking_age_count > 0 || medieval_count > 0;
    let sample = deduped
        .into_iter()
        .take(5)
        .map(|a| {
            let country = inner
                .find_inscriptions_all(&a.inscription_id)
                .into_iter()
                .next()
                .and_then(|(_, ins)| ins.object.find_place.country.clone());
            CarvedOnSample {
                inscription_id: a.inscription_id,
                signum: a.signum,
                find_place: a.find_place,
                country,
                dating: a.dating,
                token_raw: a.token_raw,
                period: a.period,
            }
        })
        .collect();
    CarvedOnSummary {
        count,
        viking_age_count: show_period_counts.then_some(viking_age_count),
        medieval_count: show_period_counts.then_some(medieval_count),
        count_note: "Count of linked inscriptions in the loaded corpus.".to_owned(),
        sample,
        carved_spellings,
        computed_spelling,
    }
}

type RenderedTokenRunes = (Option<String>, Option<ErrorSpan>);

fn render_inscription_runes_and_spans(
    inner: &CoreInner,
    ins: &PackedInscription,
) -> (Option<String>, Vec<RenderedTokenRunes>) {
    let mut joined = String::new();
    let mut per_token = Vec::with_capacity(ins.tokens.len());
    for tok in &ins.tokens {
        let tok_runes = tok.normalised.as_deref().and_then(|norm| {
            inner
                .alphabet
                .from_transliteration(DEFAULT_SCRIPT, norm)
                .ok()
        });
        let span = if let Some(ref r) = tok_runes {
            if !joined.is_empty() {
                joined.push(' ');
            }
            let start = joined.len();
            joined.push_str(r);
            let end = joined.len();
            Some(ErrorSpan { start, end })
        } else {
            None
        };
        per_token.push((tok_runes, span));
    }
    let full = (!joined.is_empty()).then_some(joined);
    (full, per_token)
}

fn map_find_place(fp: &crate::inscriptions::PackedFindPlace) -> InscriptionFindPlace {
    InscriptionFindPlace {
        place: fp.place.clone(),
        parish: fp.parish.clone(),
        district: fp.district.clone(),
        municipality: fp.municipality.clone(),
        country: fp.country.clone(),
        coordinates: fp.coordinates.map(|c| Coordinates {
            lat: c.lat(),
            lon: c.lon(),
        }),
        unknown_provenance: fp.unknown_provenance.then_some(true),
    }
}

fn map_inscription_object(obj: &crate::inscriptions::PackedObject) -> InscriptionObjectInfo {
    InscriptionObjectInfo {
        object_type: obj.object_type.clone(),
        object_type_sv: obj.object_type.clone(),
        object_type_en: obj.object_type_en.clone(),
        material_type: obj.material_type.clone(),
        material_type_sv: obj.material_type.clone(),
        material_type_en: obj.material_type_en.clone(),
        material: obj.material.clone(),
        material_sv: obj.material.clone(),
        material_en: obj.material_en.clone(),
        find_place: map_find_place(&obj.find_place),
        current_location: obj.current_location.clone(),
        lost: obj.lost,
    }
}

pub(crate) fn attestations_context_for_entry_id(
    inner: &CoreInner,
    entry_id: &str,
) -> Vec<AttestationContext> {
    inner
        .links_for_entry_all(entry_id)
        .into_iter()
        .map(|(ip, ins, tok, link)| map_attestation_context(inner, ip, ins, tok, link))
        .collect()
}

fn map_attestation_context(
    inner: &CoreInner,
    ip: &crate::inscriptions::InscriptionsPack,
    ins: &PackedInscription,
    tok: &PackedToken,
    link: &PackedTokenLink,
) -> AttestationContext {
    let (runes, token_runes_span) = if ins.corpus == crate::inscriptions::DEFAULT_V1_CORPUS_ID {
        let (r, per_token) = render_inscription_runes_and_spans(inner, ins);
        let span = ins
            .tokens
            .iter()
            .position(|t| std::ptr::eq(t, tok))
            .and_then(|idx| per_token.get(idx).and_then(|(_, span)| *span));
        (r, span)
    } else {
        (render_inscription_display_runes(inner, ins), None)
    };
    AttestationContext {
        attestation: map_attestation(ip, ins, tok, link),
        transliteration: ins.transliteration.clone(),
        runes,
        token_span: ErrorSpan {
            start: tok.span_start as usize,
            end: tok.span_end as usize,
        },
        token_runes_span,
    }
}

pub(crate) fn attestations_for_entry_id(inner: &CoreInner, entry_id: &str) -> Vec<Attestation> {
    inner
        .links_for_entry_all(entry_id)
        .into_iter()
        .map(|(ip, ins, tok, link)| map_attestation(ip, ins, tok, link))
        .collect()
}

fn map_attestation(
    ip: &crate::inscriptions::InscriptionsPack,
    ins: &PackedInscription,
    tok: &PackedToken,
    link: &PackedTokenLink,
) -> Attestation {
    let mut place_parts = Vec::new();
    if let Some(p) = &ins.object.find_place.place {
        place_parts.push(p.as_str());
    }
    if let Some(d) = &ins.object.find_place.district {
        place_parts.push(d.as_str());
    }
    if let Some(c) = &ins.object.find_place.country {
        place_parts.push(c.as_str());
    }
    let find_place = (!place_parts.is_empty()).then(|| place_parts.join(", "));
    let reading = ins
        .readings
        .iter()
        .find(|r| r.kind == "fornspr")
        .map(|r| r.text.clone());
    let translation = ins
        .readings
        .iter()
        .find(|r| r.kind == "english" || r.kind == "translation_en")
        .map(|r| r.text.clone());

    Attestation {
        inscription_id: ins.id.clone(),
        signum: ins.signum.clone(),
        object_type: ins.object.object_type.clone(),
        object_type_sv: ins.object.object_type.clone(),
        object_type_en: ins.object.object_type_en.clone(),
        find_place,
        dating: ins.dating.text.clone(),
        token_raw: tok.raw.clone(),
        token_normalised: tok.normalised.clone(),
        kind: map_attestation_kind(&link.kind),
        matched_form: link.matched_form.clone(),
        reading,
        translation,
        basis: link.basis.clone(),
        sources: link.sources.iter().map(map_attestation_source).collect(),
        corpus: Some(ins.corpus.clone()),
        corpus_label: Some(ins.corpus_label.clone()),
        region_label: ins.region_label.clone(),
        source_url: ins.source_url.clone(),
        period: crate::rundata_fmt::corpus_period(&ins.corpus).map(str::to_owned),
        source: Some(map_inscription_source(&ip.meta().source)),
    }
}

fn map_attestation_kind(raw: &str) -> AttestationKind {
    if raw == "direct" {
        AttestationKind::Direct
    } else {
        AttestationKind::Compound
    }
}

fn map_attestation_source(src: &PackedLinkSource) -> AttestationSource {
    match src {
        PackedLinkSource::Rundata {
            database,
            file,
            signum,
        } => AttestationSource::Rundata {
            database: database.clone(),
            file: file.clone(),
            signum: signum.clone(),
        },
        PackedLinkSource::Wiktionary {
            page,
            url,
            dump_date,
            lexicon_pack,
            term,
        } => AttestationSource::Wiktionary {
            page: page.clone(),
            url: url.clone(),
            dump_date: dump_date.clone(),
            lexicon_pack: lexicon_pack.clone(),
            term: term.clone(),
        },
        PackedLinkSource::Corpus {
            database,
            file,
            signum,
            id,
            url,
            ..
        } => AttestationSource::Corpus {
            database: database.clone(),
            file: file.clone(),
            signum: signum.clone(),
            id: id.clone(),
            url: url.clone(),
        },
    }
}

fn summary_from_ref(inner: &CoreInner, pack: &Pack, r: EntryRef) -> EntrySummary {
    let (gender, class, gloss_preview, label) = match pack.entry(&r.id) {
        Some(view) => {
            let (gender, class) = view_meta(&view);
            let gloss = view
                .record()
                .senses
                .first()
                .and_then(|s| s.glosses.first())
                .and_then(|g| pack.string(g.text))
                .unwrap_or_default();
            let label = label_for_entry_view(inner, pack, &view);
            (gender, class, gloss, label)
        }
        None => (None, None, String::new(), label_for_entry(inner, &r.id)),
    };
    EntrySummary {
        id: r.id,
        language: r.lang,
        lemma: r.lemma,
        pos: r.pos.into(),
        gender,
        class,
        gloss_preview,
        label,
    }
}

/// Summary of an entry that is already open.
pub(crate) fn summary_for_view(inner: &CoreInner, pack: &Pack, view: &EntryView) -> EntrySummary {
    let (gender, class) = view_meta(view);
    EntrySummary {
        id: view.id().to_owned(),
        language: view.lang().unwrap_or_default().to_owned(),
        lemma: view.lemma().to_owned(),
        pos: view.record().pos.into(),
        gender,
        class,
        gloss_preview: first_gloss_preview(pack, view),
        label: label_for_entry_view(inner, pack, view),
    }
}

pub(crate) fn view_meta(view: &EntryView) -> (Option<Gender>, Option<String>) {
    let gender = view.record().gender.as_ref().map(|g| Gender::from(g.value));
    let class = view.class();
    (gender, class)
}

pub(crate) fn order_paradigm_slots(
    morphology: &wurda_morphology::Morphology,
    pos: LexPos,
    seen_slots: &[String],
) -> Vec<String> {
    let morph_pos = match pos {
        LexPos::Noun => Some(tags::PartOfSpeech::Noun),
        LexPos::Adj => Some(tags::PartOfSpeech::Adj),
        LexPos::Verb => Some(tags::PartOfSpeech::Verb),
        LexPos::Pron | LexPos::Det => Some(tags::PartOfSpeech::Pron),
        _ => None,
    };
    let Some(mp) = morph_pos else {
        return seen_slots.to_vec();
    };
    let tag_set = morphology.tags();
    let mut ranked: Vec<(usize, &str)> = seen_slots
        .iter()
        .map(|s| {
            let rank = tags::Slot::parse(s)
                .ok()
                .and_then(|slot| tag_set.slot_index(mp, &slot))
                .unwrap_or(usize::MAX);
            (rank, s.as_str())
        })
        .collect();
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    ranked.into_iter().map(|(_, s)| s.to_owned()).collect()
}

fn map_match_kind(kind: LexMatchKind) -> SearchMatchKind {
    match kind {
        LexMatchKind::Headword => SearchMatchKind::Headword,
        LexMatchKind::HeadwordVariant => SearchMatchKind::HeadwordVariant,
        LexMatchKind::HeadwordPrefix => SearchMatchKind::HeadwordPrefix,
        LexMatchKind::HeadwordTypo(edits) => SearchMatchKind::HeadwordTypo { edits },
        LexMatchKind::Gloss { sense } => SearchMatchKind::Gloss { sense },
        LexMatchKind::Form { slot } => SearchMatchKind::Form { slot },
    }
}

pub(crate) fn map_rendering(
    rendered: Rendering,
    entry_id: Option<String>,
    label: Label,
) -> WriteResponse {
    WriteResponse {
        text: rendered.text,
        transliteration: rendered.transliteration,
        entry_id,
        glyphs: rendered
            .glyphs
            .into_iter()
            .map(|g| GlyphInfo {
                letter: g.letter,
                char: g.char,
                variant: g.variant,
                input_span: ErrorSpan {
                    start: g.input_span.start,
                    end: g.input_span.end,
                },
            })
            .collect(),
        alternatives: rendered
            .alternatives
            .into_iter()
            .map(|a| AlternativeInfo {
                text: a.text,
                transliteration: a.transliteration,
                toggled: a
                    .toggled
                    .into_iter()
                    .map(|t| RuleToggleInfo {
                        rule: t.rule,
                        active: t.active,
                    })
                    .collect(),
            })
            .collect(),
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
        warnings: map_warnings(rendered.warnings),
        pairing: map_pairing_ref(&rendered.pairing),
        rule_pack_version: rendered.rule_pack_version,
        basis: map_basis(&rendered.basis),
        direction: rendered.direction,
        label,
        variants: Vec::new(),
    }
}

fn map_warnings(warnings: Vec<wurda_alphabet::Warning>) -> Vec<WarningInfo> {
    warnings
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
        .collect()
}

#[cfg(test)]
mod tests {
    use super::class_rune_text;

    #[test]
    fn class_rune_text_handles_final_medial_and_geminate_yr() {
        assert_eq!(
            class_rune_text("ulfr", &["younger-futhark@1:ulfR".to_owned()]),
            Some("ulfʀ".to_owned())
        );
        assert_eq!(
            class_rune_text("ulfrinn", &["younger-futhark@1:ulfRin".to_owned()]),
            Some("ulfʀinn".to_owned())
        );
        assert_eq!(
            class_rune_text("ulfar", &["younger-futhark@1:ulfaR".to_owned()]),
            Some("ulfaʀ".to_owned())
        );
        assert_eq!(
            class_rune_text("ulfarnir", &["younger-futhark@1:ulfaRniR".to_owned()]),
            Some("ulfaʀniʀ".to_owned())
        );
        assert_eq!(
            class_rune_text("annarr", &["younger-futhark@1:anaR".to_owned()]),
            Some("annaʀʀ".to_owned())
        );
        assert_eq!(
            class_rune_text("atgeirr", &["younger-futhark@1:atkairR".to_owned()]),
            Some("atgeirʀ".to_owned())
        );
        assert_eq!(
            class_rune_text("atgeirrinn", &["younger-futhark@1:atkairRin".to_owned()]),
            Some("atgeirʀinn".to_owned())
        );
        assert_eq!(
            class_rune_text("diūʀ", &["younger-futhark@1:tiuR".to_owned()]),
            None
        );
        assert_eq!(
            class_rune_text("dagr", &["younger-futhark@1:takr".to_owned()]),
            None
        );
    }
}
