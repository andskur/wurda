//! Epistemic status labels attached to SDK responses.

use serde::{Deserialize, Serialize};

/// Whether a word, form, rendering, or reading is attested in inscriptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelKind {
    /// Linked directly to one or more corpus inscriptions.
    Attested,
    /// Not linked to any checked inscription corpus.
    Reconstructed,
}

/// Reference to an attesting inscription and reading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionRef {
    /// Stable inscription identifier.
    pub id: String,
    /// Optional reading identifier within the inscription.
    pub reading_id: Option<String>,
}

/// Provenance label carried by entries, forms, renderings, and readings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    /// Attestation classification.
    pub kind: LabelKind,
    /// Attesting inscriptions (empty when reconstructed or dictionary-only).
    pub inscriptions: Vec<InscriptionRef>,
    /// Version of the inscriptions pack checked, or `None` before MS2.
    pub checked_against: Option<String>,
    /// Dictionary sources attesting this entry when attested by a dictionary rather than inscriptions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dictionary_sources: Vec<String>,
}

impl Label {
    /// Returns the v0.1 reconstructed label with no checked inscriptions pack.
    pub const fn reconstructed() -> Self {
        Self {
            kind: LabelKind::Reconstructed,
            inscriptions: Vec::new(),
            checked_against: None,
            dictionary_sources: Vec::new(),
        }
    }
}

/// Name shown for a dictionary that packs cite by its key in `sources/works.yaml`.
#[must_use]
pub fn work_name(key: &str) -> &str {
    match key {
        "clark-hall-1916" => "Clark Hall (1916)",
        "pipping-1905" => "Pipping (1905-1907)",
        "richthofen-1840" => "Richthofen (1840)",
        "zoega-1910" => "Zoega (1910)",
        other => other,
    }
}
