//! Binary inscriptions pack codec (`WURDAIP\0`), reader, and lookup helpers.
//!
//! # Binary Layout
//!
//! All multi-byte header integers use little-endian byte order:
//!
//! - `0..8`: magic bytes (`b"WURDAIP\0"`)
//! - `8..10`: `format_major` (`u16` LE, currently `1`)
//! - `10..12`: `format_minor` (`u16` LE, currently `0`)
//! - `12..14`: `data_version_len` (`u16` LE, `1..=64`)
//! - `14..(14 + len)`: `data_version` (UTF-8)
//! - next 32 bytes: `payload_sha256` (SHA-256 digest of raw `payload` bytes)
//! - next 4 bytes: `payload_len` (`u32` LE, capped at [`MAX_INSCRIPTIONS_PAYLOAD_BYTES`])
//! - remaining `payload_len` bytes: `postcard`-encoded [`InscriptionsPackPayload`]

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::errors::{ErrorCode, ErrorDetails, WurdaError};

/// Eight-byte magic prefix for every Wurda inscriptions pack (`WURDAIP\0`).
pub const INSCRIPTIONS_PACK_MAGIC: [u8; 8] = *b"WURDAIP\0";

/// Current supported binary inscriptions pack major version.
pub const INSCRIPTIONS_FORMAT_MAJOR: u16 = 1;

/// Current binary inscriptions pack minor version.
pub const INSCRIPTIONS_FORMAT_MINOR: u16 = 0;

/// Maximum allowed byte length of `data_version`.
pub const MAX_DATA_VERSION_LEN: usize = 64;

/// Maximum permitted encoded payload size (16 MiB).
pub const MAX_INSCRIPTIONS_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;

/// Source attribution metadata stored inside an inscriptions pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionsSourceMeta {
    /// Upstream database name.
    pub database: String,
    /// Upstream database version.
    pub version: String,
    /// Official archive filename.
    pub archive: String,
    /// Archive SHA-256 hex digest.
    pub sha256: String,
    /// Download date (`YYYY-MM-DD`).
    pub downloaded: String,
    /// Official upstream URL.
    pub url: String,
    /// Licence identifier string.
    pub licence: String,
    /// Required human-readable attribution line.
    pub attribution: String,
}

/// Summary record counts stored in an inscriptions pack header payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InscriptionsCounts {
    /// Total inscriptions in the pack.
    pub inscriptions: u32,
    /// Total tokens across all inscriptions.
    pub tokens: u32,
    /// Accepted direct links in the pack.
    pub accepted_direct: u32,
    /// Accepted compound links in the pack.
    pub accepted_compound: u32,
    /// Distinct lexicon entries with at least one accepted link.
    pub attested_entries: u32,
}

/// Pack-level metadata stored inside an inscriptions pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionsPackMeta {
    /// Data version string.
    pub data_version: String,
    /// Pack builder version string.
    pub builder_version: String,
    /// Alphabet rule pack version used during validation.
    pub alphabet_rule_pack: String,
    /// Lexicon pack version whose entry IDs were verified.
    pub lexicon_version: String,
    /// Source metadata and required attribution notice.
    pub source: InscriptionsSourceMeta,
    /// Counts of stored records and accepted links.
    pub counts: InscriptionsCounts,
}

/// Find-place metadata for an inscribed object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedFindPlace {
    /// Place name.
    pub place: Option<String>,
    /// Parish (*socken*).
    pub parish: Option<String>,
    /// District (*härad* / *fylke*).
    pub district: Option<String>,
    /// Municipality (*kommun*).
    pub municipality: Option<String>,
    /// ISO-like country code (`DK`, `NO`, `SE`, `DE`) or `None`.
    pub country: Option<String>,
}

/// Object metadata for an inscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedObject {
    /// Object type verbatim from Rundata.
    pub object_type: Option<String>,
    /// Plain-English object type translation, if available.
    pub object_type_en: Option<String>,
    /// Material category verbatim from Rundata.
    pub material_type: Option<String>,
    /// Plain-English material category translation, if available.
    pub material_type_en: Option<String>,
    /// Specific material verbatim from Rundata.
    pub material: Option<String>,
    /// Plain-English material translation, if available.
    pub material_en: Option<String>,
    /// Find place.
    pub find_place: PackedFindPlace,
    /// Current museum/location.
    pub current_location: Option<String>,
    /// Whether the object is lost (`†`).
    pub lost: bool,
}

/// Dating metadata for an inscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedDating {
    /// Verbatim Rundata dating string.
    pub text: String,
    /// Period tag (`proto_norse`, `proto_norse_and_viking`, `proto_norse_uncertain`).
    pub period: String,
    /// Earliest stated year, if numeric in Rundata.
    pub year_from: Option<i32>,
    /// Latest stated year, if numeric in Rundata.
    pub year_to: Option<i32>,
}

/// One line inside an inscription section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedLine {
    /// Zero-based line index within its section.
    pub index: u32,
    /// Verbatim transliteration line text.
    pub text: String,
}

/// One side, face, or variant section of an inscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedSection {
    /// Section label (for example `A`, `§A`, `§P`).
    pub label: String,
    /// Optional variant group identifier.
    pub variant_group: Option<String>,
    /// Period tag (`proto_norse`, `viking`, `other`).
    pub period: String,
    /// Lines inside the section.
    pub lines: Vec<PackedLine>,
}

/// Verbatim reading or translation attached to an inscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedReading {
    /// Reading kind (`fornspr`, `fvn`, `english`).
    pub kind: String,
    /// Language label.
    pub language_label: String,
    /// Verbatim reading or translation text.
    pub text: String,
    /// Source database file (`FORNSPR`, `FVN`, `ENGLISH`).
    pub source_file: String,
    /// Source Rundata signum.
    pub source_signum: String,
}

/// Source citation attached to an accepted token link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackedLinkSource {
    /// Scandinavian Runic-text Database record.
    Rundata {
        /// Database label.
        database: String,
        /// Source file name.
        file: String,
        /// Rundata signum.
        signum: String,
    },
    /// English Wiktionary citation via Wiktextract and Wurda lexicon release.
    Wiktionary {
        /// Page title.
        page: String,
        /// Canonical HTTPS URL.
        url: String,
        /// Dump date (`YYYY-MM-DD`).
        dump_date: String,
        /// Lexicon release version.
        lexicon_pack: String,
        /// Optional descendant term cited.
        term: Option<String>,
    },
}

/// Accepted link from an inscription token to a lexicon entry ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedTokenLink {
    /// Stable lexicon entry ID.
    pub entry: String,
    /// Whether this hit is `direct` or `compound`.
    pub kind: String,
    /// Acceptance basis (`sources_agree` or `reviewed`).
    pub basis: String,
    /// Matched inscription word string.
    pub matched_form: String,
    /// Optional reviewer ID when `basis == "reviewed"`.
    pub by: Option<String>,
    /// Optional review date when `basis == "reviewed"`.
    pub date: Option<String>,
    /// Source citations.
    pub sources: Vec<PackedLinkSource>,
}

/// One token inside a Proto-Norse inscription section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedToken {
    /// Zero-based token index.
    pub index: u32,
    /// Parent section label.
    pub section: String,
    /// Raw token text verbatim from Rundata `RUNTEXT`.
    pub raw: String,
    /// Inclusive UTF-8 start byte offset in `transliteration`.
    pub span_start: u32,
    /// Exclusive UTF-8 end byte offset in `transliteration`.
    pub span_end: u32,
    /// Normalised lowercase transliteration string, if convertible.
    pub normalised: Option<String>,
    /// Canonical rune key (`elder-futhark.early@1:<norm>`), if convertible.
    pub rune_key: Option<String>,
    /// Accepted links only (`proposed` links are stripped at build time).
    pub links: Vec<PackedTokenLink>,
}

/// One complete inscription record stored inside the pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedInscription {
    /// Stable slug identifier (for example `dr-207`).
    pub id: String,
    /// Display signum (for example `DR 207`).
    pub signum: String,
    /// Full Rundata signum with flags (for example `DR 207 U`).
    pub rundata_signum: String,
    /// Alternate signa listed by Rundata.
    pub other_signa: Vec<String>,
    /// Object metadata.
    pub object: PackedObject,
    /// Dating metadata.
    pub dating: PackedDating,
    /// Full verbatim Rundata transliteration.
    pub transliteration: String,
    /// Parsed sections and lines.
    pub sections: Vec<PackedSection>,
    /// Verbatim readings and translations.
    pub readings: Vec<PackedReading>,
    /// Tokens with accepted links only.
    pub tokens: Vec<PackedToken>,
}

/// Postcard-encoded payload stored in a `WURDAIP\0` pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionsPackPayload {
    /// Pack metadata and attribution.
    pub meta: InscriptionsPackMeta,
    /// Sorted inscription records.
    pub inscriptions: Vec<PackedInscription>,
}

/// Decoded and indexed inscriptions pack held in memory by `Core`.
#[derive(Debug, Clone)]
pub struct InscriptionsPack {
    format_major: u16,
    format_minor: u16,
    meta: InscriptionsPackMeta,
    inscriptions: Vec<PackedInscription>,
    by_id: BTreeMap<String, usize>,
    by_signum: BTreeMap<String, usize>,
    by_entry: BTreeMap<String, Vec<(usize, usize, usize)>>,
    by_rune_key: BTreeMap<String, Vec<(usize, usize)>>,
}

impl InscriptionsPack {
    /// Encodes a validated payload into the deterministic `WURDAIP\0` binary format.
    #[cfg(feature = "authoring")]
    pub fn encode(payload: &InscriptionsPackPayload) -> Result<Vec<u8>, WurdaError> {
        let data_version = payload.meta.data_version.as_str();
        if data_version.is_empty() || data_version.len() > MAX_DATA_VERSION_LEN {
            return Err(pack_err(
                "pack_version",
                format!("data_version must be 1..={MAX_DATA_VERSION_LEN} bytes"),
            ));
        }
        let version_len = u16::try_from(data_version.len())
            .map_err(|_| pack_err("pack_version", "data_version length overflow"))?;
        let payload_bytes = postcard::to_allocvec(payload)
            .map_err(|err| pack_err("pack_encode", format!("postcard encode failed: {err}")))?;
        if payload_bytes.len() > MAX_INSCRIPTIONS_PAYLOAD_BYTES {
            return Err(pack_err(
                "pack_bounds",
                format!(
                    "inscriptions payload ({} bytes) exceeds limit {MAX_INSCRIPTIONS_PAYLOAD_BYTES}",
                    payload_bytes.len()
                ),
            ));
        }
        let payload_len = u32::try_from(payload_bytes.len())
            .map_err(|_| pack_err("pack_bounds", "payload exceeds u32 maximum"))?;
        let hash = Sha256::digest(&payload_bytes);

        let total = 8 + 2 + 2 + 2 + data_version.len() + 32 + 4 + payload_bytes.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&INSCRIPTIONS_PACK_MAGIC);
        out.extend_from_slice(&INSCRIPTIONS_FORMAT_MAJOR.to_le_bytes());
        out.extend_from_slice(&INSCRIPTIONS_FORMAT_MINOR.to_le_bytes());
        out.extend_from_slice(&version_len.to_le_bytes());
        out.extend_from_slice(data_version.as_bytes());
        out.extend_from_slice(&hash);
        out.extend_from_slice(&payload_len.to_le_bytes());
        out.extend_from_slice(&payload_bytes);
        Ok(out)
    }

    /// Checks header magic, format version, bounds, and SHA-256 hash without building indexes.
    pub fn verify_bytes(bytes: &[u8]) -> Result<(), WurdaError> {
        let _ = decode_header_and_payload(bytes)?;
        Ok(())
    }

    /// Opens an inscriptions pack from bytes, verifying integrity and building lookup indexes.
    pub fn open(bytes: Arc<[u8]>) -> Result<Self, WurdaError> {
        let (format_major, format_minor, payload) = decode_header_and_payload(&bytes)?;
        let mut by_id = BTreeMap::new();
        let mut by_signum = BTreeMap::new();
        let mut by_entry: BTreeMap<String, Vec<(usize, usize, usize)>> = BTreeMap::new();
        let mut by_rune_key: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();

        for (ins_idx, ins) in payload.inscriptions.iter().enumerate() {
            by_id.insert(ins.id.to_ascii_lowercase(), ins_idx);
            by_signum.insert(norm_key(&ins.signum), ins_idx);
            by_signum.insert(norm_key(&ins.rundata_signum), ins_idx);
            for alt in &ins.other_signa {
                by_signum.entry(norm_key(alt)).or_insert(ins_idx);
            }
            for (tok_idx, tok) in ins.tokens.iter().enumerate() {
                if let Some(rk) = &tok.rune_key {
                    by_rune_key
                        .entry(rk.clone())
                        .or_default()
                        .push((ins_idx, tok_idx));
                }
                for (link_idx, link) in tok.links.iter().enumerate() {
                    by_entry
                        .entry(link.entry.clone())
                        .or_default()
                        .push((ins_idx, tok_idx, link_idx));
                }
            }
        }

        // Keep direct hits before compound hits, then order by signum and token index.
        for refs in by_entry.values_mut() {
            refs.sort_by(|&(ia, ta, la), &(ib, tb, lb)| {
                let kind_rank = |k: &str| if k == "direct" { 0u8 } else { 1u8 };
                let a_ins = &payload.inscriptions[ia];
                let b_ins = &payload.inscriptions[ib];
                let a_link = &a_ins.tokens[ta].links[la];
                let b_link = &b_ins.tokens[tb].links[lb];
                kind_rank(&a_link.kind)
                    .cmp(&kind_rank(&b_link.kind))
                    .then_with(|| a_ins.signum.cmp(&b_ins.signum))
                    .then_with(|| a_ins.tokens[ta].index.cmp(&b_ins.tokens[tb].index))
            });
        }

        Ok(Self {
            format_major,
            format_minor,
            meta: payload.meta,
            inscriptions: payload.inscriptions,
            by_id,
            by_signum,
            by_entry,
            by_rune_key,
        })
    }

    /// Binary format major version.
    pub const fn format_major(&self) -> u16 {
        self.format_major
    }

    /// Binary format minor version.
    pub const fn format_minor(&self) -> u16 {
        self.format_minor
    }

    /// Pack metadata and attribution.
    pub fn meta(&self) -> &InscriptionsPackMeta {
        &self.meta
    }

    /// Returns all inscriptions in the pack in deterministic stored order.
    pub fn all(&self) -> &[PackedInscription] {
        &self.inscriptions
    }

    /// Looks up an inscription by stable ID, signum, Rundata signum, or alternate signum.
    pub fn find(&self, query: &str) -> Option<&PackedInscription> {
        let key = norm_key(query);
        let idx = self
            .by_id
            .get(&key)
            .or_else(|| self.by_signum.get(&key))
            .copied()?;
        self.inscriptions.get(idx)
    }

    /// Returns all accepted links referencing `entry_id` (direct hits first, then compounds).
    pub fn links_for_entry(
        &self,
        entry_id: &str,
    ) -> Vec<(&PackedInscription, &PackedToken, &PackedTokenLink)> {
        let Some(refs) = self.by_entry.get(entry_id) else {
            return Vec::new();
        };
        refs.iter()
            .map(|&(ins_idx, tok_idx, link_idx)| {
                let ins = &self.inscriptions[ins_idx];
                let tok = &ins.tokens[tok_idx];
                let link = &tok.links[link_idx];
                (ins, tok, link)
            })
            .collect()
    }

    /// Returns `true` when `entry_id` has at least one accepted link.
    pub fn is_attested(&self, entry_id: &str) -> bool {
        self.by_entry.contains_key(entry_id)
    }

    /// Returns all distinct attested lexicon entry IDs in deterministic sorted order.
    pub fn attested_entry_ids(&self) -> impl Iterator<Item = &str> {
        self.by_entry.keys().map(String::as_str)
    }

    /// Returns inscription tokens matching a canonical rune key.
    pub fn by_rune_key(&self, rune_key: &str) -> Vec<(&PackedInscription, &PackedToken)> {
        let Some(refs) = self.by_rune_key.get(rune_key) else {
            return Vec::new();
        };
        refs.iter()
            .map(|&(ins_idx, tok_idx)| {
                let ins = &self.inscriptions[ins_idx];
                (ins, &ins.tokens[tok_idx])
            })
            .collect()
    }
}

fn norm_key(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn decode_header_and_payload(
    bytes: &[u8],
) -> Result<(u16, u16, InscriptionsPackPayload), WurdaError> {
    let mut cursor = 0usize;
    let magic = read_exact(bytes, &mut cursor, 8, "magic")?;
    if magic != INSCRIPTIONS_PACK_MAGIC {
        return Err(pack_err("pack_magic", "expected WURDAIP\\0 magic header"));
    }
    let major = read_u16(bytes, &mut cursor, "format_major")?;
    let minor = read_u16(bytes, &mut cursor, "format_minor")?;
    if major != INSCRIPTIONS_FORMAT_MAJOR {
        return Err(pack_err(
            "pack_major",
            format!(
                "unsupported inscriptions pack major version {major} (supported: {INSCRIPTIONS_FORMAT_MAJOR})"
            ),
        ));
    }
    let version_len = usize::from(read_u16(bytes, &mut cursor, "data_version_len")?);
    if version_len == 0 || version_len > MAX_DATA_VERSION_LEN {
        return Err(pack_err(
            "pack_bounds",
            format!("data_version_len must be 1..={MAX_DATA_VERSION_LEN}, got {version_len}"),
        ));
    }
    let version_bytes = read_exact(bytes, &mut cursor, version_len, "data_version")?;
    let header_version = std::str::from_utf8(version_bytes)
        .map_err(|err| pack_err("pack_bounds", format!("invalid UTF-8 data_version: {err}")))?;

    let expected_hash = read_exact(bytes, &mut cursor, 32, "payload_sha256")?;
    let payload_len = read_u32(bytes, &mut cursor, "payload_len")? as usize;
    if payload_len > MAX_INSCRIPTIONS_PAYLOAD_BYTES {
        return Err(pack_err(
            "pack_bounds",
            format!("payload_len {payload_len} exceeds maximum {MAX_INSCRIPTIONS_PAYLOAD_BYTES}"),
        ));
    }
    let remaining = bytes.len().saturating_sub(cursor);
    if remaining != payload_len {
        return Err(pack_err(
            "pack_bounds",
            format!("payload size mismatch: header says {payload_len} bytes, got {remaining}"),
        ));
    }
    let payload_bytes = &bytes[cursor..];
    let actual_hash = Sha256::digest(payload_bytes);
    if actual_hash.as_slice() != expected_hash {
        return Err(pack_err(
            "pack_hash",
            "inscriptions pack SHA-256 hash mismatch",
        ));
    }
    let (payload, unconsumed) = postcard::take_from_bytes::<InscriptionsPackPayload>(payload_bytes)
        .map_err(|err| pack_err("pack_archive", format!("postcard decode failed: {err}")))?;
    if !unconsumed.is_empty() {
        return Err(pack_err(
            "pack_archive",
            format!("{} trailing unconsumed bytes in payload", unconsumed.len()),
        ));
    }
    if payload.meta.data_version != header_version {
        return Err(pack_err(
            "pack_bounds",
            format!(
                "header data_version '{}' does not match payload '{}'",
                header_version, payload.meta.data_version
            ),
        ));
    }
    Ok((major, minor, payload))
}

fn read_exact<'a>(
    bytes: &'a [u8],
    cursor: &mut usize,
    len: usize,
    field: &str,
) -> Result<&'a [u8], WurdaError> {
    let end = cursor.saturating_add(len);
    if end > bytes.len() {
        return Err(pack_err(
            "pack_bounds",
            format!("truncated inscriptions pack at {field}"),
        ));
    }
    let slice = &bytes[*cursor..end];
    *cursor = end;
    Ok(slice)
}

fn read_u16(bytes: &[u8], cursor: &mut usize, field: &str) -> Result<u16, WurdaError> {
    let raw = read_exact(bytes, cursor, 2, field)?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], cursor: &mut usize, field: &str) -> Result<u32, WurdaError> {
    let raw = read_exact(bytes, cursor, 4, field)?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn pack_err(pack_code: &str, message: impl Into<String>) -> WurdaError {
    let code = if pack_code == "pack_hash" {
        ErrorCode::PackHash
    } else {
        ErrorCode::Pack
    };
    WurdaError::new(
        code,
        message,
        ErrorDetails {
            pack_code: Some(pack_code.to_owned()),
            ..ErrorDetails::default()
        },
    )
}
