//! Unified typed error set and engine error conversions.

use std::fmt;

use serde::{Deserialize, Serialize};
use wurda_alphabet::AlphabetError;
use wurda_lexicon::PackError;
use wurda_morphology::MorphError;
use wurda_prosody::ProsodyError;

/// Stable machine-readable SDK error codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ErrorCode {
    /// A request field is empty or malformed.
    InvalidInput,
    /// An input limit was exceeded before engine work.
    InputTooLong,
    /// No entry exists for the requested ID or lemma.
    NotFound,
    /// Entry ID was retired with no redirect.
    Retired,
    /// No lexicon pack or morphology table exists for the language.
    UnknownLanguage,
    /// Pairing ID was not found in the loaded rule pack.
    UnknownPairing,
    /// Script ID was not found in the loaded rule pack.
    UnknownScript,
    /// Input character could not be segmented by phonology rules.
    UnmappedInput,
    /// Sound remained unmapped by orthography rules.
    UnmappedSound,
    /// Character is not valid in the target script.
    UnknownCharacter,
    /// Lemma does not match the inflection class ending.
    LemmaClassMismatch,
    /// Principal-part stems are missing for the inflection class.
    MissingStems,
    /// Lexicon pack failed to open or verify.
    Pack,
    /// Alphabet rule pack failed to load.
    RulePack,
    /// Morphology table pack failed to load.
    TablePack,
    /// Two lexicon packs declared the same language.
    DuplicateLanguage,
    /// Operation arrives in a later milestone.
    NotAvailable,
    /// Pack or manifest signature verification failed (MS3).
    Signature,
    /// Release manifest failed parsing or validation (MS3).
    Manifest,
    /// Pack or manifest version is incompatible with the SDK (MS3).
    Incompatible,
    /// Checksum or SHA-256 hash verification failed.
    PackHash,
    /// Authoring pack build or extract operation failed.
    BuildFailed,
    /// Authoring schema or cross-reference validation failed.
    ValidationFailed,
}

impl ErrorCode {
    /// Returns the stable snake_case code string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_input",
            Self::InputTooLong => "input_too_long",
            Self::NotFound => "not_found",
            Self::Retired => "retired",
            Self::UnknownLanguage => "unknown_language",
            Self::UnknownPairing => "unknown_pairing",
            Self::UnknownScript => "unknown_script",
            Self::UnmappedInput => "unmapped_input",
            Self::UnmappedSound => "unmapped_sound",
            Self::UnknownCharacter => "unknown_character",
            Self::LemmaClassMismatch => "lemma_class_mismatch",
            Self::MissingStems => "missing_stems",
            Self::Pack => "pack",
            Self::RulePack => "rule_pack",
            Self::TablePack => "table_pack",
            Self::DuplicateLanguage => "duplicate_language",
            Self::NotAvailable => "not_available",
            Self::Signature => "signature",
            Self::Manifest => "manifest",
            Self::Incompatible => "incompatible",
            Self::PackHash => "pack_hash",
            Self::BuildFailed => "build_failed",
            Self::ValidationFailed => "validation_failed",
        }
    }
}

/// Byte offset range inside caller-supplied input text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ErrorSpan {
    /// Inclusive start byte offset.
    pub start: usize,
    /// Exclusive end byte offset.
    pub end: usize,
}

/// Structured error metadata serialized canonically with explicit nulls.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ErrorDetails {
    /// Underlying pack error code (`pack_magic`, `pack_major`, `pack_hash`, and so on).
    pub pack_code: Option<String>,
    /// Offending request field name.
    pub field: Option<String>,
    /// Configured upper limit when `input_too_long` triggers.
    pub limit: Option<usize>,
    /// Identifier involved in the error (entry, language, pairing, or script).
    pub id: Option<String>,
    /// Offending input character.
    pub character: Option<String>,
    /// Unmapped sound identifier.
    pub sound: Option<String>,
    /// Profile identifier involved in the error.
    pub profile: Option<String>,
    /// Byte span in caller input.
    pub span: Option<ErrorSpan>,
    /// Candidate entry IDs when a lookup is ambiguous.
    pub candidates: Option<Vec<String>>,
    /// Additional plain-English detail.
    pub detail: Option<String>,
}

/// Unified typed error returned across all `Core` operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WurdaError {
    /// Stable error code.
    pub code: ErrorCode,
    /// Plain-English error message.
    pub message: String,
    /// Structured error details.
    pub details: Box<ErrorDetails>,
}

impl WurdaError {
    /// Returns the stable machine-readable error code string.
    pub const fn code_str(&self) -> &'static str {
        self.code.as_str()
    }

    pub(crate) fn new(code: ErrorCode, message: impl Into<String>, details: ErrorDetails) -> Self {
        Self {
            code,
            message: message.into(),
            details: Box::new(details),
        }
    }

    pub(crate) fn invalid_input(field: Option<&str>, message: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::InvalidInput,
            message,
            ErrorDetails {
                field: field.map(str::to_owned),
                ..ErrorDetails::default()
            },
        )
    }

    pub(crate) fn input_too_long(field: &str, limit: usize) -> Self {
        Self::new(
            ErrorCode::InputTooLong,
            format!("field '{field}' exceeds limit of {limit}"),
            ErrorDetails {
                field: Some(field.to_owned()),
                limit: Some(limit),
                ..ErrorDetails::default()
            },
        )
    }

    pub(crate) fn not_found(id: &str) -> Self {
        Self::new(
            ErrorCode::NotFound,
            format!("entry '{id}' not found"),
            ErrorDetails {
                id: Some(id.to_owned()),
                ..ErrorDetails::default()
            },
        )
    }

    pub(crate) fn retired(id: &str) -> Self {
        Self::new(
            ErrorCode::Retired,
            format!("entry '{id}' is retired"),
            ErrorDetails {
                id: Some(id.to_owned()),
                ..ErrorDetails::default()
            },
        )
    }

    pub(crate) fn unknown_language(language: &str) -> Self {
        Self::new(
            ErrorCode::UnknownLanguage,
            format!("unknown language '{language}'"),
            ErrorDetails {
                id: Some(language.to_owned()),
                ..ErrorDetails::default()
            },
        )
    }

    pub(crate) fn duplicate_language(language: &str) -> Self {
        Self::new(
            ErrorCode::DuplicateLanguage,
            format!("duplicate lexicon pack for language '{language}'"),
            ErrorDetails {
                id: Some(language.to_owned()),
                ..ErrorDetails::default()
            },
        )
    }

    pub(crate) fn not_available(operation: &str, milestone: &str) -> Self {
        Self::new(
            ErrorCode::NotAvailable,
            format!("operation '{operation}' is not available until {milestone}"),
            ErrorDetails {
                detail: Some(format!("arrives in {milestone}")),
                ..ErrorDetails::default()
            },
        )
    }

    pub(crate) fn from_pack_error(err: PackError, id: Option<&str>) -> Self {
        let message = err.to_string();
        let pack_code = err.code().to_owned();
        match err {
            PackError::NotFound => Self::new(
                ErrorCode::NotFound,
                message,
                ErrorDetails {
                    id: id.map(str::to_owned),
                    ..ErrorDetails::default()
                },
            ),
            PackError::Retired => Self::new(
                ErrorCode::Retired,
                message,
                ErrorDetails {
                    id: id.map(str::to_owned),
                    ..ErrorDetails::default()
                },
            ),
            PackError::QueryTooLong { max, .. } => Self::input_too_long("query", max),
            PackError::Magic
            | PackError::UnsupportedMajor { .. }
            | PackError::Bounds(_)
            | PackError::HashMismatch { .. }
            | PackError::Archive(_) => Self::new(
                ErrorCode::Pack,
                message,
                ErrorDetails {
                    pack_code: Some(pack_code),
                    ..ErrorDetails::default()
                },
            ),
        }
    }
}

impl fmt::Display for WurdaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for WurdaError {}

impl From<AlphabetError> for WurdaError {
    fn from(err: AlphabetError) -> Self {
        let message = err.to_string();
        match err {
            AlphabetError::UnknownPairing { id } => Self::new(
                ErrorCode::UnknownPairing,
                message,
                ErrorDetails {
                    id: Some(id),
                    ..ErrorDetails::default()
                },
            ),
            AlphabetError::UnknownScript { id } => Self::new(
                ErrorCode::UnknownScript,
                message,
                ErrorDetails {
                    id: Some(id),
                    ..ErrorDetails::default()
                },
            ),
            AlphabetError::EmptyInput => Self::invalid_input(None, message),
            AlphabetError::InputTooLong { field, limit } => Self::input_too_long(&field, limit),
            AlphabetError::UnmappedInput { character, span } => Self::new(
                ErrorCode::UnmappedInput,
                message,
                ErrorDetails {
                    character: Some(character.to_string()),
                    span: Some(ErrorSpan {
                        start: span.start,
                        end: span.end,
                    }),
                    ..ErrorDetails::default()
                },
            ),
            AlphabetError::UnmappedSound {
                sound,
                span,
                profile,
            } => Self::new(
                ErrorCode::UnmappedSound,
                message,
                ErrorDetails {
                    sound: Some(sound),
                    profile: Some(profile),
                    span: Some(ErrorSpan {
                        start: span.start,
                        end: span.end,
                    }),
                    ..ErrorDetails::default()
                },
            ),
            AlphabetError::UnknownCharacter { character, span } => Self::new(
                ErrorCode::UnknownCharacter,
                message,
                ErrorDetails {
                    character: Some(character.to_string()),
                    span: Some(ErrorSpan {
                        start: span.start,
                        end: span.end,
                    }),
                    ..ErrorDetails::default()
                },
            ),
            AlphabetError::UnsupportedDirection { profile, .. } => Self::new(
                ErrorCode::InvalidInput,
                message,
                ErrorDetails {
                    profile: Some(profile),
                    ..ErrorDetails::default()
                },
            ),
            AlphabetError::RulePack { detail } => Self::new(
                ErrorCode::RulePack,
                message,
                ErrorDetails {
                    detail: Some(detail),
                    ..ErrorDetails::default()
                },
            ),
            _ => Self::new(ErrorCode::RulePack, message, ErrorDetails::default()),
        }
    }
}

impl From<MorphError> for WurdaError {
    fn from(err: MorphError) -> Self {
        let message = err.to_string();
        match err {
            MorphError::UnknownLanguage { id } => Self::unknown_language(&id),
            MorphError::UnknownClass { id } => Self::new(
                ErrorCode::InvalidInput,
                message,
                ErrorDetails {
                    id: Some(id),
                    ..ErrorDetails::default()
                },
            ),
            MorphError::LemmaClassMismatch { lemma, .. } => Self::new(
                ErrorCode::LemmaClassMismatch,
                message,
                ErrorDetails {
                    id: Some(lemma),
                    ..ErrorDetails::default()
                },
            ),
            MorphError::MissingStems { lemma, .. } => Self::new(
                ErrorCode::MissingStems,
                message,
                ErrorDetails {
                    id: Some(lemma),
                    ..ErrorDetails::default()
                },
            ),
            MorphError::BadOverride { slot } => Self::invalid_input(Some("overrides"), slot),
            MorphError::InputTooLong { field, limit } => Self::input_too_long(&field, limit),
            MorphError::GenderMismatch { class, .. } => Self::new(
                ErrorCode::InvalidInput,
                message,
                ErrorDetails {
                    id: Some(class),
                    ..ErrorDetails::default()
                },
            ),
            MorphError::TablePack { detail } => Self::new(
                ErrorCode::TablePack,
                message,
                ErrorDetails {
                    detail: Some(detail),
                    ..ErrorDetails::default()
                },
            ),
            MorphError::UnsupportedNameElement { part, reason } => {
                Self::invalid_input(Some(&part), reason)
            }
        }
    }
}

impl From<PackError> for WurdaError {
    fn from(err: PackError) -> Self {
        Self::from_pack_error(err, None)
    }
}

impl From<ProsodyError> for WurdaError {
    fn from(err: ProsodyError) -> Self {
        let message = err.to_string();
        match err {
            ProsodyError::UnknownLanguage { id } => Self::unknown_language(&id),
            ProsodyError::RulePack { detail } => Self::new(
                ErrorCode::RulePack,
                message,
                ErrorDetails {
                    detail: Some(detail),
                    ..ErrorDetails::default()
                },
            ),
            _ => Self::new(ErrorCode::RulePack, message, ErrorDetails::default()),
        }
    }
}
