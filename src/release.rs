//! Release manifest and pack signature verification against the built-in public key.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use wurda_lexicon::{ManifestError, ReleasePublicKey, VerifiedManifest, sha256_hex};

use crate::errors::{ErrorCode, ErrorDetails, WurdaError};
use crate::inscriptions::{
    INSCRIPTIONS_PACK_MAGIC, InscriptionsPack, is_supported_inscriptions_major,
};

/// Production Ed25519 minisign public key embedded in `wurda` (`docs/wurda-release.pub`).
pub const BUILTIN_RELEASE_PUBKEY: &str = "RWRTNw/azQLDkqWvKAxDrSRmBa9lweYlKvNClrJCH479SuzZe34o49Oa";

/// Summary returned after verifying a release manifest, pack, and both detached signatures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseVerification {
    /// Verified release data version string.
    pub data_version: String,
    /// Minimum compatible SDK version declared by the manifest.
    pub min_sdk: String,
    /// Logical pack name matched inside the manifest.
    pub pack_name: String,
    /// Language code declared by the verified pack entry.
    pub language: String,
    /// Binary pack format (`MAJOR.MINOR`).
    pub format: String,
    /// Verified pack byte length.
    pub size: u64,
    /// Verified lowercase hex SHA-256 digest of the pack bytes.
    pub sha256: String,
    /// Trusted comment embedded in the verified manifest signature.
    pub manifest_trusted_comment: String,
    /// Trusted comment embedded in the verified pack signature.
    pub pack_trusted_comment: String,
    /// Base64 Ed25519 minisign public key used for verification.
    pub public_key: String,
}

/// Summary returned after verifying a single `.wpk` pack and its detached `.minisig` signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackVerification {
    /// Verified pack byte length.
    pub size: u64,
    /// Verified lowercase hex SHA-256 digest of the pack bytes.
    pub sha256: String,
    /// Trusted comment embedded in the verified pack signature.
    pub trusted_comment: String,
    /// Base64 Ed25519 minisign public key used for verification.
    pub public_key: String,
}

/// Verifies a `.wpk` pack and its detached `.minisig` signature against
/// [`BUILTIN_RELEASE_PUBKEY`].
pub fn verify_pack_signature(
    pack_bytes: &[u8],
    pack_sig: &str,
) -> Result<PackVerification, WurdaError> {
    verify_pack_signature_with_key(pack_bytes, pack_sig, BUILTIN_RELEASE_PUBKEY)
}

/// Verifies a `.wpk` pack and its detached `.minisig` signature against an explicit
/// base64 Ed25519 minisign public key.
pub fn verify_pack_signature_with_key(
    pack_bytes: &[u8],
    pack_sig: &str,
    pubkey_raw: &str,
) -> Result<PackVerification, WurdaError> {
    let pubkey = ReleasePublicKey::parse(pubkey_raw).map_err(|err| {
        WurdaError::new(
            ErrorCode::Signature,
            format!("invalid release public key: {err}"),
            ErrorDetails::default(),
        )
    })?;
    let trusted_comment = pubkey.verify_bytes(pack_bytes, pack_sig).map_err(|err| {
        WurdaError::new(
            ErrorCode::Signature,
            format!("signature check failed: {err}"),
            ErrorDetails::default(),
        )
    })?;
    Ok(PackVerification {
        size: pack_bytes.len() as u64,
        sha256: sha256_hex(pack_bytes),
        trusted_comment,
        public_key: pubkey.as_base64().to_owned(),
    })
}

/// Verifies a release manifest, its `.minisig`, a `.wpk` pack, and the pack's `.minisig`
/// against [`BUILTIN_RELEASE_PUBKEY`].
pub fn verify_release_pack(
    manifest_bytes: &[u8],
    manifest_sig: &str,
    pack_bytes: &[u8],
    pack_sig: &str,
) -> Result<ReleaseVerification, WurdaError> {
    verify_release_pack_with_key(
        manifest_bytes,
        manifest_sig,
        pack_bytes,
        pack_sig,
        BUILTIN_RELEASE_PUBKEY,
    )
}

fn verify_release_pack_with_key(
    manifest_bytes: &[u8],
    manifest_sig: &str,
    pack_bytes: &[u8],
    pack_sig: &str,
    pubkey_raw: &str,
) -> Result<ReleaseVerification, WurdaError> {
    let pubkey = ReleasePublicKey::parse(pubkey_raw).map_err(map_manifest_error)?;
    let verified =
        VerifiedManifest::verify_and_parse(manifest_bytes, manifest_sig, &pubkey, crate::version())
            .map_err(map_manifest_error)?;
    let manifest_trusted_comment = pubkey
        .verify_bytes(manifest_bytes, manifest_sig)
        .map_err(map_manifest_error)?;

    let pack_entry = select_manifest_pack(&verified, pack_bytes).map_err(map_manifest_error)?;
    let is_inscriptions_manifest = pack_entry.kind == "inscriptions";
    let is_inscriptions_magic = pack_bytes.starts_with(&INSCRIPTIONS_PACK_MAGIC);
    if is_inscriptions_manifest != is_inscriptions_magic {
        return Err(WurdaError::new(
            ErrorCode::Pack,
            format!(
                "manifest pack '{}' kind '{}' does not match binary header",
                pack_entry.name, pack_entry.kind
            ),
            ErrorDetails {
                pack_code: Some("pack_kind".to_owned()),
                ..ErrorDetails::default()
            },
        ));
    }

    let pack_trusted_comment = if is_inscriptions_manifest {
        let major = pack_entry
            .format
            .split('.')
            .next()
            .and_then(|s| s.parse::<u16>().ok());
        if !major.is_some_and(is_supported_inscriptions_major) {
            return Err(WurdaError::new(
                ErrorCode::Pack,
                format!(
                    "manifest pack '{}' has unsupported inscriptions format '{}'",
                    pack_entry.name, pack_entry.format
                ),
                ErrorDetails {
                    pack_code: Some("pack_major".to_owned()),
                    ..ErrorDetails::default()
                },
            ));
        }
        let actual_size = pack_bytes.len() as u64;
        if actual_size != pack_entry.size {
            return Err(WurdaError::new(
                ErrorCode::PackHash,
                format!(
                    "manifest pack '{}' size mismatch: expected {}, got {actual_size}",
                    pack_entry.name, pack_entry.size
                ),
                ErrorDetails::default(),
            ));
        }
        let actual_sha = sha256_hex(pack_bytes);
        if actual_sha != pack_entry.sha256 {
            return Err(WurdaError::new(
                ErrorCode::PackHash,
                format!(
                    "manifest pack '{}' sha256 mismatch: expected {}, got {actual_sha}",
                    pack_entry.name, pack_entry.sha256
                ),
                ErrorDetails::default(),
            ));
        }
        let comment = pubkey
            .verify_bytes(pack_bytes, pack_sig)
            .map_err(map_manifest_error)?;
        InscriptionsPack::verify_bytes(pack_bytes)?;
        let opened = InscriptionsPack::open(Arc::from(pack_bytes.to_vec()))?;
        if opened.meta().data_version != verified.manifest().data_version {
            return Err(WurdaError::new(
                ErrorCode::Manifest,
                format!(
                    "manifest pack '{}' data_version '{}' does not match manifest '{}'",
                    pack_entry.name,
                    opened.meta().data_version,
                    verified.manifest().data_version
                ),
                ErrorDetails::default(),
            ));
        }
        comment
    } else {
        verified
            .verify_pack(&pack_entry.name, pack_bytes, pack_sig)
            .map_err(map_manifest_error)?;
        pubkey
            .verify_bytes(pack_bytes, pack_sig)
            .map_err(map_manifest_error)?
    };

    Ok(ReleaseVerification {
        data_version: verified.manifest().data_version.clone(),
        min_sdk: verified.manifest().min_sdk.clone(),
        pack_name: pack_entry.name.clone(),
        language: pack_entry.language.clone(),
        format: pack_entry.format.clone(),
        size: pack_entry.size,
        sha256: pack_entry.sha256.clone(),
        manifest_trusted_comment,
        pack_trusted_comment,
        public_key: pubkey.as_base64().to_owned(),
    })
}

fn select_manifest_pack<'a>(
    verified: &'a VerifiedManifest,
    pack_bytes: &[u8],
) -> Result<&'a wurda_lexicon::ManifestPack, ManifestError> {
    let packs = &verified.manifest().packs;
    if packs.len() == 1 {
        return Ok(&packs[0]);
    }
    let digest = sha256_hex(pack_bytes);
    if let Some(found) = packs.iter().find(|p| p.sha256 == digest) {
        return Ok(found);
    }
    Err(ManifestError::PackNotFound(digest))
}

fn map_manifest_error(err: ManifestError) -> WurdaError {
    if let ManifestError::PackFormat(pack_err) = err {
        return WurdaError::from(pack_err);
    }
    let message = err.to_string();
    match err.code() {
        "incompatible" => {
            WurdaError::new(ErrorCode::Incompatible, message, ErrorDetails::default())
        }
        "pack_major" => WurdaError::new(
            ErrorCode::Pack,
            message,
            ErrorDetails {
                pack_code: Some("pack_major".to_owned()),
                ..ErrorDetails::default()
            },
        ),
        "pack_hash" => WurdaError::new(ErrorCode::PackHash, message, ErrorDetails::default()),
        "signature" => WurdaError::new(ErrorCode::Signature, message, ErrorDetails::default()),
        _ => WurdaError::new(ErrorCode::Manifest, message, ErrorDetails::default()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    use wurda_lexicon::{ManifestPack, ReleaseManifest, ReleasePublicKey, sha256_hex};
    use wurda_lexicon_builder::{MinisignKeyPair, PackInput, PackMetaInput, PackWriter};

    use super::{
        BUILTIN_RELEASE_PUBKEY, verify_pack_signature_with_key, verify_release_pack_with_key,
    };
    use crate::errors::ErrorCode;

    fn synthetic_pack() -> Vec<u8> {
        PackWriter::write(&PackInput {
            meta: PackMetaInput {
                data_version: "2026.10.01-1".to_owned(),
                languages: vec!["gem-pro".to_owned()],
                sources: vec![],
                licence: "CC BY-SA 4.0".to_owned(),
                attribution: "Test fixture".to_owned(),
                builder_version: "0.1.0".to_owned(),
                alphabet_rule_pack: None,
                morphology_table_pack: None,
                orthography_majors: BTreeMap::new(),
            },
            entries: vec![],
            redirects: vec![],
        })
        .expect("write synthetic pack")
    }

    fn build_signed_bundle(
        seed: u8,
        min_sdk: &str,
        pack_bytes: &[u8],
    ) -> (String, Vec<u8>, String, String) {
        let kp = MinisignKeyPair::from_seed([seed; 32], *b"TESTKEY1");
        let manifest = ReleaseManifest::new(
            "2026.10.01-1",
            min_sdk,
            vec![ManifestPack {
                name: "lexicon-gem-pro".to_owned(),
                kind: "lexicon".to_owned(),
                language: "gem-pro".to_owned(),
                format: "2.0".to_owned(),
                url: "https://example.org/wurda-lexicon-gem-pro-2026.10.01-1.wpk".to_owned(),
                size: pack_bytes.len() as u64,
                sha256: sha256_hex(pack_bytes),
                signature: "wurda-lexicon-gem-pro-2026.10.01-1.wpk.minisig".to_owned(),
            }],
        );
        let manifest_bytes = manifest.to_json_vec().expect("serialize manifest");
        let manifest_sig = kp
            .sign_bytes(
                &manifest_bytes,
                "wurda-test-key",
                "timestamp:1700000000\tfile:manifest.json",
            )
            .expect("sign manifest");
        let pack_sig = kp
            .sign_bytes(
                pack_bytes,
                "wurda-test-key",
                "timestamp:1700000000\tfile:pack.wpk",
            )
            .expect("sign pack");
        (
            kp.public_key_base64(),
            manifest_bytes,
            manifest_sig,
            pack_sig,
        )
    }

    #[test]
    fn builtin_pubkey_matches_docs_file() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/wurda-release.pub");
        let raw = fs::read_to_string(&path).expect("read docs/wurda-release.pub");
        let parsed = ReleasePublicKey::parse(&raw).expect("parse docs/wurda-release.pub");
        assert_eq!(parsed.as_base64(), BUILTIN_RELEASE_PUBKEY);
    }

    #[test]
    fn verifies_valid_bundle_and_rejects_tampering_and_incompatible_sdk() {
        let pack = synthetic_pack();
        let (pubkey, manifest, manifest_sig, pack_sig) = build_signed_bundle(0x42, "0.1.0", &pack);

        let ok = verify_release_pack_with_key(&manifest, &manifest_sig, &pack, &pack_sig, &pubkey)
            .expect("valid signed bundle must verify");
        assert_eq!(ok.data_version, "2026.10.01-1");
        assert_eq!(ok.pack_name, "lexicon-gem-pro");
        assert_eq!(ok.language, "gem-pro");
        assert_eq!(ok.format, "2.0");
        assert_eq!(ok.size, pack.len() as u64);
        assert_eq!(ok.sha256, sha256_hex(&pack));
        assert_eq!(
            ok.manifest_trusted_comment,
            "timestamp:1700000000\tfile:manifest.json"
        );
        assert_eq!(
            ok.pack_trusted_comment,
            "timestamp:1700000000\tfile:pack.wpk"
        );
        assert_eq!(ok.public_key, pubkey);

        let mut bad_manifest = manifest.clone();
        bad_manifest[0] ^= 0x01;
        let err =
            verify_release_pack_with_key(&bad_manifest, &manifest_sig, &pack, &pack_sig, &pubkey)
                .expect_err("tampered manifest must fail");
        assert_eq!(err.code, ErrorCode::Signature);

        let mut bad_pack = pack.clone();
        bad_pack[0] ^= 0x01;
        let err =
            verify_release_pack_with_key(&manifest, &manifest_sig, &bad_pack, &pack_sig, &pubkey)
                .expect_err("tampered pack must fail");
        assert_eq!(err.code, ErrorCode::PackHash);

        let (wrong_key, _, _, _) = build_signed_bundle(0x99, "0.1.0", &pack);
        let err =
            verify_release_pack_with_key(&manifest, &manifest_sig, &pack, &pack_sig, &wrong_key)
                .expect_err("wrong public key must fail");
        assert_eq!(err.code, ErrorCode::Signature);

        let (_, _, _, wrong_sig) = build_signed_bundle(0x42, "0.1.0", b"other-bytes");
        let err =
            verify_release_pack_with_key(&manifest, &manifest_sig, &pack, &wrong_sig, &pubkey)
                .expect_err("mismatched pack signature must fail");
        assert_eq!(err.code, ErrorCode::Signature);

        let (hi_key, hi_manifest, hi_msig, hi_psig) = build_signed_bundle(0x42, "9.9.9", &pack);
        let err = verify_release_pack_with_key(&hi_manifest, &hi_msig, &pack, &hi_psig, &hi_key)
            .expect_err("incompatible min_sdk must fail");
        assert_eq!(err.code, ErrorCode::Incompatible);
    }

    fn synthetic_inscriptions_pack(data_version: &str) -> Vec<u8> {
        use sha2::{Digest, Sha256};

        use crate::inscriptions::{
            INSCRIPTIONS_FORMAT_MAJOR, INSCRIPTIONS_FORMAT_MINOR, INSCRIPTIONS_PACK_MAGIC,
            InscriptionsCounts, InscriptionsPackMeta, InscriptionsPackPayload,
            InscriptionsSourceMeta,
        };

        let payload = InscriptionsPackPayload {
            meta: InscriptionsPackMeta {
                corpus_id: "scandinavia".to_owned(),
                corpus_label: "Scandinavia".to_owned(),
                data_version: data_version.to_owned(),
                builder_version: "0.2.0".to_owned(),
                alphabet_rule_pack: "0.1.0".to_owned(),
                lexicon_version: "2026.10.01-1".to_owned(),
                source: InscriptionsSourceMeta {
                    database: "Test DB".to_owned(),
                    version: "3.1".to_owned(),
                    archive: "test.zip".to_owned(),
                    sha256: "0".repeat(64),
                    downloaded: "2026-12-20".to_owned(),
                    url: "https://example.org/db".to_owned(),
                    licence: "ODbL-1.0 AND DbCL-1.0".to_owned(),
                    attribution: "Test attribution".to_owned(),
                },
                counts: InscriptionsCounts::default(),
            },
            inscriptions: Vec::new(),
        };
        let payload_bytes = postcard::to_allocvec(&payload).expect("encode payload");
        let hash = Sha256::digest(&payload_bytes);
        let mut out = Vec::new();
        out.extend_from_slice(&INSCRIPTIONS_PACK_MAGIC);
        out.extend_from_slice(&INSCRIPTIONS_FORMAT_MAJOR.to_le_bytes());
        out.extend_from_slice(&INSCRIPTIONS_FORMAT_MINOR.to_le_bytes());
        out.extend_from_slice(&(data_version.len() as u16).to_le_bytes());
        out.extend_from_slice(data_version.as_bytes());
        out.extend_from_slice(&hash);
        out.extend_from_slice(&(payload_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&payload_bytes);
        out
    }

    fn build_signed_inscriptions_bundle(
        seed: u8,
        min_sdk: &str,
        kind: &str,
        format: &str,
        pack_bytes: &[u8],
    ) -> (String, Vec<u8>, String, String) {
        let kp = MinisignKeyPair::from_seed([seed; 32], *b"TESTKEY2");
        let manifest = ReleaseManifest::new(
            "2026.12.20-1",
            min_sdk,
            vec![ManifestPack {
                name: "inscriptions-gmq-pro".to_owned(),
                kind: kind.to_owned(),
                language: "gmq-pro".to_owned(),
                format: format.to_owned(),
                url: "https://example.org/wurda-inscriptions-2026.12.20-1.wpk".to_owned(),
                size: pack_bytes.len() as u64,
                sha256: sha256_hex(pack_bytes),
                signature: "wurda-inscriptions-2026.12.20-1.wpk.minisig".to_owned(),
            }],
        );
        let manifest_bytes = manifest.to_json_vec().expect("serialize manifest");
        let manifest_sig = kp
            .sign_bytes(
                &manifest_bytes,
                "wurda-test-key",
                "timestamp:1700000000\tfile:manifest.json",
            )
            .expect("sign manifest");
        let pack_sig = kp
            .sign_bytes(
                pack_bytes,
                "wurda-test-key",
                "timestamp:1700000000\tfile:inscriptions.wpk",
            )
            .expect("sign pack");
        (
            kp.public_key_base64(),
            manifest_bytes,
            manifest_sig,
            pack_sig,
        )
    }

    #[test]
    fn verifies_valid_inscriptions_bundle_and_rejects_tampering_and_kind_mismatch() {
        let pack = synthetic_inscriptions_pack("2026.12.20-1");
        let (pubkey, manifest, manifest_sig, pack_sig) =
            build_signed_inscriptions_bundle(0x55, "0.2.0", "inscriptions", "1.0", &pack);

        let ok = verify_release_pack_with_key(&manifest, &manifest_sig, &pack, &pack_sig, &pubkey)
            .expect("valid inscriptions bundle must verify");
        assert_eq!(ok.data_version, "2026.12.20-1");
        assert_eq!(ok.pack_name, "inscriptions-gmq-pro");
        assert_eq!(ok.language, "gmq-pro");
        assert_eq!(ok.format, "1.0");
        assert_eq!(ok.size, pack.len() as u64);
        assert_eq!(ok.sha256, sha256_hex(&pack));

        let mut bad_pack = pack.clone();
        if let Some(last) = bad_pack.last_mut() {
            *last ^= 0x01;
        }
        let err =
            verify_release_pack_with_key(&manifest, &manifest_sig, &bad_pack, &pack_sig, &pubkey)
                .expect_err("tampered inscriptions pack must fail");
        assert_eq!(err.code, ErrorCode::PackHash);

        let mut bad_manifest = manifest.clone();
        bad_manifest[0] ^= 0x01;
        let err =
            verify_release_pack_with_key(&bad_manifest, &manifest_sig, &pack, &pack_sig, &pubkey)
                .expect_err("tampered inscriptions manifest must fail");
        assert_eq!(err.code, ErrorCode::Signature);

        let (_, _, _, wrong_sig) =
            build_signed_inscriptions_bundle(0x55, "0.2.0", "inscriptions", "1.0", b"other");
        let err =
            verify_release_pack_with_key(&manifest, &manifest_sig, &pack, &wrong_sig, &pubkey)
                .expect_err("mismatched inscriptions signature must fail");
        assert_eq!(err.code, ErrorCode::Signature);

        let (mk, mm, mms, mps) =
            build_signed_inscriptions_bundle(0x55, "0.2.0", "lexicon", "1.0", &pack);
        let err = verify_release_pack_with_key(&mm, &mms, &pack, &mps, &mk)
            .expect_err("kind mismatch must fail");
        assert_eq!(err.code, ErrorCode::Pack);
    }

    #[test]
    fn verify_pack_signature_accepts_valid_and_rejects_bad_inputs() {
        let pack = synthetic_pack();
        let kp = MinisignKeyPair::from_seed([0x22; 32], *b"TESTKEY3");
        let pubkey = kp.public_key_base64();
        let sig = kp
            .sign_bytes(
                &pack,
                "wurda-test-key",
                "timestamp:1700000000\tfile:test.wpk",
            )
            .expect("sign pack");

        let ok = verify_pack_signature_with_key(&pack, &sig, &pubkey)
            .expect("valid pack signature must verify");
        assert_eq!(ok.size, pack.len() as u64);
        assert_eq!(ok.sha256, sha256_hex(&pack));
        assert!(ok.trusted_comment.contains("file:test.wpk"));
        assert_eq!(ok.public_key, pubkey);

        let mut tampered = pack.clone();
        tampered[0] ^= 0xff;
        let err = verify_pack_signature_with_key(&tampered, &sig, &pubkey)
            .expect_err("tampered pack must fail");
        assert_eq!(err.code, ErrorCode::Signature);

        let err = verify_pack_signature_with_key(&pack, "not a signature", &pubkey)
            .expect_err("malformed signature must fail");
        assert_eq!(err.code, ErrorCode::Signature);

        let other_kp = MinisignKeyPair::from_seed([0x33; 32], *b"TESTKEY4");
        let err = verify_pack_signature_with_key(&pack, &sig, &other_kp.public_key_base64())
            .expect_err("wrong public key must fail");
        assert_eq!(err.code, ErrorCode::Signature);
    }
}
