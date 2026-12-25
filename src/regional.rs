//! Words of a language known from a few edited texts, shown beside a related language.
//!
//! A pack with text forms names the language it belongs beside. Its words answer lookups in that
//! language after the language's own entries, and each linked entry lists them with their places.

use std::collections::BTreeSet;

use wurda_alphabet::WriteRequest as AlphaWriteRequest;
use wurda_lexicon::{EntryView, Pack, TextFormsRecord, TextFormsSection};

use crate::core::{CoreInner, default_pairing_for_language};
use crate::errors::WurdaError;
use crate::ops::{entry_senses, label_for_spelling, map_rendering, summary_for_view};
use crate::types::{
    Attestation, EntrySense, RegionalEvidence, RegionalWord, TextEvidence, TextForm, TextInfo,
    TextWordRef, WriteResponse,
};

/// Slot stored for words without inflection features.
const NO_FEATURES_SLOT: &str = "_";

/// Returns the language whose entries and rune rules the words of `pack` belong beside.
pub(crate) fn related_language(pack: &Pack) -> Option<&str> {
    pack.text_forms().map(|s| s.related_language.as_str())
}

/// Indices of loaded packs whose words belong beside `language`.
pub(crate) fn companion_indices(inner: &CoreInner, language: &str) -> Vec<usize> {
    (0..inner.packs.len())
        .filter(|&idx| related_language(&inner.packs[idx].pack) == Some(language))
        .collect()
}

/// Text evidence of one entry, when its pack stores text forms.
pub(crate) fn text_evidence(
    pack: &Pack,
    view: &EntryView,
) -> Result<Option<TextEvidence>, WurdaError> {
    let (Some(section), Some(record)) = (pack.text_forms(), pack.text_forms_for(view.id())) else {
        return Ok(None);
    };
    let stored = pack.forms(view.id());
    let mut forms = Vec::with_capacity(record.rows.len());
    let mut used = BTreeSet::new();
    for row in &record.rows {
        let Some(form_row) = stored
            .as_ref()
            .and_then(|f| f.forms().rows.get(row.form_row as usize))
        else {
            continue;
        };
        let Some(text) = section.texts.get(usize::from(row.text)) else {
            continue;
        };
        used.insert(row.text);
        let slot = pack.string_result(form_row.slot)?;
        forms.push(TextForm {
            form: pack.string_result(form_row.form)?,
            slot: (slot != NO_FEATURES_SLOT).then_some(slot),
            text: text.id.clone(),
            places: row.places.clone(),
            count: row.count,
            note: row.note.clone(),
        });
    }
    let texts = used
        .into_iter()
        .filter_map(|idx| section.texts.get(usize::from(idx)))
        .map(|t| TextInfo {
            id: t.id.clone(),
            name: t.name.clone(),
            description: t.description.clone(),
            source: edition_name(pack, &t.work),
        })
        .collect();
    // The edition marks a headword as unattested for its own grammatical place. The same
    // spelling can still stand in the texts as another form.
    let headword_attested =
        record.headword_attested || forms.iter().any(|f| f.form == view.lemma());
    Ok(Some(TextEvidence {
        language_name: section.language_name.clone(),
        headword_attested,
        uncertain: record.uncertain,
        printed: record.printed.clone(),
        other_headwords: record.other_headwords.clone(),
        grammar: record.grammar.clone(),
        places_under: record
            .places_under
            .iter()
            .filter_map(|id| pack.entry(id))
            .map(|v| TextWordRef {
                entry_id: v.id().to_owned(),
                lemma: v.lemma().to_owned(),
            })
            .collect(),
        forms,
        texts,
    }))
}

fn edition_name(pack: &Pack, work: &str) -> String {
    pack.meta()
        .sources
        .iter()
        .find(|s| s.id == work)
        .map_or_else(|| work.to_owned(), |s| s.name.clone())
}

/// Runes of a headword from a pack with text forms, or `None` when a sound has no sourced rule.
pub(crate) fn lemma_runes(
    inner: &CoreInner,
    section: &TextFormsSection,
    record: Option<&TextFormsRecord>,
    entry_id: &str,
) -> Result<Option<WriteResponse>, WurdaError> {
    let (Some(text), Some(pairing)) = (
        record.and_then(|r| r.runic_text.as_deref()),
        default_pairing_for_language(&inner.alphabet, &section.related_language),
    ) else {
        return Ok(None);
    };
    let rendered = inner
        .alphabet
        .write(&AlphaWriteRequest::new(text, pairing))?;
    let label = label_for_spelling(inner, entry_id, &rendered.transliteration);
    Ok(Some(map_rendering(
        rendered,
        Some(entry_id.to_owned()),
        label,
    )))
}

/// Words linked to `entry_id` in packs that belong beside `language`, and the inscriptions of the
/// same place among `attestations`. Only places with at least one of them are returned.
pub(crate) fn regional_evidence(
    inner: &CoreInner,
    language: &str,
    entry_id: &str,
    attestations: &[Attestation],
    with_runes: bool,
) -> Result<Vec<RegionalEvidence>, WurdaError> {
    let mut out = Vec::new();
    for idx in companion_indices(inner, language) {
        let pack = &inner.packs[idx].pack;
        let Some(section) = pack.text_forms() else {
            continue;
        };
        let mut words = Vec::new();
        for referrer in pack.cross_links_to(entry_id) {
            let Some(view) = pack.entry(&referrer.id) else {
                continue;
            };
            let Some(evidence) = text_evidence(pack, &view)? else {
                continue;
            };
            let senses: Vec<EntrySense> = entry_senses(inner, pack, &view)?;
            let reason = pack
                .etymology(view.id())
                .and_then(|e| e.etymology().text)
                .map(|sid| pack.string_result(sid))
                .transpose()?;
            let runes = if with_runes {
                lemma_runes(inner, section, pack.text_forms_for(view.id()), view.id())?
            } else {
                None
            };
            words.push(RegionalWord {
                entry: summary_for_view(inner, pack, &view),
                senses,
                reason,
                runes,
                evidence,
            });
        }
        let inscriptions: Vec<Attestation> = attestations
            .iter()
            .filter(|a| {
                section
                    .inscription_prefixes
                    .iter()
                    .any(|p| a.signum.starts_with(p.as_str()))
            })
            .cloned()
            .collect();
        if words.is_empty() && inscriptions.is_empty() {
            continue;
        }
        out.push(RegionalEvidence {
            language: pack.meta().languages.first().cloned().unwrap_or_default(),
            language_name: section.language_name.clone(),
            place_label: section.place_label.clone(),
            words,
            inscriptions,
        });
    }
    Ok(out)
}
