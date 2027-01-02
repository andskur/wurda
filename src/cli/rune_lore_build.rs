//! Rune-lore corpus validator and `WURDARL\0` pack builder (`wurda build rune-lore`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Args;
use serde::{Deserialize, Serialize};
use serde_json::json;
use wurda::rune_lore::{
    IndexedKenning, IndexedMeaning, IndexedPoem, IndexedStanza, RuneLoreIndex, RuneLoreMeta,
    RuneLorePack, encode_rune_lore_index,
};
use wurda_alphabet::Alphabet;
use wurda_lexicon::Pack;
use wurda_lexicon_builder::sha256_file;

use super::output::{json_path, print_json_ok};
use super::{Cli, CliError, write_stdout_line};

const BASE_LICENCE: &str = "CC BY-SA 4.0 for curated poems, meanings, kennings, and notes";
const BASE_ATTRIBUTION: &str = "Wurda rune-lore contributors (CC BY-SA 4.0)";

const VALID_TRANSLATION_STATUSES: &[&str] = &[
    "unreviewed_wurda_translation",
    "reviewed_wurda_translation",
    "third_party_permission",
    "untranslated_uncertain",
];
const VALID_MEANING_STATUSES: &[&str] = &["attested", "reconstructed", "disputed", "unknown"];
const VALID_KENNING_SOURCE_KINDS: &[&str] = &["poem_stanza", "inscription", "manuscript"];
const VALID_KENNING_KINDS: &[&str] = &["kenning", "description"];
const VALID_KENNING_TRANS_STATUSES: &[&str] = &[
    "unreviewed_wurda_translation",
    "reviewed_wurda_translation",
    "untranslated_uncertain",
];
const VALID_LEMMA_STATUSES: &[&str] = &["accepted", "candidate"];

#[derive(Debug, Args)]
pub struct BuildRuneLoreArgs {
    /// Path to the `wurda-rune-lore` repository directory.
    #[arg(long, value_name = "DIR")]
    pub corpus: PathBuf,
    /// Path to a verified lexicon `.wpk` pack for checking word IDs (repeatable).
    #[arg(long, value_name = "FILE")]
    pub lexicon: Vec<PathBuf>,
    /// Output directory for the built `.wpk` pack, `manifest.json`, and `SHA256SUMS`.
    #[arg(long, value_name = "DIR")]
    pub out: PathBuf,
    /// Data version string written into the pack header and filename.
    #[arg(long, value_name = "VERSION")]
    pub data_version: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWorksFile {
    works: Vec<RawWork>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWork {
    id: String,
    title: String,
    author: String,
    year: serde_json::Value,
    publication: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    archive_url: Option<String>,
    licence: String,
    opened: bool,
    #[serde(default)]
    #[allow(dead_code)]
    accessed: Option<String>,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSourceRef {
    work_id: String,
    #[serde(default)]
    locator: Option<String>,
    #[serde(default)]
    cited_via: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManuscript {
    id: String,
    name: String,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    repository: Option<String>,
    #[serde(default)]
    url: Option<String>,
    status: String,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEdition {
    work_id: String,
    locator: String,
    #[serde(default)]
    url: Option<String>,
    licence: String,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTranslation {
    #[serde(default)]
    text: Option<String>,
    status: String,
    #[serde(default)]
    uncertain: bool,
    #[serde(default)]
    third_party_file: Option<String>,
    #[serde(default)]
    reviewed_by: Option<String>,
    #[serde(default)]
    reviewed_date: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStanzaRune {
    #[serde(default)]
    letter_id: Option<String>,
    #[serde(default)]
    rune_in_source: Option<String>,
    #[serde(default)]
    rune_name_in_source: Option<String>,
    #[serde(default)]
    unmapped_reason: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStanzaText {
    edition: String,
    edition_label: String,
    #[serde(default)]
    edition_verbatim_punctuation: bool,
    #[serde(default)]
    normalised: Option<String>,
    #[serde(default)]
    normalised_basis: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStanzaNote {
    kind: String,
    text: String,
    #[serde(default)]
    normalised: Option<String>,
    #[serde(default)]
    manuscript: Option<String>,
    #[serde(default)]
    translations: BTreeMap<String, RawTranslation>,
    #[serde(default)]
    note: Option<String>,
    sources: Vec<RawSourceRef>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawVariant {
    reading: String,
    #[serde(default)]
    manuscript: Option<String>,
    #[serde(default)]
    changes_meaning: bool,
    #[serde(default)]
    note: Option<String>,
    sources: Vec<RawSourceRef>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStanza {
    id: String,
    order: u16,
    runes: Vec<RawStanzaRune>,
    text: RawStanzaText,
    translations: BTreeMap<String, RawTranslation>,
    #[serde(default)]
    uncertain: bool,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    manuscript_basis: Option<String>,
    #[serde(default)]
    stanza_notes: Vec<RawStanzaNote>,
    #[serde(default)]
    variants: Vec<RawVariant>,
    sources: Vec<RawSourceRef>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPoem {
    id: String,
    name: String,
    #[serde(default)]
    native_name: Option<String>,
    language: String,
    #[serde(default)]
    language_code: Option<String>,
    date: String,
    place: String,
    script_id: String,
    #[serde(default)]
    script_choice_note: Option<String>,
    manuscripts: Vec<RawManuscript>,
    edition: RawEdition,
    sources: Vec<RawSourceRef>,
    #[serde(default)]
    notes: Option<String>,
    stanzas: Vec<RawStanza>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawThirdPartyFile {
    id: String,
    poem_id: String,
    language: String,
    rights: String,
    open_licence: bool,
    credit: String,
    source_url: String,
    #[serde(default)]
    archive_url: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    accessed: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    notes: Option<String>,
    stanzas: Vec<RawThirdPartyStanza>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawThirdPartyStanza {
    stanza_id: String,
    text: String,
    #[serde(default)]
    note_translation: Option<String>,
    status: String,
    #[serde(default)]
    wurda_notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMeaningsFile {
    script_id: String,
    #[serde(default)]
    #[allow(dead_code)]
    alphabet_note: Option<String>,
    entries: Vec<RawMeaningEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGloss {
    #[serde(default)]
    gloss: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLexiconRef {
    source_id: String,
    r#ref: String,
    #[serde(default)]
    gloss_excerpt: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawExplanation {
    proposal: String,
    proposed_by: String,
    #[serde(default)]
    note: Option<String>,
    sources: Vec<RawSourceRef>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMeaningEntry {
    letter_id: String,
    status: String,
    meanings: BTreeMap<String, RawGloss>,
    #[serde(default)]
    lexicon_refs: Vec<RawLexiconRef>,
    #[serde(default)]
    poem_refs: Vec<String>,
    #[serde(default)]
    competing_explanations: Vec<RawExplanation>,
    #[serde(default)]
    unknown_reason: Option<String>,
    sources: Vec<RawSourceRef>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKenningsFile {
    #[serde(default)]
    #[allow(dead_code)]
    source_group: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    source_kind: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    description: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    classification_rule_ref: Option<String>,
    items: Vec<RawKenningItem>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKenningExpr {
    #[serde(default)]
    edition: Option<String>,
    normalised: String,
    #[serde(default)]
    manuscript: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKenningTrans {
    literal: String,
    status: String,
    #[serde(default)]
    reviewed_by: Option<String>,
    #[serde(default)]
    reviewed_date: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLemmaCandidate {
    entry_id: String,
    status: String,
    #[serde(default)]
    #[allow(dead_code)]
    basis: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKenningWord {
    surface: String,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    lemma_candidates: Vec<RawLemmaCandidate>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKenningManuscriptSource {
    shelfmark: String,
    leaf: String,
    date: String,
    url: String,
    reading_status: String,
    #[serde(default)]
    #[allow(dead_code)]
    second_manuscript: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    latin: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKenningWitness {
    #[allow(dead_code)]
    shelfmark: String,
    #[allow(dead_code)]
    leaf: String,
    #[allow(dead_code)]
    as_written: String,
    #[serde(default)]
    #[allow(dead_code)]
    latin: Option<String>,
    work_id: String,
    #[allow(dead_code)]
    locator: String,
    #[serde(default)]
    #[allow(dead_code)]
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKenningItem {
    id: String,
    source_kind: String,
    #[serde(default)]
    stanza_id: Option<String>,
    #[serde(default)]
    inscription_id: Option<String>,
    #[serde(default)]
    inscription_signum: Option<String>,
    #[serde(default)]
    variant_of: Option<String>,
    #[serde(default)]
    manuscript_source: Option<RawKenningManuscriptSource>,
    #[serde(default)]
    witnesses: Vec<RawKenningWitness>,
    #[serde(default)]
    letter_id: Option<String>,
    #[serde(default)]
    unmapped_reason: Option<String>,
    #[serde(default)]
    rune_value_note: Option<String>,
    expression: RawKenningExpr,
    kind: String,
    kind_doubtful: bool,
    #[serde(default)]
    kind_note: Option<String>,
    #[serde(default)]
    reading_uncertain: bool,
    #[serde(default)]
    uncertainty_note: Option<String>,
    translations: BTreeMap<String, RawKenningTrans>,
    #[serde(default)]
    words: Vec<RawKenningWord>,
    sources: Vec<RawSourceRef>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreWork {
    id: String,
    title: String,
    author: String,
    year: String,
    publication: String,
    url: Option<String>,
    licence: String,
    opened: bool,
    notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreSourceRef {
    work_id: String,
    locator: Option<String>,
    cited_via: Option<String>,
    note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreManuscript {
    id: String,
    name: String,
    date: Option<String>,
    repository: Option<String>,
    url: Option<String>,
    status: String,
    notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreEdition {
    work_id: String,
    locator: String,
    url: Option<String>,
    licence: String,
    notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreTranslation {
    text: Option<String>,
    note_translation: Option<String>,
    status: String,
    uncertain: bool,
    credit: Option<String>,
    rights: Option<String>,
    source_url: Option<String>,
    archive_url: Option<String>,
    open_licence: Option<bool>,
    reviewed_by: Option<String>,
    reviewed_date: Option<String>,
    note: Option<String>,
    wurda_notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreStanzaRune {
    letter_id: Option<String>,
    rune_in_source: Option<String>,
    rune_name_in_source: Option<String>,
    unmapped_reason: Option<String>,
    note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreStanzaNote {
    kind: String,
    text: String,
    normalised: Option<String>,
    manuscript: Option<String>,
    translations: BTreeMap<String, LoreTranslation>,
    note: Option<String>,
    sources: Vec<LoreSourceRef>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreVariant {
    reading: String,
    manuscript: Option<String>,
    changes_meaning: bool,
    note: Option<String>,
    sources: Vec<LoreSourceRef>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreStanza {
    id: String,
    order: u16,
    runes: Vec<LoreStanzaRune>,
    edition_text: String,
    edition_label: String,
    edition_verbatim_punctuation: bool,
    normalised_text: Option<String>,
    normalised_basis: Option<String>,
    translations: BTreeMap<String, LoreTranslation>,
    uncertain: bool,
    notes: Option<String>,
    manuscript_basis: Option<String>,
    stanza_notes: Vec<LoreStanzaNote>,
    variants: Vec<LoreVariant>,
    sources: Vec<LoreSourceRef>,
}

#[derive(Debug, Clone, Serialize)]
struct LorePoem {
    id: String,
    name: String,
    native_name: Option<String>,
    language: String,
    language_code: Option<String>,
    date: String,
    place: String,
    script_id: String,
    script_choice_note: Option<String>,
    manuscripts: Vec<LoreManuscript>,
    edition: LoreEdition,
    sources: Vec<LoreSourceRef>,
    notes: Option<String>,
    stanzas: Vec<LoreStanza>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreGloss {
    gloss: Option<String>,
    note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreLexiconRef {
    source_id: String,
    r#ref: String,
    gloss_excerpt: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreExplanation {
    proposal: String,
    proposed_by: String,
    note: Option<String>,
    sources: Vec<LoreSourceRef>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreMeaning {
    letter_id: String,
    script_id: String,
    status: String,
    meanings: BTreeMap<String, LoreGloss>,
    lexicon_refs: Vec<LoreLexiconRef>,
    poem_refs: Vec<String>,
    competing_explanations: Vec<LoreExplanation>,
    unknown_reason: Option<String>,
    sources: Vec<LoreSourceRef>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreKenningTranslation {
    literal: String,
    status: String,
    reviewed_by: Option<String>,
    reviewed_date: Option<String>,
    note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreKenningWord {
    surface: String,
    role: Option<String>,
    accepted_entry_ids: Vec<String>,
    note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LoreKenning {
    id: String,
    source_kind: String,
    stanza_id: Option<String>,
    inscription_id: Option<String>,
    inscription_signum: Option<String>,
    letter_id: Option<String>,
    unmapped_reason: Option<String>,
    rune_value_note: Option<String>,
    edition: Option<String>,
    normalised: String,
    manuscript: Option<String>,
    kind: String,
    kind_doubtful: bool,
    kind_note: Option<String>,
    reading_uncertain: bool,
    uncertainty_note: Option<String>,
    translations: BTreeMap<String, LoreKenningTranslation>,
    words: Vec<LoreKenningWord>,
    sources: Vec<LoreSourceRef>,
}

fn to_json<T: Serialize>(v: &T) -> Result<String, CliError> {
    serde_json::to_string(v).map_err(|e| CliError::build("json_encode", e.to_string()))
}

#[derive(Debug, Serialize)]
struct RuneLoreManifest {
    format_version: u32,
    pack_type: &'static str,
    data_version: String,
    file: String,
    size_bytes: usize,
    sha256: String,
    licence: String,
    attribution: String,
    counts: RuneLoreMeta,
    lexicon_packs_checked: Vec<String>,
}

fn read_yaml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, CliError> {
    let raw = fs::read_to_string(path)
        .map_err(|e| CliError::data(format!("failed reading '{}': {e}", path.display())))?;
    serde_saphyr::from_str(&raw).map_err(|e| {
        CliError::build(
            "invalid_yaml",
            format!("failed parsing '{}': {e}", path.display()),
        )
    })
}

fn sorted_yaml_files(dir: &Path) -> Result<Vec<PathBuf>, CliError> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)
        .map_err(|e| CliError::data(format!("failed reading dir '{}': {e}", dir.display())))?
    {
        let p = entry
            .map_err(|e| CliError::data(format!("dir entry error: {e}")))?
            .path();
        if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("yaml") {
            out.push(p);
        }
    }
    out.sort();
    Ok(out)
}

fn check_enum(val: &str, allowed: &[&str], field: &str, ctx: &str) -> Result<(), CliError> {
    if !allowed.contains(&val) {
        return Err(CliError::build(
            "invalid_status",
            format!("{ctx}: invalid {field} '{val}'"),
        ));
    }
    Ok(())
}

fn check_work_id(id: &str, work_ids: &BTreeSet<String>, ctx: &str) -> Result<(), CliError> {
    if !work_ids.contains(id) {
        return Err(CliError::build(
            "unknown_work",
            format!("{ctx}: unknown work_id '{id}'"),
        ));
    }
    Ok(())
}

fn map_src(
    s: RawSourceRef,
    work_ids: &BTreeSet<String>,
    ctx: &str,
) -> Result<LoreSourceRef, CliError> {
    check_work_id(&s.work_id, work_ids, ctx)?;
    if let Some(via) = s.cited_via.as_deref() {
        check_work_id(via, work_ids, &format!("{ctx} cited_via"))?;
    }
    Ok(LoreSourceRef {
        work_id: s.work_id,
        locator: s.locator,
        cited_via: s.cited_via,
        note: s.note,
    })
}

fn derive_pack_licence_and_attribution(
    third_party_cache: &BTreeMap<String, RawThirdPartyFile>,
) -> (String, String) {
    let mut restricted: Vec<&RawThirdPartyFile> = third_party_cache
        .values()
        .filter(|tp| !tp.open_licence)
        .collect();
    restricted
        .sort_by(|a, b| (&a.poem_id, &a.language, &a.id).cmp(&(&b.poem_id, &b.language, &b.id)));
    if restricted.is_empty() {
        return (format!("{BASE_LICENCE}."), format!("{BASE_ATTRIBUTION}."));
    }
    let lic_parts: Vec<String> = restricted
        .iter()
        .map(|tp| {
            format!(
                "{} ({}) translation ({})",
                tp.poem_id, tp.language, tp.rights
            )
        })
        .collect();
    let attr_parts: Vec<String> = restricted
        .iter()
        .map(|tp| {
            format!(
                "{} ({}) translation: {} ({})",
                tp.poem_id, tp.language, tp.credit, tp.rights
            )
        })
        .collect();
    (
        format!("{BASE_LICENCE}; EXCEPT {}.", lic_parts.join("; ")),
        format!("{BASE_ATTRIBUTION}; {}.", attr_parts.join("; ")),
    )
}

fn to_u16_count(n: usize, label: &str) -> Result<u16, CliError> {
    u16::try_from(n).map_err(|_| {
        CliError::build(
            "pack_bounds",
            format!("{label} count {n} exceeds u16::MAX ({})", u16::MAX),
        )
    })
}

fn year_to_string(v: serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s,
        serde_json::Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}

pub fn run_build_rune_lore(cli: &Cli, args: &BuildRuneLoreArgs) -> Result<(), CliError> {
    let alpha = Alphabet::builtin();
    let valid_scripts: BTreeSet<String> = alpha.scripts().iter().map(|s| s.id.clone()).collect();
    let letter_to_script: BTreeMap<String, String> = alpha
        .scripts()
        .iter()
        .flat_map(|s| s.letters.iter().map(move |l| (l.id.clone(), s.id.clone())))
        .collect();
    let check_letter = |lid: &str, ctx: &str| -> Result<(), CliError> {
        if !letter_to_script.contains_key(lid) {
            return Err(CliError::build(
                "unknown_letter",
                format!("{ctx}: unknown letter_id '{lid}'"),
            ));
        }
        Ok(())
    };
    let check_script = |sid: &str, ctx: &str| -> Result<(), CliError> {
        if !valid_scripts.contains(sid) {
            return Err(CliError::build(
                "unknown_script",
                format!("{ctx}: unknown script_id '{sid}'"),
            ));
        }
        Ok(())
    };

    // Open supplied lexicon packs for word-id checking.
    let mut loaded_packs: Vec<(String, Pack)> = Vec::new();
    let mut checked_versions = Vec::new();
    for lp in &args.lexicon {
        let bytes: Arc<[u8]> = Arc::from(fs::read(lp).map_err(|e| {
            CliError::data(format!("failed reading lexicon '{}': {e}", lp.display()))
        })?);
        Pack::verify_bytes(&bytes).map_err(|e| CliError::from_sdk(e.into()))?;
        let pack = Pack::open(bytes).map_err(|e| CliError::from_sdk(e.into()))?;
        for lang in &pack.meta().languages {
            checked_versions.push(format!("{lang}:{}", pack.meta().data_version));
            loaded_packs.push((lang.clone(), pack.clone()));
        }
    }
    let check_entry_id = |entry_id: &str, ctx: &str| -> Result<(), CliError> {
        let Some((lang, slug)) = entry_id.split_once('/') else {
            return Err(CliError::build(
                "invalid_entry_id",
                format!("{ctx}: word link '{entry_id}' must use '<lang>/<id>' format"),
            ));
        };
        if lang.is_empty() || slug.is_empty() {
            return Err(CliError::build(
                "invalid_entry_id",
                format!("{ctx}: word link '{entry_id}' must use '<lang>/<id>' format"),
            ));
        }
        let matches: Vec<&Pack> = loaded_packs
            .iter()
            .filter(|(l, _)| l == lang)
            .map(|(_, p)| p)
            .collect();
        if matches.is_empty() {
            return Err(CliError::build(
                "missing_lexicon",
                format!("{ctx}: no `{lang}` lexicon pack loaded via --lexicon for '{entry_id}'"),
            ));
        }
        if !matches.iter().any(|p| p.entry(entry_id).is_some()) {
            return Err(CliError::build(
                "unknown_entry_id",
                format!("{ctx}: entry '{entry_id}' not found in supplied `{lang}` lexicon pack"),
            ));
        }
        Ok(())
    };
    if !loaded_packs.iter().any(|(l, _)| l == "non") {
        return Err(CliError::build(
            "missing_lexicon",
            "at least one Old Norse (`non`) lexicon .wpk pack is required via --lexicon",
        ));
    }

    // 1. Works bibliography
    let works_raw: RawWorksFile = read_yaml(&args.corpus.join("sources/works.yaml"))?;
    let mut work_ids = BTreeSet::new();
    let mut works: Vec<LoreWork> = Vec::with_capacity(works_raw.works.len());
    for w in works_raw.works {
        if !work_ids.insert(w.id.clone()) {
            return Err(CliError::build(
                "duplicate_work",
                format!("duplicate work id '{}'", w.id),
            ));
        }
        works.push(LoreWork {
            id: w.id,
            title: w.title,
            author: w.author,
            year: year_to_string(w.year),
            publication: w.publication,
            url: w.url,
            licence: w.licence,
            opened: w.opened,
            notes: w.notes,
        });
    }
    works.sort_by(|a, b| a.id.cmp(&b.id));

    // 2. Third-party translations (load and strictly validate rights/credit/source_url)
    let mut third_party_cache: BTreeMap<String, RawThirdPartyFile> = BTreeMap::new();
    let load_third_party = |rel: &str,
                            cache: &mut BTreeMap<String, RawThirdPartyFile>|
     -> Result<RawThirdPartyFile, CliError> {
        if let Some(existing) = cache.get(rel) {
            return Ok(RawThirdPartyFile {
                id: existing.id.clone(),
                poem_id: existing.poem_id.clone(),
                language: existing.language.clone(),
                rights: existing.rights.clone(),
                open_licence: existing.open_licence,
                credit: existing.credit.clone(),
                source_url: existing.source_url.clone(),
                archive_url: existing.archive_url.clone(),
                accessed: existing.accessed.clone(),
                notes: existing.notes.clone(),
                stanzas: existing
                    .stanzas
                    .iter()
                    .map(|s| RawThirdPartyStanza {
                        stanza_id: s.stanza_id.clone(),
                        text: s.text.clone(),
                        note_translation: s.note_translation.clone(),
                        status: s.status.clone(),
                        wurda_notes: s.wurda_notes.clone(),
                    })
                    .collect(),
            });
        }
        let tp: RawThirdPartyFile = read_yaml(&args.corpus.join(rel))?;
        if tp.credit.trim().is_empty() {
            return Err(CliError::build(
                "missing_credit",
                format!("{rel}: third-party translation is missing credit"),
            ));
        }
        if tp.rights.trim().is_empty() {
            return Err(CliError::build(
                "missing_rights",
                format!("{rel}: third-party translation is missing rights statement"),
            ));
        }
        if tp.source_url.trim().is_empty() {
            return Err(CliError::build(
                "missing_source_url",
                format!("{rel}: third-party translation is missing source_url"),
            ));
        }
        for s in &tp.stanzas {
            check_enum(
                &s.status,
                &["third_party_permission"],
                "status",
                &format!("{rel} stanza {}", s.stanza_id),
            )?;
        }
        let copy = RawThirdPartyFile {
            id: tp.id.clone(),
            poem_id: tp.poem_id.clone(),
            language: tp.language.clone(),
            rights: tp.rights.clone(),
            open_licence: tp.open_licence,
            credit: tp.credit.clone(),
            source_url: tp.source_url.clone(),
            archive_url: tp.archive_url.clone(),
            accessed: tp.accessed.clone(),
            notes: tp.notes.clone(),
            stanzas: tp
                .stanzas
                .iter()
                .map(|s| RawThirdPartyStanza {
                    stanza_id: s.stanza_id.clone(),
                    text: s.text.clone(),
                    note_translation: s.note_translation.clone(),
                    status: s.status.clone(),
                    wurda_notes: s.wurda_notes.clone(),
                })
                .collect(),
        };
        cache.insert(rel.to_owned(), tp);
        Ok(copy)
    };

    // 3. Poems
    let mut poems = Vec::new();
    let mut poem_ids = BTreeSet::new();
    let mut stanza_ids = BTreeSet::new();
    for path in sorted_yaml_files(&args.corpus.join("poems"))? {
        let p: RawPoem = read_yaml(&path)?;
        if !poem_ids.insert(p.id.clone()) {
            return Err(CliError::build(
                "duplicate_poem",
                format!("duplicate poem id '{}'", p.id),
            ));
        }
        check_script(&p.script_id, &format!("poem {}", p.id))?;
        check_work_id(
            &p.edition.work_id,
            &work_ids,
            &format!("poem {} edition", p.id),
        )?;
        let mut stanzas = Vec::with_capacity(p.stanzas.len());
        for st in p.stanzas {
            if !stanza_ids.insert(st.id.clone()) {
                return Err(CliError::build(
                    "duplicate_stanza",
                    format!("duplicate stanza id '{}'", st.id),
                ));
            }
            let ctx = format!("poem {}", st.id);
            let mut runes = Vec::with_capacity(st.runes.len());
            for r in st.runes {
                if let Some(lid) = r.letter_id.as_deref() {
                    check_letter(lid, &ctx)?;
                }
                runes.push(LoreStanzaRune {
                    letter_id: r.letter_id,
                    rune_in_source: r.rune_in_source,
                    rune_name_in_source: r.rune_name_in_source,
                    unmapped_reason: r.unmapped_reason,
                    note: r.note,
                });
            }

            let mut translations = BTreeMap::new();
            for (lang, tr) in st.translations {
                check_enum(
                    &tr.status,
                    VALID_TRANSLATION_STATUSES,
                    "translation status",
                    &ctx,
                )?;
                let mapped = if tr.status == "third_party_permission" {
                    let rel = tr.third_party_file.as_deref().ok_or_else(|| {
                        CliError::build(
                            "missing_third_party",
                            format!(
                                "{ctx} ({lang}): third_party_permission requires third_party_file"
                            ),
                        )
                    })?;
                    let tp = load_third_party(rel, &mut third_party_cache)?;
                    if tp.poem_id != p.id || tp.language != lang {
                        return Err(CliError::build(
                            "third_party_mismatch",
                            format!("{rel} does not match {}/{}", p.id, lang),
                        ));
                    }
                    let tp_st = tp
                        .stanzas
                        .iter()
                        .find(|s| s.stanza_id == st.id)
                        .ok_or_else(|| {
                            CliError::build(
                                "missing_third_party_stanza",
                                format!("{rel}: missing stanza '{}'", st.id),
                            )
                        })?;
                    LoreTranslation {
                        text: Some(tp_st.text.clone()),
                        note_translation: tp_st.note_translation.clone(),
                        status: tp_st.status.clone(),
                        uncertain: tr.uncertain,
                        credit: Some(tp.credit),
                        rights: Some(tp.rights),
                        source_url: Some(tp.source_url),
                        archive_url: tp.archive_url,
                        open_licence: Some(tp.open_licence),
                        reviewed_by: None,
                        reviewed_date: None,
                        note: tr.note,
                        wurda_notes: tp_st.wurda_notes.clone(),
                    }
                } else {
                    LoreTranslation {
                        text: tr.text,
                        note_translation: None,
                        status: tr.status,
                        uncertain: tr.uncertain,
                        credit: None,
                        rights: None,
                        source_url: None,
                        archive_url: None,
                        open_licence: Some(true),
                        reviewed_by: tr.reviewed_by,
                        reviewed_date: tr.reviewed_date,
                        note: tr.note,
                        wurda_notes: None,
                    }
                };
                translations.insert(lang, mapped);
            }

            let mut stanza_notes = Vec::with_capacity(st.stanza_notes.len());
            for sn in st.stanza_notes {
                let mut sn_tr = BTreeMap::new();
                for (lang, tr) in sn.translations {
                    check_enum(
                        &tr.status,
                        VALID_TRANSLATION_STATUSES,
                        "stanza note translation status",
                        &ctx,
                    )?;
                    sn_tr.insert(
                        lang,
                        LoreTranslation {
                            text: tr.text,
                            note_translation: None,
                            status: tr.status,
                            uncertain: tr.uncertain,
                            credit: None,
                            rights: None,
                            source_url: None,
                            archive_url: None,
                            open_licence: Some(true),
                            reviewed_by: tr.reviewed_by,
                            reviewed_date: tr.reviewed_date,
                            note: tr.note,
                            wurda_notes: None,
                        },
                    );
                }
                let mut sn_sources = Vec::with_capacity(sn.sources.len());
                for s in sn.sources {
                    sn_sources.push(map_src(s, &work_ids, &ctx)?);
                }
                stanza_notes.push(LoreStanzaNote {
                    kind: sn.kind,
                    text: sn.text,
                    normalised: sn.normalised,
                    manuscript: sn.manuscript,
                    translations: sn_tr,
                    note: sn.note,
                    sources: sn_sources,
                });
            }

            let mut variants = Vec::with_capacity(st.variants.len());
            for v in st.variants {
                let mut vs = Vec::with_capacity(v.sources.len());
                for s in v.sources {
                    vs.push(map_src(s, &work_ids, &ctx)?);
                }
                variants.push(LoreVariant {
                    reading: v.reading,
                    manuscript: v.manuscript,
                    changes_meaning: v.changes_meaning,
                    note: v.note,
                    sources: vs,
                });
            }

            let mut st_sources = Vec::with_capacity(st.sources.len());
            for s in st.sources {
                st_sources.push(map_src(s, &work_ids, &ctx)?);
            }

            stanzas.push(LoreStanza {
                id: st.id,
                order: st.order,
                runes,
                edition_text: st.text.edition,
                edition_label: st.text.edition_label,
                edition_verbatim_punctuation: st.text.edition_verbatim_punctuation,
                normalised_text: st.text.normalised,
                normalised_basis: st.text.normalised_basis,
                translations,
                uncertain: st.uncertain,
                notes: st.notes,
                manuscript_basis: st.manuscript_basis,
                stanza_notes,
                variants,
                sources: st_sources,
            });
        }
        stanzas.sort_by_key(|s| s.order);

        let mut p_sources = Vec::with_capacity(p.sources.len());
        for s in p.sources {
            p_sources.push(map_src(s, &work_ids, &p.id)?);
        }
        let p_id = p.id;
        poems.push(LorePoem {
            id: p_id,
            name: p.name,
            native_name: p.native_name,
            language: p.language,
            language_code: p.language_code,
            date: p.date,
            place: p.place,
            script_id: p.script_id,
            script_choice_note: p.script_choice_note,
            manuscripts: p
                .manuscripts
                .into_iter()
                .map(|m| LoreManuscript {
                    id: m.id,
                    name: m.name,
                    date: m.date,
                    repository: m.repository,
                    url: m.url,
                    status: m.status,
                    notes: m.notes,
                })
                .collect(),
            edition: LoreEdition {
                work_id: p.edition.work_id,
                locator: p.edition.locator,
                url: p.edition.url,
                licence: p.edition.licence,
                notes: p.edition.notes,
            },
            sources: p_sources,
            notes: p.notes,
            stanzas,
        });
    }
    poems.sort_by(|a, b| a.id.cmp(&b.id));

    // 4. Meanings
    let mut meanings = Vec::new();
    let mut meaning_ids = BTreeSet::new();
    for path in sorted_yaml_files(&args.corpus.join("meanings"))? {
        let mf: RawMeaningsFile = read_yaml(&path)?;
        check_script(&mf.script_id, &format!("meanings file {}", path.display()))?;
        for entry in mf.entries {
            let ctx = format!("meaning {}", entry.letter_id);
            if !meaning_ids.insert(entry.letter_id.clone()) {
                return Err(CliError::build(
                    "duplicate_meaning",
                    format!("duplicate meaning for letter_id '{}'", entry.letter_id),
                ));
            }
            check_letter(&entry.letter_id, &ctx)?;
            if letter_to_script.get(&entry.letter_id).map(String::as_str)
                != Some(mf.script_id.as_str())
            {
                return Err(CliError::build(
                    "script_letter_mismatch",
                    format!(
                        "{ctx}: letter_id '{}' does not belong to script '{}'",
                        entry.letter_id, mf.script_id
                    ),
                ));
            }
            check_enum(&entry.status, VALID_MEANING_STATUSES, "status", &ctx)?;
            for lr in &entry.lexicon_refs {
                if lr.source_id.starts_with("wurda-lexicon-") {
                    check_entry_id(&lr.r#ref, &format!("{ctx} lexicon_ref"))?;
                }
            }
            let mut competing = Vec::with_capacity(entry.competing_explanations.len());
            for ex in entry.competing_explanations {
                let mut es = Vec::with_capacity(ex.sources.len());
                for s in ex.sources {
                    es.push(map_src(s, &work_ids, &ctx)?);
                }
                competing.push(LoreExplanation {
                    proposal: ex.proposal,
                    proposed_by: ex.proposed_by,
                    note: ex.note,
                    sources: es,
                });
            }
            let mut m_sources = Vec::with_capacity(entry.sources.len());
            for s in entry.sources {
                m_sources.push(map_src(s, &work_ids, &ctx)?);
            }
            meanings.push(LoreMeaning {
                letter_id: entry.letter_id,
                script_id: mf.script_id.clone(),
                status: entry.status,
                meanings: entry
                    .meanings
                    .into_iter()
                    .map(|(k, v)| {
                        (
                            k,
                            LoreGloss {
                                gloss: v.gloss,
                                note: v.note,
                            },
                        )
                    })
                    .collect(),
                lexicon_refs: entry
                    .lexicon_refs
                    .into_iter()
                    .map(|lr| LoreLexiconRef {
                        source_id: lr.source_id,
                        r#ref: lr.r#ref,
                        gloss_excerpt: lr.gloss_excerpt,
                    })
                    .collect(),
                poem_refs: entry.poem_refs,
                competing_explanations: competing,
                unknown_reason: entry.unknown_reason,
                sources: m_sources,
            });
        }
    }
    meanings.sort_by(|a, b| a.letter_id.cmp(&b.letter_id));

    // 5. Kennings (ONLY `accepted` word links emitted; candidates dropped!)
    let mut kennings = Vec::new();
    let mut kenning_ids = BTreeSet::new();
    let mut variant_refs: Vec<(String, String)> = Vec::new();
    let mut kenning_variant_of: BTreeMap<String, String> = BTreeMap::new();
    for path in sorted_yaml_files(&args.corpus.join("kennings"))? {
        let kf: RawKenningsFile = read_yaml(&path)?;
        for item in kf.items {
            let ctx = format!("kenning {}", item.id);
            if !kenning_ids.insert(item.id.clone()) {
                return Err(CliError::build(
                    "duplicate_kenning",
                    format!("duplicate kenning id '{}'", item.id),
                ));
            }
            check_enum(
                &item.source_kind,
                VALID_KENNING_SOURCE_KINDS,
                "source_kind",
                &ctx,
            )?;
            let mut manuscript = item.expression.manuscript;
            if item.source_kind == "manuscript" {
                let ms = item.manuscript_source.as_ref().ok_or_else(|| {
                    CliError::build(
                        "missing_manuscript_source",
                        format!("{ctx}: source_kind 'manuscript' requires manuscript_source"),
                    )
                })?;
                if ms.shelfmark.trim().is_empty()
                    || ms.leaf.trim().is_empty()
                    || ms.date.trim().is_empty()
                    || ms.url.trim().is_empty()
                    || ms.reading_status.trim().is_empty()
                {
                    return Err(CliError::build(
                        "invalid_manuscript_source",
                        format!(
                            "{ctx}: manuscript_source requires non-empty shelfmark, leaf, date, url, and reading_status"
                        ),
                    ));
                }
                if manuscript.as_deref().is_none_or(|s| s.trim().is_empty()) {
                    manuscript = Some(format!("{}, {}", ms.shelfmark.trim(), ms.leaf.trim()));
                }
            }
            if let Some(target) = item.variant_of {
                let prefix = format!("{target}.var.");
                let valid_id = item
                    .id
                    .strip_prefix(&prefix)
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
                if !valid_id {
                    return Err(CliError::build(
                        "invalid_variant_id",
                        format!(
                            "{ctx}: variant id '{}' must have the form '{target}.var.<n>'",
                            item.id
                        ),
                    ));
                }
                kenning_variant_of.insert(item.id.clone(), target.clone());
                variant_refs.push((item.id.clone(), target));
            } else if item.id.contains(".var.") {
                return Err(CliError::build(
                    "invalid_variant_id",
                    format!("{ctx}: id containing '.var.' requires variant_of"),
                ));
            }
            for wit in &item.witnesses {
                check_work_id(&wit.work_id, &work_ids, &format!("{ctx} witness"))?;
            }
            check_enum(&item.kind, VALID_KENNING_KINDS, "kind", &ctx)?;
            for tr in item.translations.values() {
                check_enum(
                    &tr.status,
                    VALID_KENNING_TRANS_STATUSES,
                    "translation status",
                    &ctx,
                )?;
            }
            if let Some(lid) = item.letter_id.as_deref() {
                check_letter(lid, &ctx)?;
            }
            let mut words = Vec::with_capacity(item.words.len());
            for w in item.words {
                let mut accepted = Vec::new();
                for cand in w.lemma_candidates {
                    check_enum(&cand.status, VALID_LEMMA_STATUSES, "lemma status", &ctx)?;
                    if cand.status == "accepted" {
                        check_entry_id(&cand.entry_id, &ctx)?;
                        accepted.push(cand.entry_id);
                    }
                }
                words.push(LoreKenningWord {
                    surface: w.surface,
                    role: w.role,
                    accepted_entry_ids: accepted,
                    note: w.note,
                });
            }
            let mut k_sources = Vec::with_capacity(item.sources.len());
            for s in item.sources {
                k_sources.push(map_src(s, &work_ids, &ctx)?);
            }
            kennings.push(LoreKenning {
                id: item.id,
                source_kind: item.source_kind,
                stanza_id: item.stanza_id,
                inscription_id: item.inscription_id,
                inscription_signum: item.inscription_signum,
                letter_id: item.letter_id,
                unmapped_reason: item.unmapped_reason,
                rune_value_note: item.rune_value_note,
                edition: item.expression.edition,
                normalised: item.expression.normalised,
                manuscript,
                kind: item.kind,
                kind_doubtful: item.kind_doubtful,
                kind_note: item.kind_note,
                reading_uncertain: item.reading_uncertain,
                uncertainty_note: item.uncertainty_note,
                translations: item
                    .translations
                    .into_iter()
                    .map(|(k, v)| {
                        (
                            k,
                            LoreKenningTranslation {
                                literal: v.literal,
                                status: v.status,
                                reviewed_by: v.reviewed_by,
                                reviewed_date: v.reviewed_date,
                                note: v.note,
                            },
                        )
                    })
                    .collect(),
                words,
                sources: k_sources,
            });
        }
    }
    let kenning_by_id: BTreeMap<&str, &LoreKenning> =
        kennings.iter().map(|k| (k.id.as_str(), k)).collect();
    for (kid, target) in variant_refs {
        if target == kid {
            return Err(CliError::build(
                "unknown_variant_target",
                format!("kenning {kid}: variant_of cannot reference itself"),
            ));
        }
        let Some(t) = kenning_by_id.get(target.as_str()) else {
            return Err(CliError::build(
                "unknown_variant_target",
                format!("kenning {kid}: invalid variant_of target '{target}'"),
            ));
        };
        if kenning_variant_of.contains_key(&target) {
            return Err(CliError::build(
                "invalid_variant_target",
                format!(
                    "kenning {kid}: variant_of target '{target}' cannot itself be a variant (chain or cycle)"
                ),
            ));
        }
        let k = kenning_by_id[kid.as_str()];
        if t.stanza_id != k.stanza_id {
            return Err(CliError::build(
                "invalid_variant_target",
                format!(
                    "kenning {kid}: variant_of target '{target}' has stanza_id {:?} != {:?}",
                    t.stanza_id, k.stanza_id
                ),
            ));
        }
        if t.letter_id != k.letter_id {
            return Err(CliError::build(
                "invalid_variant_target",
                format!(
                    "kenning {kid}: variant_of target '{target}' has letter_id {:?} != {:?}",
                    t.letter_id, k.letter_id
                ),
            ));
        }
    }
    kennings.sort_by(|a, b| a.id.cmp(&b.id));

    let (pack_licence, pack_attribution) = derive_pack_licence_and_attribution(&third_party_cache);
    let meta = RuneLoreMeta {
        data_version: args.data_version.clone(),
        licence: pack_licence.clone(),
        attribution: pack_attribution.clone(),
        poems: to_u16_count(poems.len(), "poems")?,
        kennings: to_u16_count(kennings.len(), "kennings")?,
        meanings: to_u16_count(meanings.len(), "meanings")?,
        works: to_u16_count(works.len(), "works")?,
    };

    let mut idx_works = Vec::with_capacity(works.len());
    for w in &works {
        idx_works.push((w.id.clone(), to_json(w)?));
    }

    let mut idx_poems = Vec::with_capacity(poems.len());
    for p in &poems {
        let summary_json = to_json(&json!({
            "id": p.id,
            "name": p.name,
            "native_name": p.native_name,
            "language": p.language,
            "date": p.date,
            "script_id": p.script_id,
            "stanza_count": p.stanzas.len(),
        }))?;
        let full_json = to_json(p)?;
        let mut p_work_ids = BTreeSet::new();
        p_work_ids.insert(p.edition.work_id.clone());
        for s in &p.sources {
            p_work_ids.insert(s.work_id.clone());
        }
        let mut idx_stanzas = Vec::with_capacity(p.stanzas.len());
        for st in &p.stanzas {
            let letter_ids: Vec<String> = st
                .runes
                .iter()
                .filter_map(|r| r.letter_id.clone())
                .collect();
            let mut s_work_ids = BTreeSet::new();
            for s in &st.sources {
                s_work_ids.insert(s.work_id.clone());
                p_work_ids.insert(s.work_id.clone());
            }
            let match_json = to_json(&json!({
                "poem_id": p.id,
                "poem_name": p.name,
                "script_id": p.script_id,
                "stanza": st,
            }))?;
            idx_stanzas.push(IndexedStanza {
                letter_ids,
                work_ids: s_work_ids.into_iter().collect(),
                match_json,
            });
        }
        idx_poems.push(IndexedPoem {
            id: p.id.clone(),
            script_id: p.script_id.clone(),
            summary_json,
            full_json,
            work_ids: p_work_ids.into_iter().collect(),
            stanzas: idx_stanzas,
        });
    }

    let mut idx_meanings = Vec::with_capacity(meanings.len());
    for m in &meanings {
        let mut m_work_ids = BTreeSet::new();
        for s in &m.sources {
            m_work_ids.insert(s.work_id.clone());
        }
        idx_meanings.push(IndexedMeaning {
            letter_id: m.letter_id.clone(),
            script_id: m.script_id.clone(),
            work_ids: m_work_ids.into_iter().collect(),
            json: to_json(m)?,
        });
    }

    let mut idx_kennings = Vec::with_capacity(kennings.len());
    for k in &kennings {
        let mut k_work_ids = BTreeSet::new();
        for s in &k.sources {
            k_work_ids.insert(s.work_id.clone());
        }
        let inscription_ref_json = if k.source_kind == "inscription" {
            if let Some(iid) = &k.inscription_id {
                Some(to_json(&json!({
                    "inscription_id": iid,
                    "inscription_signum": k.inscription_signum,
                    "kenning_id": k.id,
                    "expression": k.normalised,
                    "rune_value_note": k.rune_value_note,
                    "sources": k.sources,
                }))?)
            } else {
                None
            }
        } else {
            None
        };
        idx_kennings.push(IndexedKenning {
            letter_id: k.letter_id.clone(),
            is_kenning: k.kind == "kenning",
            work_ids: k_work_ids.into_iter().collect(),
            inscription_ref_json,
            json: to_json(k)?,
        });
    }

    let index = RuneLoreIndex {
        meta: meta.clone(),
        works: idx_works,
        poems: idx_poems,
        meanings: idx_meanings,
        kennings: idx_kennings,
    };

    let pack_bytes =
        encode_rune_lore_index(&args.data_version, &index).map_err(CliError::from_sdk)?;
    RuneLorePack::verify_bytes(&pack_bytes).map_err(CliError::from_sdk)?;

    fs::create_dir_all(&args.out).map_err(|e| {
        CliError::data(format!(
            "failed creating out dir '{}': {e}",
            args.out.display()
        ))
    })?;
    let file_name = format!("wurda-rune-lore-{}.wpk", args.data_version);
    let pack_path = args.out.join(&file_name);
    fs::write(&pack_path, &pack_bytes)
        .map_err(|e| CliError::data(format!("failed writing '{}': {e}", pack_path.display())))?;
    let sha256 = sha256_file(&pack_path)
        .map_err(|e| CliError::data(format!("failed hashing '{}': {e}", pack_path.display())))?;

    let manifest = RuneLoreManifest {
        format_version: 1,
        pack_type: "rune-lore",
        data_version: args.data_version.clone(),
        file: file_name.clone(),
        size_bytes: pack_bytes.len(),
        sha256: sha256.clone(),
        licence: pack_licence,
        attribution: pack_attribution,
        counts: meta,
        lexicon_packs_checked: checked_versions,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| CliError::build("manifest_encode", e.to_string()))?;
    let manifest_path = args.out.join("manifest.json");
    fs::write(&manifest_path, &manifest_bytes)
        .map_err(|e| CliError::data(format!("failed writing manifest: {e}")))?;
    let manifest_sha = sha256_file(&manifest_path)
        .map_err(|e| CliError::data(format!("failed hashing manifest: {e}")))?;
    let sums = format!("{sha256}  {file_name}\n{manifest_sha}  manifest.json\n");
    fs::write(args.out.join("SHA256SUMS"), sums)
        .map_err(|e| CliError::data(format!("failed writing SHA256SUMS: {e}")))?;

    if cli.json {
        return print_json_ok(
            "build rune-lore",
            &json!({
                "path": json_path(&pack_path),
                "size_bytes": pack_bytes.len(),
                "sha256": sha256,
                "poems": index.meta.poems,
                "kennings": index.meta.kennings,
                "meanings": index.meta.meanings,
                "works": index.meta.works,
            }),
        );
    }
    write_stdout_line(&format!(
        "Built {} ({} B, sha256 {sha256})",
        json_path(&pack_path),
        pack_bytes.len()
    ))
}
