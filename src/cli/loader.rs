//! Pack discovery, optional minisign verification, and `Core` initialization.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use directories::BaseDirs;
use wurda::languages::language_settings;
use wurda::{
    Core, CoreConfig, inscriptions::INSCRIPTIONS_PACK_MAGIC, limits::is_entry_id,
    rune_lore::RUNE_LORE_PACK_MAGIC, verify_pack_signature_with_key,
};

use super::{Cli, CliError, Commands};

pub(crate) const BUILTIN_RELEASE_PUBKEY: Option<&str> = Some(wurda::BUILTIN_RELEASE_PUBKEY);

pub fn load_core(cli: &Cli) -> Result<Core, CliError> {
    let (paths, from_data_dir) = resolve_pack_paths(cli)?;
    let mut lexicon_buffers = Vec::with_capacity(paths.len());
    let mut inscriptions_buffers: Vec<Arc<[u8]>> = Vec::new();
    let mut rune_lore_buffer: Option<Arc<[u8]>> = None;

    for path in &paths {
        // `#![forbid(unsafe_code)]` precludes uninit `Arc` or `mmap` without `unsafe`;
        // drop each temporary `Vec<u8>` immediately via `Arc::from` before reading the next pack.
        let bytes = fs::read(path).map_err(|err| {
            CliError::data(format!("failed to read pack '{}': {err}", path.display()))
        })?;
        if from_data_dir {
            verify_pack_signature(path, &bytes, BUILTIN_RELEASE_PUBKEY, cli.quiet)?;
        }
        if bytes.starts_with(&INSCRIPTIONS_PACK_MAGIC) {
            inscriptions_buffers.push(Arc::from(bytes));
        } else if bytes.starts_with(&RUNE_LORE_PACK_MAGIC) {
            if rune_lore_buffer.replace(Arc::from(bytes)).is_some() {
                return Err(CliError::data(
                    "multiple rune-lore packs loaded; keep only one wurda-rune-lore-*.wpk",
                ));
            }
        } else {
            lexicon_buffers.push(Arc::from(bytes));
        }
    }

    let mut cfg = CoreConfig::new(lexicon_buffers);
    if !inscriptions_buffers.is_empty() {
        cfg = cfg.with_inscriptions_packs(inscriptions_buffers);
    }
    if let Some(rl) = rune_lore_buffer {
        cfg = cfg.with_rune_lore_pack(rl);
    }
    let core = Core::open(cfg).map_err(CliError::from_sdk)?;
    if !cli.quiet {
        for warning in &core.info().warnings {
            eprintln!("warning: {warning}");
        }
    }
    Ok(core)
}

/// Load `Core` when packs are present, returning `Ok(None)` if the data directory is missing or empty.
///
/// Explicit `--pack` arguments, unreadable directories, invalid packs, and bad signatures still error.
pub fn load_core_optional(cli: &Cli) -> Result<Option<Core>, CliError> {
    if !cli.pack.is_empty() {
        return load_core(cli).map(Some);
    }
    let (dir, _) = match resolve_data_dir(cli) {
        Ok(pair) => pair,
        Err(_) => return Ok(None),
    };
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(CliError::data(format!(
                "data directory '{}' unavailable ({err}); pass --pack FILE or set WURDA_DATA",
                dir.display()
            )));
        }
    };
    let mut has_wpk = false;
    for entry in entries {
        let entry = entry.map_err(|err| {
            CliError::data(format!(
                "failed to read directory '{}': {err}",
                dir.display()
            ))
        })?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("wpk") {
            has_wpk = true;
            break;
        }
    }
    if !has_wpk {
        return Ok(None);
    }
    load_core(cli).map(Some)
}

fn resolve_pack_paths(cli: &Cli) -> Result<(Vec<PathBuf>, bool), CliError> {
    if !cli.pack.is_empty() {
        for path in &cli.pack {
            if !path.is_file() {
                return Err(CliError::data(format!(
                    "pack file not found: '{}'",
                    path.display()
                )));
            }
        }
        return Ok((cli.pack.clone(), false));
    }

    let (dir, explicit_dir) = resolve_data_dir(cli)?;
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(err)
            if err.kind() == std::io::ErrorKind::NotFound
                && !explicit_dir
                && allows_packless(cli) =>
        {
            return Ok((Vec::new(), false));
        }
        Err(err) => {
            let hint = if matches!(cli.command, Commands::Read(_)) {
                "pass --pack FILE, set WURDA_DATA, or pass --pairing none"
            } else {
                "pass --pack FILE or set WURDA_DATA"
            };
            return Err(CliError::data(format!(
                "data directory '{}' unavailable ({err}); {hint}",
                dir.display()
            )));
        }
    };

    let mut packs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|err| {
            CliError::data(format!(
                "failed to read directory '{}': {err}",
                dir.display()
            ))
        })?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("wpk") {
            packs.push(path);
        }
    }
    packs.sort();

    if packs.is_empty() {
        if !explicit_dir && allows_packless(cli) {
            return Ok((Vec::new(), false));
        }
        let hint = if matches!(cli.command, Commands::Read(_)) {
            "pass --pack FILE, install a pack, or pass --pairing none for translit-only read"
        } else {
            "pass --pack FILE or install a pack"
        };
        return Err(CliError::data(format!(
            "no .wpk pack files found in '{}'; {hint}",
            dir.display()
        )));
    }
    Ok((packs, true))
}

fn allows_packless(cli: &Cli) -> bool {
    match &cli.command {
        Commands::Scripts
        | Commands::Bindrunes(_)
        | Commands::Profiles
        | Commands::Translit(_)
        | Commands::Pronounce(_)
        | Commands::Speak(_)
        | Commands::Info
        | Commands::Rune(_)
        | Commands::Poem(_)
        | Commands::Kennings(_) => true,
        Commands::Write(args) => !is_entry_id(args.text_or_id.trim()),
        Commands::Read(_) => {
            cli.pairing.as_deref() == Some("none")
                || [
                    cli.lang.as_deref(),
                    cli.pairing
                        .as_deref()
                        .and_then(|p| p.split_once('.'))
                        .map(|(lang, _)| lang),
                ]
                .into_iter()
                .flatten()
                .any(|lang| language_settings(lang).reads_without_words)
        }
        Commands::Metre(args) => args.inscription.is_none(),
        Commands::Search(_)
        | Commands::Entry(_)
        | Commands::Forms(_)
        | Commands::Analyse(_)
        | Commands::Attests(_)
        | Commands::Inscription(_)
        | Commands::Compare(_)
        | Commands::Alliterate(_)
        | Commands::Rhyme(_)
        | Commands::Name(_)
        | Commands::Data(_) => false,
        #[cfg(feature = "authoring")]
        Commands::Vectors(_) => true,
        #[cfg(feature = "authoring")]
        Commands::Build(_)
        | Commands::Validate(_)
        | Commands::Diff(_)
        | Commands::Sign(_)
        | Commands::Verify(_) => false,
    }
}

pub(crate) fn resolve_data_dir(cli: &Cli) -> Result<(PathBuf, bool), CliError> {
    if let Some(dir) = &cli.data {
        return Ok((dir.clone(), true));
    }
    if let Some(env_dir) = env::var_os("WURDA_DATA")
        && !env_dir.is_empty()
    {
        return Ok((PathBuf::from(env_dir), true));
    }
    BaseDirs::new()
        .map(|base| (base.data_dir().join("wurda"), false))
        .ok_or_else(|| {
            CliError::data(
                "cannot determine platform data directory; pass --data DIR or --pack FILE",
            )
        })
}

pub(crate) fn resolve_cache_dir() -> Result<PathBuf, CliError> {
    if let Some(env_dir) = env::var_os("WURDA_CACHE")
        && !env_dir.is_empty()
    {
        return Ok(PathBuf::from(env_dir));
    }
    BaseDirs::new()
        .map(|base| base.cache_dir().join("wurda"))
        .ok_or_else(|| CliError::data("cannot determine platform cache directory"))
}

pub(crate) fn verify_pack_signature(
    pack_path: &Path,
    pack_bytes: &[u8],
    pubkey_raw: Option<&str>,
    quiet: bool,
) -> Result<(), CliError> {
    let _ = verify_pack_signature_action(pack_path, pack_bytes, pubkey_raw, quiet, "loaded")?;
    Ok(())
}

pub(crate) fn verify_pack_signature_action(
    pack_path: &Path,
    pack_bytes: &[u8],
    pubkey_raw: Option<&str>,
    quiet: bool,
    action: &str,
) -> Result<Option<String>, CliError> {
    let mut sig_os = pack_path.as_os_str().to_os_string();
    sig_os.push(".minisig");
    let sig_path = PathBuf::from(sig_os);

    if !sig_path.is_file() {
        if !quiet {
            eprintln!(
                "warning: unsigned pack '{}' {action} without .minisig signature",
                pack_path.display()
            );
        }
        return Ok(None);
    }

    let Some(raw_key) = pubkey_raw else {
        return Err(CliError::signature(format!(
            "signature '{}' found, but no release public key is built into this CLI",
            sig_path.display()
        )));
    };

    let sig_text = fs::read_to_string(&sig_path).map_err(|err| {
        CliError::signature(format!(
            "failed to read signature '{}': {err}",
            sig_path.display()
        ))
    })?;
    verify_pack_signature_with_key(pack_bytes, &sig_text, raw_key).map_err(|err| {
        let msg = if let Some(rest) = err.message.strip_prefix("signature check failed: ") {
            format!(
                "signature check failed for '{}': {rest}",
                pack_path.display()
            )
        } else {
            err.message
        };
        CliError::signature(msg)
    })?;
    Ok(Some(sig_text))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use wurda_lexicon_builder::MinisignKeyPair;

    use super::{CliError, verify_pack_signature};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn keyed_minisig_verification_accepts_valid_and_rejects_tampered() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("wurda-loader-sig-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp dir");
        let pack_path = dir.join("test.wpk");
        let sig_path = dir.join("test.wpk.minisig");

        let payload = b"WURDAPK\0synthetic-payload";
        fs::write(&pack_path, payload).expect("write pack");

        let keypair = MinisignKeyPair::from_seed([0x11; 32], *b"TESTKEY1");
        let pubkey_b64 = keypair.public_key_base64();
        let sig = keypair
            .sign_bytes(payload, "wurda-test-key-do-not-trust", "trusted-test")
            .expect("sign bytes");
        fs::write(&sig_path, &sig).expect("write sig");

        // Valid signature succeeds.
        verify_pack_signature(&pack_path, payload, Some(&pubkey_b64), true)
            .expect("valid signature must pass");

        // Tampered payload fails with exit 6.
        let err = verify_pack_signature(&pack_path, b"WURDAPK\0tampered!", Some(&pubkey_b64), true)
            .expect_err("tampered pack must fail");
        assert!(matches!(err, CliError::Sdk { exit: 6, .. }));

        // Present .minisig with no built-in key refuses with exit 6.
        let err = verify_pack_signature(&pack_path, payload, None, true)
            .expect_err("unverifiable signature must fail");
        assert!(matches!(err, CliError::Sdk { exit: 6, .. }));

        let _ = fs::remove_dir_all(&dir);
    }
}
