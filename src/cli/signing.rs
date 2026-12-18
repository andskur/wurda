//! Release signing and verification subcommands: `sign` and `verify`.

use std::env;
use std::fs::{self, File};
use std::io::{BufReader, IsTerminal};
use std::path::{Path, PathBuf};

use clap::Args;
use minisign::SecretKey;
use serde_json::json;
use wurda_lexicon::{PACK_MAGIC, Pack, ReleasePublicKey, VerifiedManifest};

use super::loader::BUILTIN_RELEASE_PUBKEY;
use super::output::print_json_ok;
use super::{Cli, CliError, write_stdout_line};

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
    /// Signed pack, release manifest, or artifact to verify against <FILE>.minisig.
    #[arg(value_name = "FILE")]
    pub file: PathBuf,
    /// Optional minisign public key file (defaults to the built-in release key).
    #[arg(long, value_name = "FILE")]
    pub pubkey: Option<PathBuf>,
}

pub fn run_sign(cli: &Cli, args: &SignArgs) -> Result<(), CliError> {
    if env::var_os("CI").is_some_and(|v| !v.is_empty()) {
        return Err(CliError::signature(
            "refusing to run `wurda sign` while the CI environment variable is set",
        ));
    }
    reject_git_repo_key(&args.key)?;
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

    let passphrase = prompt_passphrase()?;
    let sk = SecretKey::from_file(&args.key, Some(passphrase)).map_err(|err| {
        CliError::signature(format!(
            "failed decrypting signing key '{}': {err}",
            args.key.display()
        ))
    })?;

    let mut records = Vec::with_capacity(args.files.len());
    for path in &args.files {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("artifact");
        let trusted = format!("file:{name}");
        let file = File::open(path)
            .map_err(|err| CliError::data(format!("failed opening '{}': {err}", path.display())))?;
        let sig_box = minisign::sign(
            None,
            &sk,
            BufReader::new(file),
            Some(&trusted),
            Some("untrusted comment: wurda minisign signature"),
        )
        .map_err(|err| {
            CliError::signature(format!("signing failed for '{}': {err}", path.display()))
        })?;
        let sig_path = sig_path_for(path);
        write_atomic_str(&sig_path, &sig_box.into_string())?;
        records.push((path.display().to_string(), sig_path.display().to_string()));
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
    let pubkey = resolve_pubkey(args.pubkey.as_deref())?;
    let sig_path = sig_path_for(&args.file);
    let sig_text = fs::read_to_string(&sig_path).map_err(|err| {
        CliError::signature(format!(
            "missing or unreadable signature '{}': {err}",
            sig_path.display()
        ))
    })?;

    let trusted_comment = pubkey.verify_bytes(&file_bytes, &sig_text).map_err(|err| {
        CliError::signature(format!(
            "signature verification failed for '{}': {err}",
            args.file.display()
        ))
    })?;

    let is_pack = file_bytes.starts_with(&PACK_MAGIC)
        || args.file.extension().and_then(|e| e.to_str()) == Some("wpk");
    let is_manifest = args.file.file_name().and_then(|n| n.to_str()) == Some("manifest.json")
        || args.file.extension().and_then(|e| e.to_str()) == Some("json");

    let kind = if is_pack {
        Pack::verify_bytes(&file_bytes).map_err(|e| CliError::from_sdk(e.into()))?;
        "pack"
    } else if is_manifest {
        let verified = VerifiedManifest::verify_and_parse(
            &file_bytes,
            &sig_text,
            &pubkey,
            wurda::version(),
        )
        .map_err(|err| CliError::signature(format!("manifest verification failed: {err}")))?;
        verify_sibling_manifest_packs(&args.file, &verified)?;
        "manifest"
    } else {
        "file"
    };

    if cli.json {
        return print_json_ok(
            "verify",
            &json!({
                "file": args.file.display().to_string(),
                "signature": sig_path.display().to_string(),
                "kind": kind,
                "trusted_comment": trusted_comment,
            }),
        );
    }
    write_stdout_line(&format!(
        "Verified {} ({kind}, {trusted_comment})",
        args.file.display()
    ))
}

fn verify_sibling_manifest_packs(
    manifest_path: &Path,
    verified: &VerifiedManifest,
) -> Result<(), CliError> {
    let dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    for pack in &verified.manifest().packs {
        let pack_file = pack
            .url
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .or_else(|| pack.signature.strip_suffix(".minisig"));
        let Some(name) = pack_file else { continue };
        let pack_path = dir.join(name);
        if !pack_path.is_file() {
            continue;
        }
        let bytes = fs::read(&pack_path).map_err(|err| {
            CliError::data(format!("failed reading '{}': {err}", pack_path.display()))
        })?;
        let sig_path = dir.join(&pack.signature);
        let sig = fs::read_to_string(&sig_path).map_err(|err| {
            CliError::signature(format!(
                "missing or unreadable signature '{}': {err}",
                sig_path.display()
            ))
        })?;
        verified
            .verify_pack(&pack.name, &bytes, &sig)
            .map_err(|err| {
                CliError::signature(format!(
                    "manifest pack '{}' failed verification: {err}",
                    pack.name
                ))
            })?;
    }
    Ok(())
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

fn reject_git_repo_key(key_path: &Path) -> Result<(), CliError> {
    let abs = if key_path.is_absolute() {
        key_path.to_path_buf()
    } else {
        env::current_dir()
            .map_err(|err| CliError::data(format!("cannot determine working directory: {err}")))?
            .join(key_path)
    };
    let mut probe = abs.clone();
    while !probe.exists() {
        let Some(parent) = probe.parent() else { break };
        probe = parent.to_path_buf();
    }
    let resolved = if probe.exists() {
        fs::canonicalize(&probe).unwrap_or(abs)
    } else {
        abs
    };
    for anc in resolved.ancestors() {
        if anc.join(".git").exists() {
            return Err(CliError::signature(format!(
                "refusing to read signing key '{}' inside a git repository",
                key_path.display()
            )));
        }
    }
    Ok(())
}

fn prompt_passphrase() -> Result<String, CliError> {
    if std::io::stdin().is_terminal() {
        rpassword::prompt_password("Key passphrase: ")
            .map_err(|err| CliError::data(format!("failed reading key passphrase: {err}")))
    } else {
        let mut line = String::new();
        std::io::stdin()
            .read_line(&mut line)
            .map_err(|err| CliError::data(format!("failed reading key passphrase: {err}")))?;
        Ok(line.trim_end_matches(['\r', '\n']).to_owned())
    }
}

fn sig_path_for(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".minisig");
    PathBuf::from(os)
}

fn write_atomic_str(dest: &Path, content: &str) -> Result<(), CliError> {
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output.minisig");
    let tmp = dest.with_file_name(format!(".{name}.tmp.{}", std::process::id()));
    fs::write(&tmp, content)
        .and_then(|()| fs::rename(&tmp, dest))
        .map_err(|err| {
            let _ = fs::remove_file(&tmp);
            CliError::data(format!("failed writing '{}': {err}", dest.display()))
        })
}
