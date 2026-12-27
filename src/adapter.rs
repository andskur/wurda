//! Lexicon adapter wiring `wurda_alphabet::Lexicon` to loaded `wurda_lexicon::Pack`s.

use std::collections::{BTreeMap, BTreeSet};

use wurda_alphabet::{HitKind as AlphaHitKind, Lexicon, LexiconHit, RuneKey};
use wurda_lexicon::{HitKind as LexHitKind, Pack, Pos, madr_compound_lemma_candidates};
use wurda_morphology::{AnalyseRequest as MorphAnalyseRequest, MAX_ANALYSES, Morphology};

use crate::inscriptions::InscriptionsPack;
use crate::languages::language_settings;
use crate::ops::compound_form_matches;
use crate::ops::order_paradigm_slots;

const WEIGHT_INSCRIPTION: u32 = 400;
const WEIGHT_LEMMA: u32 = 300;
const WEIGHT_FORM: u32 = 200;

/// Loaded lexicon pack paired with incompatible `(orthography_id, major)` pairs.
#[derive(Debug, Clone)]
pub(crate) struct LoadedPack {
    pub(crate) pack: Pack,
    pub(crate) disabled_runekeys: BTreeSet<(String, String)>,
}

impl LoadedPack {
    pub(crate) fn allows_rune_key(&self, key: &RuneKey) -> bool {
        let Some(ortho) = key.orthography() else {
            return true;
        };
        let Some(major) = key.major() else {
            return true;
        };
        !self
            .disabled_runekeys
            .contains(&(ortho.to_owned(), major.to_owned()))
    }
}

/// Adapter implementing [`wurda_alphabet::Lexicon`] over loaded packs in memory.
pub(crate) struct PackLexiconAdapter<'a> {
    pub(crate) packs: &'a [LoadedPack],
    pub(crate) inscriptions: &'a [InscriptionsPack],
    pub(crate) lang_to_pack: &'a BTreeMap<String, usize>,
    pub(crate) morphology: &'a Morphology,
}

struct MergedCandidate<'a> {
    pack: &'a Pack,
    pos: Pos,
    has_lemma: bool,
    slots: Vec<String>,
}

impl Lexicon for PackLexiconAdapter<'_> {
    fn by_rune_key(&self, key: &RuneKey) -> Vec<LexiconHit> {
        let mut grouped: BTreeMap<(String, String), MergedCandidate<'_>> = BTreeMap::new();
        for loaded in self.packs {
            if !loaded.allows_rune_key(key) {
                continue;
            }
            for hit in loaded.pack.by_rune_key(key.as_str()) {
                record_form_hit(&mut grouped, &loaded.pack, hit);
            }
        }
        let mut hits = finalize_hits(self.morphology, grouped);
        for ip in self.inscriptions {
            for (ins, tok) in ip.by_rune_key(key.as_str()) {
                let candidate = tok.normalised.clone().unwrap_or_else(|| tok.raw.clone());
                let entry_id = tok
                    .links
                    .first()
                    .map(|l| l.entry.clone())
                    .unwrap_or_else(|| ins.id.clone());
                hits.push(LexiconHit {
                    candidate,
                    entry_id,
                    detail: Some(format!("{} ({})", ins.signum, tok.raw)),
                    kind: AlphaHitKind::InscriptionReading,
                    weight: WEIGHT_INSCRIPTION,
                });
            }
        }
        hits
    }

    fn known(&self, language: &str, candidates: &[&str]) -> Vec<LexiconHit> {
        let Some(&pack_idx) = self.lang_to_pack.get(language) else {
            return Vec::new();
        };
        let pack = &self.packs[pack_idx].pack;
        let mut grouped: BTreeMap<(String, String), MergedCandidate<'_>> = BTreeMap::new();

        for &cand in candidates {
            for entry_ref in pack.by_lemma(cand) {
                let norm = strip_leading_asterisk(&entry_ref.lemma).to_owned();
                let entry =
                    grouped
                        .entry((entry_ref.id, norm))
                        .or_insert_with(|| MergedCandidate {
                            pack,
                            pos: entry_ref.pos,
                            has_lemma: false,
                            slots: Vec::new(),
                        });
                entry.has_lemma = true;
            }
            for hit in pack.by_form(cand) {
                record_form_hit(&mut grouped, pack, hit);
            }
            if language_settings(language).forms_on_demand
                && grouped.is_empty()
                && self.morphology.classes(language).is_ok()
            {
                let mut cands: Vec<(String, Option<String>)> = Vec::new();
                if let Ok(hits) = self.morphology.analyse(&MorphAnalyseRequest {
                    language,
                    form: cand,
                    max: MAX_ANALYSES,
                }) {
                    for h in hits {
                        cands.push((h.lemma, Some(h.class)));
                    }
                }
                for m_lemma in madr_compound_lemma_candidates(cand) {
                    cands.push((m_lemma, Some("noun.c1.m".to_owned())));
                }
                for (c_lemma, want_class) in cands {
                    for entry_ref in pack.by_lemma(&c_lemma) {
                        if pack
                            .forms(&entry_ref.id)
                            .is_some_and(|fv| !fv.forms().rows.is_empty())
                        {
                            continue;
                        }
                        let Some(view) = pack.entry(&entry_ref.id) else {
                            continue;
                        };
                        if want_class.is_some() && view.class() != want_class {
                            continue;
                        }
                        grouped
                            .entry((entry_ref.id, cand.to_owned()))
                            .or_insert_with(|| MergedCandidate {
                                pack,
                                pos: entry_ref.pos,
                                has_lemma: false,
                                slots: Vec::new(),
                            });
                    }
                }
                for (view, slot) in compound_form_matches(pack, cand) {
                    grouped
                        .entry((view.id().to_owned(), cand.to_owned()))
                        .or_insert_with(|| MergedCandidate {
                            pack,
                            pos: view.record().pos,
                            has_lemma: false,
                            slots: Vec::new(),
                        })
                        .slots
                        .push(slot);
                }
            }
        }
        finalize_hits(self.morphology, grouped)
    }
}

fn record_form_hit<'a>(
    grouped: &mut BTreeMap<(String, String), MergedCandidate<'a>>,
    pack: &'a Pack,
    hit: wurda_lexicon::FormHit,
) {
    let candidate = match &hit.kind {
        LexHitKind::Lemma => strip_leading_asterisk(&hit.entry.lemma).to_owned(),
        LexHitKind::Form { .. } => strip_leading_asterisk(&hit.form).to_owned(),
    };
    let entry = grouped
        .entry((hit.entry.id, candidate))
        .or_insert_with(|| MergedCandidate {
            pack,
            pos: hit.entry.pos,
            has_lemma: false,
            slots: Vec::new(),
        });
    match hit.kind {
        LexHitKind::Lemma => entry.has_lemma = true,
        LexHitKind::Form { slot, .. } => {
            if !entry.slots.contains(&slot) {
                entry.slots.push(slot);
            }
        }
    }
}

fn finalize_hits(
    morphology: &Morphology,
    grouped: BTreeMap<(String, String), MergedCandidate<'_>>,
) -> Vec<LexiconHit> {
    let mut hits = Vec::with_capacity(grouped.len());
    for ((entry_id, candidate), item) in grouped {
        if item.has_lemma {
            hits.push(LexiconHit {
                candidate,
                detail: first_gloss_preview(item.pack, &entry_id),
                entry_id,
                kind: AlphaHitKind::Lemma,
                weight: WEIGHT_LEMMA,
            });
        } else {
            let ordered = order_paradigm_slots(morphology, item.pos, &item.slots);
            hits.push(LexiconHit {
                candidate,
                entry_id,
                detail: (!ordered.is_empty()).then(|| ordered.join(", ")),
                kind: AlphaHitKind::Form,
                weight: WEIGHT_FORM,
            });
        }
    }
    hits
}

fn first_gloss_preview(pack: &Pack, id: &str) -> Option<String> {
    let view = pack.entry(id)?;
    let sid = view.record().senses.first()?.glosses.first()?.text;
    pack.string(sid)
}

fn strip_leading_asterisk(text: &str) -> &str {
    text.trim_start_matches('*')
}
