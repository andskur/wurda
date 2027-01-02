//! Data pack installation subcommand (`data install`) available under the `cli` feature.
//!
//! `data extract` remains gated behind the `authoring` feature; in cli-only builds it exits
//! with a clear error message naming the feature to enable.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::{Args, Subcommand};
use serde_json::json;
use wurda::ErrorCode;
use wurda::inscriptions::{INSCRIPTIONS_PACK_MAGIC, InscriptionsPack};
use wurda::rune_lore::{RUNE_LORE_PACK_MAGIC, RuneLorePack};
use wurda_lexicon::{Pack, sha256_hex};

use super::loader::{BUILTIN_RELEASE_PUBKEY, resolve_data_dir, verify_pack_signature_action};
use super::output::{json_path, print_json_ok};
#[cfg(not(feature = "authoring"))]
use super::sdk_error;
use super::{Cli, CliError, write_stdout_line};

#[derive(Debug, Args)]
pub struct DataArgs {
    #[command(subcommand)]
    pub command: DataCommands,
}

#[derive(Debug, Subcommand)]
pub enum DataCommands {
    /// Filter a raw wiktextract .jsonl.gz dump into a deterministic .jsonl.zst extract.
    #[cfg(feature = "authoring")]
    Extract(super::authoring::DataExtractArgs),
    /// Unavailable without the `authoring` feature; prints a clear error when invoked.
    #[cfg(not(feature = "authoring"))]
    #[command(hide = true)]
    Extract {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        _args: Vec<String>,
    },
    /// Verify a .wpk pack or pronunciation JSON file (and .minisig if present) and install it.
    Install(DataInstallArgs),
    /// Verify and install a voice pack (resumable for remote HTTP manifests).
    InstallVoice(super::voice::InstallVoiceArgs),
    /// Fully verify an installed voice pack (signature, sizes, and SHA-256 hashes).
    VerifyVoice(super::voice::VerifyVoiceArgs),
    /// Remove saved spoken audio files from the system cache folder.
    ClearVoiceCache(super::voice::ClearVoiceCacheArgs),
}

#[derive(Debug, Args)]
pub struct DataInstallArgs {
    pub file: PathBuf,
}

fn data_err(ctx: &str) -> impl FnOnce(std::io::Error) -> CliError + '_ {
    move |err| CliError::data(format!("{ctx}: {err}"))
}

fn read_input_bytes(path: &Path) -> Result<Vec<u8>, CliError> {
    fs::read(path)
        .map_err(|err| CliError::data(format!("missing file '{}': {err}", path.display())))
}

pub fn run_data(cli: &Cli, args: &DataArgs) -> Result<(), CliError> {
    match &args.command {
        #[cfg(feature = "authoring")]
        DataCommands::Extract(a) => super::authoring::run_data_extract(cli, a),
        #[cfg(not(feature = "authoring"))]
        DataCommands::Extract { .. } => Err(CliError::Sdk {
            exit: 4,
            err: sdk_error(
                ErrorCode::NotAvailable,
                "`wurda data extract` requires the `authoring` feature; rebuild or install with `--features authoring`",
            ),
        }),
        DataCommands::Install(a) => run_data_install(cli, a),
        DataCommands::InstallVoice(a) => super::voice::run_install_voice(cli, a),
        DataCommands::VerifyVoice(a) => super::voice::run_verify_voice(cli, a),
        DataCommands::ClearVoiceCache(a) => super::voice::run_clear_voice_cache(cli, a),
    }
}

fn run_data_install(cli: &Cli, args: &DataInstallArgs) -> Result<(), CliError> {
    if let Some(name) = args.file.file_name().and_then(|n| n.to_str())
        && super::voice::try_install_pronunciation_json(cli, &args.file, name)?
    {
        return Ok(());
    }
    let file_name = args
        .file
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| n.ends_with(".wpk"))
        .ok_or_else(|| {
            CliError::with_id(
                3,
                ErrorCode::InvalidInput,
                format!("expected a .wpk pack file, got '{}'", args.file.display()),
                args.file.display().to_string(),
            )
        })?;
    let bytes = read_input_bytes(&args.file)?;
    let sig_text = verify_pack_signature_action(
        &args.file,
        &bytes,
        BUILTIN_RELEASE_PUBKEY,
        cli.quiet,
        "installed",
    )?;

    let sha256 = sha256_hex(&bytes);
    if bytes.starts_with(&INSCRIPTIONS_PACK_MAGIC) {
        InscriptionsPack::verify_bytes(&bytes).map_err(CliError::from_sdk)?;
        let opened =
            InscriptionsPack::open(Arc::from(bytes.clone())).map_err(CliError::from_sdk)?;
        let data_version = opened.meta().data_version.clone();
        let corpus_id = opened.meta().corpus_id.clone();
        let (dest_dir, _) = resolve_data_dir(cli)?;
        fs::create_dir_all(&dest_dir).map_err(data_err("failed creating data directory"))?;
        let dest = dest_dir.join(file_name);
        write_installed_file(&dest_dir, &dest, file_name, &bytes, sig_text.as_deref())?;
        let replaced = remove_same_corpus_inscriptions_packs(&dest_dir, &dest, &corpus_id)?;
        let dest_str = json_path(&dest);
        if cli.json {
            return print_json_ok(
                "data install",
                &json!({
                    "data_version": data_version,
                    "languages": [],
                    "path": dest_str,
                    "sha256": sha256,
                    "signed": sig_text.is_some(),
                    "replaced": replaced,
                }),
            );
        }
        write_stdout_line(&format!(
            "Installed inscriptions {data_version} -> {dest_str}"
        ))?;
        if !replaced.is_empty() && !cli.quiet {
            write_stdout_line(&format!("Replaced: {}", replaced.join(", ")))?;
        }
        if !cli.quiet {
            write_stdout_line(&format!("sha256: {sha256}"))?;
        }
        return Ok(());
    }

    if bytes.starts_with(&RUNE_LORE_PACK_MAGIC) {
        let opened = RuneLorePack::open(Arc::from(bytes.clone())).map_err(CliError::from_sdk)?;
        let data_version = opened.meta().data_version.clone();
        let (dest_dir, _) = resolve_data_dir(cli)?;
        fs::create_dir_all(&dest_dir).map_err(data_err("failed creating data directory"))?;
        let dest = dest_dir.join(file_name);
        write_installed_file(&dest_dir, &dest, file_name, &bytes, sig_text.as_deref())?;
        let replaced = remove_other_rune_lore_packs(&dest_dir, &dest)?;
        let dest_str = json_path(&dest);
        if cli.json {
            return print_json_ok(
                "data install",
                &json!({
                    "data_version": data_version,
                    "languages": [],
                    "path": dest_str,
                    "sha256": sha256,
                    "signed": sig_text.is_some(),
                    "replaced": replaced,
                }),
            );
        }
        write_stdout_line(&format!("Installed rune-lore {data_version} -> {dest_str}"))?;
        if !replaced.is_empty() && !cli.quiet {
            write_stdout_line(&format!("Replaced: {}", replaced.join(", ")))?;
        }
        if !cli.quiet {
            write_stdout_line(&format!("sha256: {sha256}"))?;
        }
        return Ok(());
    }

    let pack_arc: Arc<[u8]> = Arc::from(bytes);
    Pack::verify_bytes(&pack_arc).map_err(|e| CliError::from_sdk(e.into()))?;
    let pack = Pack::open(Arc::clone(&pack_arc)).map_err(|e| CliError::from_sdk(e.into()))?;
    let meta = pack.meta();

    let (dest_dir, _) = resolve_data_dir(cli)?;
    fs::create_dir_all(&dest_dir).map_err(data_err("failed creating data directory"))?;
    let dest = dest_dir.join(file_name);
    write_installed_file(&dest_dir, &dest, file_name, &pack_arc, sig_text.as_deref())?;

    let replaced = remove_same_language_packs(&dest_dir, &dest, &meta.languages)?;
    let dest_str = json_path(&dest);
    if cli.json {
        return print_json_ok(
            "data install",
            &json!({
                "data_version": meta.data_version, "languages": meta.languages,
                "path": dest_str, "sha256": sha256, "signed": sig_text.is_some(),
                "replaced": replaced,
            }),
        );
    }
    write_stdout_line(&format!(
        "Installed {} ({}) -> {dest_str}",
        meta.data_version,
        meta.languages.join(",")
    ))?;
    if !replaced.is_empty() && !cli.quiet {
        write_stdout_line(&format!("Replaced: {}", replaced.join(", ")))?;
    }
    if !cli.quiet {
        write_stdout_line(&format!("sha256: {sha256}"))?;
    }
    Ok(())
}

fn write_installed_file(
    dest_dir: &Path,
    dest: &Path,
    file_name: &str,
    bytes: &[u8],
    sig_text: Option<&str>,
) -> Result<(), CliError> {
    let tmp = dest_dir.join(format!(".{file_name}.tmp.{}", std::process::id()));
    fs::write(&tmp, bytes)
        .and_then(|()| fs::rename(&tmp, dest))
        .map_err(|err| {
            let _ = fs::remove_file(&tmp);
            CliError::data(format!("failed installing pack: {err}"))
        })?;

    let mut sig_dest_os = dest.as_os_str().to_os_string();
    sig_dest_os.push(".minisig");
    let sig_dest = PathBuf::from(sig_dest_os);
    if let Some(sig) = sig_text {
        let sig_tmp = dest_dir.join(format!(".{file_name}.minisig.tmp.{}", std::process::id()));
        fs::write(&sig_tmp, sig)
            .and_then(|()| fs::rename(&sig_tmp, &sig_dest))
            .map_err(|err| {
                let _ = fs::remove_file(&sig_tmp);
                CliError::data(format!("failed installing signature: {err}"))
            })?;
    } else if sig_dest.exists() {
        let _ = fs::remove_file(&sig_dest);
    }
    Ok(())
}

fn remove_same_corpus_inscriptions_packs(
    dir: &Path,
    keep: &Path,
    corpus_id: &str,
) -> Result<Vec<String>, CliError> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(data_err("failed scanning data directory"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p != keep && p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("wpk")
        })
        .collect();
    paths.sort();

    let mut replaced = Vec::new();
    for path in paths {
        let Ok(bytes) = fs::read(&path) else { continue };
        if !bytes.starts_with(&INSCRIPTIONS_PACK_MAGIC) {
            continue;
        }
        // Only replace an older pack of the exact same corpus that decodes cleanly.
        // Packs from other corpora or unreadable future formats stay untouched.
        let Ok(existing) = InscriptionsPack::open(Arc::from(bytes)) else {
            continue;
        };
        if existing.meta().corpus_id == corpus_id {
            remove_pack_and_sig(&path, &mut replaced)?;
        }
    }
    Ok(replaced)
}

fn remove_same_language_packs(
    dir: &Path,
    keep: &Path,
    languages: &[String],
) -> Result<Vec<String>, CliError> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(data_err("failed scanning data directory"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p != keep && p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("wpk")
        })
        .collect();
    paths.sort();

    let mut replaced = Vec::new();
    for path in paths {
        let Ok(bytes) = fs::read(&path) else { continue };
        if bytes.starts_with(&INSCRIPTIONS_PACK_MAGIC) || bytes.starts_with(&RUNE_LORE_PACK_MAGIC) {
            continue;
        }
        let Ok(existing) = Pack::open(Arc::from(bytes)) else {
            continue;
        };
        if existing
            .meta()
            .languages
            .iter()
            .any(|l| languages.contains(l))
        {
            remove_pack_and_sig(&path, &mut replaced)?;
        }
    }
    Ok(replaced)
}

fn remove_other_rune_lore_packs(dir: &Path, keep: &Path) -> Result<Vec<String>, CliError> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(data_err("failed scanning data directory"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p != keep && p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("wpk")
        })
        .collect();
    paths.sort();

    let mut replaced = Vec::new();
    for path in paths {
        let Ok(bytes) = fs::read(&path) else { continue };
        if !bytes.starts_with(&RUNE_LORE_PACK_MAGIC) {
            continue;
        }
        let Ok(_) = RuneLorePack::open(Arc::from(bytes)) else {
            continue;
        };
        remove_pack_and_sig(&path, &mut replaced)?;
    }
    Ok(replaced)
}

fn remove_pack_and_sig(path: &Path, replaced: &mut Vec<String>) -> Result<(), CliError> {
    fs::remove_file(path).map_err(data_err("failed removing older pack"))?;
    let mut sig_os = path.as_os_str().to_os_string();
    sig_os.push(".minisig");
    let sig_path = PathBuf::from(sig_os);
    if sig_path.exists() {
        let _ = fs::remove_file(&sig_path);
    }
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        replaced.push(name.to_owned());
    }
    Ok(())
}
