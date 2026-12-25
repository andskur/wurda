//! Binary inscriptions pack codec (`WURDAIP\0`), reader, and lookup helpers.
//!
//! # Binary Layout
//!
//! All multi-byte header integers use little-endian byte order:
//!
//! - `0..8`: magic bytes (`b"WURDAIP\0"`)
//! - `8..10`: `format_major` (`u16` LE, `1` for legacy Rundata-only, `2` for general multi-corpus)
//! - `10..12`: `format_minor` (`u16` LE, currently `0`)
//! - `12..14`: `data_version_len` (`u16` LE, `1..=64`)
//! - `14..(14 + len)`: `data_version` (UTF-8)
//! - next 32 bytes: `payload_sha256` (SHA-256 digest of raw `payload` bytes)
//! - next 4 bytes: `payload_len` (`u32` LE, capped at [`MAX_INSCRIPTIONS_PAYLOAD_BYTES`])
//! - remaining `payload_len` bytes: `postcard`-encoded payload

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::errors::{ErrorCode, ErrorDetails, WurdaError};

/// Eight-byte magic prefix for every Wurda inscriptions pack (`WURDAIP\0`).
pub const INSCRIPTIONS_PACK_MAGIC: [u8; 8] = *b"WURDAIP\0";

/// Legacy inscriptions pack major version (Rundata-only schema).
pub const INSCRIPTIONS_FORMAT_MAJOR_V1: u16 = 1;

/// Current supported binary inscriptions pack major version (multi-corpus schema).
pub const INSCRIPTIONS_FORMAT_MAJOR: u16 = 2;

/// Current binary inscriptions pack minor version.
pub const INSCRIPTIONS_FORMAT_MINOR: u16 = 0;

/// Returns `true` if `major` is a supported inscriptions pack major version.
pub const fn is_supported_inscriptions_major(major: u16) -> bool {
    major == INSCRIPTIONS_FORMAT_MAJOR_V1 || major == INSCRIPTIONS_FORMAT_MAJOR
}

/// Default corpus ID assigned when reading legacy format v1 packs.
pub const DEFAULT_V1_CORPUS_ID: &str = "scandinavia";

/// Default corpus display label assigned when reading legacy format v1 packs.
pub const DEFAULT_V1_CORPUS_LABEL: &str = "Scandinavia";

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
    /// Stable corpus identifier (for example `scandinavia` or `continental`).
    pub corpus_id: String,
    /// Human-readable corpus label (for example `Scandinavia` or `Germany and neighbours`).
    pub corpus_label: String,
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

/// Deterministic integer microdegree coordinates (`deg * 1_000_000`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedCoordinates {
    /// Latitude in microdegrees (`-90_000_000..=90_000_000`).
    pub lat_e6: i32,
    /// Longitude in microdegrees (`-180_000_000..=180_000_000`).
    pub lon_e6: i32,
}

impl PackedCoordinates {
    /// Creates microdegree coordinates from decimal degrees.
    pub fn from_degrees(lat: f64, lon: f64) -> Self {
        Self {
            lat_e6: (lat * 1_000_000.0).round() as i32,
            lon_e6: (lon * 1_000_000.0).round() as i32,
        }
    }

    /// Latitude in decimal degrees.
    pub fn lat(self) -> f64 {
        f64::from(self.lat_e6) / 1_000_000.0
    }

    /// Longitude in decimal degrees.
    pub fn lon(self) -> f64 {
        f64::from(self.lon_e6) / 1_000_000.0
    }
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
    /// Optional geographic coordinates of the find spot.
    pub coordinates: Option<PackedCoordinates>,
    /// `true` when provenance is unknown or the object was bought on the art market.
    pub unknown_provenance: bool,
}

/// Object metadata for an inscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedObject {
    /// Object type verbatim from the source database.
    pub object_type: Option<String>,
    /// Plain-English object type translation, if available.
    pub object_type_en: Option<String>,
    /// Material category verbatim from the source database.
    pub material_type: Option<String>,
    /// Plain-English material category translation, if available.
    pub material_type_en: Option<String>,
    /// Specific material verbatim from the source database.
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
    /// Verbatim source dating string or plain-English range.
    pub text: String,
    /// Period tag (for example `proto_norse`, `early_runic`).
    pub period: String,
    /// Earliest stated year, if known.
    pub year_from: Option<i32>,
    /// Latest stated year, if known.
    pub year_to: Option<i32>,
}

/// Damage span within a line (`uncertain`, `supplied`, `lacuna`, `unreadable`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedDamageSpan {
    /// Damage category string.
    pub kind: String,
    /// Inclusive UTF-8 start byte offset in `PackedLine::text`.
    pub start: u32,
    /// Exclusive UTF-8 end byte offset in `PackedLine::text`.
    pub end: u32,
}

/// One line inside an inscription section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedLine {
    /// Zero-based line index within its section.
    pub index: u32,
    /// Verbatim transliteration line text.
    pub text: String,
    /// Optional cleaned reading string preserving uncertainty markers.
    pub cleaned: Option<String>,
    /// Optional rendered runic line string (for example keeping `(ᚱ)` wrapped).
    pub runes: Option<String>,
    /// Optional basis for `runes` (`rendering_of_reading`).
    pub runes_basis: Option<String>,
    /// Optional reason why `runes` is absent (for example `contains_latin_letters`).
    pub runes_reason: Option<String>,
    /// Structured damage spans on `text`.
    pub damage: Vec<PackedDamageSpan>,
}

/// One side, face, or variant section of an inscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedSection {
    /// Section label (for example `A`, `§A`, `§P`).
    pub label: String,
    /// Optional variant group identifier.
    pub variant_group: Option<String>,
    /// Period tag (`proto_norse`, `viking`, `early_runic`, `other`).
    pub period: String,
    /// Lines inside the section.
    pub lines: Vec<PackedLine>,
}

/// Verbatim reading, translation, or note attached to an inscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedReading {
    /// Reading kind (`fornspr`, `fvn`, `english`, `translation_en`, `translation_de`, `note_en`, `note_de`).
    pub kind: String,
    /// Language label.
    pub language_label: String,
    /// Verbatim reading, translation, or note text.
    pub text: String,
    /// Source database file or record ID.
    pub source_file: String,
    /// Source signum.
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
    /// General external inscription corpus record (for example RunesDB.de).
    Corpus {
        /// Short source kind tag (for example `runesdb`).
        kind: String,
        /// Database label.
        database: String,
        /// Optional source file or record identifier.
        file: Option<String>,
        /// Scholarly signum.
        signum: String,
        /// Optional upstream record identifier.
        id: Option<String>,
        /// Optional canonical HTTPS record URL.
        url: Option<String>,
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

/// One token inside an inscription section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedToken {
    /// Zero-based token index.
    pub index: u32,
    /// Parent section label.
    pub section: String,
    /// Raw token text verbatim from the source reading.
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
    /// Stable slug identifier (for example `dr-207` or `sg-97`).
    pub id: String,
    /// Corpus identifier (for example `scandinavia` or `continental`).
    pub corpus: String,
    /// Human-readable corpus label.
    pub corpus_label: String,
    /// Optional region/family label (for example `South Germanic (SG)`).
    pub region_label: Option<String>,
    /// Display signum (for example `DR 207` or `SG-97`).
    pub signum: String,
    /// Full Rundata signum with flags (empty string for non-Rundata corpora).
    pub rundata_signum: String,
    /// Optional upstream record identifier (for example RuneS numeric ID).
    pub source_id: Option<String>,
    /// Optional canonical upstream record URL.
    pub source_url: Option<String>,
    /// Optional English object title.
    pub title_en: Option<String>,
    /// Optional German object title.
    pub title_de: Option<String>,
    /// Optional certainty note when zero or very few runes are read with certainty.
    pub certainty_note: Option<String>,
    /// Alternate signa listed by the source database.
    pub other_signa: Vec<String>,
    /// Object metadata.
    pub object: PackedObject,
    /// Dating metadata.
    pub dating: PackedDating,
    /// Full verbatim source transliteration.
    pub transliteration: String,
    /// Parsed sections and lines.
    pub sections: Vec<PackedSection>,
    /// Verbatim readings, translations, and notes.
    pub readings: Vec<PackedReading>,
    /// Tokens with accepted links only.
    pub tokens: Vec<PackedToken>,
}

/// Postcard-encoded payload stored in a `WURDAIP\0` format v2 pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionsPackPayload {
    /// Pack metadata and attribution.
    pub meta: InscriptionsPackMeta,
    /// Sorted inscription records.
    pub inscriptions: Vec<PackedInscription>,
}

mod v1 {
    use super::*;

    #[derive(Deserialize)]
    pub struct InscriptionsPackMeta {
        pub data_version: String,
        pub builder_version: String,
        pub alphabet_rule_pack: String,
        pub lexicon_version: String,
        pub source: InscriptionsSourceMeta,
        pub counts: InscriptionsCounts,
    }

    #[derive(Deserialize)]
    pub struct PackedFindPlace {
        pub place: Option<String>,
        pub parish: Option<String>,
        pub district: Option<String>,
        pub municipality: Option<String>,
        pub country: Option<String>,
    }

    #[derive(Deserialize)]
    pub struct PackedObject {
        pub object_type: Option<String>,
        pub object_type_en: Option<String>,
        pub material_type: Option<String>,
        pub material_type_en: Option<String>,
        pub material: Option<String>,
        pub material_en: Option<String>,
        pub find_place: PackedFindPlace,
        pub current_location: Option<String>,
        pub lost: bool,
    }

    #[derive(Deserialize)]
    pub struct PackedLine {
        pub index: u32,
        pub text: String,
    }

    #[derive(Deserialize)]
    pub struct PackedSection {
        pub label: String,
        pub variant_group: Option<String>,
        pub period: String,
        pub lines: Vec<PackedLine>,
    }

    #[derive(Deserialize)]
    pub enum PackedLinkSource {
        Rundata {
            database: String,
            file: String,
            signum: String,
        },
        Wiktionary {
            page: String,
            url: String,
            dump_date: String,
            lexicon_pack: String,
            term: Option<String>,
        },
    }

    #[derive(Deserialize)]
    pub struct PackedTokenLink {
        pub entry: String,
        pub kind: String,
        pub basis: String,
        pub matched_form: String,
        pub by: Option<String>,
        pub date: Option<String>,
        pub sources: Vec<PackedLinkSource>,
    }

    #[derive(Deserialize)]
    pub struct PackedToken {
        pub index: u32,
        pub section: String,
        pub raw: String,
        pub span_start: u32,
        pub span_end: u32,
        pub normalised: Option<String>,
        pub rune_key: Option<String>,
        pub links: Vec<PackedTokenLink>,
    }

    #[derive(Deserialize)]
    pub struct PackedInscription {
        pub id: String,
        pub signum: String,
        pub rundata_signum: String,
        pub other_signa: Vec<String>,
        pub object: PackedObject,
        pub dating: PackedDating,
        pub transliteration: String,
        pub sections: Vec<PackedSection>,
        pub readings: Vec<PackedReading>,
        pub tokens: Vec<PackedToken>,
    }

    #[derive(Deserialize)]
    pub struct InscriptionsPackPayload {
        pub meta: InscriptionsPackMeta,
        pub inscriptions: Vec<PackedInscription>,
    }

    impl InscriptionsPackPayload {
        pub fn into_v2(self) -> super::InscriptionsPackPayload {
            let meta = super::InscriptionsPackMeta {
                corpus_id: DEFAULT_V1_CORPUS_ID.to_owned(),
                corpus_label: DEFAULT_V1_CORPUS_LABEL.to_owned(),
                data_version: self.meta.data_version,
                builder_version: self.meta.builder_version,
                alphabet_rule_pack: self.meta.alphabet_rule_pack,
                lexicon_version: self.meta.lexicon_version,
                source: self.meta.source,
                counts: self.meta.counts,
            };
            let inscriptions = self
                .inscriptions
                .into_iter()
                .map(|ins| {
                    let source_id =
                        (!ins.rundata_signum.is_empty()).then(|| ins.rundata_signum.clone());
                    super::PackedInscription {
                        id: ins.id,
                        corpus: DEFAULT_V1_CORPUS_ID.to_owned(),
                        corpus_label: DEFAULT_V1_CORPUS_LABEL.to_owned(),
                        region_label: None,
                        signum: ins.signum,
                        rundata_signum: ins.rundata_signum,
                        source_id,
                        source_url: None,
                        title_en: None,
                        title_de: None,
                        certainty_note: None,
                        other_signa: ins.other_signa,
                        object: super::PackedObject {
                            object_type: ins.object.object_type,
                            object_type_en: ins.object.object_type_en,
                            material_type: ins.object.material_type,
                            material_type_en: ins.object.material_type_en,
                            material: ins.object.material,
                            material_en: ins.object.material_en,
                            find_place: super::PackedFindPlace {
                                place: ins.object.find_place.place,
                                parish: ins.object.find_place.parish,
                                district: ins.object.find_place.district,
                                municipality: ins.object.find_place.municipality,
                                country: ins.object.find_place.country,
                                coordinates: None,
                                unknown_provenance: false,
                            },
                            current_location: ins.object.current_location,
                            lost: ins.object.lost,
                        },
                        dating: ins.dating,
                        transliteration: ins.transliteration,
                        sections: ins
                            .sections
                            .into_iter()
                            .map(|s| super::PackedSection {
                                label: s.label,
                                variant_group: s.variant_group,
                                period: s.period,
                                lines: s
                                    .lines
                                    .into_iter()
                                    .map(|l| super::PackedLine {
                                        index: l.index,
                                        text: l.text,
                                        cleaned: None,
                                        runes: None,
                                        runes_basis: None,
                                        runes_reason: None,
                                        damage: Vec::new(),
                                    })
                                    .collect(),
                            })
                            .collect(),
                        readings: ins.readings,
                        tokens: ins
                            .tokens
                            .into_iter()
                            .map(|t| super::PackedToken {
                                index: t.index,
                                section: t.section,
                                raw: t.raw,
                                span_start: t.span_start,
                                span_end: t.span_end,
                                normalised: t.normalised,
                                rune_key: t.rune_key,
                                links: t
                                    .links
                                    .into_iter()
                                    .map(|l| super::PackedTokenLink {
                                        entry: l.entry,
                                        kind: l.kind,
                                        basis: l.basis,
                                        matched_form: l.matched_form,
                                        by: l.by,
                                        date: l.date,
                                        sources: l
                                            .sources
                                            .into_iter()
                                            .map(|src| match src {
                                                PackedLinkSource::Rundata {
                                                    database,
                                                    file,
                                                    signum,
                                                } => super::PackedLinkSource::Rundata {
                                                    database,
                                                    file,
                                                    signum,
                                                },
                                                PackedLinkSource::Wiktionary {
                                                    page,
                                                    url,
                                                    dump_date,
                                                    lexicon_pack,
                                                    term,
                                                } => super::PackedLinkSource::Wiktionary {
                                                    page,
                                                    url,
                                                    dump_date,
                                                    lexicon_pack,
                                                    term,
                                                },
                                            })
                                            .collect(),
                                    })
                                    .collect(),
                            })
                            .collect(),
                    }
                })
                .collect();
            super::InscriptionsPackPayload { meta, inscriptions }
        }
    }
}

/// Decoded and indexed inscriptions pack held in memory by `Core`.
#[derive(Debug, Clone)]
pub struct InscriptionsPack {
    format_major: u16,
    format_minor: u16,
    meta: InscriptionsPackMeta,
    inscriptions: Vec<PackedInscription>,
    by_id: BTreeMap<String, usize>,
    by_signum: BTreeMap<String, Vec<usize>>,
    by_entry: BTreeMap<String, Vec<(usize, usize, usize)>>,
    by_rune_key: BTreeMap<String, Vec<(usize, usize)>>,
}

impl InscriptionsPack {
    /// Encodes a validated payload into the deterministic `WURDAIP\0` format v2 binary format.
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

    /// Opens an inscriptions pack (format v1 or v2) from bytes, verifying integrity and building indexes.
    pub fn open(bytes: Arc<[u8]>) -> Result<Self, WurdaError> {
        let (format_major, format_minor, payload) = decode_header_and_payload(&bytes)?;
        let mut by_id = BTreeMap::new();
        let mut by_signum: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut by_entry: BTreeMap<String, Vec<(usize, usize, usize)>> = BTreeMap::new();
        let mut by_rune_key: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();

        let push_unique = |map: &mut BTreeMap<String, Vec<usize>>, key: String, idx: usize| {
            let bucket = map.entry(key).or_default();
            if !bucket.contains(&idx) {
                bucket.push(idx);
            }
        };

        for (ins_idx, ins) in payload.inscriptions.iter().enumerate() {
            by_id.insert(ins.id.to_ascii_lowercase(), ins_idx);
            push_unique(&mut by_signum, norm_key(&ins.signum), ins_idx);
            if !ins.rundata_signum.is_empty() {
                push_unique(&mut by_signum, norm_key(&ins.rundata_signum), ins_idx);
            }
            if let Some(sid) = &ins.source_id
                && !sid.is_empty()
            {
                push_unique(&mut by_signum, norm_key(sid), ins_idx);
            }
            for alt in &ins.other_signa {
                push_unique(&mut by_signum, norm_key(alt), ins_idx);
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

        // Order shared signum hits deterministically by stable ID.
        for bucket in by_signum.values_mut() {
            bucket.sort_by(|&a, &b| payload.inscriptions[a].id.cmp(&payload.inscriptions[b].id));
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
                    .then_with(|| a_ins.id.cmp(&b_ins.id))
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

    /// Looks up the first inscription matching a stable ID, signum, source ID, or alternate signum.
    pub fn find(&self, query: &str) -> Option<&PackedInscription> {
        self.find_all(query).into_iter().next()
    }

    /// Looks up every inscription matching a stable ID, signum, source ID, or alternate signum.
    pub fn find_all(&self, query: &str) -> Vec<&PackedInscription> {
        let key = norm_key(query);
        if let Some(&idx) = self.by_id.get(&key) {
            return self.inscriptions.get(idx).into_iter().collect();
        }
        let Some(indices) = self.by_signum.get(&key) else {
            return Vec::new();
        };
        indices
            .iter()
            .filter_map(|&idx| self.inscriptions.get(idx))
            .collect()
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
    if !is_supported_inscriptions_major(major) {
        return Err(pack_err(
            "pack_major",
            format!(
                "unsupported inscriptions pack major version {major} (supported: {INSCRIPTIONS_FORMAT_MAJOR_V1}, {INSCRIPTIONS_FORMAT_MAJOR})"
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

    let payload = if major == INSCRIPTIONS_FORMAT_MAJOR_V1 {
        let (v1_payload, unconsumed) = postcard::take_from_bytes::<v1::InscriptionsPackPayload>(
            payload_bytes,
        )
        .map_err(|err| pack_err("pack_archive", format!("postcard decode failed: {err}")))?;
        if !unconsumed.is_empty() {
            return Err(pack_err(
                "pack_archive",
                format!("{} trailing unconsumed bytes in payload", unconsumed.len()),
            ));
        }
        v1_payload.into_v2()
    } else {
        let (v2_payload, unconsumed) =
            postcard::take_from_bytes::<InscriptionsPackPayload>(payload_bytes).map_err(|err| {
                pack_err("pack_archive", format!("postcard decode failed: {err}"))
            })?;
        if !unconsumed.is_empty() {
            return Err(pack_err(
                "pack_archive",
                format!("{} trailing unconsumed bytes in payload", unconsumed.len()),
            ));
        }
        v2_payload
    };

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
