//! Words of a language known from a few edited texts, shown beside a related language.
//!
//! A pack with text forms names the language it belongs beside. Its words answer lookups in that
//! language after the language's own entries, and each linked entry lists them with their places.

use std::collections::BTreeSet;

use wurda_alphabet::{Rendering, WriteRequest as AlphaWriteRequest};
use wurda_lexicon::{EntryView, Pack, TextFormsSection};

use crate::core::{CoreInner, default_pairing_for_language};
use crate::errors::WurdaError;
use crate::ops::{
    attestations_context_for_entry_id, attestations_for_entry_id, build_carved_on_summary,
    entry_senses, label_for_local_spelling, map_rendering, summary_for_view,
};
use crate::rundata_fmt::{MedievalConvention, medieval_convention_from_signum};
use crate::types::{
    Attestation, AttestationContext, CarvedOnSummary, EntrySense, EtymologyLinkInfo,
    RegionalEvidence, RegionalWord, TextEvidence, TextForm, TextInfo, TextWordRef, WriteResponse,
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
    pack: &Pack,
    section: &TextFormsSection,
    view: &EntryView,
) -> Result<Option<WriteResponse>, WurdaError> {
    let record = pack.text_forms_for(view.id());
    let (Some(text), Some(pairing)) = (
        record.and_then(|r| r.runic_text.as_deref()),
        default_pairing_for_language(&inner.alphabet, &section.related_language),
    ) else {
        return Ok(None);
    };
    let rendered = inner
        .alphabet
        .write(&AlphaWriteRequest::new(text, pairing))?;
    let label = label_for_local_spelling(
        inner,
        section,
        &related_ids_of(pack, section, view)?,
        false,
        &rendered.transliteration,
    );
    Ok(Some(map_rendering(
        rendered,
        Some(view.id().to_owned()),
        label,
    )))
}

/// Runes for s and y that the general medieval rules take from Norway, with the runes (and their
/// letter IDs) that Gotland, Sweden and Denmark have instead.
const EASTERN_LETTERS: [(char, char, &str); 2] = [('ᛌ', 'ᛋ', "med.s-long"), ('ᛦ', 'ᚤ', "med.y")];
/// Rules that choose between those runes.
const EASTERN_LETTER_RULES: [&str; 4] = ["med.s-short", "med.s-long", "med.y-yr", "med.y-dotted"];

/// Turns a rendering in medieval runes, whose defaults follow Norway, into the letters that the
/// inscriptions of the pack's own place have for s and y.
pub(crate) fn use_local_medieval_letters(section: &TextFormsSection, rendered: &mut Rendering) {
    let local = section
        .inscription_prefixes
        .iter()
        .any(|p| medieval_convention_from_signum(p) == MedievalConvention::Standard);
    if !local {
        return;
    }
    let eastern = |c: char| EASTERN_LETTERS.iter().find(|(from, ..)| *from == c);
    let respell = |text: &str| -> String {
        text.chars()
            .map(|c| eastern(c).map_or(c, |(_, to, _)| *to))
            .collect()
    };
    rendered.text = respell(&rendered.text);
    for glyph in &mut rendered.glyphs {
        if let Some((_, to, letter)) = glyph.char.and_then(eastern) {
            glyph.char = Some(*to);
            glyph.letter = (*letter).to_owned();
        }
    }
    let is_letter_rule = |rule: &str| EASTERN_LETTER_RULES.contains(&rule);
    rendered
        .alternatives
        .retain(|a| !a.toggled.iter().any(|t| is_letter_rule(&t.rule)));
    for alternative in &mut rendered.alternatives {
        alternative.text = respell(&alternative.text);
    }
    rendered.trace.retain(|t| !is_letter_rule(&t.rule));
    rendered.basis.text = format!(
        "This rendering writes the {} headword in medieval (dotted) runes (c. 1100 to 1500). For s and y it has the runes of the medieval inscriptions of the same place in Rundata: long-branch s (ᛋ) and dotted u (ᚤ). The other letters follow the rules for normalised Old Norse. Spelling varied between carvers.",
        section.language_name
    );
}

/// The attestations on inscriptions from the place whose texts `section` holds.
fn from_same_place(section: &TextFormsSection, attestations: &[Attestation]) -> Vec<Attestation> {
    attestations
        .iter()
        .filter(|a| is_same_place(section, &a.signum))
        .cloned()
        .collect()
}

pub(crate) fn is_same_place(section: &TextFormsSection, signum: &str) -> bool {
    section
        .inscription_prefixes
        .iter()
        .any(|p| signum.starts_with(p.as_str()))
}

/// Entries of the related language that a word of a text-form pack is linked to.
fn related_ids<'a>(
    section: &TextFormsSection,
    links: &'a [EtymologyLinkInfo],
) -> BTreeSet<&'a str> {
    links
        .iter()
        .filter(|l| l.lang == section.related_language)
        .filter_map(|l| l.target_id.as_deref())
        .collect()
}

/// Entries of the related language that `view`, a word of a text-form pack, is linked to.
pub(crate) fn related_ids_of(
    pack: &Pack,
    section: &TextFormsSection,
    view: &EntryView,
) -> Result<BTreeSet<String>, WurdaError> {
    let Some(etymology) = pack.etymology(view.id()) else {
        return Ok(BTreeSet::new());
    };
    let links: Vec<EtymologyLinkInfo> = etymology
        .resolved_links()?
        .into_iter()
        .map(Into::into)
        .collect();
    Ok(related_ids(section, &links)
        .into_iter()
        .map(str::to_owned)
        .collect())
}

/// For a word of a text-form pack: the section of its pack, and its entries in the related language.
fn local_word<'a>(
    inner: &'a CoreInner,
    entry_id: &str,
) -> Result<Option<(&'a TextFormsSection, BTreeSet<String>)>, WurdaError> {
    let pack = entry_id
        .split_once('/')
        .and_then(|(language, _)| inner.lang_to_pack.get(language))
        .map(|&idx| &inner.packs[idx].pack);
    let Some((pack, section)) = pack.and_then(|p| Some((p, p.text_forms()?))) else {
        return Ok(None);
    };
    let Some(view) = pack.entry(entry_id) else {
        return Ok(None);
    };
    Ok(Some((section, related_ids_of(pack, section, &view)?)))
}

/// Attestations of an entry. A word of a text-form pack has those of its related entries on
/// inscriptions from the same place.
pub(crate) fn attestations_of_word(
    inner: &CoreInner,
    entry_id: &str,
) -> Result<Vec<Attestation>, WurdaError> {
    let Some((section, related)) = local_word(inner, entry_id)? else {
        return Ok(attestations_for_entry_id(inner, entry_id));
    };
    Ok(related
        .iter()
        .flat_map(|id| attestations_for_entry_id(inner, id))
        .filter(|a| is_same_place(section, &a.signum))
        .collect())
}

/// [`attestations_of_word`], with the context of each inscription.
pub(crate) fn contexts_of_word(
    inner: &CoreInner,
    entry_id: &str,
) -> Result<Vec<AttestationContext>, WurdaError> {
    let Some((section, related)) = local_word(inner, entry_id)? else {
        return Ok(attestations_context_for_entry_id(inner, entry_id));
    };
    Ok(related
        .iter()
        .flat_map(|id| attestations_context_for_entry_id(inner, id))
        .filter(|c| is_same_place(section, &c.attestation.signum))
        .collect())
}

/// Inscriptions of the same place that carry a word of a text-form pack.
///
/// Inscriptions are linked to the entries of the related language, so the word is found through
/// its own links to that language.
pub(crate) fn carved_in_same_place(
    inner: &CoreInner,
    pack: &Pack,
    view: &EntryView,
    links: &[EtymologyLinkInfo],
) -> Option<CarvedOnSummary> {
    let section = pack.text_forms()?;
    let found: Vec<Attestation> = related_ids(section, links)
        .into_iter()
        .flat_map(|id| from_same_place(section, &attestations_for_entry_id(inner, id)))
        .collect();
    summary(
        inner,
        view.id(),
        view.lemma(),
        &section.related_language,
        &found,
    )
}

/// Summary without a computed spelling: that one belongs to the entry's own runes.
fn summary(
    inner: &CoreInner,
    entry_id: &str,
    lemma: &str,
    language: &str,
    found: &[Attestation],
) -> Option<CarvedOnSummary> {
    (!found.is_empty()).then(|| CarvedOnSummary {
        computed_spelling: None,
        ..build_carved_on_summary(inner, entry_id, lemma, language, found)
    })
}

/// Words linked to `entry_id` in packs that belong beside `language`, and the inscriptions of the
/// same place among `attestations`. Only places with at least one of them are returned.
pub(crate) fn regional_evidence(
    inner: &CoreInner,
    language: &str,
    entry_id: &str,
    lemma: &str,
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
                lemma_runes(inner, pack, section, &view)?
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
        let found = from_same_place(section, attestations);
        let carved_on = summary(inner, entry_id, lemma, language, &found);
        if words.is_empty() && carved_on.is_none() {
            continue;
        }
        out.push(RegionalEvidence {
            language: pack.meta().languages.first().cloned().unwrap_or_default(),
            language_name: section.language_name.clone(),
            place_label: section.place_label.clone(),
            words,
            carved_on,
        });
    }
    Ok(out)
}
