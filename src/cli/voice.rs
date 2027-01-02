//! Voice commands: `pronounce`, `speak`, and resumable verified voice-pack installation.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::fs::OpenOptions;
use std::io::Read;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
#[cfg(feature = "speak")]
use std::process::Command;
#[cfg(feature = "speak")]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(feature = "speak")]
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Args;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;
use wurda::{Core, ErrorCode};
use wurda_pronounce::{
    PronounceOptions, PronounceStage, Pronouncer, SpokenOrigin, WordClass, WordPronunciation,
};

use super::loader::{
    BUILTIN_RELEASE_PUBKEY, resolve_cache_dir, resolve_data_dir, verify_pack_signature_action,
};
use super::output::{json_path, print_json_ok};
use super::{Cli, CliError, sdk_error, write_stdout_line};

/// Default installed voice pack subdirectory relative to the Wurda data directory.
pub const DEFAULT_VOICE_PACK_SUBDIR: &str = "voice/free-man-2";

/// Public GitHub Release manifest URL for the approved FP32 reference voice pack (`2026.12.3`).
pub const DEFAULT_VOICE_MANIFEST_URL: &str = "https://github.com/wurdanet/wurda-voice/releases/download/voice-free-man-2-2026.12.3/manifest.json";

/// Approximate size of the FP32 reference voice pack shown in install guidance.
#[cfg(feature = "speak")]
pub const VOICE_PACK_SIZE_LABEL: &str = "about 834 MB (FP32 reference pack)";

/// Arguments for `wurda pronounce TEXT`.
#[derive(Debug, Args)]
pub struct PronounceArgs {
    /// Word, inflected form, or line to pronounce.
    pub text: String,
    /// Omit the per-rule trace notes in human output.
    #[arg(long)]
    pub no_trace: bool,
}

/// Maximum total size of saved spoken audio files in the system cache folder (50 MB).
#[cfg(feature = "speak")]
const MAX_SPEAK_CACHE_BYTES: u64 = 50_000_000;

/// Full synthetic-voice notice shown in `wurda speak --help` and on install.
const VOICE_NOTICE_HELP: &str = "Voice notice:\n  This voice is made by a computer. It is not a recording of a real person speaking historical languages. It converts speech features from Thorsten-Voice Dataset 2022.10 (Thorsten Müller). Thorsten Müller has not endorsed this project or this voice, and this voice must not be used to impersonate him (CC0 4a).";

/// Monotonic counter for unique temporary file names.
#[cfg(feature = "speak")]
static SPEAK_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Arguments for `wurda speak TEXT`.
#[derive(Debug, Args)]
#[command(after_help = VOICE_NOTICE_HELP)]
pub struct SpeakArgs {
    /// Word, line, or (with --ipa) phonetic spelling to speak.
    pub text: String,
    /// Write mono 16 kHz 16-bit PCM WAV to FILE instead of playing through speakers.
    #[arg(long, value_name = "FILE")]
    pub out: Option<PathBuf>,
    /// Treat TEXT as a phonetic spelling (IPA) directly, skipping language rules.
    #[arg(long)]
    pub ipa: bool,
    /// Explicit voice pack directory (defaults to `<data_dir>/voice/free-man-2`).
    #[arg(long, value_name = "DIR")]
    pub voice_dir: Option<PathBuf>,
    /// Do not read or save cached audio for this run.
    #[arg(long)]
    pub no_cache: bool,
}

/// Arguments for `wurda data verify-voice`.
#[derive(Debug, Args)]
pub struct VerifyVoiceArgs {
    /// Explicit voice pack directory (defaults to `<data_dir>/voice/free-man-2`).
    #[arg(long, value_name = "DIR")]
    pub voice_dir: Option<PathBuf>,
    /// Optional minisign public key file (defaults to embedded release public key).
    #[arg(long, value_name = "FILE")]
    pub pubkey: Option<PathBuf>,
    /// Allow verifying a local pack without `manifest.json.minisig`.
    #[arg(long)]
    pub allow_unsigned: bool,
}

/// Arguments for `wurda data clear-voice-cache`.
#[derive(Debug, Args)]
pub struct ClearVoiceCacheArgs {}

/// Arguments for `wurda data install-voice`.
#[derive(Debug, Args)]
pub struct InstallVoiceArgs {
    /// HTTPS URL or local path to `manifest.json` (expects sibling `manifest.json.minisig`).
    #[arg(long, value_name = "URL_OR_PATH")]
    pub manifest: Option<String>,
    /// Local directory containing `manifest.json`, `manifest.json.minisig`, and all pack files.
    #[arg(long, value_name = "DIR")]
    pub from_dir: Option<PathBuf>,
    /// Override destination directory (defaults to `<data_dir>/voice/free-man-2`).
    #[arg(long, value_name = "DIR")]
    pub dest: Option<PathBuf>,
    /// Optional minisign public key file (defaults to embedded release public key).
    #[arg(long, value_name = "FILE")]
    pub pubkey: Option<PathBuf>,
    /// Allow unsigned local `--from-dir` or manifest-path installs (never allowed for remote URLs).
    #[arg(long)]
    pub allow_unsigned: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct WiktPronSource {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    dump_date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct WiktPronFile {
    #[serde(default)]
    licence: Option<String>,
    #[serde(default)]
    source: Option<WiktPronSource>,
    entries: Vec<WiktPronEntry>,
}

#[derive(Debug, Clone, Deserialize)]
struct WiktPronEntry {
    lemma: String,
    ipa: String,
    #[serde(default)]
    variants: Vec<WiktPronVariant>,
    #[serde(default)]
    source: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct WiktPronVariant {
    ipa: String,
}

#[derive(Debug, Clone, Deserialize)]
struct HintsFile {
    entries: Vec<HintEntry>,
}

#[derive(Debug, Clone, Deserialize)]
struct HintEntry {
    lemma: String,
    #[serde(default)]
    pos: String,
    #[serde(default)]
    split: Option<String>,
    #[serde(default)]
    dotted: Option<String>,
    #[serde(default)]
    undotted: bool,
    #[serde(default)]
    twin_macroned: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PronounceWordOutput {
    pub word: String,
    pub status: &'static str,
    pub ipa: Option<String>,
    pub spoken_ipa: Option<String>,
    pub label: &'static str,
    pub origin: &'static str,
    pub notes: Vec<String>,
    pub sources: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal_rule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_lemma: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_entry_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_slot: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PronounceOutput {
    pub input: String,
    pub language: String,
    pub label: &'static str,
    pub ipa: Option<String>,
    pub spoken_ipa: Option<String>,
    pub origin: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribution: Option<String>,
    pub words: Vec<PronounceWordOutput>,
    pub undecided: Vec<PronounceWordOutput>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct VoiceSpeaker {
    name: String,
    source_dataset: String,
    source_licence: String,
    endorsed: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct VoiceManifest {
    format_version: u32,
    pack_version: String,
    voice_id: String,
    speaker: VoiceSpeaker,
    notice: String,
    files: Vec<VoiceManifestFile>,
}

#[derive(Debug, Clone, Deserialize)]
struct VoiceManifestFile {
    path: String,
    size: u64,
    sha256: String,
}

fn sha256_hex_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn sha256_hex_file(path: &Path) -> Result<(u64, String), CliError> {
    let (total, hex, _) = sha256_hex_file_stamped(path, "")?;
    Ok((total, hex))
}

fn sha256_hex_file_stamped(
    path: &Path,
    rel_path: &str,
) -> Result<(u64, String, CliFileStamp), CliError> {
    let mut file = fs::File::open(path)
        .map_err(|e| CliError::data(format!("failed opening '{}': {e}", path.display())))?;
    let meta = file.metadata().map_err(|e| {
        CliError::data(format!(
            "failed reading metadata for '{}': {e}",
            path.display()
        ))
    })?;
    if !meta.is_file() {
        return Err(CliError::data(format!(
            "voice file '{}' is not a regular file",
            path.display()
        )));
    }
    let stamp = cli_stamp_from_meta(rel_path, &meta);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| CliError::data(format!("failed reading '{}': {e}", path.display())))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    Ok((total, hex, stamp))
}

fn normalize_lookup_key(word: &str) -> String {
    word.trim()
        .trim_start_matches('*')
        .nfc()
        .collect::<String>()
        .to_lowercase()
}

fn parse_word_class(pos: &str) -> Option<WordClass> {
    match pos {
        "verb" => Some(WordClass::Verb),
        "noun" => Some(WordClass::Noun),
        "adj" => Some(WordClass::Adjective),
        "adv" => Some(WordClass::Adverb),
        _ => None,
    }
}

fn load_optional_data_dir(cli: &Cli) -> Option<PathBuf> {
    resolve_data_dir(cli).ok().map(|(dir, _)| dir)
}

#[derive(Debug, Default)]
struct WiktPronData {
    entries: BTreeMap<String, WiktPronEntry>,
    licence: Option<String>,
    source_name: Option<String>,
    dump_date: Option<String>,
}

fn load_wiktionary_pron(data_dir: Option<&Path>, lang: &str) -> Result<WiktPronData, CliError> {
    let Some(dir) = data_dir else {
        return Ok(WiktPronData::default());
    };
    let path = dir.join(format!("pronunciation-{lang}.json"));
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(WiktPronData::default()),
        Err(e) => {
            return Err(CliError::data(format!(
                "failed reading '{}': {e}",
                path.display()
            )));
        }
    };
    let parsed: WiktPronFile = serde_json::from_str(&raw)
        .map_err(|e| CliError::data(format!("invalid JSON in '{}': {e}", path.display())))?;
    let mut entries = BTreeMap::new();
    for entry in parsed.entries {
        entries
            .entry(normalize_lookup_key(&entry.lemma))
            .or_insert(entry);
    }
    Ok(WiktPronData {
        entries,
        licence: parsed.licence,
        source_name: parsed.source.as_ref().and_then(|s| s.name.clone()),
        dump_date: parsed.source.as_ref().and_then(|s| s.dump_date.clone()),
    })
}

fn load_optional_hints(
    data_dir: Option<&Path>,
    lang: &str,
) -> Result<BTreeMap<String, HintEntry>, CliError> {
    let mut out = BTreeMap::new();
    let Some(dir) = data_dir else {
        return Ok(out);
    };
    let path = dir.join(format!("pronunciation-hints-{lang}.json"));
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => {
            return Err(CliError::data(format!(
                "failed reading '{}': {e}",
                path.display()
            )));
        }
    };
    let parsed: HintsFile = serde_json::from_str(&raw)
        .map_err(|e| CliError::data(format!("invalid JSON in '{}': {e}", path.display())))?;
    for entry in parsed.entries {
        out.entry(normalize_lookup_key(&entry.lemma))
            .or_insert(entry);
    }
    Ok(out)
}

fn apply_hint(lang: &str, word: &str, hint: Option<&HintEntry>) -> (String, PronounceOptions) {
    let Some(h) = hint else {
        return (word.to_owned(), PronounceOptions::default());
    };
    let opts = PronounceOptions {
        word_class: parse_word_class(&h.pos),
        undotted_orthography: h.undotted,
    };
    let input = if lang == "ang" {
        h.dotted
            .clone()
            .or_else(|| h.split.clone())
            .unwrap_or_else(|| word.to_owned())
    } else if lang == "ofs" {
        h.twin_macroned
            .clone()
            .or_else(|| h.split.clone())
            .unwrap_or_else(|| word.to_owned())
    } else {
        h.split.clone().unwrap_or_else(|| word.to_owned())
    };
    (input, opts)
}

#[derive(Debug, Clone)]
enum TextTok<'a> {
    Word(&'a str),
    Punct(&'a str),
}

fn tokenize_text(text: &str) -> Vec<TextTok<'_>> {
    let mut out = Vec::new();
    let mut word_start: Option<usize> = None;
    for (idx, ch) in text.char_indices() {
        let is_punct = matches!(ch, ',' | ';' | ':' | '.' | '!' | '?');
        if ch.is_whitespace() || is_punct {
            if let Some(s) = word_start.take() {
                out.push(TextTok::Word(&text[s..idx]));
            }
            if is_punct {
                out.push(TextTok::Punct(&text[idx..idx + ch.len_utf8()]));
            }
        } else if word_start.is_none() {
            word_start = Some(idx);
        }
    }
    if let Some(s) = word_start {
        out.push(TextTok::Word(&text[s..]));
    }
    out
}

fn resolve_inflected_meta(
    core: Option<&Core>,
    lang: &str,
    word: &str,
) -> (Option<String>, Option<String>, Option<String>) {
    let Some(core) = core else {
        return (None, None, None);
    };
    let req = wurda::AnalyseRequest {
        form: word.to_owned(),
        language: Some(lang.to_owned()),
    };
    let Ok(res) = core.analyse(&req) else {
        return (None, None, None);
    };
    if let Some(hit) = res.analyses.first() {
        return (
            Some(hit.lemma.clone()),
            hit.entry_id.clone(),
            Some(hit.slot.clone()),
        );
    }
    (None, None, None)
}

pub fn build_pronunciation(
    core: Option<&Core>,
    cli: &Cli,
    text: &str,
) -> Result<PronounceOutput, CliError> {
    let lang = cli.lang.as_deref().unwrap_or("gem-pro");
    let pronouncer = Pronouncer::builtin();
    if !pronouncer.languages().contains(&lang) {
        return Err(CliError::with_id(
            3,
            ErrorCode::UnknownLanguage,
            format!(
                "unsupported pronunciation language '{lang}' (supported: {})",
                pronouncer.languages().join(", ")
            ),
            lang,
        ));
    }
    let tokens = tokenize_text(text);
    if !tokens.iter().any(|t| matches!(t, TextTok::Word(_))) {
        return Err(CliError::Sdk {
            exit: 3,
            err: sdk_error(ErrorCode::InvalidInput, "nothing to pronounce"),
        });
    }

    let data_dir = load_optional_data_dir(cli);
    let wikt_data = load_wiktionary_pron(data_dir.as_deref(), lang)?;
    let wikt = &wikt_data.entries;
    let hints = load_optional_hints(data_dir.as_deref(), lang)?;

    let mut words = Vec::new();
    let mut undecided = Vec::new();
    let mut display_joined = String::new();
    let mut spoken_joined = String::new();
    let mut all_ok = true;
    let mut need_space = false;
    let mut any_wikt = false;
    let mut any_rule = false;

    for tok in tokens {
        match tok {
            TextTok::Punct(p) => {
                display_joined.push_str(p);
                spoken_joined.push_str(p);
            }
            TextTok::Word(w) => {
                if need_space {
                    display_joined.push(' ');
                    spoken_joined.push(' ');
                }
                let key = normalize_lookup_key(w);
                let hint = hints.get(&key);
                let (input, opts) = apply_hint(lang, w, hint);
                let (res_lem, res_id, res_slot) = resolve_inflected_meta(core, lang, w);

                let wo = if let Some(we) = wikt.get(&key) {
                    let var_strs: Vec<&str> = we.variants.iter().map(|v| v.ipa.as_str()).collect();
                    let sp = pronouncer
                        .spoken_from_wiktionary(lang, &input, &we.ipa, &var_strs, &opts)
                        .map_err(|e| CliError::Sdk {
                            exit: 3,
                            err: sdk_error(ErrorCode::InvalidInput, e.to_string()),
                        })?;
                    let disp = we
                        .ipa
                        .trim()
                        .strip_prefix('/')
                        .and_then(|s| s.strip_suffix('/'))
                        .or_else(|| {
                            we.ipa
                                .trim()
                                .strip_prefix('[')
                                .and_then(|s| s.strip_suffix(']'))
                        })
                        .unwrap_or(we.ipa.trim())
                        .to_owned();
                    let mut notes = Vec::new();
                    let mut sources = Vec::new();
                    if let Some(src) = we.source.as_deref()
                        && !src.is_empty()
                    {
                        sources.push(src.to_owned());
                    }
                    for step in &sp.trace {
                        if step.stage != PronounceStage::Segment {
                            notes.push(step.note.clone());
                        }
                        for s in &step.sources {
                            if !sources.contains(s) {
                                sources.push(s.clone());
                            }
                        }
                    }
                    let origin = match sp.origin {
                        SpokenOrigin::Rules | SpokenOrigin::RulesSettledConvention => "rule",
                        SpokenOrigin::WiktionaryPhonetic | SpokenOrigin::WiktionaryAllophones => {
                            "wiktionary"
                        }
                    };
                    if let Some(s_ipa) = &sp.ipa {
                        if origin == "wiktionary" {
                            any_wikt = true;
                        } else {
                            any_rule = true;
                        }
                        display_joined.push_str(&disp);
                        spoken_joined.push_str(s_ipa);
                        PronounceWordOutput {
                            word: w.to_owned(),
                            status: "pronounced",
                            ipa: Some(disp),
                            spoken_ipa: Some(s_ipa.clone()),
                            label: "reconstructed",
                            origin,
                            notes,
                            sources,
                            refusal_rule: None,
                            reason: None,
                            resolved_lemma: res_lem,
                            resolved_entry_id: res_id,
                            resolved_slot: res_slot,
                        }
                    } else {
                        all_ok = false;
                        let item = PronounceWordOutput {
                            word: w.to_owned(),
                            status: "undecided",
                            ipa: Some(disp),
                            spoken_ipa: None,
                            label: "reconstructed",
                            origin: "undecided",
                            notes,
                            sources,
                            refusal_rule: None,
                            reason: Some(
                                "Wiktionary entry could not be converted to a spoken form"
                                    .to_owned(),
                            ),
                            resolved_lemma: res_lem,
                            resolved_entry_id: res_id,
                            resolved_slot: res_slot,
                        };
                        undecided.push(item.clone());
                        item
                    }
                } else {
                    match pronouncer.pronounce_word_with_options(lang, &input, &opts) {
                        Ok(WordPronunciation::Pronounced(pw)) => {
                            any_rule = true;
                            let mut notes = Vec::new();
                            let mut sources = Vec::new();
                            for step in &pw.trace {
                                if step.stage != PronounceStage::Segment {
                                    notes.push(step.note.clone());
                                }
                                for s in &step.sources {
                                    if !sources.contains(s) {
                                        sources.push(s.clone());
                                    }
                                }
                            }
                            display_joined.push_str(&pw.ipa);
                            spoken_joined.push_str(&pw.ipa);
                            PronounceWordOutput {
                                word: w.to_owned(),
                                status: "pronounced",
                                ipa: Some(pw.ipa.clone()),
                                spoken_ipa: Some(pw.ipa),
                                label: "reconstructed",
                                origin: "rule",
                                notes,
                                sources,
                                refusal_rule: None,
                                reason: None,
                                resolved_lemma: res_lem,
                                resolved_entry_id: res_id,
                                resolved_slot: res_slot,
                            }
                        }
                        Ok(WordPronunciation::Undecided(uw)) => {
                            all_ok = false;
                            let item = PronounceWordOutput {
                                word: w.to_owned(),
                                status: "undecided",
                                ipa: None,
                                spoken_ipa: None,
                                label: "reconstructed",
                                origin: "undecided",
                                notes: Vec::new(),
                                sources: uw.sources,
                                refusal_rule: Some(uw.rule),
                                reason: Some(uw.reason),
                                resolved_lemma: res_lem,
                                resolved_entry_id: res_id,
                                resolved_slot: res_slot,
                            };
                            undecided.push(item.clone());
                            item
                        }
                        Err(err) => {
                            return Err(CliError::Sdk {
                                exit: 3,
                                err: sdk_error(ErrorCode::UnmappedInput, err.to_string()),
                            });
                        }
                    }
                };
                words.push(wo);
                need_space = true;
            }
        }
    }

    let overall_origin = match (any_wikt, any_rule, undecided.is_empty()) {
        (_, _, false) => "undecided",
        (true, true, true) => "mixed",
        (true, false, true) => "wiktionary",
        (false, _, true) => "rule",
    };

    let (licence, attribution) = if any_wikt {
        let lic = wikt_data
            .licence
            .clone()
            .unwrap_or_else(|| "CC BY-SA 4.0".to_owned());
        let src_label = wikt_data
            .source_name
            .as_deref()
            .unwrap_or("English Wiktionary contributors via kaikki.org");
        let lic_suffix = if lic == "CC BY-SA 4.0" {
            "CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/)".to_owned()
        } else {
            lic.clone()
        };
        let attr = if let Some(d) = &wikt_data.dump_date {
            format!("{src_label} (dump {d}), {lic_suffix}")
        } else {
            format!("{src_label}, {lic_suffix}")
        };
        (Some(lic), Some(attr))
    } else {
        (None, None)
    };

    Ok(PronounceOutput {
        input: text.to_owned(),
        language: lang.to_owned(),
        label: "reconstructed",
        ipa: if all_ok { Some(display_joined) } else { None },
        spoken_ipa: if all_ok { Some(spoken_joined) } else { None },
        origin: overall_origin,
        licence,
        attribution,
        words,
        undecided,
    })
}

pub fn run_pronounce(core: Option<&Core>, cli: &Cli, args: &PronounceArgs) -> Result<(), CliError> {
    let out = build_pronunciation(core, cli, &args.text)?;
    if !out.undecided.is_empty() {
        let msg = if out.words.len() == 1 {
            let w = &out.undecided[0];
            format!(
                "{}: no answer ({}: {})",
                w.word,
                w.refusal_rule.as_deref().unwrap_or("undecided"),
                w.reason.as_deref().unwrap_or("spelling does not decide it")
            )
        } else {
            let details: Vec<String> = out
                .undecided
                .iter()
                .map(|u| {
                    format!(
                        "{} ({})",
                        u.word,
                        u.reason.as_deref().unwrap_or("no answer")
                    )
                })
                .collect();
            format!("no answer for: {}", details.join(", "))
        };
        return Err(CliError::Sdk {
            exit: 3,
            err: sdk_error(ErrorCode::InvalidInput, msg),
        });
    }
    if cli.json {
        return print_json_ok("pronounce", &out);
    }
    if out.words.len() == 1 {
        let w = &out.words[0];
        let ipa = w.ipa.as_deref().unwrap_or("");
        let tail = if w.origin == "wiktionary" {
            let lic = out.licence.as_deref().unwrap_or("CC BY-SA 4.0");
            format!("reconstructed, from Wiktionary ({lic})")
        } else if !args.no_trace && !w.notes.is_empty() {
            format!("reconstructed, by rule: {}", w.notes.join("; "))
        } else {
            "reconstructed, by rule".to_owned()
        };
        write_stdout_line(&format!("{}   /{ipa}/   {tail}", w.word))?;
        if !cli.quiet
            && let Some(attr) = &out.attribution
        {
            write_stdout_line(&format!("attribution: {attr}"))?;
        }
        return Ok(());
    }

    let full = out.ipa.as_deref().unwrap_or("");
    write_stdout_line(&format!(
        "{}   /{full}/   reconstructed ({})",
        out.input, out.origin
    ))?;
    if !args.no_trace {
        for w in &out.words {
            let ipa = w.ipa.as_deref().unwrap_or("");
            let src = if w.origin == "wiktionary" {
                let lic = out.licence.as_deref().unwrap_or("CC BY-SA 4.0");
                format!("Wiktionary ({lic})")
            } else if !w.notes.is_empty() {
                format!("rule: {}", w.notes.join("; "))
            } else {
                "rule".to_owned()
            };
            write_stdout_line(&format!("  {}   /{ipa}/   {src}", w.word))?;
        }
    }
    if !cli.quiet
        && let Some(attr) = &out.attribution
    {
        write_stdout_line(&format!("attribution: {attr}"))?;
    }
    Ok(())
}

pub fn run_speak(core: Option<&Core>, cli: &Cli, args: &SpeakArgs) -> Result<(), CliError> {
    run_speak_impl(core, cli, args)
}

#[cfg(not(feature = "speak"))]
fn run_speak_impl(_core: Option<&Core>, _cli: &Cli, _args: &SpeakArgs) -> Result<(), CliError> {
    Err(CliError::Sdk {
        exit: 4,
        err: sdk_error(
            ErrorCode::NotAvailable,
            "`wurda speak` is not enabled in this build; install it with `cargo install wurda --features speak` (Intel Macs need their own ONNX Runtime via `ORT_LIB_PATH`)",
        ),
    })
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_speak_cache_wav(name: &str) -> bool {
    name.strip_suffix(".wav").is_some_and(is_hex64)
}

fn is_speak_cache_tmp(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('.') else {
        return false;
    };
    let Some((key, suffix)) = rest.split_once(".tmp.") else {
        return false;
    };
    if !is_hex64(key) {
        return false;
    }
    let Some((pid, seq)) = suffix.split_once('.') else {
        return false;
    };
    !pid.is_empty()
        && !seq.is_empty()
        && pid.bytes().all(|b| b.is_ascii_digit())
        && seq.bytes().all(|b| b.is_ascii_digit())
}

fn is_speak_cache_file(name: &str) -> bool {
    is_speak_cache_wav(name) || is_speak_cache_tmp(name)
}

#[cfg(feature = "speak")]
fn speak_cache_dir() -> Result<PathBuf, CliError> {
    Ok(resolve_cache_dir()?.join("speak"))
}

#[cfg(feature = "speak")]
fn compute_speak_cache_key(
    engine_version: &str,
    manifest_sha256: &str,
    spoken_ipa: &str,
    is_word: bool,
    settings: &wurda_speak::SpeakSettings,
) -> String {
    let ort_lib_path = std::env::var("ORT_LIB_PATH").unwrap_or_default();
    let payload = serde_json::json!({
        "cache_format": 1u32,
        "engine_version": engine_version,
        "wurda_version": env!("CARGO_PKG_VERSION"),
        "ort_lib_path": ort_lib_path,
        "manifest_sha256": manifest_sha256,
        "spoken_ipa": spoken_ipa,
        "is_word": is_word,
        "speed_bits": settings.speed.to_bits(),
        "style_offset": settings.style_offset,
        "r_symbol": settings.r_symbol.to_string(),
        "mix_alpha_bits": settings.mix_alpha.to_bits(),
        "top_k": settings.top_k,
        "cut_pause_fraction_bits": settings.cut_pause_fraction.to_bits(),
        "lead_pad_24k": settings.lead_pad_24k,
        "fade_samples_16k": settings.fade_samples_16k,
        "peak_target_bits": settings.peak_target.to_bits(),
        "carrier_prefix": settings.carrier_prefix,
        "carrier_suffix": settings.carrier_suffix,
        "intra_threads": settings.intra_threads,
    });
    let bytes = serde_json::to_vec(&payload).unwrap_or_default();
    sha256_hex_bytes(&bytes)
}

#[cfg(feature = "speak")]
fn validate_cached_wav(bytes: &[u8]) -> Option<(u32, usize)> {
    if bytes.len() < 46 {
        return None;
    }
    if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" || &bytes[12..16] != b"fmt " {
        return None;
    }
    let fmt_size = u32::from_le_bytes(bytes[16..20].try_into().ok()?);
    let audio_format = u16::from_le_bytes(bytes[20..22].try_into().ok()?);
    let channels = u16::from_le_bytes(bytes[22..24].try_into().ok()?);
    let sample_rate = u32::from_le_bytes(bytes[24..28].try_into().ok()?);
    let byte_rate = u32::from_le_bytes(bytes[28..32].try_into().ok()?);
    let block_align = u16::from_le_bytes(bytes[32..34].try_into().ok()?);
    let bits_per_sample = u16::from_le_bytes(bytes[34..36].try_into().ok()?);
    if fmt_size != 16
        || audio_format != 1
        || channels != 1
        || sample_rate != 16_000
        || byte_rate != 32_000
        || block_align != 2
        || bits_per_sample != 16
    {
        return None;
    }
    if &bytes[36..40] != b"data" {
        return None;
    }
    let data_len = u32::from_le_bytes(bytes[40..44].try_into().ok()?) as usize;
    let riff_size = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
    if data_len == 0 || !data_len.is_multiple_of(2) || 44 + data_len != bytes.len() {
        return None;
    }
    if riff_size != 36 + data_len {
        return None;
    }
    Some((sample_rate, data_len / 2))
}

#[cfg(feature = "speak")]
struct SpeakCache {
    dir: PathBuf,
    max_bytes: u64,
}

#[cfg(feature = "speak")]
impl SpeakCache {
    fn new(dir: PathBuf, max_bytes: u64) -> Self {
        Self { dir, max_bytes }
    }

    fn entry_path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.wav"))
    }

    fn get(&self, key: &str) -> Option<(Vec<u8>, u32, usize)> {
        let path = self.entry_path(key);
        let meta = fs::metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > self.max_bytes {
            let _ = fs::remove_file(&path);
            return None;
        }
        let bytes = fs::read(&path).ok()?;
        let Some((sr, samples)) = validate_cached_wav(&bytes) else {
            let _ = fs::remove_file(&path);
            return None;
        };
        // Best-effort LRU touch.
        if let Ok(file) = OpenOptions::new().write(true).open(&path) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some((bytes, sr, samples))
    }

    fn put(&self, key: &str, wav_bytes: &[u8]) {
        if wav_bytes.len() as u64 > self.max_bytes {
            return;
        }
        if fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let seq = SPEAK_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = self
            .dir
            .join(format!(".{key}.tmp.{}.{seq}", std::process::id()));
        let dest = self.entry_path(key);
        let write_ok = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .and_then(|mut f| {
                f.write_all(wav_bytes)?;
                f.flush()
            })
            .and_then(|()| fs::rename(&tmp, &dest));
        if write_ok.is_err() {
            let _ = fs::remove_file(&tmp);
            return;
        }
        self.prune(&dest);
    }

    fn prune(&self, keep: &Path) {
        let Ok(rd) = fs::read_dir(&self.dir) else {
            return;
        };
        let now = SystemTime::now();
        let tmp_grace = std::time::Duration::from_secs(60);
        let mut entries: Vec<(SystemTime, String, PathBuf, u64, bool)> = Vec::new();
        let mut total = 0u64;
        for item in rd.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if !is_speak_cache_file(&name) {
                continue;
            }
            let Ok(meta) = item.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let path = item.path();
            let len = meta.len();
            let modified = meta.modified().unwrap_or(UNIX_EPOCH);
            let is_tmp = is_speak_cache_tmp(&name);
            total = total.saturating_add(len);
            entries.push((modified, name, path, len, is_tmp));
        }
        if total <= self.max_bytes {
            return;
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for (modified, _, path, len, is_tmp) in entries {
            if total <= self.max_bytes {
                break;
            }
            if path == keep {
                continue;
            }
            if is_tmp && now.duration_since(modified).unwrap_or_default() < tmp_grace {
                continue;
            }
            if fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
    }
}

#[cfg(feature = "speak")]
fn verify_pack_present_fast(
    voice_dir: &Path,
    manifest: &wurda_speak::VoicePackManifest,
) -> Result<(), CliError> {
    let root = fs::canonicalize(voice_dir).map_err(|e| {
        CliError::data(format!(
            "cannot resolve voice pack '{}': {e}",
            voice_dir.display()
        ))
    })?;
    for entry in &manifest.files {
        let rel = validate_safe_rel_path(&entry.path)?;
        let canon = fs::canonicalize(root.join(&rel)).map_err(|e| {
            CliError::data(format!("voice pack file '{}' is missing: {e}", entry.path))
        })?;
        if !canon.starts_with(&root) || !canon.is_file() {
            return Err(CliError::data(format!(
                "voice pack file '{}' is missing or invalid",
                entry.path
            )));
        }
    }
    Ok(())
}

#[cfg(feature = "speak")]
fn run_speak_impl(core: Option<&Core>, cli: &Cli, args: &SpeakArgs) -> Result<(), CliError> {
    use wurda_speak::{
        PackOverrides, PackVerification, PackVerificationRecord, SpeakSettings, SpeechEngine,
        encode_wav_i16, manifest_sha256,
    };

    let (display_ipa, spoken_ipa, is_word) = if args.ipa {
        let trimmed = args.text.trim();
        if trimmed.is_empty() {
            return Err(CliError::Sdk {
                exit: 3,
                err: sdk_error(ErrorCode::InvalidInput, "nothing to speak"),
            });
        }
        let disp = trimmed
            .strip_prefix('/')
            .and_then(|s| s.strip_suffix('/'))
            .unwrap_or(trimmed)
            .to_owned();
        (
            disp,
            trimmed.to_owned(),
            !trimmed.contains(char::is_whitespace) && !trimmed.contains(['.', ',', '!', '?']),
        )
    } else {
        let pron = build_pronunciation(core, cli, &args.text)?;
        if !pron.undecided.is_empty() {
            let names: Vec<String> = pron
                .undecided
                .iter()
                .map(|u| {
                    format!(
                        "{} ({})",
                        u.word,
                        u.reason.as_deref().unwrap_or("no answer")
                    )
                })
                .collect();
            return Err(CliError::Sdk {
                exit: 3,
                err: sdk_error(
                    ErrorCode::InvalidInput,
                    format!(
                        "cannot speak because spelling does not decide: {}; nothing was spoken",
                        names.join(", ")
                    ),
                ),
            });
        }
        let s = pron.spoken_ipa.ok_or_else(|| CliError::Sdk {
            exit: 3,
            err: sdk_error(ErrorCode::InvalidInput, "nothing to speak"),
        })?;
        let disp = pron.ipa.unwrap_or_else(|| s.clone());
        (disp, s, pron.words.len() == 1)
    };

    let voice_dir = resolve_voice_dir(cli, args.voice_dir.as_deref())?;
    if !voice_dir.join("manifest.json").is_file() {
        return Err(CliError::Sdk {
            exit: 4,
            err: sdk_error(
                ErrorCode::NotAvailable,
                format!(
                    "voice pack not installed at '{}' ({VOICE_PACK_SIZE_LABEL}). Wurda never downloads automatically. Run: wurda data install-voice --manifest {DEFAULT_VOICE_MANIFEST_URL}",
                    json_path(&voice_dir)
                ),
            ),
        });
    }

    let (m_sha, manifest) = manifest_sha256(&voice_dir)
        .map_err(|e| CliError::data(format!("failed loading voice pack: {e}")))?;
    verify_pack_present_fast(&voice_dir, &manifest)?;

    let notice = manifest.notice.clone();
    let speaker = manifest.speaker.clone();
    let speaker_json = serde_json::json!({
        "name": speaker.name,
        "source_dataset": speaker.source_dataset,
        "source_licence": speaker.source_licence,
        "endorsed": speaker.endorsed,
    });

    let settings = SpeakSettings::default();
    let cache = if args.no_cache {
        None
    } else {
        speak_cache_dir()
            .ok()
            .map(|dir| SpeakCache::new(dir, MAX_SPEAK_CACHE_BYTES))
    };
    let cache_key = compute_speak_cache_key(
        wurda_speak::VERSION,
        &m_sha,
        &spoken_ipa,
        is_word,
        &settings,
    );

    let (wav_bytes, sample_rate, sample_count) =
        if let Some((bytes, sr, count)) = cache.as_ref().and_then(|c| c.get(&cache_key)) {
            (bytes, sr, count)
        } else {
            let rec_path = PackVerificationRecord::record_path(&voice_dir).ok();
            let loaded_rec = rec_path
                .as_deref()
                .and_then(|p| PackVerificationRecord::read_from(p).ok())
                .filter(|r| r.matches_pack(&voice_dir).ok() == Some(true));
            let used_full = loaded_rec.is_none();
            let mode = match loaded_rec.as_ref() {
                Some(rec) => PackVerification::SkipSha256(rec),
                None => PackVerification::Full,
            };
            let mut engine = SpeechEngine::load_with_verification(
                &voice_dir,
                &PackOverrides::default(),
                settings.intra_threads,
                mode,
            )
            .map_err(|e| CliError::data(format!("failed loading voice pack: {e}")))?;
            if used_full
                && let Some(p) = rec_path.as_deref()
                && let Some(rec) = engine.verification_record()
            {
                let _ = rec.write_atomic(p);
            }
            let audio = if is_word {
                engine.speak_word(&spoken_ipa, &settings)
            } else {
                engine.speak_line(&spoken_ipa, &settings)
            }
            .map_err(|e| CliError::Sdk {
                exit: 3,
                err: sdk_error(ErrorCode::InvalidInput, format!("speak failed: {e}")),
            })?;
            let bytes = encode_wav_i16(&audio.samples, audio.sample_rate)
                .map_err(|e| CliError::data(format!("failed encoding WAV: {e}")))?;
            if let Some(c) = &cache {
                c.put(&cache_key, &bytes);
            }
            (bytes, audio.sample_rate, audio.samples.len())
        };

    let duration_sec = (sample_count as f64) / (sample_rate as f64);

    if let Some(out_path) = &args.out {
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| {
                CliError::data(format!("failed creating '{}': {e}", parent.display()))
            })?;
        }
        fs::write(out_path, &wav_bytes)
            .map_err(|e| CliError::data(format!("failed writing '{}': {e}", out_path.display())))?;
        if cli.json {
            return print_json_ok(
                "speak",
                &serde_json::json!({
                    "input": args.text,
                    "spoken_ipa": spoken_ipa,
                    "label": "reconstructed",
                    "out": json_path(out_path),
                    "sample_rate": sample_rate,
                    "samples": sample_count,
                    "duration_sec": duration_sec,
                    "notice": notice,
                    "speaker": speaker_json,
                }),
            );
        }
        if !cli.quiet {
            write_stdout_line(&format!(
                "Wrote {} ({duration_sec:.2}s, reconstructed, computer-generated)",
                json_path(out_path)
            ))?;
        }
        return Ok(());
    }

    if !cli.json && !cli.quiet {
        if args.ipa {
            write_stdout_line(&format!("/{display_ipa}/   reconstructed, computer voice"))?;
        } else {
            write_stdout_line(&format!(
                "{}   /{display_ipa}/   reconstructed, computer voice",
                args.text
            ))?;
        }
    }

    let seq = SPEAK_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_guard = TempWav::new(
        &std::env::temp_dir().join(format!("wurda-speak-{}-{seq}.wav", std::process::id())),
    );
    fs::write(&tmp_guard.0, &wav_bytes)
        .map_err(|e| CliError::data(format!("failed writing temporary WAV: {e}")))?;
    play_wav_file(&tmp_guard.0)?;
    if cli.json {
        return print_json_ok(
            "speak",
            &serde_json::json!({
                "input": args.text,
                "spoken_ipa": spoken_ipa,
                "label": "reconstructed",
                "out": null,
                "sample_rate": sample_rate,
                "samples": sample_count,
                "duration_sec": duration_sec,
                "notice": notice,
                "speaker": speaker_json,
            }),
        );
    }
    Ok(())
}

#[cfg(feature = "speak")]
struct TempWav(PathBuf);

#[cfg(feature = "speak")]
impl TempWav {
    fn new(path: &Path) -> Self {
        Self(path.to_owned())
    }
}

#[cfg(feature = "speak")]
impl Drop for TempWav {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(feature = "speak")]
fn play_wav_file(path: &Path) -> Result<(), CliError> {
    #[cfg(target_os = "macos")]
    {
        let status = Command::new("afplay").arg(path).status();
        return match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(CliError::data(format!(
                "afplay exited with status {s}; pass --out FILE to save the WAV"
            ))),
            Err(e) => Err(CliError::data(format!(
                "could not run afplay ({e}); pass --out FILE to save the WAV"
            ))),
        };
    }
    #[cfg(target_os = "linux")]
    {
        for player in ["pw-play", "paplay", "aplay"] {
            if let Ok(s) = Command::new(player).arg(path).status()
                && s.success()
            {
                return Ok(());
            }
        }
        return Err(CliError::data(
            "no audio player found (tried pw-play, paplay, aplay); pass --out FILE to save the WAV",
        ));
    }
    #[cfg(target_os = "windows")]
    {
        let cmd = format!(
            "(New-Object Media.SoundPlayer '{}').PlaySync()",
            path.display().to_string().replace('\'', "''")
        );
        let status = Command::new("powershell")
            .args(["-NoProfile", "-Command", &cmd])
            .status();
        return match status {
            Ok(s) if s.success() => Ok(()),
            _ => Err(CliError::data(
                "could not play audio via PowerShell; pass --out FILE to save the WAV",
            )),
        };
    }
    #[allow(unreachable_code)]
    Err(CliError::data(
        "audio playback is not supported on this platform; pass --out FILE to save the WAV",
    ))
}

fn resolve_voice_dir(cli: &Cli, explicit: Option<&Path>) -> Result<PathBuf, CliError> {
    if let Some(dir) = explicit {
        return Ok(dir.to_owned());
    }
    let (data_dir, _) = resolve_data_dir(cli)?;
    Ok(data_dir.join(DEFAULT_VOICE_PACK_SUBDIR))
}

fn validate_safe_rel_path(raw: &str) -> Result<PathBuf, CliError> {
    let p = Path::new(raw);
    if p.is_absolute() || raw.is_empty() {
        return Err(CliError::signature(format!(
            "manifest entry path '{raw}' must be relative"
        )));
    }
    let mut clean = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::Normal(c) => clean.push(c),
            Component::CurDir => {}
            _ => {
                return Err(CliError::signature(format!(
                    "manifest entry path '{raw}' contains disallowed traversal"
                )));
            }
        }
    }
    Ok(clean)
}

fn resolve_pubkey(args: &InstallVoiceArgs) -> Result<Option<String>, CliError> {
    if let Some(pk) = &args.pubkey {
        let raw = fs::read_to_string(pk).map_err(|e| {
            CliError::signature(format!("failed reading pubkey '{}': {e}", pk.display()))
        })?;
        // Support either raw base64 line or two-line minisign .pub file.
        let key_line = raw
            .lines()
            .find(|l| !l.trim().is_empty() && !l.starts_with("untrusted comment:"))
            .map(|l| l.trim().to_owned())
            .ok_or_else(|| CliError::signature("empty minisign public key file"))?;
        Ok(Some(key_line))
    } else {
        Ok(BUILTIN_RELEASE_PUBKEY.map(str::to_owned))
    }
}

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_MINISIG_BYTES: u64 = 64 * 1024;
#[cfg(feature = "speak")]
const MAX_REDIRECTS: usize = 5;

fn validate_remote_url(url: &str) -> Result<(), CliError> {
    if url.starts_with("https://") {
        return Ok(());
    }
    let allow_loopback = std::env::var("WURDA_TEST_ALLOW_LOOPBACK_HTTP").as_deref() == Ok("1");
    if allow_loopback && (url.starts_with("http://127.0.0.1:") || url.starts_with("http://[::1]:"))
    {
        return Ok(());
    }
    Err(CliError::Sdk {
        exit: 3,
        err: sdk_error(
            ErrorCode::InvalidInput,
            format!("remote voice downloads require https:// URLs (rejected '{url}')"),
        ),
    })
}

fn part_file_path(parts_root: &Path, rel: &Path) -> PathBuf {
    let mut name = rel
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| OsString::from("file"));
    name.push(".part");
    let mut out = parts_root.join(rel);
    out.set_file_name(name);
    out
}

pub fn run_install_voice(cli: &Cli, args: &InstallVoiceArgs) -> Result<(), CliError> {
    let dest_dir = resolve_voice_dir(cli, args.dest.as_deref())?;
    let pubkey = resolve_pubkey(args)?;

    let (manifest_bytes, manifest_sig_text, base_is_http, base_str) = if let Some(dir) =
        &args.from_dir
    {
        let m_path = dir.join("manifest.json");
        let s_path = dir.join("manifest.json.minisig");
        let mb = fs::read(&m_path)
            .map_err(|e| CliError::data(format!("failed reading '{}': {e}", m_path.display())))?;
        let sig = if s_path.is_file() {
            Some(fs::read_to_string(&s_path).map_err(|e| {
                CliError::signature(format!("failed reading '{}': {e}", s_path.display()))
            })?)
        } else {
            None
        };
        (mb, sig, false, dir.to_string_lossy().into_owned())
    } else {
        let manifest_src = args
            .manifest
            .as_deref()
            .unwrap_or(DEFAULT_VOICE_MANIFEST_URL);
        if manifest_src.starts_with("https://") || manifest_src.starts_with("http://") {
            validate_remote_url(manifest_src)?;
            let mb = http_fetch_bytes(manifest_src, MAX_MANIFEST_BYTES)?;
            let sig_url = format!("{manifest_src}.minisig");
            let sig = Some(
                String::from_utf8(http_fetch_bytes(&sig_url, MAX_MINISIG_BYTES)?)
                    .map_err(|_| CliError::signature("manifest signature is not valid UTF-8"))?,
            );
            let base = manifest_src
                .rsplit_once('/')
                .map(|(b, _)| b.to_owned())
                .unwrap_or_else(|| manifest_src.to_owned());
            (mb, sig, true, base)
        } else {
            let m_path = PathBuf::from(manifest_src);
            let mb = fs::read(&m_path).map_err(|e| {
                CliError::data(format!("failed reading '{}': {e}", m_path.display()))
            })?;
            let mut sig_os = m_path.as_os_str().to_os_string();
            sig_os.push(".minisig");
            let s_path = PathBuf::from(sig_os);
            let sig = if s_path.is_file() {
                Some(fs::read_to_string(&s_path).map_err(|e| {
                    CliError::signature(format!("failed reading '{}': {e}", s_path.display()))
                })?)
            } else {
                None
            };
            let base = m_path
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            (mb, sig, false, base)
        }
    };

    // Verify manifest signature: mandatory for remote installs; local unsigned requires --allow-unsigned.
    if let Some(sig) = &manifest_sig_text {
        let Some(ref key) = pubkey else {
            return Err(CliError::signature(
                "signature present but no public key available",
            ));
        };
        wurda::verify_pack_signature_with_key(&manifest_bytes, sig, key).map_err(|e| {
            CliError::signature(format!("manifest signature check failed: {}", e.message))
        })?;
    } else if base_is_http {
        return Err(CliError::signature(
            "remote voice manifest is missing its .minisig signature",
        ));
    } else if args.allow_unsigned {
        if !cli.quiet {
            eprintln!("warning: installing unsigned local voice manifest (--allow-unsigned)");
        }
    } else {
        return Err(CliError::signature(
            "local voice manifest is missing its .minisig signature; pass --allow-unsigned to override",
        ));
    }

    let manifest: VoiceManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| CliError::data(format!("invalid voice manifest JSON: {e}")))?;
    if manifest.format_version != 1 {
        return Err(CliError::data(format!(
            "unsupported voice manifest format_version {}",
            manifest.format_version
        )));
    }

    let parent_dir = dest_dir.parent().ok_or_else(|| {
        CliError::data(format!(
            "voice destination '{}' has no parent directory",
            dest_dir.display()
        ))
    })?;
    let dest_name = dest_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| {
            CliError::data(format!(
                "voice destination '{}' has no directory name",
                dest_dir.display()
            ))
        })?;
    fs::create_dir_all(parent_dir)
        .map_err(|e| CliError::data(format!("failed creating '{}': {e}", parent_dir.display())))?;

    let parts_dir = parent_dir.join(format!("{dest_name}.parts"));
    let lock_path = parent_dir.join(format!("{dest_name}.install.lock"));
    let _lock_guard = acquire_install_lock(&lock_path)?;
    let staging_dir = parent_dir.join(format!("{dest_name}.staging.{}", std::process::id()));
    let old_dir = parent_dir.join(format!("{dest_name}.old.{}", std::process::id()));
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    fs::create_dir_all(&staging_dir)
        .map_err(|e| CliError::data(format!("failed creating '{}': {e}", staging_dir.display())))?;
    let _staging_guard = DirCleanupGuard(Some(staging_dir.clone()));

    let mut installed = Vec::with_capacity(manifest.files.len());
    for entry in &manifest.files {
        let rel = validate_safe_rel_path(&entry.path)?;
        let staged_target = staging_dir.join(&rel);
        if let Some(parent) = staged_target.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                CliError::data(format!("failed creating '{}': {e}", parent.display()))
            })?;
        }

        // Reuse existing valid file from dest_dir when size and SHA-256 already match.
        let existing_target = dest_dir.join(&rel);
        if existing_target.is_file()
            && let Ok((sz, hex)) = sha256_hex_file(&existing_target)
            && sz == entry.size
            && hex == entry.sha256.to_lowercase()
        {
            if fs::hard_link(&existing_target, &staged_target).is_err() {
                fs::copy(&existing_target, &staged_target).map_err(|e| {
                    CliError::data(format!(
                        "failed reusing '{}': {e}",
                        existing_target.display()
                    ))
                })?;
            }
            installed.push(entry.path.clone());
            continue;
        }

        // Reuse a previously verified file cached inside parts_dir (multi-file resume).
        let cached_done = parts_dir.join(&rel);
        if cached_done.is_file()
            && let Ok((sz, hex)) = sha256_hex_file(&cached_done)
            && sz == entry.size
            && hex == entry.sha256.to_lowercase()
        {
            if fs::hard_link(&cached_done, &staged_target).is_err() {
                fs::copy(&cached_done, &staged_target).map_err(|e| {
                    CliError::data(format!("failed staging '{}': {e}", cached_done.display()))
                })?;
            }
            installed.push(entry.path.clone());
            continue;
        }

        let part = part_file_path(&parts_dir, &rel);
        if let Some(parent) = part.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                CliError::data(format!("failed creating '{}': {e}", parent.display()))
            })?;
        }
        if base_is_http {
            let url = format!("{}/{}", base_str.trim_end_matches('/'), entry.path);
            validate_remote_url(&url)?;
            http_download_resumable(&url, &part, entry.size)?;
        } else {
            let src = Path::new(&base_str).join(&rel);
            fs::copy(&src, &part)
                .map_err(|e| CliError::data(format!("failed copying '{}': {e}", src.display())))?;
        }

        let (actual_size, actual_sha) = sha256_hex_file(&part)?;
        if actual_size != entry.size {
            let _ = fs::remove_file(&part);
            return Err(CliError::hash(format!(
                "size mismatch for '{}': expected {} bytes, got {actual_size} bytes",
                entry.path, entry.size
            )));
        }
        if actual_sha != entry.sha256.to_lowercase() {
            let _ = fs::remove_file(&part);
            return Err(CliError::hash(format!(
                "SHA-256 mismatch for '{}': expected {}, got {actual_sha}",
                entry.path, entry.sha256
            )));
        }
        // Keep verified file in parts_dir until the entire manifest finishes, so later failures resume cleanly.
        fs::rename(&part, &cached_done).map_err(|e| {
            CliError::data(format!("failed caching '{}': {e}", cached_done.display()))
        })?;
        if fs::hard_link(&cached_done, &staged_target).is_err() {
            fs::copy(&cached_done, &staged_target).map_err(|e| {
                CliError::data(format!("failed staging '{}': {e}", staged_target.display()))
            })?;
        }
        installed.push(entry.path.clone());
    }

    fs::write(staging_dir.join("manifest.json"), &manifest_bytes)
        .map_err(|e| CliError::data(format!("failed writing manifest.json: {e}")))?;
    if let Some(sig) = manifest_sig_text {
        fs::write(staging_dir.join("manifest.json.minisig"), sig)
            .map_err(|e| CliError::data(format!("failed writing manifest.json.minisig: {e}")))?;
    }

    // Staged directory swap (two renames): move old dest_dir aside, promote staging_dir, then remove old_dir.
    if old_dir.exists() {
        let _ = fs::remove_dir_all(&old_dir);
    }
    let had_old = dest_dir.exists();
    if had_old {
        fs::rename(&dest_dir, &old_dir).map_err(|e| {
            CliError::data(format!(
                "failed moving previous voice pack aside '{}': {e}",
                dest_dir.display()
            ))
        })?;
    }
    if let Err(e) = fs::rename(&staging_dir, &dest_dir) {
        if had_old && let Err(rb_err) = fs::rename(&old_dir, &dest_dir) {
            return Err(CliError::data(format!(
                "failed activating voice pack '{}' ({e}) and rollback failed ({rb_err}); previous pack remains at '{}'",
                dest_dir.display(),
                old_dir.display()
            )));
        }
        return Err(CliError::data(format!(
            "failed activating voice pack '{}': {e}",
            dest_dir.display()
        )));
    }
    let mut _staging_guard = _staging_guard;
    _staging_guard.0 = None;
    if had_old {
        let _ = fs::remove_dir_all(&old_dir);
    }
    let _ = fs::remove_dir_all(&parts_dir);

    let record_path = parent_dir.join(format!("{dest_name}.verified.json"));
    if let Ok(dest_root) = fs::canonicalize(&dest_dir) {
        let mut stamps = Vec::with_capacity(manifest.files.len());
        let mut all_ok = true;
        for entry in &manifest.files {
            let Ok(rel) = validate_safe_rel_path(&entry.path) else {
                all_ok = false;
                break;
            };
            let Ok(canon) = fs::canonicalize(dest_root.join(&rel)) else {
                all_ok = false;
                break;
            };
            if !canon.starts_with(&dest_root) {
                all_ok = false;
                break;
            }
            match sha256_hex_file_stamped(&canon, &entry.path) {
                Ok((sz, hex, stamp)) if sz == entry.size && hex == entry.sha256.to_lowercase() => {
                    stamps.push(stamp);
                }
                _ => {
                    all_ok = false;
                    break;
                }
            }
        }
        if all_ok {
            let _ =
                write_cli_verification_record_from_stamps(&manifest_bytes, stamps, &record_path);
        }
    }

    if !cli.quiet {
        eprintln!("note: {}", manifest.notice);
    }

    if cli.json {
        return print_json_ok(
            "data install-voice",
            &serde_json::json!({
                "voice_id": manifest.voice_id,
                "pack_version": manifest.pack_version,
                "path": json_path(&dest_dir),
                "files": installed,
                "manifest_sha256": sha256_hex_bytes(&manifest_bytes),
                "notice": manifest.notice,
                "speaker": manifest.speaker,
            }),
        );
    }
    write_stdout_line(&format!(
        "Installed voice pack '{}' ({}, {} files) -> {}",
        manifest.voice_id,
        manifest.pack_version,
        installed.len(),
        json_path(&dest_dir)
    ))?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
struct CliFileStamp {
    path: String,
    size: u64,
    mtime_secs: i64,
    mtime_nanos: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    ctime_secs: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ctime_nanos: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
struct CliVerificationRecord {
    format_version: u32,
    manifest_sha256: String,
    files: Vec<CliFileStamp>,
}

fn system_time_to_pair(t: Option<SystemTime>) -> (i64, u32) {
    let Some(t) = t else {
        return (0, 0);
    };
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as i64, d.subsec_nanos()),
        Err(e) => {
            let d = e.duration();
            if d.subsec_nanos() == 0 {
                (-(d.as_secs() as i64), 0)
            } else {
                (-(d.as_secs() as i64) - 1, 1_000_000_000 - d.subsec_nanos())
            }
        }
    }
}

fn cli_stamp_from_meta(path: &str, meta: &fs::Metadata) -> CliFileStamp {
    let (mtime_secs, mtime_nanos) = system_time_to_pair(meta.modified().ok());
    #[cfg(unix)]
    let (ctime_secs, ctime_nanos) = {
        use std::os::unix::fs::MetadataExt;
        (Some(meta.ctime()), Some(meta.ctime_nsec() as u32))
    };
    #[cfg(not(unix))]
    let (ctime_secs, ctime_nanos) = (None, None);
    CliFileStamp {
        path: path.to_owned(),
        size: meta.len(),
        mtime_secs,
        mtime_nanos,
        ctime_secs,
        ctime_nanos,
    }
}

fn verification_record_path_for_dir(voice_dir: &Path) -> Result<PathBuf, CliError> {
    let canon = fs::canonicalize(voice_dir).map_err(|e| {
        CliError::data(format!(
            "cannot resolve voice pack '{}': {e}",
            voice_dir.display()
        ))
    })?;
    let parent = canon.parent().ok_or_else(|| {
        CliError::data(format!(
            "voice pack '{}' has no parent directory",
            voice_dir.display()
        ))
    })?;
    let name = canon
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| {
            CliError::data(format!(
                "voice pack '{}' has no directory name",
                voice_dir.display()
            ))
        })?;
    Ok(parent.join(format!("{name}.verified.json")))
}

fn write_cli_verification_record_from_stamps(
    manifest_bytes: &[u8],
    mut files: Vec<CliFileStamp>,
    record_path: &Path,
) -> Result<(), CliError> {
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let record = CliVerificationRecord {
        format_version: 1,
        manifest_sha256: sha256_hex_bytes(manifest_bytes),
        files,
    };
    let mut bytes = serde_json::to_vec_pretty(&record)
        .map_err(|e| CliError::data(format!("failed serializing verification record: {e}")))?;
    bytes.push(b'\n');
    let parent = record_path.parent().unwrap_or_else(|| Path::new("."));
    let name = record_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("verified.json");
    let tmp = parent.join(format!(".{name}.tmp.{}", std::process::id()));
    let write_res = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&tmp)
        .and_then(|mut f| {
            f.write_all(&bytes)?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, record_path));
    write_res.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        CliError::data(format!(
            "failed writing verification record '{}': {e}",
            record_path.display()
        ))
    })
}

/// Always run a full signature, size, and SHA-256 check on an installed voice pack.
pub fn run_verify_voice(cli: &Cli, args: &VerifyVoiceArgs) -> Result<(), CliError> {
    let voice_dir = resolve_voice_dir(cli, args.voice_dir.as_deref())?;
    let manifest_path = voice_dir.join("manifest.json");
    if !manifest_path.is_file() {
        return Err(CliError::Sdk {
            exit: 4,
            err: sdk_error(
                ErrorCode::NotAvailable,
                format!("voice pack not installed at '{}'", json_path(&voice_dir)),
            ),
        });
    }
    let result = run_verify_voice_checked(cli, args, &voice_dir, &manifest_path);
    if result.is_err()
        && let Ok(rec_path) = verification_record_path_for_dir(&voice_dir)
    {
        let _ = fs::remove_file(&rec_path);
    }
    result
}

fn run_verify_voice_checked(
    cli: &Cli,
    args: &VerifyVoiceArgs,
    voice_dir: &Path,
    manifest_path: &Path,
) -> Result<(), CliError> {
    let manifest_meta = fs::metadata(manifest_path)
        .map_err(|e| CliError::data(format!("failed reading manifest.json metadata: {e}")))?;
    if manifest_meta.len() > MAX_MANIFEST_BYTES {
        return Err(CliError::signature(
            "manifest.json exceeds maximum allowed size",
        ));
    }
    let manifest_bytes = fs::read(manifest_path)
        .map_err(|e| CliError::data(format!("failed reading manifest.json: {e}")))?;

    let pubkey = if let Some(pk) = &args.pubkey {
        let raw = fs::read_to_string(pk).map_err(|e| {
            CliError::signature(format!("failed reading pubkey '{}': {e}", pk.display()))
        })?;
        let line = raw
            .lines()
            .find(|l| !l.trim().is_empty() && !l.starts_with("untrusted comment:"))
            .map(|l| l.trim().to_owned())
            .ok_or_else(|| CliError::signature("empty minisign public key file"))?;
        Some(line)
    } else {
        BUILTIN_RELEASE_PUBKEY.map(str::to_owned)
    };

    let sig_path = voice_dir.join("manifest.json.minisig");
    let signed = if sig_path.is_file() {
        let sig_meta = fs::metadata(&sig_path)
            .map_err(|e| CliError::signature(format!("failed reading signature metadata: {e}")))?;
        if sig_meta.len() > MAX_MINISIG_BYTES {
            return Err(CliError::signature(
                "manifest.json.minisig exceeds maximum allowed size",
            ));
        }
        let sig = fs::read_to_string(&sig_path).map_err(|e| {
            CliError::signature(format!("failed reading '{}': {e}", sig_path.display()))
        })?;
        let Some(ref key) = pubkey else {
            return Err(CliError::signature(
                "signature present but no public key available",
            ));
        };
        wurda::verify_pack_signature_with_key(&manifest_bytes, &sig, key).map_err(|e| {
            CliError::signature(format!("manifest signature check failed: {}", e.message))
        })?;
        true
    } else if args.allow_unsigned {
        if !cli.quiet {
            eprintln!("warning: verifying unsigned local voice manifest (--allow-unsigned)");
        }
        false
    } else {
        return Err(CliError::signature(
            "voice manifest is missing its .minisig signature; pass --allow-unsigned to override",
        ));
    };

    let manifest: VoiceManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| CliError::data(format!("invalid voice manifest JSON: {e}")))?;
    if manifest.format_version != 1 {
        return Err(CliError::data(format!(
            "unsupported voice manifest format_version {}",
            manifest.format_version
        )));
    }

    let pack_root = fs::canonicalize(voice_dir).map_err(|e| {
        CliError::data(format!(
            "cannot resolve voice pack '{}': {e}",
            voice_dir.display()
        ))
    })?;
    let mut stamps = Vec::with_capacity(manifest.files.len());
    for entry in &manifest.files {
        let rel = validate_safe_rel_path(&entry.path)?;
        let canon = fs::canonicalize(pack_root.join(&rel)).map_err(|e| {
            CliError::data(format!("missing voice pack file '{}': {e}", entry.path))
        })?;
        if !canon.starts_with(&pack_root) {
            return Err(CliError::signature(format!(
                "manifest entry path '{}' escapes pack directory",
                entry.path
            )));
        }
        let (actual_size, actual_sha, stamp) = sha256_hex_file_stamped(&canon, &entry.path)?;
        if actual_size != entry.size {
            return Err(CliError::hash(format!(
                "size mismatch for '{}': expected {} bytes, got {actual_size} bytes",
                entry.path, entry.size
            )));
        }
        if actual_sha != entry.sha256.to_lowercase() {
            return Err(CliError::hash(format!(
                "SHA-256 mismatch for '{}': expected {}, got {actual_sha}",
                entry.path, entry.sha256
            )));
        }
        stamps.push(stamp);
    }

    if let Ok(rec_path) = verification_record_path_for_dir(voice_dir)
        && let Err(e) =
            write_cli_verification_record_from_stamps(&manifest_bytes, stamps, &rec_path)
        && !cli.quiet
    {
        let msg = match e {
            CliError::Sdk { err, .. } => err.message,
            CliError::BrokenPipe => "broken pipe".to_owned(),
        };
        eprintln!("warning: could not update verification record: {msg}");
    }

    let manifest_sha = sha256_hex_bytes(&manifest_bytes);
    if cli.json {
        return print_json_ok(
            "data verify-voice",
            &serde_json::json!({
                "voice_id": manifest.voice_id,
                "pack_version": manifest.pack_version,
                "path": json_path(voice_dir),
                "files": manifest.files.len(),
                "signed": signed,
                "manifest_sha256": manifest_sha,
            }),
        );
    }
    if !cli.quiet {
        write_stdout_line(&format!(
            "Verified voice pack '{}' ({}, {} files) at {}",
            manifest.voice_id,
            manifest.pack_version,
            manifest.files.len(),
            json_path(voice_dir)
        ))?;
    }
    Ok(())
}

/// Remove saved spoken audio files from the system cache folder.
pub fn run_clear_voice_cache(cli: &Cli, _args: &ClearVoiceCacheArgs) -> Result<(), CliError> {
    let dir = resolve_cache_dir()?.join("speak");
    let mut removed_files = 0u64;
    let mut removed_bytes = 0u64;
    if dir.is_dir() {
        let rd = fs::read_dir(&dir)
            .map_err(|e| CliError::data(format!("failed reading '{}': {e}", dir.display())))?;
        for item in rd {
            let item = item
                .map_err(|e| CliError::data(format!("failed scanning '{}': {e}", dir.display())))?;
            let path = item.path();
            let name = item.file_name().to_string_lossy().into_owned();
            if !is_speak_cache_file(&name) {
                continue;
            }
            let Ok(meta) = item.metadata() else {
                continue;
            };
            if meta.is_file() && fs::remove_file(&path).is_ok() {
                removed_files += 1;
                removed_bytes += meta.len();
            }
        }
    }
    if cli.json {
        return print_json_ok(
            "data clear-voice-cache",
            &serde_json::json!({
                "path": json_path(&dir),
                "removed_files": removed_files,
                "removed_bytes": removed_bytes,
            }),
        );
    }
    if !cli.quiet {
        write_stdout_line(&format!(
            "Cleared {removed_files} saved audio file(s) ({removed_bytes} bytes) from {}",
            json_path(&dir)
        ))?;
    }
    Ok(())
}

struct DirCleanupGuard(Option<PathBuf>);
impl Drop for DirCleanupGuard {
    fn drop(&mut self) {
        if let Some(dir) = &self.0 {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

struct InstallLockGuard {
    // Keep the lock file in place on drop so concurrent openers never lock an unlinked inode.
    _file: fs::File,
}

fn acquire_install_lock(path: &Path) -> Result<InstallLockGuard, CliError> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|e| {
            CliError::data(format!(
                "failed creating install lock '{}': {e}",
                path.display()
            ))
        })?;
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => CliError::data(format!(
            "another voice pack install appears to be running (lock '{}')",
            path.display()
        )),
        std::fs::TryLockError::Error(io_err) => CliError::data(format!(
            "failed locking install lock '{}': {io_err}",
            path.display()
        )),
    })?;
    Ok(InstallLockGuard { _file: file })
}

#[cfg(not(feature = "speak"))]
fn http_fetch_bytes(_url: &str, _max_bytes: u64) -> Result<Vec<u8>, CliError> {
    Err(CliError::Sdk {
        exit: 4,
        err: sdk_error(
            ErrorCode::NotAvailable,
            "remote voice downloads require building with `--features speak`",
        ),
    })
}

#[cfg(feature = "speak")]
fn build_http_config() -> ureq::config::Config {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
}

#[cfg(feature = "speak")]
fn build_http_agent() -> ureq::Agent {
    ureq::Agent::new_with_config(build_http_config())
}

#[cfg(feature = "speak")]
fn http_get_following_https(
    url: &str,
    range_header: Option<&str>,
) -> Result<ureq::http::Response<ureq::Body>, CliError> {
    let agent = build_http_agent();
    let mut current = url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        validate_remote_url(&current)?;
        let mut req = agent.get(&current);
        if let Some(r) = range_header {
            req = req.header("Range", r);
        }
        let resp = req
            .call()
            .map_err(|e| CliError::data(format!("download failed for '{current}': {e}")))?;
        let status = resp.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let loc = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| {
                    CliError::data(format!(
                        "redirect {status} missing Location for '{current}'"
                    ))
                })?;
            let next_url = if loc.starts_with('/') && !loc.starts_with("//") {
                let Some(scheme_end) = current.find("://") else {
                    return Err(CliError::data(format!(
                        "cannot resolve relative redirect '{loc}' against '{current}'"
                    )));
                };
                let rest = &current[scheme_end + 3..];
                let origin_end = rest
                    .find('/')
                    .map(|i| scheme_end + 3 + i)
                    .unwrap_or(current.len());
                format!("{}{loc}", &current[..origin_end])
            } else {
                loc.to_owned()
            };
            validate_remote_url(&next_url)?;
            current = next_url;
            continue;
        }
        if status >= 400 {
            return Err(CliError::data(format!(
                "download failed for '{current}': HTTP {status}"
            )));
        }
        return Ok(resp);
    }
    Err(CliError::data(format!(
        "too many redirects downloading '{url}'"
    )))
}

#[cfg(feature = "speak")]
fn http_fetch_bytes(url: &str, max_bytes: u64) -> Result<Vec<u8>, CliError> {
    let mut resp = http_get_following_https(url, None)?;
    let mut out = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(max_bytes + 1)
        .read_to_end(&mut out)
        .map_err(|e| CliError::data(format!("failed reading '{url}': {e}")))?;
    if out.len() as u64 > max_bytes {
        return Err(CliError::data(format!(
            "response from '{url}' exceeded maximum allowed size of {max_bytes} bytes"
        )));
    }
    Ok(out)
}

#[cfg(not(feature = "speak"))]
fn http_download_resumable(_url: &str, _part: &Path, _expected_size: u64) -> Result<(), CliError> {
    Err(CliError::Sdk {
        exit: 4,
        err: sdk_error(
            ErrorCode::NotAvailable,
            "remote voice downloads require building with `--features speak`",
        ),
    })
}

#[cfg(feature = "speak")]
fn verify_content_range(header: &str, expected_start: u64, expected_total: u64) -> bool {
    let Some(spec) = header.trim().strip_prefix("bytes ") else {
        return false;
    };
    let Some((range, total_str)) = spec.split_once('/') else {
        return false;
    };
    let Some((start_str, end_str)) = range.split_once('-') else {
        return false;
    };
    let (Ok(start), Ok(end), Ok(total)) = (
        start_str.parse::<u64>(),
        end_str.parse::<u64>(),
        total_str.parse::<u64>(),
    ) else {
        return false;
    };
    start == expected_start && end >= start && end < total && total == expected_total
}

#[cfg(feature = "speak")]
fn http_download_resumable(url: &str, part: &Path, expected_size: u64) -> Result<(), CliError> {
    let existing = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if existing == expected_size && expected_size > 0 {
        return Ok(());
    }
    let range_str = if existing > 0 && existing < expected_size {
        Some(format!("bytes={existing}-"))
    } else {
        None
    };
    let mut resp = http_get_following_https(url, range_str.as_deref())?;
    let status = resp.status().as_u16();
    let (mut file, remaining) = if status == 206 && existing > 0 && existing < expected_size {
        let cr = resp
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if !verify_content_range(cr, existing, expected_size) {
            let _ = fs::remove_file(part);
            return Err(CliError::data(format!(
                "invalid Content-Range '{cr}' when resuming '{url}' at byte {existing}/{expected_size}"
            )));
        }
        let f = OpenOptions::new()
            .append(true)
            .open(part)
            .map_err(|e| CliError::data(format!("failed opening '{}': {e}", part.display())))?;
        (f, expected_size - existing)
    } else {
        let f = fs::File::create(part)
            .map_err(|e| CliError::data(format!("failed creating '{}': {e}", part.display())))?;
        (f, expected_size)
    };

    let mut reader = resp.body_mut().as_reader().take(remaining + 1);
    let mut buf = [0u8; 64 * 1024];
    let mut written = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| CliError::data(format!("download interrupted for '{url}': {e}")))?;
        if n == 0 {
            break;
        }
        written += n as u64;
        if written > remaining {
            drop(file);
            let _ = fs::remove_file(part);
            return Err(CliError::hash(format!(
                "download for '{url}' exceeded expected size of {expected_size} bytes"
            )));
        }
        file.write_all(&buf[..n])
            .map_err(|e| CliError::data(format!("failed writing '{}': {e}", part.display())))?;
    }
    file.flush()
        .map_err(|e| CliError::data(format!("failed flushing '{}': {e}", part.display())))?;
    Ok(())
}

/// Handle `wurda data install pronunciation-<lang>.json` (and optional hints JSON).
pub fn try_install_pronunciation_json(
    cli: &Cli,
    src_path: &Path,
    file_name: &str,
) -> Result<bool, CliError> {
    let is_pron = (file_name.starts_with("pronunciation-")
        || file_name.starts_with("pronunciation-hints-"))
        && file_name.ends_with(".json");
    if !is_pron {
        return Ok(false);
    }
    let bytes = fs::read(src_path)
        .map_err(|e| CliError::data(format!("missing file '{}': {e}", src_path.display())))?;
    let sig_text = verify_pack_signature_action(
        src_path,
        &bytes,
        BUILTIN_RELEASE_PUBKEY,
        cli.quiet,
        "installed",
    )?;
    // Validate JSON parses cleanly and matches expected pronunciation/hints shape before installing.
    let val: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|e| CliError::data(format!("invalid JSON in '{}': {e}", src_path.display())))?;
    let valid_shape = val.get("format_version").and_then(|v| v.as_u64()).is_some()
        && val.get("entries").and_then(|v| v.as_array()).is_some();
    if !valid_shape {
        return Err(CliError::data(format!(
            "invalid pronunciation file shape in '{}': expected integer 'format_version' and array 'entries'",
            src_path.display()
        )));
    }
    let (dest_dir, _) = resolve_data_dir(cli)?;
    fs::create_dir_all(&dest_dir)
        .map_err(|e| CliError::data(format!("failed creating data directory: {e}")))?;
    let dest = dest_dir.join(file_name);
    let tmp = dest_dir.join(format!(".{file_name}.tmp.{}", std::process::id()));
    fs::write(&tmp, &bytes)
        .and_then(|()| fs::rename(&tmp, &dest))
        .map_err(|e| CliError::data(format!("failed installing '{file_name}': {e}")))?;
    if let Some(sig) = sig_text.as_deref() {
        let sig_dest = dest_dir.join(format!("{file_name}.minisig"));
        let sig_tmp = dest_dir.join(format!(".{file_name}.minisig.tmp.{}", std::process::id()));
        fs::write(&sig_tmp, sig)
            .and_then(|()| fs::rename(&sig_tmp, &sig_dest))
            .map_err(|e| CliError::data(format!("failed installing signature: {e}")))?;
    }
    let sha256 = sha256_hex_bytes(&bytes);
    if cli.json {
        print_json_ok(
            "data install",
            &serde_json::json!({
                "path": json_path(&dest),
                "sha256": sha256,
                "signed": sig_text.is_some(),
                "kind": "pronunciation",
            }),
        )?;
    } else {
        write_stdout_line(&format!(
            "Installed pronunciation data -> {}",
            json_path(&dest)
        ))?;
        if !cli.quiet {
            write_stdout_line(&format!("sha256: {sha256}"))?;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "speak")]
    #[test]
    fn http_agent_uses_native_tls_and_platform_verifier() {
        let cfg = build_http_config();
        assert_eq!(
            cfg.tls_config().provider(),
            ureq::tls::TlsProvider::NativeTls
        );
        assert!(matches!(
            cfg.tls_config().root_certs(),
            ureq::tls::RootCerts::PlatformVerifier
        ));
    }

    #[test]
    fn install_lock_blocks_concurrent_and_recovers_after_drop() {
        let dir = std::env::temp_dir().join(format!(
            "wurda-install-lock-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let lock_path = dir.join("free-man-2.install.lock");

        let guard = acquire_install_lock(&lock_path).expect("first lock should succeed");
        let second = acquire_install_lock(&lock_path);
        assert!(second.is_err(), "second concurrent lock should fail");

        drop(guard);
        assert!(
            lock_path.exists(),
            "lock file should stay in place after guard drops"
        );

        let third = acquire_install_lock(&lock_path);
        assert!(third.is_ok(), "lock should succeed after previous drop");
        drop(third);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(feature = "speak")]
    #[test]
    fn speak_cache_key_changes_with_pack_engine_mode_ipa_and_settings() {
        let s = wurda_speak::SpeakSettings::default();
        let base = compute_speak_cache_key("0.2.0", "aaa", "ˈulvr̩", true, &s);
        assert_ne!(
            base,
            compute_speak_cache_key("0.3.0", "aaa", "ˈulvr̩", true, &s)
        );
        assert_ne!(
            base,
            compute_speak_cache_key("0.2.0", "bbb", "ˈulvr̩", true, &s)
        );
        assert_ne!(
            base,
            compute_speak_cache_key("0.2.0", "aaa", "ˈulvr̩", false, &s)
        );
        assert_ne!(
            base,
            compute_speak_cache_key("0.2.0", "aaa", "ˈxrɑvn", true, &s)
        );
        let mut s2 = s.clone();
        s2.speed = 0.90;
        assert_ne!(
            base,
            compute_speak_cache_key("0.2.0", "aaa", "ˈulvr̩", true, &s2)
        );
        let mut s3 = s.clone();
        s3.mix_alpha = 0.6;
        assert_ne!(
            base,
            compute_speak_cache_key("0.2.0", "aaa", "ˈulvr̩", true, &s3)
        );
    }

    #[cfg(feature = "speak")]
    #[test]
    fn speak_cache_handles_corrupt_lru_unwritable_and_concurrent_puts() {
        use std::time::Duration;
        let base = std::env::temp_dir().join(format!(
            "wurda-speak-cache-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&base);
        let wav1 = wurda_speak::encode_wav_i16(&[0.0; 100], 16_000).unwrap();
        let wav2 = wurda_speak::encode_wav_i16(&[0.1; 100], 16_000).unwrap();
        let wav3 = wurda_speak::encode_wav_i16(&[0.2; 100], 16_000).unwrap();
        assert_eq!(wav1.len(), 244);

        let cache = SpeakCache::new(base.join("speak"), 500);
        let k1 = "1".repeat(64);
        let k2 = "2".repeat(64);
        let k3 = "3".repeat(64);
        let kbad = "b".repeat(64);
        let ktmp_hex = "a".repeat(64);
        // Damaged saved sound is removed and treated as a miss.
        fs::create_dir_all(&cache.dir).unwrap();
        fs::write(cache.entry_path(&kbad), b"not-a-wav").unwrap();
        assert!(cache.get(&kbad).is_none());
        assert!(!cache.entry_path(&kbad).exists());

        // Unrelated user WAV and old orphaned temp file in speak/ dir.
        let user_wav = cache.dir.join("user.wav");
        fs::write(&user_wav, b"keep-me").unwrap();
        let orphan_tmp = cache.dir.join(format!(".{ktmp_hex}.tmp.99999.0"));
        fs::write(&orphan_tmp, vec![0u8; 300]).unwrap();
        let ft = OpenOptions::new().write(true).open(&orphan_tmp).unwrap();
        ft.set_modified(UNIX_EPOCH + Duration::from_secs(5))
            .unwrap();
        drop(ft);

        // Put 3 entries into a 500-byte cache: orphan tmp + oldest entry evicted, user.wav preserved.
        cache.put(&k1, &wav1);
        let f1 = OpenOptions::new()
            .write(true)
            .open(cache.entry_path(&k1))
            .unwrap();
        f1.set_modified(UNIX_EPOCH + Duration::from_secs(10))
            .unwrap();
        drop(f1);
        cache.put(&k2, &wav2);
        let f2 = OpenOptions::new()
            .write(true)
            .open(cache.entry_path(&k2))
            .unwrap();
        f2.set_modified(UNIX_EPOCH + Duration::from_secs(20))
            .unwrap();
        drop(f2);
        cache.put(&k3, &wav3);
        assert!(
            !orphan_tmp.exists(),
            "old orphaned temp file should be evicted"
        );
        assert!(user_wav.exists(), "unrelated user.wav must not be deleted");
        assert!(cache.get(&k1).is_none(), "oldest entry should be evicted");
        assert!(cache.get(&k2).is_some());
        assert!(cache.get(&k3).is_some());

        // Unwritable cache path (regular file where dir should be) fails silently.
        let blocked = base.join("blocked");
        fs::write(&blocked, b"file").unwrap();
        let bad_cache = SpeakCache::new(blocked.join("speak"), 500);
        bad_cache.put(&k1, &wav1);
        assert!(bad_cache.get(&k1).is_none());

        // Concurrent puts leave valid intact WAV data.
        let same_key = "c".repeat(64);
        let shared = std::sync::Arc::new(SpeakCache::new(base.join("race"), 50_000));
        std::thread::scope(|s| {
            for i in 0..4 {
                let c = std::sync::Arc::clone(&shared);
                let k = same_key.clone();
                let data = if i % 2 == 0 {
                    wav1.clone()
                } else {
                    wav2.clone()
                };
                s.spawn(move || {
                    for _ in 0..10 {
                        c.put(&k, &data);
                    }
                });
            }
        });
        let (bytes, sr, count) = shared
            .get(&same_key)
            .expect("race entry should be readable");
        assert_eq!(sr, 16_000);
        assert_eq!(count, 100);
        assert!(bytes == wav1 || bytes == wav2);

        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(feature = "speak")]
    #[test]
    fn cli_verification_record_matches_wurda_speak_record() {
        let base = std::env::temp_dir().join(format!(
            "wurda-rec-interop-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let pack_dir = base.join("free-man-2");
        fs::create_dir_all(&pack_dir).unwrap();
        let style = vec![0u8; wurda_speak::STYLE_ROWS * wurda_speak::STYLE_DIM * 4];
        let pool = vec![0u8; wurda_speak::FEATURE_DIM * 4];
        let dummy = b"onnx".to_vec();
        let tokens = b"a 43\n".to_vec();
        let mut files = Vec::new();
        for (name, bytes, lic) in [
            ("kokoro_d.onnx", &dummy, "Apache-2.0"),
            ("wavlm_enc6.onnx", &dummy, "CC-BY-SA-3.0"),
            ("hifigan_vocoder.onnx", &dummy, "MIT"),
            ("kokoro_tokens.txt", &tokens, "Apache-2.0"),
            ("em_alex.bin", &style, "Apache-2.0"),
            ("thorsten_pool.bin", &pool, "CC0-1.0 AND CC-BY-SA-3.0"),
        ] {
            fs::write(pack_dir.join(name), bytes).unwrap();
            files.push(serde_json::json!({
                "name": name,
                "path": name,
                "size": bytes.len(),
                "sha256": sha256_hex_bytes(bytes),
                "licence": lic,
            }));
        }
        let manifest_json = serde_json::json!({
            "format_version": 1,
            "pack_version": "test-1",
            "voice_id": "free-man-2",
            "kokoro_sample_rate": 24000,
            "output_sample_rate": 16000,
            "speaker": {
                "name": "Thorsten M\u{00fc}ller",
                "source_dataset": "Thorsten-Voice Dataset 2022.10 (DOI:10.5281/zenodo.7265581)",
                "source_licence": "CC0-1.0",
                "endorsed": false,
            },
            "notice": "This voice is made by a computer.",
            "pool": { "rows": 1, "cols": 1024, "dtype": "float32" },
            "files": files,
        });
        let manifest_bytes = serde_json::to_vec(&manifest_json).unwrap();
        fs::write(pack_dir.join("manifest.json"), &manifest_bytes).unwrap();
        let parsed: VoiceManifest = serde_json::from_slice(&manifest_bytes).unwrap();
        let rec_path = verification_record_path_for_dir(&pack_dir).unwrap();
        let mut stamps = Vec::new();
        for entry in &parsed.files {
            let (_, _, stamp) =
                sha256_hex_file_stamped(&pack_dir.join(&entry.path), &entry.path).unwrap();
            stamps.push(stamp);
        }
        write_cli_verification_record_from_stamps(&manifest_bytes, stamps, &rec_path).unwrap();

        let sp_rec_path = wurda_speak::PackVerificationRecord::record_path(&pack_dir).unwrap();
        assert_eq!(rec_path, sp_rec_path);
        let sp_rec = wurda_speak::PackVerificationRecord::read_from(&sp_rec_path).unwrap();
        assert!(sp_rec.matches_pack(&pack_dir).unwrap());
        let _ = fs::remove_dir_all(&base);
    }
}
