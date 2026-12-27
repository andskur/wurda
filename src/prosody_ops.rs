//! Implementations of `Core::alliterate` and `Core::rhyme` combining `wurda-prosody` with a
//! linear scan over a loaded `wurda-lexicon` pack.

use wurda_lexicon::{Pack, Pos as LexPos, fold_term};
use wurda_prosody::{ProsodyOptions, RhymeKind, Stave};

use crate::core::CoreInner;
use crate::errors::{ErrorCode, ErrorDetails, WurdaError};
use crate::languages::language_settings;
use crate::limits::{
    DEFAULT_LANGUAGE, DEFAULT_PROSODY_LIMIT, MAX_PROSODY_LIMIT, MAX_PROSODY_QUERY_CHARS,
    check_max_chars, require_non_empty,
};
use crate::ops::label_for_entry_view;
use crate::types::{
    AlliterateRequest, AlliterateResponse, Gender, Pos, ProsodyHit, RhymeKindInfo, RhymeRequest,
    RhymeResponse, RimeInfo, StaveInfo,
};

struct RawMatch {
    folded: String,
    entry_id: String,
    entry_idx: u32,
    pos: Pos,
    skipped_prefix: Option<String>,
}

pub(crate) fn alliterate(
    inner: &CoreInner,
    req: &AlliterateRequest,
) -> Result<AlliterateResponse, WurdaError> {
    let trimmed = require_non_empty("word", &req.word)?;
    check_max_chars("word", trimmed, MAX_PROSODY_QUERY_CHARS)?;
    require_prosody(req.language.as_deref())?;
    let limit = resolve_limit(req.limit)?;
    let (language, pack) = resolve_pack(inner, req.language.as_deref())?;

    let opts = ProsodyOptions {
        prefix_skip: req.prefix_skip,
        same_vowel: req.same_vowel,
        norse: req.norse,
        loose: false,
    };
    let query_norm = inner.prosody.normalise(language, trimmed)?;
    let query_is_verb = query_has_verb(&inner.prosody, language, pack, &query_norm);
    let query_stressed = inner
        .prosody
        .stressed_part(language, trimmed, query_is_verb, opts, |cand| {
            is_non_affix_lemma(&inner.prosody, language, pack, cand)
        })?
        .ok_or_else(|| {
            WurdaError::invalid_input(Some("word"), format!("invalid prosody query '{trimmed}'"))
        })?;
    let query_stave = inner.prosody.stave(&query_stressed, opts)?.ok_or_else(|| {
        WurdaError::invalid_input(
            Some("word"),
            format!("query '{trimmed}' has no extractable stave"),
        )
    })?;

    let mut matches = Vec::new();
    let mut same_root_hidden = 0usize;
    for idx in 0..pack.entry_count() {
        let Some(view) = pack.entry_by_index(idx) else {
            continue;
        };
        if view.lang() != Some(language) || view.record().affix.is_some() {
            continue;
        }
        let lemma = view.lemma();
        if is_affix_lemma(lemma) {
            continue;
        }
        let pos = Pos::from(view.record().pos);
        if !req.pos.is_empty() && !req.pos.contains(&pos) {
            continue;
        }
        let Some(cand_stressed) =
            inner
                .prosody
                .stressed_part(language, lemma, pos == Pos::Verb, opts, |cand| {
                    is_non_affix_lemma(&inner.prosody, language, pack, cand)
                })?
        else {
            continue;
        };
        if is_same_normalised(&cand_stressed, &query_norm) {
            continue;
        }
        let Some(cand_stave) = inner.prosody.stave(&cand_stressed, opts)? else {
            continue;
        };
        if inner.prosody.alliterates(&query_stave, &cand_stave, opts) {
            if !req.same_root && inner.prosody.same_root(&query_stressed, &cand_stressed)? {
                same_root_hidden += 1;
                continue;
            }
            matches.push(RawMatch {
                folded: fold_term(lemma),
                entry_id: view.id().to_owned(),
                entry_idx: idx,
                pos,
                skipped_prefix: cand_stressed.skipped_prefix,
            });
        }
    }

    let (hits, total, truncated) = finalize_hits(inner, pack, language, matches, limit);
    let stave = match query_stave {
        Stave::Vowel(v) => StaveInfo::Vowel(v),
        Stave::Consonant(c) => StaveInfo::Consonant(c),
    };
    Ok(AlliterateResponse {
        language: language.to_owned(),
        stressed: query_stressed.remainder,
        skipped_prefix: query_stressed.skipped_prefix,
        stave,
        hits,
        total,
        truncated,
        same_root_hidden,
    })
}

/// Refuses a language that has no rules for alliteration, rhyme and metre.
pub(crate) fn require_prosody(language: Option<&str>) -> Result<(), WurdaError> {
    let Some(code) = language.filter(|l| language_settings(l).no_prosody) else {
        return Ok(());
    };
    let name = crate::language_name(code).unwrap_or(code);
    Err(WurdaError {
        code: ErrorCode::NotAvailable,
        message: format!("alliteration, rhyme and metre are not available for {name} ({code})"),
        details: Box::new(ErrorDetails {
            field: Some("language".to_owned()),
            ..ErrorDetails::default()
        }),
    })
}

pub(crate) fn rhyme(inner: &CoreInner, req: &RhymeRequest) -> Result<RhymeResponse, WurdaError> {
    require_prosody(req.language.as_deref())?;
    let trimmed = require_non_empty("word", &req.word)?;
    check_max_chars("word", trimmed, MAX_PROSODY_QUERY_CHARS)?;
    let limit = resolve_limit(req.limit)?;
    let (language, pack) = resolve_pack(inner, req.language.as_deref())?;

    let opts = ProsodyOptions {
        prefix_skip: req.prefix_skip,
        same_vowel: false,
        norse: false,
        loose: req.loose,
    };
    let kind = if req.half {
        RhymeKind::Half
    } else {
        RhymeKind::Full
    };
    let query_norm = inner.prosody.normalise(language, trimmed)?;
    let query_is_verb = query_has_verb(&inner.prosody, language, pack, &query_norm);
    let query_stressed = inner
        .prosody
        .stressed_part(language, trimmed, query_is_verb, opts, |cand| {
            is_non_affix_lemma(&inner.prosody, language, pack, cand)
        })?
        .ok_or_else(|| {
            WurdaError::invalid_input(Some("word"), format!("invalid prosody query '{trimmed}'"))
        })?;
    let query_rime = inner.prosody.rime(&query_stressed, opts)?.ok_or_else(|| {
        WurdaError::invalid_input(
            Some("word"),
            format!("query '{trimmed}' has no vowel nucleus for rhyme"),
        )
    })?;

    let mut matches = Vec::new();
    let mut same_root_hidden = 0usize;
    for idx in 0..pack.entry_count() {
        let Some(view) = pack.entry_by_index(idx) else {
            continue;
        };
        if view.lang() != Some(language) || view.record().affix.is_some() {
            continue;
        }
        let lemma = view.lemma();
        if is_affix_lemma(lemma) {
            continue;
        }
        let pos = Pos::from(view.record().pos);
        if !req.pos.is_empty() && !req.pos.contains(&pos) {
            continue;
        }
        let Some(cand_stressed) =
            inner
                .prosody
                .stressed_part(language, lemma, pos == Pos::Verb, opts, |cand| {
                    is_non_affix_lemma(&inner.prosody, language, pack, cand)
                })?
        else {
            continue;
        };
        if is_same_normalised(&cand_stressed, &query_norm) {
            continue;
        }
        let Some(cand_rime) = inner.prosody.rime(&cand_stressed, opts)? else {
            continue;
        };
        if inner
            .prosody
            .rhymes(language, &query_rime, &cand_rime, kind, opts)?
        {
            if !req.same_root && inner.prosody.same_root(&query_stressed, &cand_stressed)? {
                same_root_hidden += 1;
                continue;
            }
            matches.push(RawMatch {
                folded: fold_term(lemma),
                entry_id: view.id().to_owned(),
                entry_idx: idx,
                pos,
                skipped_prefix: cand_stressed.skipped_prefix,
            });
        }
    }

    let (hits, total, truncated) = finalize_hits(inner, pack, language, matches, limit);
    Ok(RhymeResponse {
        language: language.to_owned(),
        stressed: query_stressed.remainder,
        skipped_prefix: query_stressed.skipped_prefix,
        rime: RimeInfo {
            nucleus: query_rime.nucleus,
            coda: query_rime.coda,
        },
        kind: if req.half {
            RhymeKindInfo::Half
        } else {
            RhymeKindInfo::Full
        },
        loose: req.loose,
        hits,
        total,
        truncated,
        same_root_hidden,
    })
}

pub(crate) struct WordProsody {
    pub(crate) stave: Option<Stave>,
    pub(crate) rime: Option<wurda_prosody::Rime>,
    pub(crate) rime_total: usize,
}

pub(crate) fn word_prosody(
    inner: &CoreInner,
    language: &str,
    lemma: &str,
    is_verb: bool,
) -> Result<WordProsody, WurdaError> {
    if language_settings(language).no_prosody {
        return Ok(WordProsody {
            stave: None,
            rime: None,
            rime_total: 0,
        });
    }
    let opts = ProsodyOptions {
        prefix_skip: true,
        same_vowel: false,
        norse: false,
        loose: false,
    };
    let Some(&pack_idx) = inner.lang_to_pack.get(language) else {
        return Err(WurdaError::unknown_language(language));
    };
    let pack = &inner.packs[pack_idx].pack;
    let Some(stressed) = inner
        .prosody
        .stressed_part(language, lemma, is_verb, opts, |cand| {
            is_non_affix_lemma(&inner.prosody, language, pack, cand)
        })?
    else {
        return Ok(WordProsody {
            stave: None,
            rime: None,
            rime_total: 0,
        });
    };
    let stave = inner.prosody.stave(&stressed, opts)?;
    let rime = inner.prosody.rime(&stressed, opts)?;
    let rime_total = if let Some(ref query_rime) = rime {
        let query_norm = inner.prosody.normalise(language, lemma)?;
        let mut count = 0usize;
        for idx in 0..pack.entry_count() {
            let Some(view) = pack.entry_by_index(idx) else {
                continue;
            };
            if view.lang() != Some(language) || view.record().affix.is_some() {
                continue;
            }
            let cand_lemma = view.lemma();
            if is_affix_lemma(cand_lemma) {
                continue;
            }
            let cand_pos = Pos::from(view.record().pos);
            let Some(cand_stressed) = inner.prosody.stressed_part(
                language,
                cand_lemma,
                cand_pos == Pos::Verb,
                opts,
                |cand| is_non_affix_lemma(&inner.prosody, language, pack, cand),
            )?
            else {
                continue;
            };
            if is_same_normalised(&cand_stressed, &query_norm) {
                continue;
            }
            let Some(cand_rime) = inner.prosody.rime(&cand_stressed, opts)? else {
                continue;
            };
            if inner
                .prosody
                .rhymes(language, query_rime, &cand_rime, RhymeKind::Full, opts)?
                && !inner.prosody.same_root(&stressed, &cand_stressed)?
            {
                count += 1;
            }
        }
        count
    } else {
        0
    };
    Ok(WordProsody {
        stave,
        rime,
        rime_total,
    })
}

fn resolve_limit(limit: u16) -> Result<usize, WurdaError> {
    if limit > MAX_PROSODY_LIMIT {
        return Err(WurdaError::input_too_long(
            "limit",
            usize::from(MAX_PROSODY_LIMIT),
        ));
    }
    Ok(usize::from(if limit == 0 {
        DEFAULT_PROSODY_LIMIT
    } else {
        limit
    }))
}

fn resolve_pack<'a>(
    inner: &'a CoreInner,
    req_lang: Option<&'a str>,
) -> Result<(&'a str, &'a Pack), WurdaError> {
    let language = req_lang.unwrap_or(DEFAULT_LANGUAGE);
    let Some(&pack_idx) = inner.lang_to_pack.get(language) else {
        return Err(WurdaError::unknown_language(language));
    };
    Ok((language, &inner.packs[pack_idx].pack))
}

fn is_same_normalised(stressed: &wurda_prosody::Stressed, query_norm: &str) -> bool {
    match stressed.skipped_prefix.as_deref() {
        None => stressed.remainder == query_norm,
        Some(prefix) => {
            query_norm.len() == prefix.len() + stressed.remainder.len()
                && query_norm.starts_with(prefix)
                && query_norm[prefix.len()..] == stressed.remainder
        }
    }
}

fn is_affix_lemma(lemma: &str) -> bool {
    let body = lemma.trim().strip_prefix('*').unwrap_or(lemma.trim());
    body.starts_with('-') || body.ends_with('-')
}

pub(crate) fn is_non_affix_lemma(
    prosody: &wurda_prosody::Prosody,
    language: &str,
    pack: &Pack,
    cand: &str,
) -> bool {
    pack.by_lemma(cand).iter().any(|r| {
        !is_affix_lemma(&r.lemma)
            && prosody.normalise(language, &r.lemma).ok().as_deref() == Some(cand)
            && pack
                .entry(&r.id)
                .is_some_and(|v| v.record().affix.is_none())
    })
}

fn query_has_verb(
    prosody: &wurda_prosody::Prosody,
    language: &str,
    pack: &Pack,
    query_norm: &str,
) -> bool {
    pack.by_lemma(query_norm).iter().any(|r| {
        r.pos == LexPos::Verb
            && !is_affix_lemma(&r.lemma)
            && prosody.normalise(language, &r.lemma).ok().as_deref() == Some(query_norm)
            && pack
                .entry(&r.id)
                .is_some_and(|v| v.record().affix.is_none())
    })
}

fn finalize_hits(
    inner: &CoreInner,
    pack: &Pack,
    language: &str,
    mut matches: Vec<RawMatch>,
    limit: usize,
) -> (Vec<ProsodyHit>, usize, bool) {
    matches.sort_by(|a, b| {
        a.folded
            .cmp(&b.folded)
            .then_with(|| a.entry_id.cmp(&b.entry_id))
    });
    let total = matches.len();
    let truncated = total > limit;
    matches.truncate(limit);

    let hits = matches
        .into_iter()
        .filter_map(|m| {
            let view = pack.entry_by_index(m.entry_idx)?;
            let gender = view.record().gender.as_ref().map(|g| Gender::from(g.value));
            let class = view.class();
            let gloss_preview = view
                .record()
                .senses
                .first()
                .and_then(|s| s.glosses.first())
                .and_then(|g| pack.string(g.text))
                .unwrap_or_default();
            let label = label_for_entry_view(inner, pack, &view);
            Some(ProsodyHit {
                entry_id: m.entry_id,
                language: language.to_owned(),
                lemma: view.lemma().to_owned(),
                pos: m.pos,
                gender,
                class,
                skipped_prefix: m.skipped_prefix,
                gloss_preview,
                label,
            })
        })
        .collect();
    (hits, total, truncated)
}
