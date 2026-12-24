//! Implementations of all `Core` query, morphology, and runic operations.

use std::collections::{BTreeMap, BTreeSet};

use wurda_alphabet::{
    CandidateSource, HitKind as AlphaHitKind, ReadRequest as AlphaReadRequest, Rendering,
    WriteRequest as AlphaWriteRequest,
};
use wurda_lexicon::{
    EntryRef, EntryView, HitKind as LexHitKind, MatchKind as LexMatchKind, Pack, PackError,
    Pos as LexPos, SearchMode as LexSearchMode, SearchQuery,
};
use wurda_morphology::{AnalyseRequest as MorphAnalyseRequest, MAX_ANALYSES, tags};

use crate::adapter::PackLexiconAdapter;
use crate::core::{
    CoreInner, default_pairing, default_pairing_for_language, default_script, map_basis,
    map_inscription_source, map_pairing_ref,
};
use crate::errors::{ErrorCode, ErrorDetails, ErrorSpan, WurdaError};
use crate::inscriptions::{PackedInscription, PackedLinkSource, PackedToken, PackedTokenLink};
use crate::labels::{InscriptionRef, Label, LabelKind};
use crate::limits::{
    DEFAULT_LANGUAGE, DEFAULT_PAIRING, DEFAULT_SCRIPT, DEFAULT_SEARCH_LIMIT, MAX_ALTERNATIVES,
    MAX_ANALYSE_CHARS, MAX_ID_OR_LEMMA_CHARS, MAX_SEARCH_LIMIT, MAX_SEARCH_QUERY_CHARS,
    MAX_TRANSLIT_CHARS, check_max_chars, check_read_limits, check_write_text_limits, is_entry_id,
    require_non_empty,
};
use crate::types::{
    AlternativeInfo, AnalyseRequest, AnalyseResponse, AnalysisHit, AnalysisSource, Attestation,
    AttestationContext, AttestationKind, AttestationSource, AttestsDetailResponse, AttestsResponse,
    CandidateSourceKind, Coordinates, DamageSpan, EntryDetail, EntryDetailWithContext,
    EntryEtymologySummary, EntryGloss, EntryRequest, EntryResponse, EntryResponseWithContext,
    EntrySense, EntrySummary, EtymologyResponse, EtymologyStepInfo, Gender, GlyphInfo,
    InscriptionDatingInfo, InscriptionDetail, InscriptionDetailWithSpans, InscriptionFindPlace,
    InscriptionLineInfo, InscriptionObjectInfo, InscriptionReadingInfo, InscriptionSectionInfo,
    InscriptionSummary, InscriptionTokenInfo, InscriptionTokenLinkInfo, InscriptionTokenWithSpan,
    InscriptionsListResponse, ParadigmForm, ParadigmResponse, ParadigmRow, Pos, ReadCandidate,
    ReadRequest, ReadResponse, ReadWord, RuleToggleInfo, SearchHit, SearchMatchKind, SearchMode,
    SearchRequest, SearchResponse, TraceStepInfo, TranslitRequest, TranslitResponse, WarningInfo,
    WriteRequest, WriteResponse,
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
    let trimmed = req.query.trim();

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
    let mut truncated = false;
    for idx in pack_indices {
        let pack = &inner.packs[idx].pack;
        let res = pack.search(&query)?;
        if res.truncated {
            truncated = true;
        }
        for hit in res.hits {
            if req.attested_only && !inner.is_entry_attested_any(&hit.entry.id) {
                continue;
            }
            let (gender, class) = entry_meta(pack, &hit.entry.id);
            let label = label_for_entry(inner, &hit.entry.id);
            hits.push(SearchHit {
                entry_id: hit.entry.id,
                language: hit.entry.lang,
                lemma: hit.entry.lemma,
                pos: hit.entry.pos.into(),
                gender,
                class,
                matched: map_match_kind(hit.matched),
                score: hit.score,
                gloss_preview: hit.gloss_preview,
                label,
            });
        }
    }

    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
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

    if trimmed.contains('/') {
        let (pack, view) = lookup_by_id(inner, &pack_indices, trimmed)?;
        let detail = build_entry_detail(inner, pack, &view, req.with_runes)?;
        return Ok(EntryResponse::Found(Box::new(detail)));
    }

    let mut matches: Vec<(&Pack, EntryRef)> = Vec::new();
    for idx in pack_indices {
        let pack = &inner.packs[idx].pack;
        for entry_ref in pack.by_lemma(trimmed) {
            matches.push((pack, entry_ref));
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

    let entry_label = label_for_entry(inner, &entry_id);
    let form_label = label_checked(inner);
    let mut grouped: BTreeMap<String, Vec<ParadigmForm>> = BTreeMap::new();
    let mut first_seen_order = Vec::new();
    if let Some(forms_view) = pack.forms(view.id()) {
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
            grouped.entry(slot).or_default().push(ParadigmForm {
                form,
                origin: row.origin.into(),
                rune_keys,
                label: form_label.clone(),
            });
        }
    }

    let ordered_slots = order_paradigm_slots(&inner.morphology, record.pos, &first_seen_order);
    let rows = ordered_slots
        .into_iter()
        .filter_map(|slot| {
            grouped
                .remove(&slot)
                .map(|forms| ParadigmRow { slot, forms })
        })
        .collect();

    Ok(ParadigmResponse {
        entry_id,
        language,
        lemma,
        pos,
        gender,
        class,
        rows,
        label: entry_label,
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

    if let Some(p) = pack {
        for hit in p.by_form(clean_form) {
            if let LexHitKind::Form { slot, .. } = hit.kind {
                let class = p.entry(&hit.entry.id).and_then(|e| e.class());
                if seen.insert((
                    Some(hit.entry.id.clone()),
                    hit.entry.lemma.clone(),
                    slot.clone(),
                )) {
                    analyses.push(AnalysisHit {
                        label: label_for_entry(inner, &hit.entry.id),
                        entry_id: Some(hit.entry.id),
                        lemma: hit.entry.lemma,
                        class,
                        slot,
                        source: AnalysisSource::Pack,
                        score: 1_000_000,
                        undone_rules: Vec::new(),
                    });
                }
            }
        }
    }

    if analyses.is_empty() && has_tables {
        let morph_hits = inner.morphology.analyse(&MorphAnalyseRequest {
            language: lang,
            form: clean_form,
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
                        });
                    }
                }
            }
        }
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

    let (text, entry_id, entry_lang) = if is_entry_id(trimmed) {
        let all_indices: Vec<usize> = (0..inner.packs.len()).collect();
        let (_pack, view) = lookup_by_id(inner, &all_indices, trimmed)?;
        let lemma = view.lemma().to_owned();
        check_write_text_limits(&lemma)?;
        let lang = view.lang().map(str::to_owned);
        (lemma, Some(view.id().to_owned()), lang)
    } else {
        (trimmed.to_owned(), None, None)
    };

    let pairing_id = match req.pairing.as_deref() {
        Some(p) => p,
        None => match entry_lang.as_deref() {
            Some(lang) => default_pairing_for_language(&inner.alphabet, lang)
                .ok_or_else(|| WurdaError::unknown_language(lang))?,
            None => default_pairing(&inner.alphabet).unwrap_or(DEFAULT_PAIRING),
        },
    };

    let alpha_req = AlphaWriteRequest {
        text: &text,
        pairing: pairing_id,
        separator: req.separator,
        direction: req.direction,
        max_alternatives: req.max_alternatives,
        trace: req.trace,
    };
    let rendered = inner.alphabet.write(&alpha_req)?;
    let label = label_for_opt_spelling(inner, entry_id.as_deref(), &rendered.transliteration);
    Ok(map_rendering(rendered, entry_id, label))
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
                            label_for_opt_spelling(inner, c.entry_id.as_deref(), &w.transliteration)
                        }
                        CandidateSourceKind::Known => {
                            if is_lemma_candidate(inner, c.entry_id.as_deref(), &c.text) {
                                label_for_opt_spelling(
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
                    ReadCandidate {
                        text: c.text,
                        entry_id: c.entry_id,
                        detail: c.detail,
                        source,
                        score: c.score,
                        assumptions: c.assumptions,
                        label,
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

    Ok(ReadResponse {
        transliteration: reading.transliteration,
        words,
        warnings: map_warnings(reading.warnings),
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
            .map(|idx| vec![idx])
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

    let mut senses = Vec::with_capacity(record.senses.len());
    for s in &record.senses {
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
        senses.push(EntrySense {
            id: pack.string_result(s.id)?,
            glosses,
            tags: tags_vec,
        });
    }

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

    let label = label_for_entry(inner, &id);
    let entry_attestations = attestations_for_entry_id(inner, &id);

    let runes = if with_runes {
        if let Some(pairing_id) = default_pairing_for_language(&inner.alphabet, &language) {
            let rendered = inner
                .alphabet
                .write(&AlphaWriteRequest::new(&lemma, pairing_id))?;
            let rune_label = label_for_spelling(inner, &id, &rendered.transliteration);
            Some(map_rendering(rendered, Some(id.clone()), rune_label))
        } else {
            None
        }
    } else {
        None
    };

    let mut sources = Vec::with_capacity(record.sources.len());
    for &src in &record.sources {
        sources.push(pack.resolve_source_id(src)?.into());
    }
    let review = pack.resolve_review_id(record.review)?.into();

    Ok(EntryDetail {
        id,
        language,
        lemma,
        pos: record.pos.into(),
        affix,
        gender,
        class,
        senses,
        etymology,
        runes,
        sources,
        review,
        label,
        attestations: entry_attestations,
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
    let attestations = attestations_for_entry_id(inner, &detail.id);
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
    Ok(AttestsResponse {
        entry_id: detail.id,
        lemma: detail.lemma,
        pos: detail.pos,
        gloss_preview,
        label: detail.label,
        attestations,
        source: primary_source,
        sources,
    })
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
    Ok(attestations_for_entry_id(inner, &resolved_id))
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
        },
        None => Label::reconstructed(),
    }
}

pub(crate) fn label_for_spelling(
    inner: &CoreInner,
    entry_id: &str,
    transliteration: &str,
) -> Label {
    let Some(ver) = inner.primary_inscriptions_version() else {
        return Label::reconstructed();
    };
    let ver = Some(ver.to_owned());
    let target = transliteration.to_lowercase();
    let mut seen = BTreeSet::new();
    let mut refs = Vec::new();
    for (_ip, ins, tok, link) in inner.links_for_entry_all(entry_id) {
        if link.kind != "direct" {
            continue;
        }
        let matches = tok
            .normalised
            .as_deref()
            .is_some_and(|n| n.to_lowercase() == target);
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
        }
    } else {
        Label {
            kind: LabelKind::Attested,
            inscriptions: refs,
            checked_against: ver,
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
            let attestations = attestations_context_for_entry_id(inner, &d.id);
            Ok(EntryResponseWithContext::Found(Box::new(
                EntryDetailWithContext {
                    id: d.id,
                    language: d.language,
                    lemma: d.lemma,
                    pos: d.pos,
                    affix: d.affix,
                    gender: d.gender,
                    class: d.class,
                    senses: d.senses,
                    etymology: d.etymology,
                    runes: d.runes,
                    sources: d.sources,
                    review: d.review,
                    label: d.label,
                    attestations,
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
    let base = attests(inner, id_or_lemma, language)?;
    let attestations = attestations_context_for_entry_id(inner, &base.entry_id);
    Ok(AttestsDetailResponse {
        entry_id: base.entry_id,
        lemma: base.lemma,
        pos: base.pos,
        gloss_preview: base.gloss_preview,
        label: base.label,
        attestations,
        source: base.source,
        sources: base.sources,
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

fn render_inscription_display_runes(inner: &CoreInner, ins: &PackedInscription) -> Option<String> {
    if ins.corpus == crate::inscriptions::DEFAULT_V1_CORPUS_ID {
        let (runes, _) = render_inscription_runes_and_spans(inner, ins);
        return runes;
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

fn attestations_context_for_entry_id(inner: &CoreInner, entry_id: &str) -> Vec<AttestationContext> {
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

fn attestations_for_entry_id(inner: &CoreInner, entry_id: &str) -> Vec<Attestation> {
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
    let (gender, class, gloss_preview) = match pack.entry(&r.id) {
        Some(view) => {
            let (gender, class) = view_meta(&view);
            let gloss = view
                .record()
                .senses
                .first()
                .and_then(|s| s.glosses.first())
                .and_then(|g| pack.string(g.text))
                .unwrap_or_default();
            (gender, class, gloss)
        }
        None => (None, None, String::new()),
    };
    let label = label_for_entry(inner, &r.id);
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

fn entry_meta(pack: &Pack, id: &str) -> (Option<Gender>, Option<String>) {
    pack.entry(id)
        .map(|v| view_meta(&v))
        .unwrap_or((None, None))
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
        LexMatchKind::HeadwordPrefix => SearchMatchKind::HeadwordPrefix,
        LexMatchKind::HeadwordTypo(edits) => SearchMatchKind::HeadwordTypo { edits },
        LexMatchKind::Gloss { sense } => SearchMatchKind::Gloss { sense },
        LexMatchKind::Form { slot } => SearchMatchKind::Form { slot },
    }
}

fn map_rendering(rendered: Rendering, entry_id: Option<String>, label: Label) -> WriteResponse {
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
