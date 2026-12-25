//! Implementation of `Core::compare`, composing existing lookup, paradigm, runes,
//! attestation, and prosody operations with no new linguistic rules.

use std::collections::BTreeSet;

use wurda_prosody::{ProsodyOptions, RhymeKind, Rime, Stave};

use crate::core::CoreInner;
use crate::errors::{ErrorCode, ErrorDetails, WurdaError};
use crate::limits::is_entry_id;
use crate::ops;
use crate::prosody_ops;
use crate::types::{
    AttestationKind, CompareAlliterationGroup, CompareAmbiguous, CompareAttestation,
    CompareCaseScope, CompareCases, CompareRequest, CompareResponse, CompareResult,
    CompareRhymeGroup, CompareRime, CompareWord, EntryDetail, EntryRequest, EntryResponse,
    ParadigmRow, Pos, RimeInfo, StaveInfo,
};

const MIN_COMPARE_WORDS: usize = 2;
const MAX_COMPARE_WORDS: usize = 8;

pub(crate) fn compare(
    inner: &CoreInner,
    req: &CompareRequest,
) -> Result<CompareResponse, WurdaError> {
    if req.words.len() < MIN_COMPARE_WORDS {
        return Err(WurdaError::invalid_input(
            Some("words"),
            format!("compare requires between {MIN_COMPARE_WORDS} and {MAX_COMPARE_WORDS} words"),
        ));
    }
    if req.words.len() > MAX_COMPARE_WORDS {
        return Err(WurdaError::input_too_long("words", MAX_COMPARE_WORDS));
    }

    let opts = ProsodyOptions {
        prefix_skip: true,
        same_vowel: false,
        norse: false,
        loose: false,
    };

    let mut seen_ids = BTreeSet::new();
    let mut words = Vec::with_capacity(req.words.len());
    let mut staves: Vec<(String, String, Option<Stave>)> = Vec::with_capacity(req.words.len());
    let mut rimes: Vec<(String, String, Option<Rime>)> = Vec::with_capacity(req.words.len());

    for raw in &req.words {
        let trimmed = raw.trim();
        let language = if is_entry_id(trimmed) && req.language.is_none() {
            None
        } else {
            req.language.clone()
        };
        let entry_res = ops::entry(
            inner,
            &EntryRequest {
                id_or_lemma: trimmed.to_owned(),
                language,
                with_runes: true,
            },
        )?;
        let detail = match entry_res {
            EntryResponse::Found(detail) => *detail,
            EntryResponse::Ambiguous(candidates) => {
                return Ok(CompareResponse::Ambiguous(CompareAmbiguous {
                    word: trimmed.to_owned(),
                    candidates,
                }));
            }
        };

        if !seen_ids.insert(detail.id.clone()) {
            return Err(WurdaError::new(
                ErrorCode::InvalidInput,
                format!("duplicate entry '{}' in compare request", detail.id),
                ErrorDetails {
                    field: Some("words".to_owned()),
                    id: Some(detail.id),
                    ..ErrorDetails::default()
                },
            ));
        }

        let meaning = meaning_preview(inner, &detail);

        let (runes, rune_count) = match detail.runes {
            Some(r) => {
                let count = r.glyphs.len();
                (Some(r.text), count)
            }
            None => (None, 0),
        };

        let wp = match prosody_ops::word_prosody(
            inner,
            &detail.language,
            &detail.lemma,
            detail.pos == Pos::Verb,
        ) {
            Ok(wp) => wp,
            // The dictionary has this language but there are no verse rules for it. The other rows
            // of the comparison still hold, so the stave and rime stay empty.
            Err(err) if err.code == ErrorCode::UnknownLanguage => prosody_ops::WordProsody {
                stave: None,
                rime: None,
                rime_total: 0,
            },
            Err(err) => return Err(err),
        };
        let stave_info = wp.stave.as_ref().map(|s| match s {
            Stave::Vowel(v) => StaveInfo::Vowel(v.clone()),
            Stave::Consonant(c) => StaveInfo::Consonant(c.clone()),
        });
        let rime_info = wp.rime.as_ref().map(|r| CompareRime {
            nucleus: r.nucleus.clone(),
            coda: r.coda.clone(),
            total: wp.rime_total,
        });

        let attestations = detail
            .attestations
            .into_iter()
            .map(|a| {
                let form = if a.kind == AttestationKind::Compound {
                    a.matched_form
                } else {
                    a.token_raw
                };
                CompareAttestation {
                    inscription_id: a.inscription_id,
                    signum: a.signum,
                    form,
                    kind: a.kind,
                }
            })
            .collect();

        let paradigm = ops::paradigm(inner, &detail.id)?;
        let cases = extract_cases(detail.pos, &paradigm.rows);

        staves.push((detail.id.clone(), detail.language.clone(), wp.stave));
        rimes.push((detail.id.clone(), detail.language.clone(), wp.rime));

        words.push(CompareWord {
            entry_id: detail.id,
            language: detail.language,
            lemma: detail.lemma,
            label: detail.label,
            runes,
            rune_count,
            meaning,
            pos: detail.pos,
            gender: detail.gender,
            class: detail.class,
            stave: stave_info,
            rime: rime_info,
            attestations,
            cases,
        });
    }

    let alliteration_groups = group_alliteration(&inner.prosody, &staves, opts);
    let rhyme_groups = group_rhymes(&inner.prosody, &rimes, opts)?;
    let mut inscriptions_sources = Vec::new();
    for word in &words {
        for att in &word.attestations {
            if let Some((ip, _)) = inner.find_inscription_first(&att.inscription_id) {
                let src = crate::core::map_inscription_source(&ip.meta().source);
                if !inscriptions_sources
                    .iter()
                    .any(|s: &crate::types::InscriptionSourceInfo| {
                        s.database == src.database && s.url == src.url
                    })
                {
                    inscriptions_sources.push(src);
                }
            }
        }
    }
    if inscriptions_sources.is_empty() {
        inscriptions_sources = inner.all_inscription_sources();
    }
    let inscriptions_source = inscriptions_sources.first().cloned();

    Ok(CompareResponse::Compared(Box::new(CompareResult {
        words,
        alliteration_groups,
        rhyme_groups,
        inscriptions_source,
        inscriptions_sources,
    })))
}

/// First English meaning of the word, or its first meaning named by language when none is English.
fn meaning_preview(inner: &CoreInner, detail: &EntryDetail) -> String {
    inner
        .lang_to_pack
        .get(&detail.language)
        .and_then(|&idx| inner.packs[idx].pack.entry(&detail.id))
        .and_then(|view| view.gloss_preview().ok())
        .unwrap_or_default()
}

fn extract_cases(pos: Pos, rows: &[ParadigmRow]) -> CompareCases {
    match pos {
        Pos::Noun | Pos::Propn => {
            let mut cases = CompareCases {
                scope: Some(CompareCaseScope::Singular),
                ..CompareCases::default()
            };
            for row in rows {
                let target = match row.slot.as_str() {
                    "Case=Nom|Number=Sing" | "Case=Nom|Definite=Ind|Number=Sing" => {
                        &mut cases.nominative
                    }
                    "Case=Acc|Number=Sing" | "Case=Acc|Definite=Ind|Number=Sing" => {
                        &mut cases.accusative
                    }
                    "Case=Gen|Number=Sing" | "Case=Gen|Definite=Ind|Number=Sing" => {
                        &mut cases.genitive
                    }
                    "Case=Dat|Number=Sing" | "Case=Dat|Definite=Ind|Number=Sing" => {
                        &mut cases.dative
                    }
                    _ => continue,
                };
                push_unique_forms(target, row);
            }
            cases
        }
        Pos::Adj => {
            let mut cases = CompareCases {
                scope: Some(CompareCaseScope::StrongMasculineSingular),
                ..CompareCases::default()
            };
            for row in rows {
                let target = match row.slot.as_str() {
                    "Case=Nom|Gender=Masc|Number=Sing|Strength=Strong" => &mut cases.nominative,
                    "Case=Acc|Gender=Masc|Number=Sing|Strength=Strong" => &mut cases.accusative,
                    "Case=Gen|Gender=Masc|Number=Sing|Strength=Strong" => &mut cases.genitive,
                    "Case=Dat|Gender=Masc|Number=Sing|Strength=Strong" => &mut cases.dative,
                    _ => continue,
                };
                push_unique_forms(target, row);
            }
            cases
        }
        Pos::Pron => {
            let mut cases = CompareCases {
                scope: None,
                ..CompareCases::default()
            };
            let mut found_any = false;
            for row in rows {
                if !is_ungendered_singular_slot(&row.slot) {
                    continue;
                }
                let target = if has_slot_tag(&row.slot, "Case=Nom") {
                    &mut cases.nominative
                } else if has_slot_tag(&row.slot, "Case=Acc") {
                    &mut cases.accusative
                } else if has_slot_tag(&row.slot, "Case=Gen") {
                    &mut cases.genitive
                } else if has_slot_tag(&row.slot, "Case=Dat") {
                    &mut cases.dative
                } else {
                    continue;
                };
                if !row.forms.is_empty() {
                    found_any = true;
                }
                push_unique_forms(target, row);
            }
            if found_any {
                cases.scope = Some(CompareCaseScope::Singular);
            }
            cases
        }
        _ => CompareCases::default(),
    }
}

fn is_ungendered_singular_slot(slot: &str) -> bool {
    has_slot_tag(slot, "Number=Sing")
        && !slot.split('|').any(|tag| tag.starts_with("Gender="))
        && !slot.split('|').any(|tag| tag.starts_with("Strength="))
}

fn has_slot_tag(slot: &str, needle: &str) -> bool {
    slot.split('|').any(|tag| tag == needle)
}

fn push_unique_forms(out: &mut Vec<String>, row: &ParadigmRow) {
    for form in &row.forms {
        if !out.contains(&form.form) {
            out.push(form.form.clone());
        }
    }
}

fn group_alliteration(
    prosody: &wurda_prosody::Prosody,
    items: &[(String, String, Option<Stave>)],
    opts: ProsodyOptions,
) -> Vec<CompareAlliterationGroup> {
    let mut visited = vec![false; items.len()];
    let mut groups = Vec::new();
    for i in 0..items.len() {
        if visited[i] {
            continue;
        }
        let Some(ref stave_a) = items[i].2 else {
            visited[i] = true;
            continue;
        };
        visited[i] = true;
        let mut entry_ids = vec![items[i].0.clone()];
        for j in (i + 1)..items.len() {
            if visited[j] {
                continue;
            }
            let Some(ref stave_b) = items[j].2 else {
                continue;
            };
            if prosody.alliterates(stave_a, stave_b, opts) {
                visited[j] = true;
                entry_ids.push(items[j].0.clone());
            }
        }
        if entry_ids.len() >= 2 {
            let (stave, is_vowel) = match stave_a {
                Stave::Vowel(_) => ("vowel".to_owned(), true),
                Stave::Consonant(c) => (c.clone(), false),
            };
            groups.push(CompareAlliterationGroup {
                stave,
                is_vowel,
                entry_ids,
            });
        }
    }
    groups
}

fn group_rhymes(
    prosody: &wurda_prosody::Prosody,
    items: &[(String, String, Option<Rime>)],
    opts: ProsodyOptions,
) -> Result<Vec<CompareRhymeGroup>, WurdaError> {
    let mut visited = vec![false; items.len()];
    let mut groups = Vec::new();
    for i in 0..items.len() {
        if visited[i] {
            continue;
        }
        let Some(ref rime_a) = items[i].2 else {
            visited[i] = true;
            continue;
        };
        let lang_a = items[i].1.as_str();
        visited[i] = true;
        let mut entry_ids = vec![items[i].0.clone()];
        for j in (i + 1)..items.len() {
            if visited[j] || items[j].1 != lang_a {
                continue;
            }
            let Some(ref rime_b) = items[j].2 else {
                continue;
            };
            if prosody.rhymes(lang_a, rime_a, rime_b, RhymeKind::Full, opts)? {
                visited[j] = true;
                entry_ids.push(items[j].0.clone());
            }
        }
        if entry_ids.len() >= 2 {
            groups.push(CompareRhymeGroup {
                rime: RimeInfo {
                    nucleus: rime_a.nucleus.clone(),
                    coda: rime_a.coda.clone(),
                },
                entry_ids,
            });
        }
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::group_alliteration;
    use wurda_prosody::{Prosody, ProsodyOptions};

    #[test]
    fn alliteration_groups_use_prosody_engine_vowel_and_cluster_rules() {
        let prosody = Prosody::builtin();
        let opts = ProsodyOptions {
            prefix_skip: true,
            same_vowel: false,
            norse: false,
            loose: false,
        };
        let words = [
            ("id/a", "ansuz"),
            ("id/e", "erþō"),
            ("id/sp1", "spadô"),
            ("id/sp2", "spahō"),
            ("id/st", "stainaz"),
            ("id/sk", "skapą"),
            ("id/s", "salą"),
        ];
        let items: Vec<(String, String, Option<wurda_prosody::Stave>)> = words
            .iter()
            .map(|(id, lemma)| {
                let stressed = prosody
                    .stressed_part("gem-pro", lemma, false, opts, |_| false)
                    .expect("stressed_part")
                    .expect("some stressed");
                let stave = prosody.stave(&stressed, opts).expect("stave");
                ((*id).to_owned(), "gem-pro".to_owned(), stave)
            })
            .collect();

        let groups = group_alliteration(prosody, &items, opts);
        assert_eq!(groups.len(), 2);
        assert!(groups[0].is_vowel);
        assert_eq!(groups[0].stave, "vowel");
        assert_eq!(groups[0].entry_ids, vec!["id/a", "id/e"]);
        assert!(!groups[1].is_vowel);
        assert_eq!(groups[1].stave, "sp");
        assert_eq!(groups[1].entry_ids, vec!["id/sp1", "id/sp2"]);
    }
}
