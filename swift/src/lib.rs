//! UniFFI bindings wrapping `wurda::Core` and pack verification for Apple platforms.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use wurda::{
    Core, CoreConfig, ErrorCode, ErrorDetails, WurdaError,
    bindings::{self, envelope_err, envelope_ok},
    verify_pack_signature, verify_release_pack,
};
use wurda_morphology::{
    AnalyseRequest as MorphAnalyseRequest, FirstElement as MorphFirstElement,
    GenerateRequest as MorphGenerateRequest, Morphology, NameRequest as MorphNameRequest, Override,
    PartOfSpeech as MorphPos, PrincipalParts, SecondElement as MorphSecondElement,
    tags::{self, Slot},
};

uniffi::setup_scaffolding!();

/// Error raised when opening a `WurdaCore` fails.
/// The payload is always a canonical `JsonEnvelope` error string.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum WurdaFfiError {
    /// Canonical JSON envelope describing the failure.
    #[error("{envelope_json}")]
    Envelope {
        /// Serialized `JsonEnvelope` error JSON.
        envelope_json: String,
    },
}

/// Thread-safe, immutable handle over `wurda::Core`.
#[derive(uniffi::Object)]
pub struct WurdaCore {
    core: Core,
}

#[uniffi::export]
impl WurdaCore {
    /// Opens a `WurdaCore` from zero or more lexicon `.wpk` buffers and an optional
    /// inscriptions `.wpk` buffer (`WURDAIP\0`).
    ///
    /// Pass an empty `packs` list to open a packless core with built-in rules and tables.
    /// Hash checks are enabled; callers opening packs from untrusted paths should verify
    /// detached `.minisig` signatures first using `verify_pack` or `verify_release`.
    #[uniffi::constructor]
    pub fn open(
        packs: Vec<Vec<u8>>,
        inscriptions_pack: Option<Vec<u8>>,
    ) -> Result<Arc<Self>, WurdaFfiError> {
        let ins = inscriptions_pack.into_iter().collect();
        Self::open_multi(packs, ins)
    }

    /// Opens a `WurdaCore` from zero or more lexicon `.wpk` buffers and zero or more
    /// inscriptions `.wpk` buffers (`WURDAIP\0`).
    #[uniffi::constructor]
    pub fn open_multi(
        packs: Vec<Vec<u8>>,
        inscriptions_packs: Vec<Vec<u8>>,
    ) -> Result<Arc<Self>, WurdaFfiError> {
        Self::open_all(packs, inscriptions_packs, None)
    }

    /// Opens a `WurdaCore` from zero or more lexicon `.wpk` buffers, zero or more
    /// inscriptions `.wpk` buffers (`WURDAIP\0`), and an optional rune-lore `.wpk` buffer
    /// (`WURDARL\0`).
    #[uniffi::constructor]
    pub fn open_all(
        packs: Vec<Vec<u8>>,
        inscriptions_packs: Vec<Vec<u8>>,
        rune_lore_pack: Option<Vec<u8>>,
    ) -> Result<Arc<Self>, WurdaFfiError> {
        let buffers: Vec<Arc<[u8]>> = packs.into_iter().map(Arc::from).collect();
        let ins_buffers: Vec<Arc<[u8]>> = inscriptions_packs.into_iter().map(Arc::from).collect();
        let mut config = CoreConfig::new(buffers);
        if !ins_buffers.is_empty() {
            config = config.with_inscriptions_packs(ins_buffers);
        }
        if let Some(rl) = rune_lore_pack {
            config = config.with_rune_lore_pack(Arc::from(rl));
        }
        let core = Core::open(config).map_err(|err| WurdaFfiError::Envelope {
            envelope_json: envelope_err("open", &err),
        })?;
        Ok(Arc::new(Self { core }))
    }

    /// Invokes any `Core` operation (plus conformance engine operations) with a JSON
    /// request string and returns a canonical JSON envelope string. Invalid input and
    /// unknown operations return error envelopes rather than panicking.
    pub fn call(&self, op: String, request_json: String) -> String {
        match op.as_str() {
            "alphabet.write" => bindings::call(&self.core, "write", &request_json),
            "alphabet.read" => bindings::call(&self.core, "read", &request_json),
            "alphabet.transliterate" => bindings::call(&self.core, "translit", &request_json),
            "morphology.classes"
            | "morphology.generate"
            | "morphology.analyse"
            | "morphology.compound_name" => call_morphology(&op, &request_json),
            _ => bindings::call(&self.core, &op, &request_json),
        }
    }
}

/// Verifies a release manifest, its `.minisig`, a `.wpk` pack, and its `.minisig`
/// against the built-in Ed25519 release public key. Returns a canonical JSON envelope.
#[uniffi::export]
pub fn verify_release(
    manifest: Vec<u8>,
    manifest_sig: String,
    pack: Vec<u8>,
    pack_sig: String,
) -> String {
    match verify_release_pack(&manifest, &manifest_sig, &pack, &pack_sig) {
        Ok(res) => envelope_ok("verify_release", &res),
        Err(err) => envelope_err("verify_release", &err),
    }
}

/// Verifies a single `.wpk` pack and its detached `.minisig` signature against the
/// built-in Ed25519 release public key. Returns a canonical JSON envelope.
#[uniffi::export]
pub fn verify_pack(pack: Vec<u8>, pack_sig: String) -> String {
    match verify_pack_signature(&pack, &pack_sig) {
        Ok(res) => envelope_ok("verify_pack", &res),
        Err(err) => envelope_err("verify_pack", &err),
    }
}

#[derive(Deserialize)]
struct LangArg {
    language: String,
}

#[derive(Deserialize)]
enum MorphOverrideArg {
    Forms { slot: String, forms: Vec<String> },
    Add { slot: String, form: String },
    Defective { slot: String },
}

#[derive(Deserialize)]
struct MorphGenArgs {
    language: String,
    lemma: String,
    class: String,
    #[serde(default)]
    gender: Option<tags::Gender>,
    #[serde(default)]
    stems: Option<PrincipalParts>,
    #[serde(default)]
    overrides: Vec<MorphOverrideArg>,
}

#[derive(Deserialize)]
struct MorphAnalyseArgs {
    language: String,
    form: String,
    #[serde(default)]
    max: u8,
}

#[derive(Deserialize)]
struct MorphNameFirstArg {
    lemma: String,
    pos: MorphPos,
    #[serde(default)]
    class: Option<String>,
    #[serde(default)]
    attested_stem: Option<String>,
}

#[derive(Deserialize)]
struct MorphNameSecondArg {
    lemma: String,
    class: String,
    gender: tags::Gender,
    #[serde(default)]
    attested_female_lemma: Option<String>,
    #[serde(default)]
    attested_female_class: Option<String>,
}

#[derive(Deserialize)]
struct MorphNameArgs {
    language: String,
    first: MorphNameFirstArg,
    second: MorphNameSecondArg,
    #[serde(default)]
    female: bool,
}

fn call_morphology(op: &str, request_json: &str) -> String {
    let morph = Morphology::builtin();
    match op {
        "morphology.classes" => {
            let args: LangArg = match parse_json(op, request_json) {
                Ok(v) => v,
                Err(e) => return envelope_err(op, &e),
            };
            match morph.classes(&args.language) {
                Ok(classes) => envelope_ok(op, &json!({ "classes": classes })),
                Err(e) => envelope_err(op, &WurdaError::from(e)),
            }
        }
        "morphology.generate" => {
            let args: MorphGenArgs = match parse_json(op, request_json) {
                Ok(v) => v,
                Err(e) => return envelope_err(op, &e),
            };
            let overrides = match parse_morph_overrides(args.overrides) {
                Ok(v) => v,
                Err(e) => return envelope_err(op, &e),
            };
            match morph.generate(&MorphGenerateRequest {
                language: &args.language,
                lemma: &args.lemma,
                class: &args.class,
                gender: args.gender,
                stems: args.stems.as_ref(),
                overrides: &overrides,
            }) {
                Ok(p) => envelope_ok(op, &p),
                Err(e) => envelope_err(op, &WurdaError::from(e)),
            }
        }
        "morphology.analyse" => {
            let args: MorphAnalyseArgs = match parse_json(op, request_json) {
                Ok(v) => v,
                Err(e) => return envelope_err(op, &e),
            };
            match morph.analyse(&MorphAnalyseRequest {
                language: &args.language,
                form: &args.form,
                max: args.max,
            }) {
                Ok(hits) => {
                    let items: Vec<Value> = hits
                        .into_iter()
                        .map(|h| {
                            json!({
                                "lemma": h.lemma,
                                "class": h.class,
                                "slot": h.slot.to_string(),
                                "score": h.score,
                                "undone_rules": h.undone_rules,
                            })
                        })
                        .collect();
                    envelope_ok(op, &json!({ "analyses": items }))
                }
                Err(e) => envelope_err(op, &WurdaError::from(e)),
            }
        }
        "morphology.compound_name" => {
            let args: MorphNameArgs = match parse_json(op, request_json) {
                Ok(v) => v,
                Err(e) => return envelope_err(op, &e),
            };
            match morph.compound_name(&MorphNameRequest {
                language: &args.language,
                first: MorphFirstElement {
                    lemma: &args.first.lemma,
                    pos: args.first.pos,
                    class: args.first.class.as_deref(),
                    attested_stem: args.first.attested_stem.as_deref(),
                },
                second: MorphSecondElement {
                    lemma: &args.second.lemma,
                    class: &args.second.class,
                    gender: args.second.gender,
                    attested_female_lemma: args.second.attested_female_lemma.as_deref(),
                    attested_female_class: args.second.attested_female_class.as_deref(),
                },
                female: args.female,
            }) {
                Ok(res) => envelope_ok(op, &res),
                Err(e) => envelope_err(op, &WurdaError::from(e)),
            }
        }
        _ => envelope_err(
            op,
            &WurdaError {
                code: ErrorCode::InvalidInput,
                message: format!("unknown operation '{op}'"),
                details: Box::new(ErrorDetails::default()),
            },
        ),
    }
}

fn parse_json<T: serde::de::DeserializeOwned>(op: &str, raw: &str) -> Result<T, WurdaError> {
    serde_json::from_str(raw).map_err(|err| WurdaError {
        code: ErrorCode::InvalidInput,
        message: format!("invalid request for '{op}': {err}"),
        details: Box::new(ErrorDetails::default()),
    })
}

fn parse_morph_overrides(items: Vec<MorphOverrideArg>) -> Result<Vec<Override>, WurdaError> {
    items
        .into_iter()
        .map(|item| match item {
            MorphOverrideArg::Forms { slot, forms } => Ok(Override::Forms {
                slot: parse_slot(&slot)?,
                forms,
            }),
            MorphOverrideArg::Add { slot, form } => Ok(Override::Add {
                slot: parse_slot(&slot)?,
                form,
            }),
            MorphOverrideArg::Defective { slot } => Ok(Override::Defective {
                slot: parse_slot(&slot)?,
            }),
        })
        .collect()
}

fn parse_slot(raw: &str) -> Result<Slot, WurdaError> {
    Slot::parse(raw).map_err(|err| WurdaError {
        code: ErrorCode::InvalidInput,
        message: format!("invalid slot '{raw}': {err}"),
        details: Box::new(ErrorDetails::default()),
    })
}
