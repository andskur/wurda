//! Binary rune-lore pack codec (`WURDARL\0`) and uniform flat tagged-record reader.
//!
//! Stores pre-serialized canonical JSON fragments as uniform tagged records
//! `(tag: u8, id: str, aux: str, keys: str, works: str, json: str)` inside a
//! zstd-compressed `WURDARL\0` container with SHA-256 verification and strict size bounds.
//! On open, only metadata is materialized and the record table is validated in place
//! without allocating nested Rust structs.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::errors::{ErrorCode, ErrorDetails, WurdaError};
use crate::inscriptions::decompress_zstd_capped_with_limit;

/// Eight-byte magic prefix for every Wurda rune-lore pack (`WURDARL\0`).
pub const RUNE_LORE_PACK_MAGIC: [u8; 8] = *b"WURDARL\0";

/// Binary format major version.
pub const RUNE_LORE_FORMAT_MAJOR: u16 = 1;

/// Binary format minor version (`1` = zstd-compressed uniform tagged record table).
pub const RUNE_LORE_FORMAT_MINOR: u16 = 1;

/// Maximum permitted compressed pack size in bytes (250,000 B).
pub const MAX_RUNE_LORE_PACK_BYTES: usize = 250_000;

/// Maximum permitted decompressed payload size in bytes (2 MiB).
pub const MAX_RUNE_LORE_DECOMPRESSED_BYTES: usize = 2 * 1024 * 1024;

/// Maximum allowed byte length of `data_version`.
pub const MAX_DATA_VERSION_LEN: usize = 64;

/// Record tags stored in the uniform 6-field `WURDARL\0` body table.
#[cfg(any(feature = "bindings", feature = "authoring"))]
pub(crate) const TAG_WORK: u8 = 0;
#[cfg(any(feature = "bindings", feature = "authoring"))]
pub(crate) const TAG_POEM_SUMMARY: u8 = 1;
#[cfg(any(feature = "bindings", feature = "authoring"))]
pub(crate) const TAG_POEM_FULL: u8 = 2;
#[cfg(any(feature = "bindings", feature = "authoring"))]
pub(crate) const TAG_STANZA: u8 = 3;
#[cfg(any(feature = "bindings", feature = "authoring"))]
pub(crate) const TAG_MEANING: u8 = 4;
#[cfg(any(feature = "bindings", feature = "authoring"))]
pub(crate) const TAG_KENNING: u8 = 5;
#[cfg(any(feature = "bindings", feature = "authoring"))]
pub(crate) const TAG_INSCRIPTION_REF: u8 = 6;
const MAX_RECORD_TAG: u8 = 6;

/// Pack-level metadata for a `rune-lore` pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuneLoreMeta {
    /// Release data version string.
    pub data_version: String,
    /// Licence summary noting any non-CC-BY-SA third-party parts.
    pub licence: String,
    /// Human-readable attribution line.
    pub attribution: String,
    /// Number of poems stored in the pack.
    pub poems: u16,
    /// Number of kennings/descriptions stored in the pack.
    pub kennings: u16,
    /// Number of rune meaning entries stored in the pack.
    pub meanings: u16,
    /// Number of bibliographic works stored in the pack.
    pub works: u16,
}

/// Pre-indexed stanza entry used when building a `WURDARL\0` pack.
#[cfg(feature = "authoring")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedStanza {
    /// Pinned letter IDs referenced by this stanza.
    pub letter_ids: Vec<String>,
    /// Bibliography work IDs cited by this stanza.
    pub work_ids: Vec<String>,
    /// Pre-serialized canonical JSON for `RuneStanzaMatch`.
    pub match_json: String,
}

/// Pre-indexed poem entry used when building a `WURDARL\0` pack.
#[cfg(feature = "authoring")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedPoem {
    /// Stable poem ID.
    pub id: String,
    /// Script ID used by the poem.
    pub script_id: String,
    /// Pre-serialized canonical JSON for `PoemSummary`.
    pub summary_json: String,
    /// Pre-serialized canonical JSON for the full poem object.
    pub full_json: String,
    /// Bibliography work IDs cited by the poem (edition + poem + stanzas).
    pub work_ids: Vec<String>,
    /// Indexed stanzas belonging to this poem.
    pub stanzas: Vec<IndexedStanza>,
}

/// Pre-indexed rune meaning entry used when building a `WURDARL\0` pack.
#[cfg(feature = "authoring")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedMeaning {
    /// Pinned letter ID.
    pub letter_id: String,
    /// Script ID owning `letter_id`.
    pub script_id: String,
    /// Bibliography work IDs cited by this meaning.
    pub work_ids: Vec<String>,
    /// Pre-serialized canonical JSON for the meaning object.
    pub json: String,
}

/// Pre-indexed kenning/description entry used when building a `WURDARL\0` pack.
#[cfg(feature = "authoring")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedKenning {
    /// Pinned letter ID, if mapped.
    pub letter_id: Option<String>,
    /// Whether `kind == "kenning"`.
    pub is_kenning: bool,
    /// Bibliography work IDs cited by this item.
    pub work_ids: Vec<String>,
    /// Pre-serialized canonical JSON for `RuneInscriptionRef` when `source_kind == "inscription"`.
    pub inscription_ref_json: Option<String>,
    /// Pre-serialized canonical JSON for the kenning/description object.
    pub json: String,
}

/// Flat indexed payload used when building a `WURDARL\0` pack.
#[cfg(feature = "authoring")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuneLoreIndex {
    /// Pack metadata.
    pub meta: RuneLoreMeta,
    /// `(work_id, json)` pairs sorted by `work_id`.
    pub works: Vec<(String, String)>,
    /// Indexed poems sorted by `id`.
    pub poems: Vec<IndexedPoem>,
    /// Indexed meanings sorted by `letter_id`.
    pub meanings: Vec<IndexedMeaning>,
    /// Indexed kennings/descriptions sorted by `id`.
    pub kennings: Vec<IndexedKenning>,
}

/// Opened, immutable rune-lore pack handle.
#[derive(Debug, Clone)]
pub struct RuneLorePack {
    meta: RuneLoreMeta,
    #[cfg_attr(not(feature = "bindings"), allow(dead_code))]
    body: Arc<[u8]>,
}

impl RuneLorePack {
    /// Verifies container framing, bounds, SHA-256 hash, and flat record table.
    pub fn verify_bytes(bytes: &[u8]) -> Result<(), WurdaError> {
        let _ = decode_pack(bytes)?;
        Ok(())
    }

    /// Opens a rune-lore pack from raw bytes (always checks header, hash, and record table).
    pub fn open(bytes: Arc<[u8]>) -> Result<Self, WurdaError> {
        let (meta, body) = decode_pack(&bytes)?;
        Ok(Self { meta, body })
    }

    /// Returns pack metadata.
    pub fn meta(&self) -> &RuneLoreMeta {
        &self.meta
    }

    /// Returns the validated uniform record table body for zero-copy scanning.
    #[cfg(feature = "bindings")]
    pub(crate) fn body(&self) -> &[u8] {
        &self.body
    }
}

/// Encodes a [`RuneLoreIndex`] into a zstd-compressed `WURDARL\0` pack.
#[cfg(feature = "authoring")]
pub fn encode_rune_lore_index(
    data_version: &str,
    idx: &RuneLoreIndex,
) -> Result<Vec<u8>, WurdaError> {
    if data_version.is_empty() || data_version.len() > MAX_DATA_VERSION_LEN {
        return Err(rl_err("pack_header", "invalid data_version length"));
    }
    let join_ids = |ids: &[String], field: &str| -> Result<String, WurdaError> {
        for id in ids {
            if id.contains(' ') {
                return Err(rl_err(
                    "pack_encode",
                    format!("{field} id '{id}' contains a space"),
                ));
            }
        }
        Ok(ids.join(" "))
    };

    let mut recs: Vec<(u8, &str, &str, String, String, &str)> = Vec::new();
    for (id, json) in &idx.works {
        recs.push((TAG_WORK, id, "", String::new(), String::new(), json));
    }
    for p in &idx.poems {
        recs.push((
            TAG_POEM_SUMMARY,
            &p.id,
            &p.script_id,
            String::new(),
            String::new(),
            &p.summary_json,
        ));
        recs.push((
            TAG_POEM_FULL,
            &p.id,
            &p.script_id,
            String::new(),
            join_ids(&p.work_ids, "poem.work_ids")?,
            &p.full_json,
        ));
        for s in &p.stanzas {
            recs.push((
                TAG_STANZA,
                &p.id,
                "",
                join_ids(&s.letter_ids, "stanza.letter_ids")?,
                join_ids(&s.work_ids, "stanza.work_ids")?,
                &s.match_json,
            ));
        }
    }
    for m in &idx.meanings {
        recs.push((
            TAG_MEANING,
            &m.letter_id,
            &m.script_id,
            String::new(),
            join_ids(&m.work_ids, "meaning.work_ids")?,
            &m.json,
        ));
    }
    for k in &idx.kennings {
        let lid = k.letter_id.as_deref().unwrap_or("");
        let works = join_ids(&k.work_ids, "kenning.work_ids")?;
        recs.push((
            TAG_KENNING,
            lid,
            if k.is_kenning { "1" } else { "0" },
            String::new(),
            works.clone(),
            &k.json,
        ));
        if let Some(ir) = k.inscription_ref_json.as_deref() {
            recs.push((TAG_INSCRIPTION_REF, lid, "", String::new(), works, ir));
        }
    }

    let mut raw = Vec::new();
    w_str(&mut raw, &idx.meta.data_version);
    w_str(&mut raw, &idx.meta.licence);
    w_str(&mut raw, &idx.meta.attribution);
    raw.extend_from_slice(&idx.meta.poems.to_le_bytes());
    raw.extend_from_slice(&idx.meta.kennings.to_le_bytes());
    raw.extend_from_slice(&idx.meta.meanings.to_le_bytes());
    raw.extend_from_slice(&idx.meta.works.to_le_bytes());

    w_var(&mut raw, recs.len());
    for (tag, id, aux, keys, works, json) in &recs {
        if !is_valid_json_object(json) {
            return Err(rl_err(
                "pack_encode",
                format!("record tag {tag} id '{id}' json must be a valid JSON object"),
            ));
        }
        raw.push(*tag);
        w_str(&mut raw, id);
        w_str(&mut raw, aux);
        w_str(&mut raw, keys);
        w_str(&mut raw, works);
        w_str(&mut raw, json);
    }

    if raw.len() > MAX_RUNE_LORE_DECOMPRESSED_BYTES {
        return Err(rl_err(
            "pack_bounds",
            format!(
                "decompressed rune-lore payload ({} B) exceeds {MAX_RUNE_LORE_DECOMPRESSED_BYTES} B",
                raw.len()
            ),
        ));
    }
    let compressed = zstd::bulk::compress(&raw, 19)
        .map_err(|e| rl_err("pack_encode", format!("zstd compress failed: {e}")))?;
    let header_len = 8 + 2 + 2 + 2 + data_version.len() + 32 + 4;
    if header_len + compressed.len() > MAX_RUNE_LORE_PACK_BYTES {
        return Err(rl_err(
            "pack_bounds",
            format!(
                "rune-lore pack ({} B) exceeds limit {MAX_RUNE_LORE_PACK_BYTES} B",
                header_len + compressed.len()
            ),
        ));
    }
    let hash = Sha256::digest(&compressed);
    let mut out = Vec::with_capacity(header_len + compressed.len());
    out.extend_from_slice(&RUNE_LORE_PACK_MAGIC);
    out.extend_from_slice(&RUNE_LORE_FORMAT_MAJOR.to_le_bytes());
    out.extend_from_slice(&RUNE_LORE_FORMAT_MINOR.to_le_bytes());
    out.extend_from_slice(&(data_version.len() as u16).to_le_bytes());
    out.extend_from_slice(data_version.as_bytes());
    out.extend_from_slice(&hash);
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(&compressed);
    Ok(out)
}

#[inline(never)]
fn decode_pack(bytes: &[u8]) -> Result<(RuneLoreMeta, Arc<[u8]>), WurdaError> {
    let bad = || rl_err("pack_decode", "bad pack");
    if bytes.len() > MAX_RUNE_LORE_PACK_BYTES {
        return Err(bad());
    }
    let mut d = Dec { b: bytes, i: 0 };
    if d.slice(8).ok() != Some(RUNE_LORE_PACK_MAGIC.as_slice())
        || d.u16().map_err(|()| bad())? != RUNE_LORE_FORMAT_MAJOR
        || d.u16().map_err(|()| bad())? != RUNE_LORE_FORMAT_MINOR
    {
        return Err(bad());
    }
    let ver_len = usize::from(d.u16().map_err(|()| bad())?);
    if ver_len == 0 || ver_len > MAX_DATA_VERSION_LEN {
        return Err(bad());
    }
    let expected_ver =
        std::str::from_utf8(d.slice(ver_len).map_err(|()| bad())?).map_err(|_| bad())?;
    let expected_hash = d.slice(32).map_err(|()| bad())?;
    let len_b = d.slice(4).map_err(|()| bad())?;
    let rest = &bytes[d.i..];
    if rest.len() != u32::from_le_bytes([len_b[0], len_b[1], len_b[2], len_b[3]]) as usize {
        return Err(bad());
    }
    if Sha256::digest(rest).as_slice() != expected_hash {
        return Err(WurdaError::new(
            ErrorCode::PackHash,
            "rune-lore SHA-256 mismatch",
            ErrorDetails {
                pack_code: Some("pack_hash".to_owned()),
                ..ErrorDetails::default()
            },
        ));
    }
    let raw =
        decompress_zstd_capped_with_limit(rest, MAX_RUNE_LORE_DECOMPRESSED_BYTES, "rune-lore")?;
    let mut p = Dec { b: &raw, i: 0 };
    let dv = p.str_ref().map_err(|()| bad())?;
    let licence = p.str_ref().map_err(|()| bad())?;
    let attribution = p.str_ref().map_err(|()| bad())?;
    let poems = p.u16().map_err(|()| bad())?;
    let kennings = p.u16().map_err(|()| bad())?;
    let meanings = p.u16().map_err(|()| bad())?;
    let works = p.u16().map_err(|()| bad())?;
    if dv != expected_ver {
        return Err(bad());
    }
    let body_start = p.i;
    for _ in 0..p.var().map_err(|()| bad())? {
        if p.slice(1).map_err(|()| bad())?[0] > MAX_RECORD_TAG {
            return Err(bad());
        }
        for _ in 0..4 {
            p.str_ref().map_err(|()| bad())?;
        }
        if !is_valid_json_object(p.str_ref().map_err(|()| bad())?) {
            return Err(bad());
        }
    }
    if p.i != raw.len() {
        return Err(bad());
    }
    Ok((
        RuneLoreMeta {
            data_version: dv.to_owned(),
            licence: licence.to_owned(),
            attribution: attribution.to_owned(),
            poems,
            kennings,
            meanings,
            works,
        },
        Arc::from(&raw[body_start..]),
    ))
}

/// Zero-copy cursor over a validated `WURDARL\0` payload buffer.
pub(crate) struct Dec<'a> {
    pub(crate) b: &'a [u8],
    pub(crate) i: usize,
}

impl<'a> Dec<'a> {
    #[inline(never)]
    pub(crate) fn slice(&mut self, n: usize) -> Result<&'a [u8], ()> {
        let end = self
            .i
            .checked_add(n)
            .filter(|&e| e <= self.b.len())
            .ok_or(())?;
        let s = &self.b[self.i..end];
        self.i = end;
        Ok(s)
    }

    pub(crate) fn u16(&mut self) -> Result<u16, ()> {
        let s = self.slice(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }

    #[inline(never)]
    pub(crate) fn var(&mut self) -> Result<usize, ()> {
        let mut val = 0usize;
        let mut shift = 0u32;
        loop {
            let byte = self.slice(1)?[0];
            val |= usize::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(val);
            }
            shift += 7;
            if shift >= 28 {
                return Err(());
            }
        }
    }

    #[inline(never)]
    pub(crate) fn str_ref(&mut self) -> Result<&'a str, ()> {
        let n = self.var()?;
        std::str::from_utf8(self.slice(n)?).map_err(|_| ())
    }
}

#[cfg(feature = "authoring")]
fn w_var(o: &mut Vec<u8>, mut n: usize) {
    loop {
        let mut byte = (n & 0x7f) as u8;
        n >>= 7;
        if n != 0 {
            byte |= 0x80;
        }
        o.push(byte);
        if n == 0 {
            break;
        }
    }
}

#[cfg(feature = "authoring")]
fn w_str(o: &mut Vec<u8>, s: &str) {
    w_var(o, s.len());
    o.extend_from_slice(s.as_bytes());
}

const MAX_JSON_DEPTH: usize = 32;

/// Strict zero-allocation RFC 8259 validator ensuring each stored record
/// fragment is exactly one valid JSON object with no trailing bytes.
#[inline(never)]
fn is_valid_json_object(s: &str) -> bool {
    let mut j = JVal {
        b: s.as_bytes(),
        i: 0,
    };
    j.ws();
    if j.peek() != Some(b'{') || j.val(0).is_err() {
        return false;
    }
    j.ws();
    j.i == j.b.len()
}

struct JVal<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> JVal<'a> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn next(&mut self) -> Result<u8, ()> {
        let c = self.peek().ok_or(())?;
        self.i += 1;
        Ok(c)
    }

    fn ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\r' | b'\n') = self.peek() {
            self.i += 1;
        }
    }

    fn lit(&mut self, expected: &[u8]) -> Result<(), ()> {
        if self
            .b
            .get(self.i..)
            .is_some_and(|r| r.starts_with(expected))
        {
            self.i += expected.len();
            Ok(())
        } else {
            Err(())
        }
    }

    fn string(&mut self) -> Result<(), ()> {
        if self.next()? != b'"' {
            return Err(());
        }
        while let Ok(c) = self.next() {
            match c {
                b'"' => return Ok(()),
                b'\\' => match self.next()? {
                    b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                    b'u' => {
                        for _ in 0..4 {
                            if !self.next()?.is_ascii_hexdigit() {
                                return Err(());
                            }
                        }
                    }
                    _ => return Err(()),
                },
                0x00..=0x1f => return Err(()),
                _ => {}
            }
        }
        Err(())
    }

    fn number(&mut self) -> Result<(), ()> {
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        match self.next()? {
            b'0' => {}
            b'1'..=b'9' => {
                while let Some(b'0'..=b'9') = self.peek() {
                    self.i += 1;
                }
            }
            _ => return Err(()),
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            if !self.next()?.is_ascii_digit() {
                return Err(());
            }
            while let Some(b'0'..=b'9') = self.peek() {
                self.i += 1;
            }
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.i += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.i += 1;
            }
            if !self.next()?.is_ascii_digit() {
                return Err(());
            }
            while let Some(b'0'..=b'9') = self.peek() {
                self.i += 1;
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn val(&mut self, depth: usize) -> Result<(), ()> {
        if depth >= MAX_JSON_DEPTH {
            return Err(());
        }
        self.ws();
        match self.peek().ok_or(())? {
            b'{' => {
                self.i += 1;
                self.ws();
                if self.peek() == Some(b'}') {
                    self.i += 1;
                    return Ok(());
                }
                loop {
                    self.ws();
                    self.string()?;
                    self.ws();
                    if self.next()? != b':' {
                        return Err(());
                    }
                    self.val(depth + 1)?;
                    self.ws();
                    match self.next()? {
                        b',' => continue,
                        b'}' => return Ok(()),
                        _ => return Err(()),
                    }
                }
            }
            b'[' => {
                self.i += 1;
                self.ws();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(());
                }
                loop {
                    self.val(depth + 1)?;
                    self.ws();
                    match self.next()? {
                        b',' => continue,
                        b']' => return Ok(()),
                        _ => return Err(()),
                    }
                }
            }
            b'"' => self.string(),
            b't' => self.lit(b"true"),
            b'f' => self.lit(b"false"),
            b'n' => self.lit(b"null"),
            b'-' | b'0'..=b'9' => self.number(),
            _ => Err(()),
        }
    }
}

fn rl_err(pack_code: &str, message: impl Into<String>) -> WurdaError {
    WurdaError::new(
        ErrorCode::Pack,
        message,
        ErrorDetails {
            pack_code: Some(pack_code.to_owned()),
            ..ErrorDetails::default()
        },
    )
}
