//! Release manifest and pack signature verification against the built-in public key.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use wurda_lexicon::{ManifestError, Pack, ReleasePublicKey, VerifiedManifest, sha256_hex};

use crate::errors::{ErrorCode, ErrorDetails, WurdaError};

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
    verified
        .verify_pack(&pack_entry.name, pack_bytes, pack_sig)
        .map_err(map_manifest_error)?;
    let pack_trusted_comment = pubkey
        .verify_bytes(pack_bytes, pack_sig)
        .map_err(map_manifest_error)?;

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
    if let Ok(opened) = Pack::open(Arc::from(pack_bytes)) {
        let langs = &opened.meta().languages;
        if let Some(found) = packs.iter().find(|p| langs.contains(&p.language)) {
            return Ok(found);
        }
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

    use super::{BUILTIN_RELEASE_PUBKEY, verify_release_pack_with_key};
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
}
