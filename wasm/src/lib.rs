//! WebAssembly bindings wrapping `wurda::Core` and release verification.

use std::sync::Arc;

use js_sys::{JSON, Uint8Array};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;
use wurda::{
    AlliterateRequest, AnalyseRequest, Core, CoreConfig, Direction, EntryRequest, ErrorCode,
    ErrorDetails, JsonEnvelope, NameRequest, Pos, ReadRequest, RhymeRequest, SearchMode,
    SearchRequest, Separator, TranslitRequest, WriteRequest, WurdaError, verify_release_pack,
};

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &'static str = r#"
import type {
  AlliterateRequest,
  AlliterateResult,
  AnalyseRequest,
  AnalyseResult,
  AttestsResult,
  EntryRequest,
  EntryResult,
  Envelope,
  EtymologyRequest,
  EtymologyResult,
  InfoResult,
  InscriptionResult,
  InscriptionsListResult,
  NameElementsResult,
  NameRequest,
  NameResult,
  PairingSummary,
  ParadigmRequest,
  ParadigmResult,
  ProfilesResult,
  ReadRequest,
  ReadResult,
  RhymeRequest,
  RhymeResult,
  ScriptSummary,
  SearchRequest,
  SearchResult,
  TranslitRequest,
  TranslitResult,
  VerifyReleaseResult,
  WriteRequest,
  WriteResult,
} from "./types.js";
export type * from "./types.js";
"#;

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchInput {
    query: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    mode: SearchMode,
    #[serde(default)]
    limit: u16,
    #[serde(default = "default_true")]
    typos: bool,
    #[serde(default)]
    attested_only: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryInput {
    id_or_lemma: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(default = "default_true")]
    with_runes: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EtymologyInput {
    id: String,
    #[serde(default = "default_etymology_depth")]
    max_depth: u8,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ParadigmInput {
    Id(String),
    Obj(ParadigmObj),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ParadigmObj {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnalyseInput {
    form: String,
    #[serde(default)]
    language: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteInput {
    text_or_id: String,
    #[serde(default)]
    pairing: Option<String>,
    #[serde(default)]
    separator: Option<Separator>,
    #[serde(default)]
    direction: Option<Direction>,
    #[serde(default = "default_write_alternatives")]
    max_alternatives: u8,
    #[serde(default = "default_true")]
    trace: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadInput {
    runes: String,
    #[serde(default)]
    pairing: Option<String>,
    #[serde(default)]
    max_candidates: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TranslitInput {
    text: String,
    #[serde(default)]
    script: Option<String>,
    #[serde(default)]
    reverse: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AlliterateInput {
    word: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    pos: Vec<Pos>,
    #[serde(default)]
    limit: u16,
    #[serde(default = "default_true")]
    prefix_skip: bool,
    #[serde(default)]
    same_vowel: bool,
    #[serde(default)]
    norse: bool,
    #[serde(default)]
    same_root: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RhymeInput {
    word: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    pos: Vec<Pos>,
    #[serde(default)]
    limit: u16,
    #[serde(default = "default_true")]
    prefix_skip: bool,
    #[serde(default)]
    half: bool,
    #[serde(default)]
    loose: bool,
    #[serde(default)]
    same_root: bool,
}

/// WebAssembly facade over `wurda::Core`.
#[wasm_bindgen]
pub struct Wurda {
    core: Core,
}

#[wasm_bindgen]
impl Wurda {
    /// Opens a `Wurda` instance from one or more lexicon `.wpk` buffers and an optional
    /// inscriptions `.wpk` buffer (`WURDAIP\0`), with verification enabled.
    #[wasm_bindgen(constructor)]
    pub fn new(
        packs: Vec<Uint8Array>,
        inscriptions_pack: Option<Uint8Array>,
    ) -> Result<Wurda, JsValue> {
        open_core(packs, inscriptions_pack)
    }

    /// Opens a `Wurda` instance with one or more lexicon packs and a required inscriptions pack,
    /// with verification enabled.
    #[wasm_bindgen(js_name = "withInscriptions")]
    pub fn with_inscriptions(
        packs: Vec<Uint8Array>,
        inscriptions_pack: Uint8Array,
    ) -> Result<Wurda, JsValue> {
        open_core(packs, Some(inscriptions_pack))
    }

    /// Returns engine versions, loaded packs, licences, attribution, and warnings.
    #[wasm_bindgen(unchecked_return_type = "Envelope<InfoResult, \"info\">")]
    pub fn info(&self) -> Result<JsValue, JsValue> {
        envelope_ok("info", &self.core.info())
    }

    /// Lists all scripts in the loaded Alphabet rule pack.
    #[wasm_bindgen(unchecked_return_type = "Envelope<ScriptSummary[], \"scripts\">")]
    pub fn scripts(&self) -> Result<JsValue, JsValue> {
        envelope_ok("scripts", &self.core.scripts())
    }

    /// Lists all language-to-script pairings in the loaded Alphabet rule pack.
    #[wasm_bindgen(unchecked_return_type = "Envelope<PairingSummary[], \"pairings\">")]
    pub fn pairings(&self) -> Result<JsValue, JsValue> {
        envelope_ok("pairings", &self.core.pairings())
    }

    /// Lists pairings alongside phonology, orthography, and transliteration profiles.
    #[wasm_bindgen(unchecked_return_type = "Envelope<ProfilesResult, \"profiles\">")]
    pub fn profiles(&self) -> Result<JsValue, JsValue> {
        envelope_ok("profiles", &self.core.profiles())
    }

    /// Searches headwords, inflected forms, and English glosses.
    #[wasm_bindgen(unchecked_return_type = "Envelope<SearchResult, \"search\">")]
    pub fn search(
        &self,
        #[wasm_bindgen(unchecked_param_type = "SearchRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("search", req, |input: SearchInput| {
            self.core.search(&SearchRequest {
                query: input.query,
                language: input.language,
                mode: input.mode,
                limit: input.limit,
                typos: input.typos,
                attested_only: input.attested_only,
            })
        })
    }

    /// Looks up an entry by stable ID or headword lemma.
    #[wasm_bindgen(unchecked_return_type = "Envelope<EntryResult, \"entry\">")]
    pub fn entry(
        &self,
        #[wasm_bindgen(unchecked_param_type = "EntryRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("entry", req, |input: EntryInput| {
            self.core.entry_full(&EntryRequest {
                id_or_lemma: input.id_or_lemma,
                language: input.language,
                with_runes: input.with_runes,
            })
        })
    }

    /// Walks bounded etymology, cognate, and descendant links from an entry ID.
    #[wasm_bindgen(unchecked_return_type = "Envelope<EtymologyResult, \"etymology\">")]
    pub fn etymology(
        &self,
        #[wasm_bindgen(unchecked_param_type = "EtymologyRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("etymology", req, |input: EtymologyInput| {
            self.core.etymology(&input.id, input.max_depth)
        })
    }

    /// Returns stored paradigm forms in slot order for an entry ID.
    #[wasm_bindgen(unchecked_return_type = "Envelope<ParadigmResult, \"forms\">")]
    pub fn paradigm(
        &self,
        #[wasm_bindgen(unchecked_param_type = "ParadigmRequest | string")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("forms", req, |input: ParadigmInput| {
            let id = match input {
                ParadigmInput::Id(id) => id,
                ParadigmInput::Obj(obj) => obj.id,
            };
            self.core.paradigm(&id)
        })
    }

    /// Analyses an inflected form using the pack form index first, then Morphology.
    #[wasm_bindgen(unchecked_return_type = "Envelope<AnalyseResult, \"analyse\">")]
    pub fn analyse(
        &self,
        #[wasm_bindgen(unchecked_param_type = "AnalyseRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("analyse", req, |input: AnalyseInput| {
            self.core.analyse(&AnalyseRequest {
                form: input.form,
                language: input.language,
            })
        })
    }

    /// Renders text or a lexicon entry ID into runes with alternatives and trace.
    #[wasm_bindgen(unchecked_return_type = "Envelope<WriteResult, \"write\">")]
    pub fn write(
        &self,
        #[wasm_bindgen(unchecked_param_type = "WriteRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("write", req, |input: WriteInput| {
            self.core.write(&WriteRequest {
                text_or_id: input.text_or_id,
                pairing: input.pairing,
                separator: input.separator,
                direction: input.direction,
                max_alternatives: input.max_alternatives,
                trace: input.trace,
            })
        })
    }

    /// Reads runes into transliteration and ranked candidate readings.
    #[wasm_bindgen(unchecked_return_type = "Envelope<ReadResult, \"read\">")]
    pub fn read(
        &self,
        #[wasm_bindgen(unchecked_param_type = "ReadRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("read", req, |input: ReadInput| {
            self.core.read(&ReadRequest {
                runes: input.runes,
                pairing: input.pairing,
                max_candidates: input.max_candidates,
            })
        })
    }

    /// Transliterates between runes and Latin script notation.
    #[wasm_bindgen(unchecked_return_type = "Envelope<TranslitResult, \"translit\">")]
    pub fn transliterate(
        &self,
        #[wasm_bindgen(unchecked_param_type = "TranslitRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("translit", req, |input: TranslitInput| {
            self.core.transliterate(&TranslitRequest {
                text: input.text,
                script: input.script,
                reverse: input.reverse,
            })
        })
    }

    /// Finds lexicon lemmas that alliterate with the query word.
    #[wasm_bindgen(unchecked_return_type = "Envelope<AlliterateResult, \"alliterate\">")]
    pub fn alliterate(
        &self,
        #[wasm_bindgen(unchecked_param_type = "AlliterateRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("alliterate", req, |input: AlliterateInput| {
            self.core.alliterate(&AlliterateRequest {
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

    /// Returns accepted attesting inscriptions for an entry ID or headword lemma.
    #[wasm_bindgen(unchecked_return_type = "Envelope<AttestsResult, \"attests\">")]
    pub fn attestations(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] id_or_lemma: &str,
    ) -> Result<JsValue, JsValue> {
        match self.core.attests_full(id_or_lemma, None) {
            Ok(res) => envelope_ok("attests", &res),
            Err(err) => envelope_err("attests", &err),
        }
    }

    /// Returns full details for an inscription by stable ID, signum, Rundata signum, or alternate signum.
    #[wasm_bindgen(unchecked_return_type = "Envelope<InscriptionResult, \"inscription\">")]
    pub fn inscription(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] id_or_signum: &str,
    ) -> Result<JsValue, JsValue> {
        match self.core.inscription_full(id_or_signum) {
            Ok(res) => envelope_ok("inscription", &res),
            Err(err) => envelope_err("inscription", &err),
        }
    }

    /// Lists summary metadata for every inscription in the loaded inscriptions pack.
    #[wasm_bindgen(unchecked_return_type = "Envelope<InscriptionsListResult, \"inscriptions\">")]
    pub fn inscriptions(&self) -> Result<JsValue, JsValue> {
        match self.core.inscriptions() {
            Ok(res) => envelope_ok("inscriptions", &res),
            Err(err) => envelope_err("inscriptions", &err),
        }
    }

    /// Builds a dithematic Proto-Germanic personal name from two elements.
    #[wasm_bindgen(
        js_name = "buildName",
        unchecked_return_type = "Envelope<NameResult, \"name\">"
    )]
    pub fn build_name(
        &self,
        first: &str,
        second: &str,
        female: Option<bool>,
    ) -> Result<JsValue, JsValue> {
        let req = NameRequest {
            first: first.to_owned(),
            second: second.to_owned(),
            female: female.unwrap_or(false),
            language: None,
            pairing: None,
        };
        match self.core.build_name(&req) {
            Ok(res) => envelope_ok("name", &res),
            Err(err) => envelope_err("name", &err),
        }
    }

    /// Lists attested first and second name elements from the loaded lexicon pack.
    #[wasm_bindgen(
        js_name = "nameElements",
        unchecked_return_type = "Envelope<NameElementsResult, \"name_elements\">"
    )]
    pub fn name_elements(&self) -> Result<JsValue, JsValue> {
        match self.core.name_elements(None) {
            Ok(res) => envelope_ok("name_elements", &res),
            Err(err) => envelope_err("name_elements", &err),
        }
    }

    /// Finds lexicon lemmas that rhyme with the query word.
    #[wasm_bindgen(unchecked_return_type = "Envelope<RhymeResult, \"rhyme\">")]
    pub fn rhyme(
        &self,
        #[wasm_bindgen(unchecked_param_type = "RhymeRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        run_json("rhyme", req, |input: RhymeInput| {
            self.core.rhyme(&RhymeRequest {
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
}

/// Verifies a release manifest, its `.minisig`, a `.wpk` pack, and its `.minisig`
/// against the built-in Ed25519 release public key.
#[wasm_bindgen(
    js_name = "verifyRelease",
    unchecked_return_type = "Envelope<VerifyReleaseResult, \"verify_release\">"
)]
pub fn verify_release(
    manifest: &[u8],
    manifest_sig: &str,
    pack: &[u8],
    pack_sig: &str,
) -> Result<JsValue, JsValue> {
    match verify_release_pack(manifest, manifest_sig, pack, pack_sig) {
        Ok(res) => envelope_ok("verify_release", &res),
        Err(err) => envelope_err("verify_release", &err),
    }
}

fn open_core(
    packs: Vec<Uint8Array>,
    inscriptions_pack: Option<Uint8Array>,
) -> Result<Wurda, JsValue> {
    if packs.is_empty() {
        return Err(js_error(
            ErrorCode::InvalidInput,
            "at least one lexicon pack buffer is required",
        ));
    }
    let mut buffers = Vec::with_capacity(packs.len());
    for buf in packs {
        buffers.push(Arc::from(buf.to_vec()));
    }
    let mut config = CoreConfig::new(buffers);
    if let Some(ins_buf) = inscriptions_pack {
        config = config.with_inscriptions_pack(Arc::from(ins_buf.to_vec()));
    }
    let core = Core::open(config).map_err(|err| {
        serde_json::to_string(&JsonEnvelope::error("open", &err))
            .map(JsValue::from)
            .unwrap_or_else(|_| JsValue::from_str(&err.message))
    })?;
    Ok(Wurda { core })
}

fn run_json<I, O, F>(command: &str, req: JsValue, op: F) -> Result<JsValue, JsValue>
where
    I: DeserializeOwned,
    O: Serialize,
    F: FnOnce(I) -> Result<O, WurdaError>,
{
    let input = match parse_request::<I>(req) {
        Ok(parsed) => parsed,
        Err(err) => return envelope_err(command, &err),
    };
    match op(input) {
        Ok(res) => envelope_ok(command, &res),
        Err(err) => envelope_err(command, &err),
    }
}

fn parse_request<I: DeserializeOwned>(req: JsValue) -> Result<I, WurdaError> {
    let raw = JSON::stringify(&req)
        .map_err(|_| invalid_input("request could not be serialized to JSON"))?
        .as_string()
        .ok_or_else(|| invalid_input("request must be a JSON value"))?;
    serde_json::from_str(&raw).map_err(|err| invalid_input(format!("invalid request: {err}")))
}

fn envelope_ok<T: Serialize>(command: &str, result: &T) -> Result<JsValue, JsValue> {
    let json = serde_json::to_string(&JsonEnvelope::ok(command, result))
        .map_err(|err| JsValue::from_str(&format!("envelope serialization failed: {err}")))?;
    JSON::parse(&json)
}

fn envelope_err(command: &str, err: &WurdaError) -> Result<JsValue, JsValue> {
    let json = serde_json::to_string(&JsonEnvelope::error(command, err))
        .map_err(|e| JsValue::from_str(&format!("envelope serialization failed: {e}")))?;
    JSON::parse(&json)
}

fn invalid_input(message: impl Into<String>) -> WurdaError {
    WurdaError {
        code: ErrorCode::InvalidInput,
        message: message.into(),
        details: Box::new(ErrorDetails::default()),
    }
}

fn js_error(code: ErrorCode, message: impl Into<String>) -> JsValue {
    let err = WurdaError {
        code,
        message: message.into(),
        details: Box::new(ErrorDetails::default()),
    };
    JsValue::from_str(&err.to_string())
}
