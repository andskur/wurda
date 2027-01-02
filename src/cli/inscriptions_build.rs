//! Inscriptions corpus validator and `WURDAIP\0` pack builder (`wurda build inscriptions`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use clap::Args;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wurda::inscriptions::{
    DEFAULT_V1_CORPUS_ID, DEFAULT_V1_CORPUS_LABEL, INSCRIPTIONS_FORMAT_MAJOR,
    INSCRIPTIONS_FORMAT_MINOR, INSCRIPTIONS_FORMAT_MINOR_V1, InscriptionsCounts, InscriptionsPack,
    InscriptionsPackMeta, InscriptionsPackPayload, InscriptionsSourceMeta, PackedCoordinates,
    PackedDamageSpan, PackedDating, PackedFindPlace, PackedInscription, PackedLine,
    PackedLinkSource, PackedObject, PackedReading, PackedSection, PackedToken, PackedTokenLink,
};
use wurda_alphabet::{Alphabet, RuneKey};
use wurda_lexicon::{DataVersion, ManifestPack, Pack, PackError, ReleaseManifest};
use wurda_lexicon_builder::{ReviewersFile, sha256_file};

use super::output::{json_path, print_json_ok};
use super::{Cli, CliError, write_stdout_line};

const DEFAULT_SCRIPT: &str = "elder-futhark";
const DEFAULT_ORTHOGRAPHY: &str = "elder-futhark.early";
const DEFAULT_ORTHO_MAJOR: u16 = 1;
/// Accepted links that start from the source's normalised word: one that only one entry fits, or
/// one from a word list compared with the source's translation.
const NORMALISED_WORD_BASES: [&str; 2] = ["fvn_analyse_unique", "translated_word_list"];

#[derive(Debug, Args)]
pub struct BuildInscriptionsArgs {
    /// Path to the `wurda-inscriptions` repository directory.
    #[arg(long, value_name = "DIR")]
    pub corpus: PathBuf,
    /// Path to the verified lexicon `.wpk` pack whose entry IDs are checked.
    #[arg(long, value_name = "FILE")]
    pub lexicon: PathBuf,
    /// Output directory for the built `.wpk` pack, reports, and `SHA256SUMS`.
    #[arg(long, value_name = "DIR")]
    pub out: PathBuf,
    /// Data version string written into the pack header and filename.
    #[arg(long, value_name = "VERSION")]
    pub data_version: String,
    /// Optional path to `inscription.schema.json` (defaults to `<corpus>/schemas/inscription.schema.json`).
    #[arg(long, value_name = "FILE")]
    pub schema: Option<PathBuf>,
    /// Optional path to corpus source config JSON (defaults to `<corpus>/config/source.json`).
    #[arg(long, value_name = "FILE")]
    pub source_config: Option<PathBuf>,
    /// Optional inscriptions directory relative to `--corpus` (defaults to `inscriptions`).
    #[arg(long, value_name = "REL_DIR")]
    pub inscriptions_dir: Option<PathBuf>,
    /// Emit a zstd-compressed format v2.1 pack (enabled automatically for `viking-age`).
    #[arg(long)]
    pub compress: bool,
}

#[derive(Debug, Deserialize)]
struct SourceConfig {
    #[serde(default)]
    corpus_id: Option<String>,
    #[serde(default)]
    corpus_label: Option<String>,
    #[serde(default)]
    pack_prefix: Option<String>,
    #[serde(default)]
    release_repo: Option<String>,
    #[serde(default)]
    manifest_name: Option<String>,
    #[serde(default)]
    language: Option<String>,
    /// Script of the corpus transliterations (defaults to the Elder Futhark).
    #[serde(default)]
    script: Option<String>,
    /// Orthography profile that keys the clearly read words (defaults to the early Elder Futhark).
    #[serde(default)]
    orthography: Option<String>,
    /// Letters that the source writes in its own way, with the Alphabet's letter for each.
    #[serde(default)]
    letters: BTreeMap<String, String>,
    database: String,
    version: String,
    archive: String,
    sha256: String,
    downloaded: String,
    official_url: String,
    licence: String,
    attribution: String,
}

#[derive(Debug, Deserialize)]
struct RawInscription {
    id: String,
    #[serde(default)]
    corpus: Option<String>,
    #[serde(default)]
    corpus_label: Option<String>,
    #[serde(default)]
    region_label: Option<String>,
    signum: String,
    #[serde(default)]
    rundata_signum: String,
    #[serde(default)]
    source_id: Option<String>,
    #[serde(default)]
    source_url: Option<String>,
    #[serde(default)]
    title_en: Option<String>,
    #[serde(default)]
    title_de: Option<String>,
    other_signa: Vec<String>,
    object: RawObject,
    dating: RawDating,
    inscription: RawInscriptionBody,
    readings: Vec<RawReading>,
    tokens: Vec<RawToken>,
    source: RawCorpusSource,
}

#[derive(Debug, Deserialize)]
struct RawCoordinates {
    lat: f64,
    lon: f64,
}

#[derive(Debug, Deserialize)]
struct RawFindPlace {
    place: Option<String>,
    parish: Option<String>,
    district: Option<String>,
    municipality: Option<String>,
    country: Option<String>,
    #[serde(default)]
    coordinates: Option<RawCoordinates>,
    #[serde(default)]
    unknown_provenance: bool,
}

#[derive(Debug, Deserialize)]
struct RawObject {
    #[serde(rename = "type")]
    object_type: Option<String>,
    #[serde(default)]
    object_type_sv: Option<String>,
    #[serde(default)]
    object_type_en: Option<String>,
    material_type: Option<String>,
    #[serde(default)]
    material_type_sv: Option<String>,
    #[serde(default)]
    material_type_en: Option<String>,
    material: Option<String>,
    #[serde(default)]
    material_sv: Option<String>,
    #[serde(default)]
    material_en: Option<String>,
    find_place: RawFindPlace,
    current_location: Option<String>,
    lost: bool,
}

#[derive(Debug, Deserialize)]
struct RawDating {
    text: String,
    period: String,
    year_from: Option<i32>,
    year_to: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct RawDamageSpan {
    kind: String,
    start: u32,
    end: u32,
}

#[derive(Debug, Deserialize)]
struct RawLine {
    index: u32,
    text: String,
    #[serde(default)]
    cleaned: Option<String>,
    #[serde(default)]
    runes: Option<String>,
    #[serde(default)]
    runes_basis: Option<String>,
    #[serde(default)]
    runes_reason: Option<String>,
    #[serde(default)]
    damage: Option<Vec<RawDamageSpan>>,
}

#[derive(Debug, Deserialize)]
struct RawSection {
    label: String,
    variant_group: Option<String>,
    period: String,
    lines: Vec<RawLine>,
}

#[derive(Debug, Deserialize)]
struct RawInscriptionBody {
    transliteration: String,
    #[serde(default)]
    certainty_note: Option<String>,
    #[serde(default)]
    rune_variant: Option<Vec<String>>,
    #[serde(default)]
    rune_types_raw: Option<String>,
    sections: Vec<RawSection>,
}

#[derive(Debug, Deserialize)]
struct RawReadingSource {
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    runes_id: Option<String>,
    signum: String,
}

#[derive(Debug, Deserialize)]
struct RawReading {
    kind: String,
    language_label: String,
    text: String,
    source: RawReadingSource,
}

#[derive(Debug, Deserialize)]
struct RawSpan {
    start: usize,
    end: usize,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum RawLinkSource {
    Rundata {
        database: String,
        file: String,
        signum: String,
    },
    Runesdb {
        database: String,
        runes_id: String,
        signum: String,
        url: String,
    },
    Wiktionary {
        page: String,
        url: String,
        dump_date: String,
        lexicon_pack: String,
        #[serde(default)]
        term: Option<String>,
        #[serde(default)]
        #[allow(dead_code)]
        lang: Option<String>,
    },
    Tool {
        #[allow(dead_code)]
        tool: String,
        #[allow(dead_code)]
        version: String,
    },
}

#[derive(Debug, Deserialize)]
struct RawTokenLink {
    entry: String,
    kind: String,
    basis: String,
    status: String,
    matched_form: String,
    #[serde(default)]
    by: Option<String>,
    #[serde(default)]
    date: Option<String>,
    sources: Vec<RawLinkSource>,
}

#[derive(Debug, Deserialize)]
struct RawToken {
    index: u32,
    section: String,
    raw: String,
    span: RawSpan,
    normalised: Option<String>,
    #[serde(default)]
    fvn: Option<String>,
    #[serde(default)]
    is_name: bool,
    links: Vec<RawTokenLink>,
    #[serde(default)]
    unlinked_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawCorpusSource {
    sha256: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TranslitIssue {
    pub id: String,
    pub signum: String,
    pub token_index: u32,
    pub raw: String,
    pub normalised: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InscriptionsBuildReport {
    pub data_version: String,
    pub lexicon_version: String,
    pub alphabet_rule_pack: String,
    pub format: String,
    pub inscriptions: u32,
    pub tokens: u32,
    pub accepted_direct: u32,
    pub accepted_compound: u32,
    pub stripped_proposed: u32,
    pub attested_entries: u32,
    pub exempt_tokens_by_reason: BTreeMap<String, u32>,
    pub unconvertible_tokens: Vec<TranslitIssue>,
}

pub fn run_build_inscriptions(cli: &Cli, args: &BuildInscriptionsArgs) -> Result<(), CliError> {
    if !args.corpus.is_dir() {
        return Err(CliError::data(format!(
            "corpus directory not found: '{}'",
            args.corpus.display()
        )));
    }
    if !args.lexicon.is_file() {
        return Err(CliError::data(format!(
            "lexicon pack not found: '{}'",
            args.lexicon.display()
        )));
    }
    let schema_path = args
        .schema
        .clone()
        .unwrap_or_else(|| args.corpus.join("schemas/inscription.schema.json"));
    if !schema_path.is_file() {
        return Err(CliError::data(format!(
            "schema file not found: '{}'",
            schema_path.display()
        )));
    }
    let source_cfg_path = args
        .source_config
        .clone()
        .unwrap_or_else(|| args.corpus.join("config/source.json"));
    if !source_cfg_path.is_file() {
        return Err(CliError::data(format!(
            "source config not found: '{}'",
            source_cfg_path.display()
        )));
    }
    let reviewers_path = args.corpus.join("reviewers.yaml");
    let reviewers = if reviewers_path.is_file() {
        Some(
            ReviewersFile::from_path(&reviewers_path)
                .map_err(|e| CliError::build("reviewers_invalid", e.to_string()))?,
        )
    } else {
        None
    };

    let source_cfg: SourceConfig = serde_json::from_slice(
        &fs::read(&source_cfg_path)
            .map_err(|e| CliError::data(format!("failed reading source config: {e}")))?,
    )
    .map_err(|e| CliError::build("invalid_source_config", e.to_string()))?;

    let schema_raw: Value = serde_json::from_slice(
        &fs::read(&schema_path)
            .map_err(|e| CliError::data(format!("failed reading schema: {e}")))?,
    )
    .map_err(|e| CliError::build("schema_invalid", e.to_string()))?;
    let validator = jsonschema::draft202012::new(&schema_raw)
        .map_err(|e| CliError::build("schema_invalid", e.to_string()))?;

    let lex_bytes: Arc<[u8]> = Arc::from(
        fs::read(&args.lexicon)
            .map_err(|e| CliError::data(format!("failed reading lexicon pack: {e}")))?,
    );
    Pack::verify_bytes(&lex_bytes).map_err(|e| CliError::from_sdk(e.into()))?;
    let lex_pack = Pack::open(lex_bytes).map_err(|e| CliError::from_sdk(e.into()))?;
    let lexicon_version = lex_pack.meta().data_version.clone();

    let alphabet = Alphabet::builtin();
    let alpha_ver = alphabet.rule_pack_version().to_owned();
    let script = source_cfg.script.as_deref().unwrap_or(DEFAULT_SCRIPT);
    let orthography = source_cfg
        .orthography
        .as_deref()
        .unwrap_or(DEFAULT_ORTHOGRAPHY);
    // Longest first, so that a sequence is read before the letters in it.
    let mut letters: Vec<(&String, &String)> = source_cfg.letters.iter().collect();
    letters.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
    let ortho_major = alphabet
        .pairings()
        .iter()
        .find(|p| p.orthography.id == orthography)
        .and_then(|p| p.orthography.version.split('.').next())
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(DEFAULT_ORTHO_MAJOR);

    let ins_dir = match &args.inscriptions_dir {
        Some(rel) if rel.is_absolute() => rel.clone(),
        Some(rel) => args.corpus.join(rel),
        None => args.corpus.join("inscriptions"),
    };
    let is_old_norse = source_cfg.corpus_id.as_deref() == Some("viking-age")
        || source_cfg.language.as_deref() == Some("non");
    let use_zstd = args.compress || is_old_norse;
    if !ins_dir.is_dir() {
        return Err(CliError::build(
            "corpus_empty",
            format!("inscriptions directory not found: '{}'", ins_dir.display()),
        ));
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(&ins_dir)
        .map_err(|e| CliError::data(format!("failed reading '{}': {e}", ins_dir.display())))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err(CliError::build(
            "corpus_empty",
            format!("no inscription JSON files found in '{}'", ins_dir.display()),
        ));
    }

    let mut errors = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut packed_records = Vec::with_capacity(paths.len());
    let mut total_tokens: u32 = 0;
    let mut accepted_direct: u32 = 0;
    let mut accepted_compound: u32 = 0;
    let mut stripped_proposed: u32 = 0;
    let mut attested_entries = BTreeSet::new();
    let mut exempt_tokens_by_reason: BTreeMap<String, u32> = BTreeMap::new();
    let mut unconvertible_tokens = Vec::new();

    for path in &paths {
        let raw_bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                errors.push(format!("{}: unreadable: {e}", path.display()));
                continue;
            }
        };
        let val: Value = match serde_json::from_slice(&raw_bytes) {
            Ok(v) => v,
            Err(e) => {
                errors.push(format!("{}: invalid JSON: {e}", path.display()));
                continue;
            }
        };
        let schema_errs: Vec<String> = validator
            .iter_errors(&val)
            .map(|e| format!("{}: {}: {e}", path.display(), e.instance_path()))
            .collect();
        if !schema_errs.is_empty() {
            errors.extend(schema_errs);
            continue;
        }
        let rec: RawInscription = match serde_json::from_value(val) {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!("{}: failed decoding record: {e}", path.display()));
                continue;
            }
        };
        if !seen_ids.insert(rec.id.clone()) {
            errors.push(format!(
                "{}: duplicate inscription id '{}'",
                path.display(),
                rec.id
            ));
            continue;
        }
        if rec.source.sha256 != source_cfg.sha256 {
            errors.push(format!(
                "{}: source.sha256 '{}' does not match config/source.json '{}'",
                path.display(),
                rec.source.sha256,
                source_cfg.sha256
            ));
            continue;
        }

        let tx_bytes = rec.inscription.transliteration.as_bytes();
        let mut packed_tokens = Vec::with_capacity(rec.tokens.len());
        for tok in rec.tokens {
            total_tokens = total_tokens.saturating_add(1);
            if tok.span.start > tok.span.end || tok.span.end > tx_bytes.len() {
                errors.push(format!(
                    "{}: token[{}]: invalid span {}..{} (len {})",
                    path.display(),
                    tok.index,
                    tok.span.start,
                    tok.span.end,
                    tx_bytes.len()
                ));
                continue;
            }
            match std::str::from_utf8(&tx_bytes[tok.span.start..tok.span.end]) {
                Ok(sliced) if sliced == tok.raw => {}
                Ok(sliced) => {
                    errors.push(format!(
                        "{}: token[{}]: span slice '{sliced}' != raw '{}'",
                        path.display(),
                        tok.index,
                        tok.raw
                    ));
                    continue;
                }
                Err(_) => {
                    errors.push(format!(
                        "{}: token[{}]: span splits UTF-8",
                        path.display(),
                        tok.index
                    ));
                    continue;
                }
            }

            let mut rune_key = None;
            let is_exempt = tok.raw.contains('-')
                || tok.raw.contains('?')
                || tok.raw.contains("...")
                || tok.raw.contains('{')
                || tok.raw.contains('}')
                || matches!(
                    tok.unlinked_reason.as_deref(),
                    Some(
                        "lacuna"
                            | "uncertain_reading"
                            | "latin_script"
                            | "non_elder_futhark"
                            | "non_lexical"
                    )
                );
            if is_old_norse {
                if let Some(reason) = tok.unlinked_reason.as_deref() {
                    *exempt_tokens_by_reason
                        .entry(reason.to_owned())
                        .or_insert(0) += 1;
                }
            } else if is_exempt {
                let reason = tok
                    .unlinked_reason
                    .clone()
                    .unwrap_or_else(|| "lacuna_or_uncertain".to_owned());
                *exempt_tokens_by_reason.entry(reason.clone()).or_insert(0) += 1;
                unconvertible_tokens.push(TranslitIssue {
                    id: rec.id.clone(),
                    signum: rec.signum.clone(),
                    token_index: tok.index,
                    raw: tok.raw.clone(),
                    normalised: tok.normalised.clone(),
                    reason,
                });
            } else {
                let Some(norm) = tok.normalised.as_deref().filter(|s| !s.is_empty()) else {
                    errors.push(format!(
                        "{}: token[{}]: clean token '{}' is missing normalised transliteration",
                        path.display(),
                        tok.index,
                        tok.raw
                    ));
                    continue;
                };
                let raw = letters
                    .iter()
                    .fold(tok.raw.clone(), |raw, (from, to)| raw.replace(*from, to));
                match validate_raw_token_variants(alphabet, script, &raw) {
                    Ok(()) => {}
                    Err(msg) => {
                        errors.push(format!(
                            "{}: token[{}]: raw transliteration '{}' failed Alphabet check: {msg}",
                            path.display(),
                            tok.index,
                            tok.raw
                        ));
                        continue;
                    }
                }
                match alphabet.from_transliteration(script, norm) {
                    Ok(runes) => match alphabet.transliterate(script, &runes) {
                        Ok(roundtrip) => {
                            let rk = RuneKey::from_parts(
                                orthography,
                                &ortho_major.to_string(),
                                &roundtrip,
                            );
                            rune_key = Some(rk.as_str().to_owned());
                        }
                        Err(e) => {
                            errors.push(format!(
                                "{}: token[{}]: transliteration round-trip failed for '{norm}': {e}",
                                path.display(),
                                tok.index
                            ));
                            continue;
                        }
                    },
                    Err(e) => {
                        errors.push(format!(
                            "{}: token[{}]: normalised transliteration '{norm}' failed Alphabet check: {e}",
                            path.display(),
                            tok.index
                        ));
                        continue;
                    }
                }
            }

            let mut accepted_links = Vec::new();
            for link in tok.links {
                // Verify every linked entry ID (accepted or proposed) exists in the lexicon pack.
                match lex_pack.lookup(&link.entry) {
                    Ok(_) => {}
                    Err(PackError::NotFound) => {
                        errors.push(format!(
                            "{}: token[{}]: unknown lexicon entry '{}'",
                            path.display(),
                            tok.index,
                            link.entry
                        ));
                        continue;
                    }
                    Err(PackError::Retired) => {
                        errors.push(format!(
                            "{}: token[{}]: retired lexicon entry '{}'",
                            path.display(),
                            tok.index,
                            link.entry
                        ));
                        continue;
                    }
                    Err(e) => {
                        errors.push(format!(
                            "{}: token[{}]: lexicon lookup error for '{}': {e}",
                            path.display(),
                            tok.index,
                            link.entry
                        ));
                        continue;
                    }
                }

                if link.basis == "reviewed" {
                    let Some(by) = &link.by else {
                        errors.push(format!(
                            "{}: token[{}]: reviewed link missing 'by'",
                            path.display(),
                            tok.index
                        ));
                        continue;
                    };
                    if reviewers
                        .as_ref()
                        .is_none_or(|r| !r.reviewers.contains_key(by))
                    {
                        errors.push(format!(
                            "{}: token[{}]: unknown reviewer '{by}'",
                            path.display(),
                            tok.index
                        ));
                        continue;
                    }
                }

                if link.status != "accepted" {
                    stripped_proposed = stripped_proposed.saturating_add(1);
                    continue;
                }
                if link.basis != "sources_agree"
                    && link.basis != "reviewed"
                    && !(is_old_norse && NORMALISED_WORD_BASES.contains(&link.basis.as_str()))
                {
                    errors.push(format!(
                        "{}: token[{}]: accepted link has disallowed basis '{}'",
                        path.display(),
                        tok.index,
                        link.basis
                    ));
                    continue;
                }
                if link.kind == "direct" {
                    accepted_direct = accepted_direct.saturating_add(1);
                } else {
                    accepted_compound = accepted_compound.saturating_add(1);
                }
                attested_entries.insert(link.entry.clone());

                let mut sources = Vec::new();
                for src in link.sources {
                    match src {
                        RawLinkSource::Rundata {
                            database,
                            file,
                            signum,
                        } => sources.push(PackedLinkSource::Rundata {
                            database,
                            file,
                            signum,
                        }),
                        RawLinkSource::Runesdb {
                            database,
                            runes_id,
                            signum,
                            url,
                        } => sources.push(PackedLinkSource::Corpus {
                            kind: "runesdb".to_owned(),
                            database,
                            file: None,
                            signum,
                            id: Some(runes_id),
                            url: Some(url),
                        }),
                        RawLinkSource::Wiktionary {
                            page,
                            url,
                            dump_date,
                            lexicon_pack,
                            term,
                            ..
                        } => sources.push(PackedLinkSource::Wiktionary {
                            page,
                            url,
                            dump_date,
                            lexicon_pack,
                            term,
                        }),
                        RawLinkSource::Tool { .. } => {}
                    }
                }

                accepted_links.push(PackedTokenLink {
                    entry: link.entry,
                    kind: link.kind,
                    basis: link.basis,
                    matched_form: link.matched_form,
                    by: link.by,
                    date: link.date,
                    sources,
                });
            }

            packed_tokens.push(PackedToken {
                index: tok.index,
                section: tok.section,
                raw: tok.raw,
                span_start: tok.span.start as u32,
                span_end: tok.span.end as u32,
                normalised: tok.normalised,
                rune_key,
                fvn: tok.fvn,
                is_name: tok.is_name,
                links: accepted_links,
            });
        }

        let rec_corpus_id = rec
            .corpus
            .clone()
            .or_else(|| source_cfg.corpus_id.clone())
            .unwrap_or_else(|| DEFAULT_V1_CORPUS_ID.to_owned());
        let rec_corpus_label = rec
            .corpus_label
            .clone()
            .or_else(|| source_cfg.corpus_label.clone())
            .unwrap_or_else(|| DEFAULT_V1_CORPUS_LABEL.to_owned());

        packed_records.push(PackedInscription {
            id: rec.id,
            corpus: rec_corpus_id,
            corpus_label: rec_corpus_label,
            region_label: rec.region_label,
            signum: rec.signum,
            rundata_signum: rec.rundata_signum,
            source_id: rec.source_id,
            source_url: rec.source_url,
            title_en: rec.title_en,
            title_de: rec.title_de,
            certainty_note: rec.inscription.certainty_note,
            rune_variant: rec.inscription.rune_variant.unwrap_or_default(),
            rune_types_raw: rec.inscription.rune_types_raw,
            other_signa: rec.other_signa,
            object: PackedObject {
                object_type: rec.object.object_type_sv.or(rec.object.object_type),
                object_type_en: rec.object.object_type_en,
                material_type: rec.object.material_type_sv.or(rec.object.material_type),
                material_type_en: rec.object.material_type_en,
                material: rec.object.material_sv.or(rec.object.material),
                material_en: rec.object.material_en,
                find_place: PackedFindPlace {
                    place: rec.object.find_place.place,
                    parish: rec.object.find_place.parish,
                    district: rec.object.find_place.district,
                    municipality: rec.object.find_place.municipality,
                    country: rec.object.find_place.country,
                    coordinates: rec
                        .object
                        .find_place
                        .coordinates
                        .map(|c| PackedCoordinates::from_degrees(c.lat, c.lon)),
                    unknown_provenance: rec.object.find_place.unknown_provenance,
                },
                current_location: rec.object.current_location,
                lost: rec.object.lost,
            },
            dating: PackedDating {
                text: rec.dating.text,
                period: rec.dating.period,
                year_from: rec.dating.year_from,
                year_to: rec.dating.year_to,
            },
            transliteration: rec.inscription.transliteration,
            sections: rec
                .inscription
                .sections
                .into_iter()
                .map(|s| PackedSection {
                    label: s.label,
                    variant_group: s.variant_group,
                    period: s.period,
                    lines: s
                        .lines
                        .into_iter()
                        .map(|l| PackedLine {
                            index: l.index,
                            text: l.text,
                            cleaned: l.cleaned,
                            runes: l.runes,
                            runes_basis: l.runes_basis,
                            runes_reason: l.runes_reason,
                            damage: l
                                .damage
                                .unwrap_or_default()
                                .into_iter()
                                .map(|d| PackedDamageSpan {
                                    kind: d.kind,
                                    start: d.start,
                                    end: d.end,
                                })
                                .collect(),
                        })
                        .collect(),
                })
                .collect(),
            readings: rec
                .readings
                .into_iter()
                .map(|r| PackedReading {
                    kind: r.kind,
                    language_label: r.language_label,
                    text: r.text,
                    source_file: r.source.file.or(r.source.runes_id).unwrap_or_default(),
                    source_signum: r.source.signum,
                })
                .collect(),
            tokens: packed_tokens,
        });
    }

    if !errors.is_empty() {
        let preview = errors
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ");
        return Err(CliError::build(
            "validation_error",
            format!(
                "inscriptions build failed with {} error(s): {preview}",
                errors.len()
            ),
        ));
    }

    packed_records.sort_by(|a, b| a.id.cmp(&b.id));
    let counts = InscriptionsCounts {
        inscriptions: packed_records.len() as u32,
        tokens: total_tokens,
        accepted_direct,
        accepted_compound,
        attested_entries: attested_entries.len() as u32,
    };
    let corpus_id = source_cfg
        .corpus_id
        .clone()
        .unwrap_or_else(|| DEFAULT_V1_CORPUS_ID.to_owned());
    let corpus_label = source_cfg
        .corpus_label
        .clone()
        .unwrap_or_else(|| DEFAULT_V1_CORPUS_LABEL.to_owned());
    let pack_prefix = source_cfg
        .pack_prefix
        .clone()
        .unwrap_or_else(|| "wurda-inscriptions".to_owned());

    let payload = InscriptionsPackPayload {
        meta: InscriptionsPackMeta {
            corpus_id,
            corpus_label,
            data_version: args.data_version.clone(),
            builder_version: wurda::version().to_owned(),
            alphabet_rule_pack: alpha_ver.clone(),
            lexicon_version: lexicon_version.clone(),
            source: InscriptionsSourceMeta {
                database: source_cfg.database,
                version: source_cfg.version,
                archive: source_cfg.archive,
                sha256: source_cfg.sha256,
                downloaded: source_cfg.downloaded,
                url: source_cfg.official_url,
                licence: source_cfg.licence,
                attribution: source_cfg.attribution,
            },
            counts,
        },
        inscriptions: packed_records,
    };

    let pack_bytes = if use_zstd {
        InscriptionsPack::encode_zstd(&payload).map_err(CliError::from_sdk)?
    } else {
        InscriptionsPack::encode(&payload).map_err(CliError::from_sdk)?
    };
    let format_minor = if use_zstd {
        INSCRIPTIONS_FORMAT_MINOR_V1
    } else {
        INSCRIPTIONS_FORMAT_MINOR
    };
    InscriptionsPack::verify_bytes(&pack_bytes).map_err(CliError::from_sdk)?;

    fs::create_dir_all(&args.out)
        .map_err(|e| CliError::data(format!("failed creating output dir: {e}")))?;
    let pack_name = format!("{pack_prefix}-{}.wpk", args.data_version);
    let pack_path = args.out.join(&pack_name);
    fs::write(&pack_path, &pack_bytes)
        .map_err(|e| CliError::data(format!("failed writing '{}': {e}", pack_path.display())))?;
    let pack_sha256 = sha256_file(&pack_path)
        .map_err(|e| CliError::data(format!("failed hashing '{}': {e}", pack_path.display())))?;

    let report = InscriptionsBuildReport {
        data_version: args.data_version.clone(),
        lexicon_version,
        alphabet_rule_pack: alpha_ver,
        format: format!("{INSCRIPTIONS_FORMAT_MAJOR}.{format_minor}"),
        inscriptions: counts.inscriptions,
        tokens: counts.tokens,
        accepted_direct: counts.accepted_direct,
        accepted_compound: counts.accepted_compound,
        stripped_proposed,
        attested_entries: counts.attested_entries,
        exempt_tokens_by_reason,
        unconvertible_tokens,
    };

    let report_json_path = args.out.join("report.json");
    let report_json = serde_json::to_string_pretty(&report)
        .map_err(|e| CliError::data(format!("JSON serialization failed: {e}")))?;
    fs::write(&report_json_path, format!("{report_json}\n"))
        .map_err(|e| CliError::data(format!("failed writing report.json: {e}")))?;

    let report_md_path = args.out.join("report.md");
    fs::write(&report_md_path, format_report_md(&report))
        .map_err(|e| CliError::data(format!("failed writing report.md: {e}")))?;

    let mut sums_lines = vec![format!("{pack_sha256}  {pack_name}")];
    let manifest_path = if DataVersion::parse(&args.data_version).is_ok() {
        let corpus_id = &payload.meta.corpus_id;
        let release_repo = if let Some(repo) = source_cfg.release_repo.as_deref() {
            repo.to_owned()
        } else if corpus_id == DEFAULT_V1_CORPUS_ID {
            "wurdanet/wurda-inscriptions".to_owned()
        } else {
            return Err(CliError::build(
                "missing_release_repo",
                format!(
                    "config/source.json for corpus '{corpus_id}' must specify release_repo (owner/repo)"
                ),
            ));
        };
        let manifest_name = source_cfg.manifest_name.clone().unwrap_or_else(|| {
            if corpus_id == DEFAULT_V1_CORPUS_ID {
                "inscriptions-gmq-pro".to_owned()
            } else {
                format!("inscriptions-{corpus_id}")
            }
        });
        let manifest_language = source_cfg.language.clone().unwrap_or_else(|| {
            if corpus_id == DEFAULT_V1_CORPUS_ID {
                "gmq-pro".to_owned()
            } else {
                "und".to_owned()
            }
        });
        let manifest_min_sdk = match (INSCRIPTIONS_FORMAT_MAJOR, format_minor) {
            // Scripts other than the Elder Futhark came with the Anglo-Saxon futhorc.
            _ if script != DEFAULT_SCRIPT => "0.11.0",
            (major, minor) if major > 2 || (major == 2 && minor >= 1) => "0.8.0",
            (2, 0) => "0.7.0",
            _ => "0.2.0",
        };
        let manifest_url = format!(
            "https://github.com/{release_repo}/releases/download/{}/{pack_name}",
            args.data_version
        );
        let manifest = ReleaseManifest::new(
            args.data_version.clone(),
            manifest_min_sdk,
            vec![ManifestPack {
                name: manifest_name,
                kind: "inscriptions".to_owned(),
                language: manifest_language,
                format: format!("{INSCRIPTIONS_FORMAT_MAJOR}.{format_minor}"),
                url: manifest_url,
                size: pack_bytes.len() as u64,
                sha256: pack_sha256.clone(),
                signature: format!("{pack_name}.minisig"),
            }],
        );
        let manifest_bytes = manifest
            .to_json_vec()
            .map_err(|e| CliError::build("manifest_invalid", e.to_string()))?;
        let path = args.out.join("manifest.json");
        fs::write(&path, &manifest_bytes)
            .map_err(|e| CliError::data(format!("failed writing manifest.json: {e}")))?;
        let manifest_sha256 = sha256_file(&path)
            .map_err(|e| CliError::data(format!("failed hashing manifest.json: {e}")))?;
        sums_lines.push(format!("{manifest_sha256}  manifest.json"));
        Some(path)
    } else {
        None
    };

    let sums_path = args.out.join("SHA256SUMS");
    fs::write(&sums_path, format!("{}\n", sums_lines.join("\n")))
        .map_err(|e| CliError::data(format!("failed writing SHA256SUMS: {e}")))?;

    if cli.json {
        return print_json_ok(
            "build inscriptions",
            &json!({
                "data_version": report.data_version,
                "lexicon_version": report.lexicon_version,
                "format": report.format,
                "pack_path": json_path(&pack_path),
                "pack_sha256": pack_sha256,
                "manifest_path": manifest_path.as_deref().map(json_path),
                "report_json_path": json_path(&report_json_path),
                "report_md_path": json_path(&report_md_path),
                "sha256sums_path": json_path(&sums_path),
                "inscriptions": report.inscriptions,
                "tokens": report.tokens,
                "accepted_direct": report.accepted_direct,
                "accepted_compound": report.accepted_compound,
                "stripped_proposed": report.stripped_proposed,
                "attested_entries": report.attested_entries,
                "exempt_tokens_by_reason": report.exempt_tokens_by_reason,
                "unconvertible_tokens": report.unconvertible_tokens.len(),
            }),
        );
    }

    write_stdout_line(&format!("Built inscriptions pack {}", report.data_version))?;
    write_stdout_line(&format!("pack: {}", pack_path.display()))?;
    write_stdout_line(&format!("sha256: {pack_sha256}"))?;
    if let Some(path) = &manifest_path {
        write_stdout_line(&format!("manifest: {}", path.display()))?;
    }
    write_stdout_line(&format!("report: {}", report_md_path.display()))?;
    write_stdout_line(&format!("SHA256SUMS: {}", sums_path.display()))?;
    write_stdout_line(&format!(
        "counts: {} inscriptions, {} tokens, {} direct, {} compound, {} attested entries, {} proposed stripped, {} unconvertible",
        report.inscriptions,
        report.tokens,
        report.accepted_direct,
        report.accepted_compound,
        report.attested_entries,
        report.stripped_proposed,
        report.unconvertible_tokens.len()
    ))?;
    Ok(())
}

fn validate_raw_token_variants(alphabet: &Alphabet, script: &str, raw: &str) -> Result<(), String> {
    let mut checked_any = false;
    for part in raw.split('/') {
        let mut cleaned = String::with_capacity(part.len());
        for ch in part.chars() {
            if matches!(
                ch,
                '(' | ')'
                    | '['
                    | ']'
                    | '<'
                    | '>'
                    | '^'
                    | '|'
                    | '¶'
                    | '·'
                    | ':'
                    | '×'
                    | '¤'
                    | '\''
                    | '+'
                    | '÷'
            ) {
                continue;
            }
            match ch {
                'A' => cleaned.push('a'),
                'R' => cleaned.push('z'),
                'ñ' => cleaned.push('ŋ'),
                'B' | 'D' | 'E' | 'F' | 'G' | 'H' | 'I' | 'J' | 'K' | 'L' | 'M' | 'N' | 'O'
                | 'P' | 'S' | 'T' | 'U' | 'W' | 'Z' => {
                    for lc in ch.to_lowercase() {
                        cleaned.push(lc);
                    }
                }
                other => cleaned.push(other),
            }
        }
        if cleaned.is_empty() {
            continue;
        }
        checked_any = true;
        alphabet
            .from_transliteration(script, &cleaned)
            .map_err(|e| format!("variant '{cleaned}': {e}"))?;
    }
    if !checked_any {
        return Err("no transliteration characters remain after stripping markup".to_owned());
    }
    Ok(())
}

fn format_report_md(report: &InscriptionsBuildReport) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Inscriptions Pack Build Report ({})\n\n",
        report.data_version
    ));
    out.push_str(&format!("- Format: `{}`\n", report.format));
    out.push_str(&format!(
        "- Lexicon version: `{}`\n",
        report.lexicon_version
    ));
    out.push_str(&format!(
        "- Alphabet rule pack: `{}`\n",
        report.alphabet_rule_pack
    ));
    out.push_str(&format!("- Inscriptions: {}\n", report.inscriptions));
    out.push_str(&format!("- Tokens: {}\n", report.tokens));
    out.push_str(&format!(
        "- Accepted direct links: {}\n",
        report.accepted_direct
    ));
    out.push_str(&format!(
        "- Accepted compound links: {}\n",
        report.accepted_compound
    ));
    out.push_str(&format!(
        "- Proposed links stripped: {}\n",
        report.stripped_proposed
    ));
    out.push_str(&format!(
        "- Attested entries: {}\n",
        report.attested_entries
    ));
    out.push_str(&format!(
        "- Unconvertible tokens: {}\n",
        report.unconvertible_tokens.len()
    ));

    if !report.exempt_tokens_by_reason.is_empty() {
        out.push_str("\n## Exempt tokens by reason\n\n");
        out.push_str("| Reason | Count |\n");
        out.push_str("| --- | ---: |\n");
        for (reason, count) in &report.exempt_tokens_by_reason {
            out.push_str(&format!("| `{reason}` | {count} |\n"));
        }
    }

    if !report.unconvertible_tokens.is_empty() {
        out.push_str("\n## Unconvertible tokens\n\n");
        out.push_str("| Signum | Token index | Raw | Normalised | Reason |\n");
        out.push_str("| --- | ---: | --- | --- | --- |\n");
        for item in &report.unconvertible_tokens {
            let norm = item.normalised.as_deref().unwrap_or("-");
            out.push_str(&format!(
                "| {} | {} | `{}` | `{}` | {} |\n",
                item.signum, item.token_index, item.raw, norm, item.reason
            ));
        }
    }
    out
}
