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
    map_pairing_ref,
};
use crate::errors::{ErrorSpan, WurdaError};
use crate::labels::Label;
use crate::limits::{
    DEFAULT_LANGUAGE, DEFAULT_PAIRING, DEFAULT_SCRIPT, DEFAULT_SEARCH_LIMIT, MAX_ALTERNATIVES,
    MAX_ANALYSE_CHARS, MAX_ID_OR_LEMMA_CHARS, MAX_SEARCH_LIMIT, MAX_SEARCH_QUERY_CHARS,
    MAX_TRANSLIT_CHARS, check_max_chars, check_read_limits, check_write_text_limits,
    require_non_empty,
};
use crate::types::{
    AlternativeInfo, AnalyseRequest, AnalyseResponse, AnalysisHit, AnalysisSource,
    CandidateSourceKind, EntryDetail, EntryEtymologySummary, EntryGloss, EntryRequest,
    EntryResponse, EntrySense, EntrySummary, EtymologyResponse, EtymologyStepInfo, Gender,
    GlyphInfo, ParadigmForm, ParadigmResponse, ParadigmRow, Pos, ReadCandidate, ReadRequest,
    ReadResponse, ReadWord, RuleToggleInfo, SearchHit, SearchMatchKind, SearchMode, SearchRequest,
    SearchResponse, TraceStepInfo, TranslitRequest, TranslitResponse, WarningInfo, WriteRequest,
    WriteResponse,
};

pub(crate) fn search(inner: &CoreInner, req: &SearchRequest) -> Result<SearchResponse, WurdaError> {
    let trimmed = require_non_empty("query", &req.query)?;
    check_max_chars("query", trimmed, MAX_SEARCH_QUERY_CHARS)?;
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
    let lex_mode = match req.mode {
        SearchMode::Auto => LexSearchMode::Auto,
        SearchMode::Headword => LexSearchMode::Headword,
        SearchMode::Gloss => LexSearchMode::Gloss,
    };

    let query = SearchQuery {
        text: trimmed,
        language: req.language.as_deref(),
        mode: lex_mode,
        limit: effective_limit,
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
            let (gender, class) = entry_meta(pack, &hit.entry.id);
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
                label: Label::reconstructed(),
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
                .map(|(pack, r)| summary_from_ref(pack, r))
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
    let root = summary_from_ref(pack, walk.root);
    let steps = walk
        .steps
        .into_iter()
        .map(|s| EtymologyStepInfo {
            entry: summary_from_ref(pack, s.entry),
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
        label: Label::reconstructed(),
    })
}

pub(crate) fn paradigm(inner: &CoreInner, id: &str) -> Result<ParadigmResponse, WurdaError> {
    let trimmed = require_non_empty("id", id)?;
    check_max_chars("id", trimmed, MAX_ID_OR_LEMMA_CHARS)?;
    let all_indices: Vec<usize> = (0..inner.packs.len()).collect();
    let (pack, view) = lookup_by_id(inner, &all_indices, trimmed)?;
    let record = view.to_owned()?;
    let language = view.lang().unwrap_or_default().to_owned();
    let class = view.class().map(str::to_owned);
    let gender = record.gender.map(|g| g.value.into());
    let pos: Pos = record.pos.into();

    let mut grouped: BTreeMap<String, Vec<ParadigmForm>> = BTreeMap::new();
    let mut first_seen_order = Vec::new();
    if let Some(forms_view) = pack.forms(view.id()) {
        let forms = forms_view.to_owned()?;
        for row in forms.rows {
            let slot = pack
                .string(row.slot)
                .ok_or_else(|| WurdaError::from(PackError::Archive("invalid slot ID".to_owned())))?
                .to_owned();
            if !grouped.contains_key(&slot) {
                first_seen_order.push(slot.clone());
            }
            grouped.entry(slot).or_default().push(ParadigmForm {
                form: row.form,
                origin: row.origin.into(),
                rune_keys: row.rune_keys,
                label: Label::reconstructed(),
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
        entry_id: record.id,
        language,
        lemma: record.lemma,
        pos,
        gender,
        class,
        rows,
        label: Label::reconstructed(),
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
                let class = p
                    .entry(&hit.entry.id)
                    .and_then(|e| e.class().map(str::to_owned));
                if seen.insert((
                    Some(hit.entry.id.clone()),
                    hit.entry.lemma.clone(),
                    slot.clone(),
                )) {
                    analyses.push(AnalysisHit {
                        entry_id: Some(hit.entry.id),
                        lemma: hit.entry.lemma,
                        class,
                        slot,
                        source: AnalysisSource::Pack,
                        score: 1_000_000,
                        undone_rules: Vec::new(),
                        label: Label::reconstructed(),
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
                        label: Label::reconstructed(),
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
                            entry_id: Some(entry_ref.id),
                            lemma: entry_ref.lemma,
                            class: Some(hit.class.clone()),
                            slot: slot_str.clone(),
                            source: AnalysisSource::Analyser,
                            score: hit.score,
                            undone_rules: hit.undone_rules.clone(),
                            label: Label::reconstructed(),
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
    Ok(map_rendering(rendered, entry_id))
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

    let words = reading
        .words
        .into_iter()
        .map(|w| ReadWord {
            runes: w.runes,
            transliteration: w.transliteration,
            rune_key: w.rune_key.into(),
            candidates: w
                .candidates
                .into_iter()
                .map(|c| ReadCandidate {
                    text: c.text,
                    entry_id: c.entry_id,
                    detail: c.detail,
                    source: match c.source {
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
                    },
                    score: c.score,
                    assumptions: c.assumptions,
                    label: Label::reconstructed(),
                })
                .collect(),
            truncated: w.truncated,
        })
        .collect();

    Ok(ReadResponse {
        transliteration: reading.transliteration,
        words,
        warnings: map_warnings(reading.warnings),
        pairing: reading.pairing.as_ref().map(map_pairing_ref),
        rule_pack_version: reading.rule_pack_version,
        label: Label::reconstructed(),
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

fn target_pack_indices(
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
) -> Result<(&'a Pack, EntryView<'a>), WurdaError> {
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
    view: &EntryView<'_>,
    with_runes: bool,
) -> Result<EntryDetail, WurdaError> {
    let record = view.to_owned()?;
    let language = view.lang().unwrap_or_default().to_owned();
    let class = view.class().map(str::to_owned);
    let affix = record.affix.map(|a| format!("{a:?}").to_lowercase());
    let gender = record.gender.map(|g| g.value.into());

    let mut senses = Vec::with_capacity(record.senses.len());
    for s in record.senses {
        let mut glosses = Vec::with_capacity(s.glosses.len());
        for g in s.glosses {
            let glang = pack
                .string(g.lang)
                .ok_or_else(|| {
                    WurdaError::from(PackError::Archive("invalid gloss lang".to_owned()))
                })?
                .to_owned();
            glosses.push(EntryGloss {
                lang: glang,
                text: g.text,
                source: pack.resolve_source(&g.source)?.into(),
                review: pack.resolve_review(&g.review)?.into(),
            });
        }
        let mut tags_vec = Vec::with_capacity(s.tags.len());
        for tid in s.tags {
            let t = pack
                .string(tid)
                .ok_or_else(|| WurdaError::from(PackError::Archive("invalid tag ID".to_owned())))?
                .to_owned();
            tags_vec.push(t);
        }
        senses.push(EntrySense {
            id: s.id,
            glosses,
            tags: tags_vec,
        });
    }

    let etymology = match pack.etymology(view.id()) {
        Some(ev) => EntryEtymologySummary {
            text: ev.archived().text.as_ref().map(|s| s.as_str().to_owned()),
            links: ev.resolved_links()?.into_iter().map(Into::into).collect(),
            descendants: ev.descendants_tree()?.into_iter().map(Into::into).collect(),
        },
        None => EntryEtymologySummary {
            text: None,
            links: Vec::new(),
            descendants: Vec::new(),
        },
    };

    let runes = if with_runes {
        if let Some(pairing_id) = default_pairing_for_language(&inner.alphabet, &language) {
            let rendered = inner
                .alphabet
                .write(&AlphaWriteRequest::new(&record.lemma, pairing_id))?;
            Some(map_rendering(rendered, Some(record.id.clone())))
        } else {
            None
        }
    } else {
        None
    };

    let mut sources = Vec::with_capacity(record.sources.len());
    for src in &record.sources {
        sources.push(pack.resolve_source(src)?.into());
    }
    let review = pack.resolve_review(&record.review)?.into();

    Ok(EntryDetail {
        id: record.id,
        language,
        lemma: record.lemma,
        pos: record.pos.into(),
        affix,
        gender,
        class,
        senses,
        etymology,
        runes,
        sources,
        review,
        label: Label::reconstructed(),
    })
}

fn summary_from_ref(pack: &Pack, r: EntryRef) -> EntrySummary {
    let (gender, class, gloss_preview) = match pack.entry(&r.id) {
        Some(view) => {
            let (gender, class) = view_meta(&view);
            let gloss = view
                .archived()
                .senses
                .first()
                .and_then(|s| s.glosses.first())
                .map(|g| g.text.as_str().to_owned())
                .unwrap_or_default();
            (gender, class, gloss)
        }
        None => (None, None, String::new()),
    };
    EntrySummary {
        id: r.id,
        language: r.lang,
        lemma: r.lemma,
        pos: r.pos.into(),
        gender,
        class,
        gloss_preview,
        label: Label::reconstructed(),
    }
}

fn entry_meta(pack: &Pack, id: &str) -> (Option<Gender>, Option<String>) {
    pack.entry(id)
        .map(|v| view_meta(&v))
        .unwrap_or((None, None))
}

fn view_meta(view: &EntryView<'_>) -> (Option<Gender>, Option<String>) {
    let gender = view
        .to_owned()
        .ok()
        .and_then(|rec| rec.gender.map(|g| Gender::from(g.value)));
    let class = view.class().map(str::to_owned);
    (gender, class)
}

fn is_entry_id(s: &str) -> bool {
    let Some((lang, rest)) = s.split_once('/') else {
        return false;
    };
    if rest.contains('/') || !is_slug_token(lang) {
        return false;
    }
    let Some((slug, num)) = rest.rsplit_once('-') else {
        return false;
    };
    is_slug_token(slug)
        && !num.is_empty()
        && !num.starts_with('0')
        && num.bytes().all(|b| b.is_ascii_digit())
        && num.parse::<u32>().is_ok()
}

fn is_slug_token(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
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

fn map_rendering(rendered: Rendering, entry_id: Option<String>) -> WriteResponse {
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
        label: Label::reconstructed(),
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
