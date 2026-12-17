//! Lexicon adapter wiring `wurda_alphabet::Lexicon` to loaded `wurda_lexicon::Pack`s.

use std::collections::{BTreeMap, BTreeSet};

use wurda_alphabet::{HitKind as AlphaHitKind, Lexicon, LexiconHit, RuneKey};
use wurda_lexicon::{HitKind as LexHitKind, Pack};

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
    pub(crate) lang_to_pack: &'a BTreeMap<String, usize>,
}

impl Lexicon for PackLexiconAdapter<'_> {
    fn by_rune_key(&self, key: &RuneKey) -> Vec<LexiconHit> {
        let mut hits = Vec::new();
        for loaded in self.packs {
            if !loaded.allows_rune_key(key) {
                continue;
            }
            for hit in loaded.pack.by_rune_key(key.as_str()) {
                hits.push(map_form_hit(&loaded.pack, hit));
            }
        }
        hits
    }

    fn known(&self, language: &str, candidates: &[&str]) -> Vec<LexiconHit> {
        let Some(&pack_idx) = self.lang_to_pack.get(language) else {
            return Vec::new();
        };
        let pack = &self.packs[pack_idx].pack;
        let mut hits = Vec::new();
        let mut seen = BTreeSet::new();

        for &cand in candidates {
            for entry_ref in pack.by_lemma(cand) {
                if seen.insert((0u8, entry_ref.id.clone(), entry_ref.lemma.clone(), None)) {
                    let detail = first_gloss_preview(pack, &entry_ref.id);
                    hits.push(LexiconHit {
                        candidate: strip_leading_asterisk(&entry_ref.lemma).to_owned(),
                        entry_id: entry_ref.id,
                        detail,
                        kind: AlphaHitKind::Lemma,
                        weight: WEIGHT_LEMMA,
                    });
                }
            }
            for hit in pack.by_form(cand) {
                let mapped = map_form_hit(pack, hit);
                let kind_rank = match mapped.kind {
                    AlphaHitKind::InscriptionReading => 0,
                    AlphaHitKind::Lemma => 1,
                    AlphaHitKind::Form => 2,
                };
                if seen.insert((
                    kind_rank,
                    mapped.entry_id.clone(),
                    mapped.candidate.clone(),
                    mapped.detail.clone(),
                )) {
                    hits.push(mapped);
                }
            }
        }
        hits
    }
}

fn map_form_hit(pack: &Pack, hit: wurda_lexicon::FormHit) -> LexiconHit {
    match hit.kind {
        LexHitKind::Lemma => LexiconHit {
            candidate: strip_leading_asterisk(&hit.entry.lemma).to_owned(),
            detail: first_gloss_preview(pack, &hit.entry.id),
            entry_id: hit.entry.id,
            kind: AlphaHitKind::Lemma,
            weight: WEIGHT_LEMMA,
        },
        LexHitKind::Form { slot, .. } => LexiconHit {
            candidate: strip_leading_asterisk(&hit.form).to_owned(),
            entry_id: hit.entry.id,
            detail: Some(slot),
            kind: AlphaHitKind::Form,
            weight: WEIGHT_FORM,
        },
    }
}

fn first_gloss_preview(pack: &Pack, id: &str) -> Option<String> {
    let view = pack.entry(id)?;
    view.archived()
        .senses
        .first()
        .and_then(|s| s.glosses.first())
        .map(|g| g.text.as_str().to_owned())
}

fn strip_leading_asterisk(text: &str) -> &str {
    text.trim_start_matches('*')
}
