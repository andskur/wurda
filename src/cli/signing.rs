//! Release signing and verification subcommands: `sign` and `verify`.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, IsTerminal, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Args;
use minisign::SecretKey;
use serde_json::json;
use wurda::ErrorCode;
use wurda::inscriptions::{
    INSCRIPTIONS_PACK_MAGIC, InscriptionsPack, is_supported_inscriptions_major,
};
use wurda_lexicon::{
    MAX_SIGNATURE_BYTES, PACK_MAGIC, Pack, ReleaseManifest, ReleasePublicKey, VerifiedManifest,
    sha256_hex,
};
use zeroize::Zeroizing;

use super::loader::BUILTIN_RELEASE_PUBKEY;
use super::output::{json_path, print_json_ok};
use super::{Cli, CliError, write_stdout_line};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Args)]
pub struct SignArgs {
    /// Files to sign (each writes <FILE>.minisig).
    #[arg(required = true, value_name = "FILE")]
    pub files: Vec<PathBuf>,
    /// Minisign encrypted secret key file (must live outside any git repository).
    #[arg(long, value_name = "FILE")]
    pub key: PathBuf,
}

#[derive(Debug, Args)]
pub struct VerifyArgs {
    /// Pack, release manifest, or artifact to verify (against <FILE>.minisig unless --unsigned).
    #[arg(value_name = "FILE")]
    pub file: PathBuf,
    /// Optional minisign public key file (defaults to the built-in release key).
    #[arg(long, value_name = "FILE")]
    pub pubkey: Option<PathBuf>,
    /// Verify pack/manifest structure and SHA-256 hashes without checking .minisig signatures.
    #[arg(long)]
    pub unsigned: bool,
    /// Require every pack listed in a release manifest to be present on disk.
    #[arg(long)]
    pub require_packs: bool,
}

pub fn run_sign(cli: &Cli, args: &SignArgs) -> Result<(), CliError> {
    if env::var_os("CI").is_some_and(|v| !v.is_empty()) {
        return Err(CliError::signature(
            "refusing to run `wurda sign` while the CI environment variable is set",
        ));
    }
    let file_names = validate_target_names(&args.files)?;
    reject_git_repo_key(&args.key)?;
    reject_key_overwrite(&args.key, &args.files)?;
    if !args.key.is_file() {
        return Err(CliError::data(format!(
            "missing file '{}'",
            args.key.display()
        )));
    }
    for path in &args.files {
        if !path.is_file() {
            return Err(CliError::data(format!("missing file '{}'", path.display())));
        }
    }

    let mut passphrase = prompt_passphrase()?;
    let sk =
        SecretKey::from_file(&args.key, Some(std::mem::take(&mut *passphrase))).map_err(|err| {
            CliError::signature(format!(
                "failed decrypting signing key '{}': {err}",
                args.key.display()
            ))
        })?;

    let ts = current_unix_secs();
    let mut records = Vec::with_capacity(args.files.len());
    for (path, name) in args.files.iter().zip(file_names.iter()) {
        let trusted = format!("timestamp:{ts}\tfile:{name}");
        let file = File::open(path)
            .map_err(|err| CliError::data(format!("failed opening '{}': {err}", path.display())))?;
        let sig_box = minisign::sign(
            None,
            &sk,
            BufReader::new(file),
            Some(&trusted),
            Some("wurda minisign signature"),
        )
        .map_err(|err| {
            CliError::signature(format!("signing failed for '{}': {err}", path.display()))
        })?;
        let sig_path = sig_path_for(path);
        write_atomic_str(&sig_path, &sig_box.into_string())?;
        records.push((json_path(path), json_path(&sig_path)));
    }

    if cli.json {
        let items: Vec<_> = records
            .iter()
            .map(|(file, sig)| json!({ "file": file, "signature": sig }))
            .collect();
        return print_json_ok("sign", &json!({ "signed": items }));
    }
    for (file, sig) in &records {
        write_stdout_line(&format!("Signed {file} -> {sig}"))?;
    }
    Ok(())
}

pub fn run_verify(cli: &Cli, args: &VerifyArgs) -> Result<(), CliError> {
    let file_bytes = fs::read(&args.file)
        .map_err(|err| CliError::data(format!("missing file '{}': {err}", args.file.display())))?;
    let is_inscriptions_pack = file_bytes.starts_with(&INSCRIPTIONS_PACK_MAGIC);
    let is_pack = is_inscriptions_pack
        || file_bytes.starts_with(&PACK_MAGIC)
        || args.file.extension().and_then(|e| e.to_str()) == Some("wpk");
    let is_manifest = !is_pack
        && (args.file.file_name().and_then(|n| n.to_str()) == Some("manifest.json")
            || (args.file.extension().and_then(|e| e.to_str()) == Some("json")
                && serde_json::from_slice::<ReleaseManifest>(&file_bytes).is_ok()));

    let (sig_path, trusted_comment, verified_packs, skipped_packs, kind) = if args.unsigned {
        let (verified, skipped, kind) = verify_unsigned_target(
            &args.file,
            &file_bytes,
            is_pack,
            is_manifest,
            args.require_packs,
        )?;
        (None, None, verified, skipped, kind)
    } else {
        let pubkey = resolve_pubkey(args.pubkey.as_deref())?;
        let sig_p = sig_path_for(&args.file);
        let sig_text = read_capped_sig(&sig_p)?;
        let comment = pubkey.verify_bytes(&file_bytes, &sig_text).map_err(|err| {
            CliError::signature(format!(
                "signature verification failed for '{}': {err}",
                args.file.display()
            ))
        })?;
        let (verified, skipped, kind) = verify_signed_target(
            &args.file,
            &file_bytes,
            &sig_text,
            &pubkey,
            is_pack,
            is_manifest,
            args.require_packs,
        )?;
        (
            Some(json_path(&sig_p)),
            Some(comment),
            verified,
            skipped,
            kind,
        )
    };

    if cli.json {
        return print_json_ok(
            "verify",
            &json!({
                "file": json_path(&args.file),
                "signature": sig_path,
                "kind": kind,
                "unsigned": args.unsigned,
                "trusted_comment": trusted_comment,
                "verified_packs": verified_packs,
                "skipped_packs": skipped_packs,
            }),
        );
    }
    let summary = match &trusted_comment {
        Some(comment) => format!("Verified {} ({kind}, {comment})", args.file.display()),
        None => format!("Verified unsigned {} ({kind})", args.file.display()),
    };
    write_stdout_line(&summary)?;
    if is_manifest {
        write_stdout_line(&format!(
            "verified_packs: {}",
            format_pack_list(&verified_packs)
        ))?;
        write_stdout_line(&format!(
            "skipped_packs: {}",
            format_pack_list(&skipped_packs)
        ))?;
    }
    Ok(())
}

fn verify_signed_target(
    path: &Path,
    file_bytes: &[u8],
    sig_text: &str,
    pubkey: &ReleasePublicKey,
    is_pack: bool,
    is_manifest: bool,
    require_packs: bool,
) -> Result<(Vec<String>, Vec<String>, &'static str), CliError> {
    if is_pack {
        if file_bytes.starts_with(&INSCRIPTIONS_PACK_MAGIC) {
            InscriptionsPack::verify_bytes(file_bytes).map_err(CliError::from_sdk)?;
            return Ok((Vec::new(), Vec::new(), "inscriptions_pack"));
        }
        Pack::verify_bytes(file_bytes).map_err(|e| CliError::from_sdk(e.into()))?;
        return Ok((Vec::new(), Vec::new(), "pack"));
    }
    if is_manifest {
        let verified =
            VerifiedManifest::verify_and_parse(file_bytes, sig_text, pubkey, wurda::version())
                .map_err(|err| {
                    CliError::signature(format!("manifest verification failed: {err}"))
                })?;
        let (ok_packs, skipped) = verify_sibling_manifest_packs(
            path,
            &verified.manifest().data_version,
            &verified.manifest().packs,
            Some(&verified),
            Some(pubkey),
            require_packs,
        )?;
        return Ok((ok_packs, skipped, "manifest"));
    }
    Ok((Vec::new(), Vec::new(), "file"))
}

fn verify_unsigned_target(
    path: &Path,
    file_bytes: &[u8],
    is_pack: bool,
    is_manifest: bool,
    require_packs: bool,
) -> Result<(Vec<String>, Vec<String>, &'static str), CliError> {
    if is_pack {
        if file_bytes.starts_with(&INSCRIPTIONS_PACK_MAGIC) {
            InscriptionsPack::verify_bytes(file_bytes).map_err(CliError::from_sdk)?;
            return Ok((Vec::new(), Vec::new(), "inscriptions_pack"));
        }
        Pack::verify_bytes(file_bytes).map_err(|e| CliError::from_sdk(e.into()))?;
        return Ok((Vec::new(), Vec::new(), "pack"));
    }
    if is_manifest {
        let manifest: ReleaseManifest = serde_json::from_slice(file_bytes)
            .map_err(|err| CliError::signature(format!("manifest parse failed: {err}")))?;
        manifest
            .validate()
            .map_err(|err| CliError::signature(format!("manifest validation failed: {err}")))?;
        manifest
            .check_sdk_compatibility(wurda::version())
            .map_err(|err| CliError::signature(format!("manifest compatibility failed: {err}")))?;
        let (ok_packs, skipped) = verify_sibling_manifest_packs(
            path,
            &manifest.data_version,
            &manifest.packs,
            None,
            None,
            require_packs,
        )?;
        return Ok((ok_packs, skipped, "manifest"));
    }
    Ok((Vec::new(), Vec::new(), "file"))
}

fn verify_sibling_manifest_packs(
    manifest_path: &Path,
    expected_data_version: &str,
    packs: &[wurda_lexicon::ManifestPack],
    verified_manifest: Option<&VerifiedManifest>,
    pubkey: Option<&ReleasePublicKey>,
    require_packs: bool,
) -> Result<(Vec<String>, Vec<String>), CliError> {
    let dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let mut verified_packs = Vec::new();
    let mut skipped_packs = Vec::new();
    for pack in packs {
        let pack_file = pack
            .url
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .or_else(|| pack.signature.strip_suffix(".minisig"));
        let Some(name) = pack_file else {
            skipped_packs.push(pack.name.clone());
            continue;
        };
        let pack_path = dir.join(name);
        if !pack_path.is_file() {
            skipped_packs.push(pack.name.clone());
            continue;
        }
        let bytes = fs::read(&pack_path).map_err(|err| {
            CliError::data(format!("failed reading '{}': {err}", pack_path.display()))
        })?;
        let is_inscriptions =
            pack.kind == "inscriptions" || bytes.starts_with(&INSCRIPTIONS_PACK_MAGIC);
        if is_inscriptions {
            let major = pack
                .format
                .split('.')
                .next()
                .and_then(|s| s.parse::<u16>().ok());
            if !major.is_some_and(is_supported_inscriptions_major) {
                return Err(CliError::signature(format!(
                    "manifest pack '{}' has unsupported inscriptions format '{}'",
                    pack.name, pack.format
                )));
            }
            if bytes.len() as u64 != pack.size {
                return Err(CliError::signature(format!(
                    "manifest pack '{}' size mismatch: expected {}, got {}",
                    pack.name,
                    pack.size,
                    bytes.len()
                )));
            }
            let actual = sha256_hex(&bytes);
            if actual != pack.sha256 {
                return Err(CliError::signature(format!(
                    "manifest pack '{}' sha256 mismatch: expected {}, got {actual}",
                    pack.name, pack.sha256
                )));
            }
            if verified_manifest.is_some()
                && let Some(pk) = pubkey
            {
                let sig = read_capped_sig(&dir.join(&pack.signature))?;
                pk.verify_bytes(&bytes, &sig).map_err(|err| {
                    CliError::signature(format!(
                        "manifest pack '{}' failed verification: {err}",
                        pack.name
                    ))
                })?;
            }
            let pack_arc: Arc<[u8]> = Arc::from(bytes);
            InscriptionsPack::verify_bytes(&pack_arc).map_err(CliError::from_sdk)?;
            let opened = InscriptionsPack::open(pack_arc).map_err(CliError::from_sdk)?;
            if opened.meta().data_version != expected_data_version {
                return Err(CliError::signature(format!(
                    "manifest pack '{}' metadata mismatch",
                    pack.name
                )));
            }
            verified_packs.push(pack.name.clone());
            continue;
        }
        match verified_manifest {
            Some(verified) => {
                let sig = read_capped_sig(&dir.join(&pack.signature))?;
                verified
                    .verify_pack(&pack.name, &bytes, &sig)
                    .map_err(|err| {
                        CliError::signature(format!(
                            "manifest pack '{}' failed verification: {err}",
                            pack.name
                        ))
                    })?;
            }
            None => {
                if bytes.len() as u64 != pack.size {
                    return Err(CliError::signature(format!(
                        "manifest pack '{}' size mismatch: expected {}, got {}",
                        pack.name,
                        pack.size,
                        bytes.len()
                    )));
                }
                let actual = sha256_hex(&bytes);
                if actual != pack.sha256 {
                    return Err(CliError::signature(format!(
                        "manifest pack '{}' sha256 mismatch: expected {}, got {actual}",
                        pack.name, pack.sha256
                    )));
                }
                let pack_arc: Arc<[u8]> = Arc::from(bytes);
                Pack::verify_bytes(&pack_arc).map_err(|e| CliError::from_sdk(e.into()))?;
                let opened = Pack::open(pack_arc).map_err(|e| CliError::from_sdk(e.into()))?;
                let meta = opened.meta();
                if meta.data_version != expected_data_version
                    || !meta.languages.contains(&pack.language)
                {
                    return Err(CliError::signature(format!(
                        "manifest pack '{}' metadata mismatch",
                        pack.name
                    )));
                }
            }
        }
        verified_packs.push(pack.name.clone());
    }
    if require_packs && !skipped_packs.is_empty() {
        return Err(CliError::signature(format!(
            "missing required manifest pack(s): {}",
            skipped_packs.join(", ")
        )));
    }
    Ok((verified_packs, skipped_packs))
}

fn read_capped_sig(sig_path: &Path) -> Result<String, CliError> {
    let meta = fs::metadata(sig_path).map_err(|err| {
        CliError::signature(format!(
            "missing or unreadable signature '{}': {err}",
            sig_path.display()
        ))
    })?;
    if meta.len() > MAX_SIGNATURE_BYTES as u64 {
        return Err(CliError::signature(format!(
            "signature '{}' exceeds {MAX_SIGNATURE_BYTES} byte limit",
            sig_path.display()
        )));
    }
    fs::read_to_string(sig_path).map_err(|err| {
        CliError::signature(format!(
            "missing or unreadable signature '{}': {err}",
            sig_path.display()
        ))
    })
}

fn resolve_pubkey(explicit: Option<&Path>) -> Result<ReleasePublicKey, CliError> {
    let raw = match explicit {
        Some(path) => fs::read_to_string(path)
            .map_err(|err| CliError::data(format!("missing file '{}': {err}", path.display())))?,
        None => BUILTIN_RELEASE_PUBKEY
            .ok_or_else(|| {
                CliError::signature(
                    "no release public key is built into this CLI; pass --pubkey FILE",
                )
            })?
            .to_owned(),
    };
    ReleasePublicKey::parse(&raw)
        .map_err(|err| CliError::signature(format!("invalid public key: {err}")))
}

fn validate_target_names(files: &[PathBuf]) -> Result<Vec<String>, CliError> {
    let mut names = Vec::with_capacity(files.len());
    for path in files {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return Err(CliError::with_id(
                3,
                ErrorCode::InvalidInput,
                format!("target '{}' has no valid UTF-8 filename", path.display()),
                path.display().to_string(),
            ));
        };
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(CliError::with_id(
                3,
                ErrorCode::InvalidInput,
                format!(
                    "target '{}' filename contains invalid control characters",
                    path.display()
                ),
                path.display().to_string(),
            ));
        }
        names.push(name.to_owned());
    }
    Ok(names)
}

fn reject_key_overwrite(key_path: &Path, targets: &[PathBuf]) -> Result<(), CliError> {
    let (_, canon_key) = resolve_paths_for_compare(key_path)?;
    for target in targets {
        let (_, canon_target) = resolve_paths_for_compare(target)?;
        let (_, canon_sig) = resolve_paths_for_compare(&sig_path_for(target))?;
        if canon_key == canon_target || canon_key == canon_sig {
            return Err(CliError::signature(format!(
                "refusing to sign or overwrite the signing key path '{}'",
                key_path.display()
            )));
        }
    }
    Ok(())
}

fn reject_git_repo_key(key_path: &Path) -> Result<(), CliError> {
    let (normalized, canonical) = resolve_paths_for_compare(key_path)?;
    for root in [&normalized, &canonical] {
        for anc in root.ancestors() {
            if anc.file_name().and_then(|n| n.to_str()) == Some(".git") {
                return Err(CliError::signature(format!(
                    "refusing to read signing key '{}' inside a git repository",
                    key_path.display()
                )));
            }
            check_git_marker(&anc.join(".git"), key_path)?;
            if is_bare_git_dir(anc, key_path)? {
                return Err(CliError::signature(format!(
                    "refusing to read signing key '{}' inside a bare git repository",
                    key_path.display()
                )));
            }
        }
    }
    Ok(())
}

fn check_git_marker(path: &Path, key_path: &Path) -> Result<(), CliError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(CliError::signature(format!(
            "refusing to read signing key '{}' inside a git repository",
            key_path.display()
        ))),
        Err(err)
            if matches!(
                err.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(())
        }
        Err(err) => Err(CliError::signature(format!(
            "failed checking git repository boundary at '{}': {err}",
            path.display()
        ))),
    }
}

fn is_bare_git_dir(dir: &Path, key_path: &Path) -> Result<bool, CliError> {
    let head = check_metadata_kind(&dir.join("HEAD"), false, key_path)?;
    let objects = check_metadata_kind(&dir.join("objects"), true, key_path)?;
    let refs = check_metadata_kind(&dir.join("refs"), true, key_path)?;
    Ok(head && objects && refs)
}

fn check_metadata_kind(path: &Path, want_dir: bool, key_path: &Path) -> Result<bool, CliError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(if want_dir {
            meta.is_dir()
        } else {
            meta.is_file()
        }),
        Err(err)
            if matches!(
                err.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(false)
        }
        Err(err) => Err(CliError::signature(format!(
            "failed inspecting repository check near '{}': {err}",
            key_path.display()
        ))),
    }
}

fn resolve_paths_for_compare(path: &Path) -> Result<(PathBuf, PathBuf), CliError> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir()
            .map_err(|err| CliError::data(format!("cannot determine working directory: {err}")))?
            .join(path)
    };
    let mut normalized = PathBuf::new();
    for comp in abs.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    let mut probe = normalized.as_path();
    let mut suffix = Vec::new();
    while !probe.exists() {
        let Some(name) = probe.file_name() else { break };
        suffix.push(name.to_os_string());
        let Some(parent) = probe.parent() else { break };
        probe = parent;
    }
    let mut canonical = if probe.exists() {
        fs::canonicalize(probe).unwrap_or_else(|_| probe.to_path_buf())
    } else {
        normalized.clone()
    };
    for part in suffix.into_iter().rev() {
        canonical.push(part);
    }
    Ok((normalized, canonical))
}

fn prompt_passphrase() -> Result<Zeroizing<String>, CliError> {
    if std::io::stdin().is_terminal() {
        let pw = rpassword::prompt_password("Key passphrase: ")
            .map_err(|err| CliError::data(format!("failed reading key passphrase: {err}")))?;
        Ok(Zeroizing::new(pw))
    } else {
        let mut line = Zeroizing::new(String::new());
        std::io::stdin()
            .read_line(&mut line)
            .map_err(|err| CliError::data(format!("failed reading key passphrase: {err}")))?;
        while line.ends_with(['\r', '\n']) {
            line.pop();
        }
        Ok(line)
    }
}

fn sig_path_for(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".minisig");
    PathBuf::from(os)
}

fn current_unix_secs() -> u64 {
    if let Ok(raw) = env::var("SOURCE_DATE_EPOCH")
        && let Ok(secs) = raw.trim().parse::<u64>()
    {
        return secs;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn format_pack_list(list: &[String]) -> String {
    if list.is_empty() {
        "(none)".to_owned()
    } else {
        list.join(", ")
    }
}

fn write_atomic_str(dest: &Path, content: &str) -> Result<(), CliError> {
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output.minisig");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dest.with_file_name(format!(".{name}.tmp.{}.{seq}", std::process::id()));
    let write_res = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut file| {
            file.write_all(content.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, dest));
    write_res.map_err(|err| {
        let _ = fs::remove_file(&tmp);
        CliError::data(format!("failed writing '{}': {err}", dest.display()))
    })
}
