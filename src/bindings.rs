//! Shared JSON request parsing and envelope dispatch for language bindings.

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::core::Core;
use crate::errors::{ErrorCode, ErrorDetails, WurdaError};
use crate::types::{
    AlliterateRequest, AnalyseRequest, CompareRequest, Direction, EntryRequest, MetreRequest,
    MetreWordInput, NameRequest, Pos, ReadRequest, RhymeRequest, SearchMode, SearchRequest,
    Separator, TranslitRequest, WriteRequest,
};

const DEFAULT_ETYMOLOGY_DEPTH: u8 = 4;
const DEFAULT_WRITE_ALTERNATIVES: u8 = 4;

fn default_true() -> bool {
    true
}

fn default_etymology_depth() -> u8 {
    DEFAULT_ETYMOLOGY_DEPTH
}

fn default_write_alternatives() -> u8 {
    DEFAULT_WRITE_ALTERNATIVES
}

/// JSON request payload for `search`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchInput {
    /// Query text.
    pub query: String,
    /// Optional language filter.
    #[serde(default)]
    pub language: Option<String>,
    /// Search matching mode.
    #[serde(default)]
    pub mode: SearchMode,
    /// Result limit (`0` uses the SDK default).
    #[serde(default)]
    pub limit: u16,
    /// Enable typo-tolerant matching.
    #[serde(default = "default_true")]
    pub typos: bool,
    /// Restrict results to entries attested in inscriptions.
    #[serde(default)]
    pub attested_only: bool,
}

/// JSON request payload for `entry`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryInput {
    /// Stable entry ID or headword lemma.
    pub id_or_lemma: String,
    /// Optional language filter.
    #[serde(default)]
    pub language: Option<String>,
    /// Include runic rendering for the lemma.
    #[serde(default = "default_true")]
    pub with_runes: bool,
}

/// JSON request payload for `etymology`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EtymologyInput {
    /// Stable entry ID.
    pub id: String,
    /// Maximum link walk depth.
    #[serde(default = "default_etymology_depth")]
    pub max_depth: u8,
}

/// JSON request payload for `descendants`.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum DescendantsInput {
    /// Bare entry ID string.
    Id(String),
    /// Object carrying `{ "id": "..." }`.
    Obj(DescendantsObj),
}

/// Object form of [`DescendantsInput`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescendantsObj {
    /// Stable entry ID.
    pub id: String,
}

/// JSON request payload for `paradigm` / `forms`.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum ParadigmInput {
    /// Bare entry ID string.
    Id(String),
    /// Object carrying `{ "id": "..." }`.
    Obj(ParadigmObj),
}

/// Object form of [`ParadigmInput`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParadigmObj {
    /// Stable entry ID.
    pub id: String,
}

/// JSON request payload for `analyse`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalyseInput {
    /// Surface form to analyse.
    pub form: String,
    /// Optional language filter.
    #[serde(default)]
    pub language: Option<String>,
}

/// JSON request payload for `write`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteInput {
    /// Input text or stable entry ID.
    pub text_or_id: String,
    /// Optional morphological slot tag when `text_or_id` is an entry ID.
    #[serde(default)]
    pub slot: Option<String>,
    /// Optional pairing ID.
    #[serde(default)]
    pub pairing: Option<String>,
    /// Optional word separator.
    #[serde(default)]
    pub separator: Option<Separator>,
    /// Optional writing direction.
    #[serde(default)]
    pub direction: Option<Direction>,
    /// Maximum number of alternatives to emit.
    #[serde(default = "default_write_alternatives")]
    pub max_alternatives: u8,
    /// Include rule trace steps.
    #[serde(default = "default_true")]
    pub trace: bool,
    /// Join eligible adjacent rune pairs with U+200D.
    #[serde(default)]
    pub bindrunes: bool,
}

/// JSON request payload for `read`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadInput {
    /// Runic input text.
    pub runes: String,
    /// Optional pairing ID.
    #[serde(default)]
    pub pairing: Option<String>,
    /// Maximum number of candidates (`0` uses the SDK default).
    #[serde(default)]
    pub max_candidates: u8,
}

/// JSON request payload for `transliterate` / `translit`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranslitInput {
    /// Input text (runes or Latin transliteration).
    pub text: String,
    /// Optional script ID.
    #[serde(default)]
    pub script: Option<String>,
    /// Reverse direction (Latin transliteration to runes).
    #[serde(default)]
    pub reverse: bool,
}

/// JSON request payload for `compare`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompareInput {
    /// Two to eight lemmas or entry IDs to compare.
    pub words: Vec<String>,
    /// Optional language filter.
    #[serde(default)]
    pub language: Option<String>,
}

/// JSON request payload for `alliterate`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlliterateInput {
    /// Query word.
    pub word: String,
    /// Optional language filter.
    #[serde(default)]
    pub language: Option<String>,
    /// Optional part-of-speech filter.
    #[serde(default)]
    pub pos: Vec<Pos>,
    /// Maximum number of hits (`0` uses the SDK default).
    #[serde(default)]
    pub limit: u16,
    /// Skip unstressed prefixes when finding the stave.
    #[serde(default = "default_true")]
    pub prefix_skip: bool,
    /// Match exact vowel stave instead of any vowel.
    #[serde(default)]
    pub same_vowel: bool,
    /// Use Old Norse stave rules.
    #[serde(default)]
    pub norse: bool,
    /// Include hits sharing the same root.
    #[serde(default)]
    pub same_root: bool,
}

/// JSON request payload for `rhyme`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RhymeInput {
    /// Query word.
    pub word: String,
    /// Optional language filter.
    #[serde(default)]
    pub language: Option<String>,
    /// Optional part-of-speech filter.
    #[serde(default)]
    pub pos: Vec<Pos>,
    /// Maximum number of hits (`0` uses the SDK default).
    #[serde(default)]
    pub limit: u16,
    /// Skip unstressed prefixes when computing the rime.
    #[serde(default = "default_true")]
    pub prefix_skip: bool,
    /// Match half-rhyme (coda only).
    #[serde(default)]
    pub half: bool,
    /// Match loose vowel classes.
    #[serde(default)]
    pub loose: bool,
    /// Include hits sharing the same root.
    #[serde(default)]
    pub same_root: bool,
}

/// JSON request payload for `attests` / `attestations`.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum AttestsInput {
    /// Bare entry ID or headword lemma string.
    Text(String),
    /// Object carrying `{ "id_or_lemma": "...", "language": ... }`.
    Obj(AttestsObj),
}

/// Object form of [`AttestsInput`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttestsObj {
    /// Entry ID or headword lemma.
    pub id_or_lemma: String,
    /// Optional language filter.
    #[serde(default)]
    pub language: Option<String>,
    /// Optional ISO-like country code filter.
    #[serde(default)]
    pub country: Option<String>,
    /// Optional case-insensitive substring filter on find-place or region.
    #[serde(default)]
    pub region: Option<String>,
    /// Optional historical period filter (`viking-age`, `medieval`, or exact corpus ID).
    #[serde(default)]
    pub period: Option<String>,
    /// Optional maximum number of distinct inscriptions to return.
    #[serde(default)]
    pub limit: Option<usize>,
    /// Optional zero-based offset into sorted matching inscriptions.
    #[serde(default)]
    pub offset: Option<usize>,
}

/// JSON request payload for `inscription`.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum InscriptionInput {
    /// Bare inscription ID or signum string.
    Text(String),
    /// Object carrying `{ "id_or_signum": "..." }`.
    Obj(InscriptionObj),
}

/// Object form of [`InscriptionInput`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InscriptionObj {
    /// Stable inscription ID, signum, Rundata signum, or alternate signum.
    pub id_or_signum: String,
}

/// JSON request payload for `name` / `build_name`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameInput {
    /// First name element lemma or entry ID.
    pub first: String,
    /// Second name element lemma or entry ID.
    pub second: String,
    /// Whether to build the feminine form.
    #[serde(default)]
    pub female: bool,
    /// Optional language code filter.
    #[serde(default)]
    pub language: Option<String>,
    /// Optional script pairing ID.
    #[serde(default)]
    pub pairing: Option<String>,
}

/// JSON request payload for `name_elements`.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameElementsInput {
    /// Optional language code filter.
    #[serde(default)]
    pub language: Option<String>,
}

/// JSON request payload for `metre`.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetreInput {
    /// Optional language code (`gem-pro` or `non`).
    #[serde(default)]
    pub language: Option<String>,
    /// Optional single metre ID to check.
    #[serde(default)]
    pub metre: Option<String>,
    /// Plain text input with optional newline or ` / ` line breaks.
    #[serde(default)]
    pub text: Option<String>,
    /// Ordered word forms with optional entry IDs, stress marks, and line breaks.
    #[serde(default)]
    pub words: Option<Vec<MetreWordInput>>,
    /// Released inscription ID or signum.
    #[serde(default)]
    pub inscription: Option<String>,
    /// Optional section label when checking an inscription.
    #[serde(default)]
    pub section: Option<String>,
}

/// Returns engine versions, loaded packs, licences, attribution, and warnings as a JSON envelope.
pub fn info(core: &Core) -> String {
    envelope_ok("info", &core.info())
}

/// Lists all scripts in the loaded Alphabet rule pack as a JSON envelope.
pub fn scripts(core: &Core) -> String {
    envelope_ok("scripts", &core.scripts())
}

/// Lists all language-to-script pairings in the loaded Alphabet rule pack as a JSON envelope.
pub fn pairings(core: &Core) -> String {
    envelope_ok("pairings", &core.pairings())
}

/// Lists pairings alongside phonology, orthography, and transliteration profiles as a JSON envelope.
pub fn profiles(core: &Core) -> String {
    envelope_ok("profiles", &core.profiles())
}

/// Lists summary metadata for every inscription in the loaded inscriptions pack as a JSON envelope.
pub fn inscriptions(core: &Core) -> String {
    match core.inscriptions() {
        Ok(res) => envelope_ok("inscriptions", &res),
        Err(err) => envelope_err("inscriptions", &err),
    }
}

/// Executes `search` from a JSON request string and returns a JSON envelope.
pub fn search(core: &Core, request_json: &str) -> String {
    run_json("search", request_json, |input: SearchInput| {
        core.search(&SearchRequest {
            query: input.query,
            language: input.language,
            mode: input.mode,
            limit: input.limit,
            typos: input.typos,
            attested_only: input.attested_only,
        })
    })
}

/// Executes `entry` with full inscription context from a JSON request string and returns a JSON envelope.
pub fn entry(core: &Core, request_json: &str) -> String {
    run_json("entry", request_json, |input: EntryInput| {
        core.entry_full(&EntryRequest {
            id_or_lemma: input.id_or_lemma,
            language: input.language,
            with_runes: input.with_runes,
        })
    })
}

/// Executes `etymology` from a JSON request string and returns a JSON envelope.
pub fn etymology(core: &Core, request_json: &str) -> String {
    run_json("etymology", request_json, |input: EtymologyInput| {
        core.etymology(&input.id, input.max_depth)
    })
}

/// Executes `descendants` from a JSON request string and returns a JSON envelope.
pub fn descendants(core: &Core, request_json: &str) -> String {
    run_json("descendants", request_json, |input: DescendantsInput| {
        let id = match input {
            DescendantsInput::Id(id) => id,
            DescendantsInput::Obj(obj) => obj.id,
        };
        core.descendants(&id)
    })
}

/// Returns the map from Wiktionary language codes to full English display names as a JSON envelope.
pub fn language_names() -> String {
    envelope_ok("language_names", crate::descendants::language_names())
}

/// Executes `paradigm` / `forms` from a JSON request string and returns a JSON envelope.
pub fn paradigm(core: &Core, request_json: &str) -> String {
    run_json("forms", request_json, |input: ParadigmInput| {
        let id = match input {
            ParadigmInput::Id(id) => id,
            ParadigmInput::Obj(obj) => obj.id,
        };
        core.paradigm(&id)
    })
}

/// Executes `analyse` from a JSON request string and returns a JSON envelope.
pub fn analyse(core: &Core, request_json: &str) -> String {
    run_json("analyse", request_json, |input: AnalyseInput| {
        core.analyse(&AnalyseRequest {
            form: input.form,
            language: input.language,
        })
    })
}

/// Executes `write` from a JSON request string and returns a JSON envelope.
pub fn write(core: &Core, request_json: &str) -> String {
    run_json("write", request_json, |input: WriteInput| {
        core.write(&WriteRequest {
            text_or_id: input.text_or_id,
            slot: input.slot,
            pairing: input.pairing,
            separator: input.separator,
            direction: input.direction,
            max_alternatives: input.max_alternatives,
            trace: input.trace,
            bindrunes: input.bindrunes,
        })
    })
}

/// Executes `read` from a JSON request string and returns a JSON envelope.
pub fn read(core: &Core, request_json: &str) -> String {
    run_json("read", request_json, |input: ReadInput| {
        core.read(&ReadRequest {
            runes: input.runes,
            pairing: input.pairing,
            max_candidates: input.max_candidates,
        })
    })
}

/// Executes `transliterate` / `translit` from a JSON request string and returns a JSON envelope.
pub fn transliterate(core: &Core, request_json: &str) -> String {
    run_json("translit", request_json, |input: TranslitInput| {
        core.transliterate(&TranslitRequest {
            text: input.text,
            script: input.script,
            reverse: input.reverse,
        })
    })
}

/// Executes `compare` from a JSON request string and returns a JSON envelope.
pub fn compare(core: &Core, request_json: &str) -> String {
    run_json("compare", request_json, |input: CompareInput| {
        core.compare(&CompareRequest {
            words: input.words,
            language: input.language,
        })
    })
}

/// Executes `alliterate` from a JSON request string and returns a JSON envelope.
pub fn alliterate(core: &Core, request_json: &str) -> String {
    run_json("alliterate", request_json, |input: AlliterateInput| {
        core.alliterate(&AlliterateRequest {
            word: input.word,
            language: input.language,
            pos: input.pos,
            limit: input.limit,
            prefix_skip: input.prefix_skip,
            same_vowel: input.same_vowel,
            norse: input.norse,
            same_root: input.same_root,
        })
    })
}

/// Executes `rhyme` from a JSON request string and returns a JSON envelope.
pub fn rhyme(core: &Core, request_json: &str) -> String {
    run_json("rhyme", request_json, |input: RhymeInput| {
        core.rhyme(&RhymeRequest {
            word: input.word,
            language: input.language,
            pos: input.pos,
            limit: input.limit,
            prefix_skip: input.prefix_skip,
            half: input.half,
            loose: input.loose,
            same_root: input.same_root,
        })
    })
}

/// Executes `attests` / `attestations` with full inscription context and returns a JSON envelope.
pub fn attests(core: &Core, request_json: &str) -> String {
    run_json("attests", request_json, |input: AttestsInput| match input {
        AttestsInput::Text(s) => core.attests_full(&s, None),
        AttestsInput::Obj(obj) => core.attests_full_query(
            &obj.id_or_lemma,
            obj.language.as_deref(),
            &crate::types::AttestsQuery {
                country: obj.country,
                region: obj.region,
                period: obj.period,
                limit: obj.limit,
                offset: obj.offset,
            },
        ),
    })
}

/// Executes `inscription` with exact UTF-8 byte spans and returns a JSON envelope.
pub fn inscription(core: &Core, request_json: &str) -> String {
    run_json("inscription", request_json, |input: InscriptionInput| {
        let id_or_signum = match input {
            InscriptionInput::Text(s) => s,
            InscriptionInput::Obj(obj) => obj.id_or_signum,
        };
        core.inscription_full(&id_or_signum)
    })
}

/// Executes `name` / `build_name` from a JSON request string and returns a JSON envelope.
pub fn build_name(core: &Core, request_json: &str) -> String {
    run_json("name", request_json, |input: NameInput| {
        core.build_name(&NameRequest {
            first: input.first,
            second: input.second,
            female: input.female,
            language: input.language,
            pairing: input.pairing,
        })
    })
}

/// Executes `name_elements` from a JSON request string and returns a JSON envelope.
pub fn name_elements(core: &Core, request_json: &str) -> String {
    let trimmed = request_json.trim();
    let json = if trimmed.is_empty() { "{}" } else { trimmed };
    run_json("name_elements", json, |input: NameElementsInput| {
        core.name_elements(input.language.as_deref())
    })
}

/// Executes `metre` from a JSON request string and returns a JSON envelope.
pub fn metre(core: &Core, request_json: &str) -> String {
    run_json("metre", request_json, |input: MetreInput| {
        core.metre(&MetreRequest {
            language: input.language,
            metre: input.metre,
            text: input.text,
            words: input.words,
            inscription: input.inscription,
            section: input.section,
        })
    })
}

/// Returns the attested bindrune combination list for a script as a JSON envelope.
/// Accepts either a JSON string (`"medieval-runes"`) or `{"script": "medieval-runes"}`.
pub fn bindrunes(core: &Core, request_json: &str) -> String {
    let trimmed = request_json.trim();
    let script = if trimmed.starts_with('"') {
        trimmed
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .filter(|s| !s.contains(['"', '\\']))
            .map(str::to_owned)
    } else {
        crate::rune_lore_ops::parse_req_str(trimmed, "script")
    };
    let Some(script) = script else {
        return envelope_err(
            "bindrunes",
            &WurdaError::invalid_input(Some("script"), "missing 'script'"),
        );
    };
    wrap_raw_json(
        "bindrunes",
        crate::bindrunes::bindrunes_json(&core.inner_ref().alphabet, &script),
    )
}

/// Lists all poetic metres in the loaded prosody rule pack as a JSON envelope.
pub fn metres(core: &Core) -> String {
    envelope_ok("metres", &core.metres())
}

/// Looks up one rune across alphabets as a JSON envelope.
pub fn rune(core: &Core, request_json: &str) -> String {
    let Some(query) = crate::rune_lore_ops::parse_req_str(request_json, "query") else {
        return envelope_err(
            "rune",
            &WurdaError::invalid_input(Some("query"), "missing 'query'"),
        );
    };
    let req = crate::rune_lore_ops::RuneRequest {
        query,
        script: crate::rune_lore_ops::parse_req_str(request_json, "script"),
    };
    wrap_raw_json("rune", core.rune_json(&req))
}

/// Lists or returns one rune poem as a JSON envelope.
pub fn poem(core: &Core, request_json: &str) -> String {
    let req = crate::rune_lore_ops::PoemRequest {
        id: crate::rune_lore_ops::parse_req_str(request_json, "id"),
    };
    wrap_raw_json("poem", core.poem_json(&req))
}

/// Returns kennings (and optionally descriptions) for a rune as a JSON envelope.
pub fn kennings(core: &Core, request_json: &str) -> String {
    let Some(query) = crate::rune_lore_ops::parse_req_str(request_json, "query") else {
        return envelope_err(
            "kennings",
            &WurdaError::invalid_input(Some("query"), "missing 'query'"),
        );
    };
    let req = crate::rune_lore_ops::KenningsRequest {
        query,
        script: crate::rune_lore_ops::parse_req_str(request_json, "script"),
        all: crate::rune_lore_ops::parse_req_bool(request_json, "all"),
    };
    wrap_raw_json("kennings", core.kennings_json(&req))
}

fn wrap_envelope(command: &str, ok: bool, result_json: &str, error_json: &str) -> String {
    let cmd_json = serde_json::to_string(command).unwrap_or_else(|_| "\"\"".to_owned());
    let mut out = String::with_capacity(result_json.len() + error_json.len() + cmd_json.len() + 64);
    out.push_str("{\"format\":1,\"wurda\":\"");
    out.push_str(crate::version());
    out.push_str("\",\"command\":");
    out.push_str(&cmd_json);
    out.push_str(if ok {
        ",\"ok\":true,\"result\":"
    } else {
        ",\"ok\":false,\"result\":"
    });
    out.push_str(result_json);
    out.push_str(",\"error\":");
    out.push_str(error_json);
    out.push('}');
    out
}

fn wrap_raw_json(command: &str, res: Result<String, WurdaError>) -> String {
    match res {
        Ok(result_json) => wrap_envelope(command, true, &result_json, "null"),
        Err(err) => envelope_err(command, &err),
    }
}

/// Executes a named `Core` operation from a JSON request string and returns the
/// canonical CLI `--json` envelope string. Never panics on invalid input or unknown ops.
pub fn call(core: &Core, op: &str, request_json: &str) -> String {
    match op {
        "info" => info(core),
        "scripts" => scripts(core),
        "pairings" => pairings(core),
        "profiles" => profiles(core),
        "inscriptions" => inscriptions(core),
        "search" => search(core, request_json),
        "entry" => entry(core, request_json),
        "etymology" => etymology(core, request_json),
        "descendants" => descendants(core, request_json),
        "language_names" => language_names(),
        "paradigm" | "forms" => paradigm(core, request_json),
        "analyse" => analyse(core, request_json),
        "write" => write(core, request_json),
        "read" => read(core, request_json),
        "transliterate" | "translit" => transliterate(core, request_json),
        "alliterate" => alliterate(core, request_json),
        "rhyme" => rhyme(core, request_json),
        "compare" => compare(core, request_json),
        "attests" | "attestations" => attests(core, request_json),
        "inscription" => inscription(core, request_json),
        "name" | "build_name" => build_name(core, request_json),
        "name_elements" => name_elements(core, request_json),
        "metre" => metre(core, request_json),
        "metres" => metres(core),
        "bindrunes" => bindrunes(core, request_json),
        "rune" => rune(core, request_json),
        "poem" => poem(core, request_json),
        "kennings" => kennings(core, request_json),
        _ => envelope_err(
            "wurda",
            &WurdaError::new(
                ErrorCode::InvalidInput,
                format!("unknown operation '{op}'"),
                ErrorDetails {
                    field: Some("op".to_owned()),
                    ..ErrorDetails::default()
                },
            ),
        ),
    }
}

/// Serializes a successful operation payload into a canonical JSON envelope string.
pub fn envelope_ok<T: Serialize>(command: &str, result: &T) -> String {
    match serde_json::to_string(result) {
        Ok(json) => wrap_envelope(command, true, &json, "null"),
        Err(_) => "{\"format\":1,\"ok\":false}".to_owned(),
    }
}

/// Serializes an error payload into a canonical JSON envelope string.
pub fn envelope_err(command: &str, err: &WurdaError) -> String {
    match serde_json::to_string(err) {
        Ok(json) => wrap_envelope(command, false, "null", &json),
        Err(_) => "{\"format\":1,\"ok\":false}".to_owned(),
    }
}

fn invalid_request_err(command: &str, err: serde_json::Error) -> String {
    let wurda_err = WurdaError::new(
        ErrorCode::InvalidInput,
        format!("invalid request: {err}"),
        ErrorDetails::default(),
    );
    envelope_err(command, &wurda_err)
}

fn run_json<I, O, F>(command: &str, request_json: &str, op: F) -> String
where
    I: DeserializeOwned,
    O: Serialize,
    F: FnOnce(I) -> Result<O, WurdaError>,
{
    let input = match serde_json::from_str::<I>(request_json) {
        Ok(parsed) => parsed,
        Err(err) => return invalid_request_err(command, err),
    };
    match op(input) {
        Ok(res) => envelope_ok(command, &res),
        Err(err) => envelope_err(command, &err),
    }
}

#[cfg(test)]
mod tests {
    use super::call;
    use crate::core::Core;
    use crate::types::CoreConfig;

    #[test]
    fn call_dispatches_name_and_unknown_ops_as_envelopes() {
        let core = Core::open(CoreConfig::new(vec![])).expect("open packless core");

        let elements: serde_json::Value =
            serde_json::from_str(&call(&core, "name_elements", "")).expect("parse envelope");
        assert_eq!(elements["command"], "name_elements");
        assert_eq!(elements["ok"], false);
        assert_eq!(elements["error"]["code"], "unknown_language");

        let name: serde_json::Value = serde_json::from_str(&call(
            &core,
            "build_name",
            r#"{"first":"hlewaz","second":"gastiz"}"#,
        ))
        .expect("parse envelope");
        assert_eq!(name["command"], "name");
        assert_eq!(name["ok"], false);
        assert_eq!(name["error"]["code"], "unknown_language");

        let unknown: serde_json::Value =
            serde_json::from_str(&call(&core, "does_not_exist", "{}")).expect("parse envelope");
        assert_eq!(unknown["command"], "wurda");
        assert_eq!(unknown["ok"], false);
        assert_eq!(unknown["error"]["code"], "invalid_input");

        let lang_names: serde_json::Value =
            serde_json::from_str(&call(&core, "language_names", "{}")).expect("parse envelope");
        assert_eq!(lang_names["command"], "language_names");
        assert_eq!(lang_names["ok"], true);
        assert_eq!(lang_names["result"]["gmq-pro"], "Proto-Norse");

        let desc: serde_json::Value =
            serde_json::from_str(&call(&core, "descendants", r#"{"id":"gem-pro/hurna-1"}"#))
                .expect("parse envelope");
        assert_eq!(desc["command"], "descendants");
        assert_eq!(desc["ok"], false);
        assert_eq!(desc["error"]["code"], "not_found");
    }
}
