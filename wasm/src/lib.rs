//! WebAssembly bindings wrapping `wurda::Core` and release verification.

use std::sync::Arc;

use js_sys::{JSON, Uint8Array};
use wasm_bindgen::prelude::*;
use wurda::{
    Core, CoreConfig, ErrorCode, ErrorDetails, NameRequest, WurdaError,
    bindings::{self, envelope_err, envelope_ok},
    verify_pack_signature, verify_release_pack,
};

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &'static str = r#"
import type {
  AlliterateRequest,
  AlliterateResult,
  AnalyseRequest,
  AnalyseResult,
  AttestsResult,
  BindrunesRequest,
  BindrunesResult,
  CompareRequest,
  CompareResult,
  DescendantsResult,
  EntryRequest,
  EntryResult,
  Envelope,
  EtymologyRequest,
  EtymologyResult,
  InfoResult,
  InscriptionResult,
  InscriptionsListResult,
  KenningsRequest,
  KenningsResult,
  LanguageNamesResult,
  MetreListResult,
  MetreRequest,
  MetreResult,
  NameElementsResult,
  NameResult,
  PairingSummary,
  ParadigmRequest,
  ParadigmResult,
  PoemRequest,
  PoemResult,
  ProfilesResult,
  ReadRequest,
  ReadResult,
  RhymeRequest,
  RhymeResult,
  RuneRequest,
  RuneResult,
  ScriptSummary,
  SearchRequest,
  SearchResult,
  TranslitRequest,
  TranslitResult,
  VerifyPackResult,
  VerifyReleaseResult,
  WriteRequest,
  WriteResult,
} from "./types.js";
export type * from "./types.js";
"#;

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
        open_core_multi(packs, vec![inscriptions_pack])
    }

    /// Opens a `Wurda` instance with one or more lexicon packs and zero or more inscriptions
    /// packs (`WURDAIP\0`), with verification enabled.
    #[wasm_bindgen(js_name = "withInscriptionsPacks")]
    pub fn with_inscriptions_packs(
        packs: Vec<Uint8Array>,
        inscriptions_packs: Vec<Uint8Array>,
    ) -> Result<Wurda, JsValue> {
        open_core_multi(packs, inscriptions_packs)
    }

    /// Returns engine versions, loaded packs, licences, attribution, and warnings.
    #[wasm_bindgen(unchecked_return_type = "Envelope<InfoResult, \"info\">")]
    pub fn info(&self) -> Result<JsValue, JsValue> {
        JSON::parse(&bindings::info(&self.core))
    }

    /// Lists all scripts in the loaded Alphabet rule pack.
    #[wasm_bindgen(unchecked_return_type = "Envelope<ScriptSummary[], \"scripts\">")]
    pub fn scripts(&self) -> Result<JsValue, JsValue> {
        JSON::parse(&bindings::scripts(&self.core))
    }

    /// Lists all language-to-script pairings in the loaded Alphabet rule pack.
    #[wasm_bindgen(unchecked_return_type = "Envelope<PairingSummary[], \"pairings\">")]
    pub fn pairings(&self) -> Result<JsValue, JsValue> {
        JSON::parse(&bindings::pairings(&self.core))
    }

    /// Lists pairings alongside phonology, orthography, and transliteration profiles.
    #[wasm_bindgen(unchecked_return_type = "Envelope<ProfilesResult, \"profiles\">")]
    pub fn profiles(&self) -> Result<JsValue, JsValue> {
        JSON::parse(&bindings::profiles(&self.core))
    }

    /// Searches headwords, inflected forms, and English glosses.
    #[wasm_bindgen(unchecked_return_type = "Envelope<SearchResult, \"search\">")]
    pub fn search(
        &self,
        #[wasm_bindgen(unchecked_param_type = "SearchRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "search", req, bindings::search)
    }

    /// Looks up an entry by stable ID or headword lemma.
    #[wasm_bindgen(unchecked_return_type = "Envelope<EntryResult, \"entry\">")]
    pub fn entry(
        &self,
        #[wasm_bindgen(unchecked_param_type = "EntryRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "entry", req, bindings::entry)
    }

    /// Walks bounded etymology, cognate, and descendant links from an entry ID.
    #[wasm_bindgen(unchecked_return_type = "Envelope<EtymologyResult, \"etymology\">")]
    pub fn etymology(
        &self,
        #[wasm_bindgen(unchecked_param_type = "EtymologyRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "etymology", req, bindings::etymology)
    }

    /// Returns the merged descendant tree, full language names, and counts for an entry ID.
    #[wasm_bindgen(unchecked_return_type = "Envelope<DescendantsResult, \"descendants\">")]
    pub fn descendants(
        &self,
        #[wasm_bindgen(unchecked_param_type = "DescendantsRequest | string")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "descendants", req, bindings::descendants)
    }

    /// Returns the map from Wiktionary language codes to full English display names.
    #[wasm_bindgen(
        js_name = "languageNames",
        unchecked_return_type = "Envelope<LanguageNamesResult, \"language_names\">"
    )]
    pub fn language_names(&self) -> Result<JsValue, JsValue> {
        JSON::parse(&bindings::language_names())
    }

    /// Returns stored paradigm forms in slot order for an entry ID.
    #[wasm_bindgen(unchecked_return_type = "Envelope<ParadigmResult, \"forms\">")]
    pub fn paradigm(
        &self,
        #[wasm_bindgen(unchecked_param_type = "ParadigmRequest | string")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "forms", req, bindings::paradigm)
    }

    /// Analyses an inflected form using the pack form index first, then Morphology.
    #[wasm_bindgen(unchecked_return_type = "Envelope<AnalyseResult, \"analyse\">")]
    pub fn analyse(
        &self,
        #[wasm_bindgen(unchecked_param_type = "AnalyseRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "analyse", req, bindings::analyse)
    }

    /// Renders text or a lexicon entry ID into runes with alternatives and trace.
    #[wasm_bindgen(unchecked_return_type = "Envelope<WriteResult, \"write\">")]
    pub fn write(
        &self,
        #[wasm_bindgen(unchecked_param_type = "WriteRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "write", req, bindings::write)
    }

    /// Reads runes into transliteration and ranked candidate readings.
    #[wasm_bindgen(unchecked_return_type = "Envelope<ReadResult, \"read\">")]
    pub fn read(
        &self,
        #[wasm_bindgen(unchecked_param_type = "ReadRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "read", req, bindings::read)
    }

    /// Transliterates between runes and Latin script notation.
    #[wasm_bindgen(unchecked_return_type = "Envelope<TranslitResult, \"translit\">")]
    pub fn transliterate(
        &self,
        #[wasm_bindgen(unchecked_param_type = "TranslitRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "translit", req, bindings::transliterate)
    }

    /// Finds lexicon lemmas that alliterate with the query word.
    #[wasm_bindgen(unchecked_return_type = "Envelope<AlliterateResult, \"alliterate\">")]
    pub fn alliterate(
        &self,
        #[wasm_bindgen(unchecked_param_type = "AlliterateRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "alliterate", req, bindings::alliterate)
    }

    /// Returns accepted attesting inscriptions for an entry ID or headword lemma, with optional filters and pagination.
    #[wasm_bindgen(unchecked_return_type = "Envelope<AttestsResult, \"attests\">")]
    pub fn attestations(
        &self,
        #[wasm_bindgen(unchecked_param_type = "AttestsRequest | string")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "attests", req, bindings::attests)
    }

    /// Returns full details for an inscription by stable ID, signum, Rundata signum, or alternate signum.
    #[wasm_bindgen(unchecked_return_type = "Envelope<InscriptionResult, \"inscription\">")]
    pub fn inscription(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] id_or_signum: &str,
    ) -> Result<JsValue, JsValue> {
        match self.core.inscription_full(id_or_signum) {
            Ok(res) => JSON::parse(&envelope_ok("inscription", &res)),
            Err(err) => JSON::parse(&envelope_err("inscription", &err)),
        }
    }

    /// Lists summary metadata for every inscription in the loaded inscriptions pack.
    #[wasm_bindgen(unchecked_return_type = "Envelope<InscriptionsListResult, \"inscriptions\">")]
    pub fn inscriptions(&self) -> Result<JsValue, JsValue> {
        JSON::parse(&bindings::inscriptions(&self.core))
    }

    /// Looks up one rune across alphabets.
    #[wasm_bindgen(unchecked_return_type = "Envelope<RuneResult, \"rune\">")]
    pub fn rune(
        &self,
        #[wasm_bindgen(unchecked_param_type = "RuneRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "rune", req, bindings::rune)
    }

    /// Lists or fetches one rune poem.
    #[wasm_bindgen(unchecked_return_type = "Envelope<PoemResult, \"poem\">")]
    pub fn poem(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PoemRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "poem", req, bindings::poem)
    }

    /// Returns kennings (and optionally descriptions) for a rune.
    #[wasm_bindgen(unchecked_return_type = "Envelope<KenningsResult, \"kennings\">")]
    pub fn kennings(
        &self,
        #[wasm_bindgen(unchecked_param_type = "KenningsRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "kennings", req, bindings::kennings)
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
            Ok(res) => JSON::parse(&envelope_ok("name", &res)),
            Err(err) => JSON::parse(&envelope_err("name", &err)),
        }
    }

    /// Lists attested first and second name elements from the loaded lexicon pack.
    #[wasm_bindgen(
        js_name = "nameElements",
        unchecked_return_type = "Envelope<NameElementsResult, \"name_elements\">"
    )]
    pub fn name_elements(&self) -> Result<JsValue, JsValue> {
        match self.core.name_elements(None) {
            Ok(res) => JSON::parse(&envelope_ok("name_elements", &res)),
            Err(err) => JSON::parse(&envelope_err("name_elements", &err)),
        }
    }

    /// Compares 2 to 8 words side by side using lookup, paradigm, runes, attestations, and prosody.
    #[wasm_bindgen(unchecked_return_type = "Envelope<CompareResult, \"compare\">")]
    pub fn compare(
        &self,
        #[wasm_bindgen(unchecked_param_type = "CompareRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "compare", req, bindings::compare)
    }

    /// Finds lexicon lemmas that rhyme with the query word.
    #[wasm_bindgen(unchecked_return_type = "Envelope<RhymeResult, \"rhyme\">")]
    pub fn rhyme(
        &self,
        #[wasm_bindgen(unchecked_param_type = "RhymeRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "rhyme", req, bindings::rhyme)
    }

    /// Checks a verse text, structured word list, or inscription reading against loaded metres.
    #[wasm_bindgen(unchecked_return_type = "Envelope<MetreResult, \"metre\">")]
    pub fn metre(
        &self,
        #[wasm_bindgen(unchecked_param_type = "MetreRequest")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "metre", req, bindings::metre)
    }

    /// Lists all loaded metres and their metadata.
    #[wasm_bindgen(unchecked_return_type = "Envelope<MetreListResult, \"metres\">")]
    pub fn metres(&self) -> Result<JsValue, JsValue> {
        JSON::parse(&bindings::metres(&self.core))
    }

    /// Returns attested bindrune combinations for a script (empty for known scripts without data).
    #[wasm_bindgen(unchecked_return_type = "Envelope<BindrunesResult, \"bindrunes\">")]
    pub fn bindrunes(
        &self,
        #[wasm_bindgen(unchecked_param_type = "BindrunesRequest | string")] req: JsValue,
    ) -> Result<JsValue, JsValue> {
        call_js(&self.core, "bindrunes", req, bindings::bindrunes)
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
        Ok(res) => JSON::parse(&envelope_ok("verify_release", &res)),
        Err(err) => JSON::parse(&envelope_err("verify_release", &err)),
    }
}

/// Verifies a single `.wpk` pack and its detached `.minisig` signature
/// against the built-in Ed25519 release public key.
#[wasm_bindgen(
    js_name = "verifyPack",
    unchecked_return_type = "Envelope<VerifyPackResult, \"verify_pack\">"
)]
pub fn verify_pack(pack: &[u8], pack_sig: &str) -> Result<JsValue, JsValue> {
    match verify_pack_signature(pack, pack_sig) {
        Ok(res) => JSON::parse(&envelope_ok("verify_pack", &res)),
        Err(err) => JSON::parse(&envelope_err("verify_pack", &err)),
    }
}

fn open_core(
    packs: Vec<Uint8Array>,
    inscriptions_pack: Option<Uint8Array>,
) -> Result<Wurda, JsValue> {
    let ins = inscriptions_pack.into_iter().collect();
    open_core_multi(packs, ins)
}

fn open_core_multi(
    packs: Vec<Uint8Array>,
    inscriptions_packs: Vec<Uint8Array>,
) -> Result<Wurda, JsValue> {
    if packs.is_empty() {
        return Err(js_error(
            ErrorCode::InvalidInput,
            "at least one lexicon pack buffer is required",
        ));
    }
    open_with_lore(packs, inscriptions_packs, None)
}

/// Opens a `Wurda` instance from lexicon packs, inscriptions packs, and an optional rune-lore pack.
#[wasm_bindgen(js_name = "openWithLore")]
pub fn open_with_lore(
    packs: Vec<Uint8Array>,
    inscriptions_packs: Vec<Uint8Array>,
    rune_lore_pack: Option<Uint8Array>,
) -> Result<Wurda, JsValue> {
    let mut buffers = Vec::with_capacity(packs.len());
    for buf in packs {
        buffers.push(Arc::from(buf.to_vec()));
    }
    let mut config = CoreConfig::new(buffers);
    if !inscriptions_packs.is_empty() {
        config = config.with_inscriptions_packs(
            inscriptions_packs
                .into_iter()
                .map(|b| Arc::from(b.to_vec()))
                .collect(),
        );
    }
    if let Some(rl) = rune_lore_pack {
        config = config.with_rune_lore_pack(Arc::from(rl.to_vec()));
    }
    let core = Core::open(config).map_err(|err| JsValue::from_str(&envelope_err("open", &err)))?;
    Ok(Wurda { core })
}

fn call_js(
    core: &Core,
    op: &str,
    req: JsValue,
    handler: fn(&Core, &str) -> String,
) -> Result<JsValue, JsValue> {
    let raw = match JSON::stringify(&req).ok().and_then(|s| s.as_string()) {
        Some(raw) => raw,
        None => {
            let err = WurdaError {
                code: ErrorCode::InvalidInput,
                message: "request must be a JSON value".to_owned(),
                details: Box::new(ErrorDetails::default()),
            };
            return JSON::parse(&envelope_err(op, &err));
        }
    };
    JSON::parse(&handler(core, &raw))
}

fn js_error(code: ErrorCode, message: impl Into<String>) -> JsValue {
    let err = WurdaError {
        code,
        message: message.into(),
        details: Box::new(ErrorDetails::default()),
    };
    JsValue::from_str(&err.to_string())
}
