//! Pack discovery, optional minisign verification, and `Core` initialization.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use directories::BaseDirs;
use wurda::{Core, CoreConfig};
use wurda_lexicon::ReleasePublicKey;

use super::{Cli, CliError};

const BUILTIN_RELEASE_PUBKEY: Option<&str> = None;

pub fn load_core(cli: &Cli) -> Result<Core, CliError> {
    let (paths, from_data_dir) = resolve_pack_paths(cli)?;
    let mut buffers = Vec::with_capacity(paths.len());

    for path in &paths {
        let bytes = fs::read(path).map_err(|err| {
            CliError::data(format!("failed to read pack '{}': {err}", path.display()))
        })?;
        if from_data_dir {
            verify_pack_signature(path, &bytes, BUILTIN_RELEASE_PUBKEY, cli.quiet || cli.json)?;
        }
        buffers.push(Arc::from(bytes));
    }

    let core = Core::open(CoreConfig::new(buffers)).map_err(CliError::from_sdk)?;
    if !(cli.quiet || cli.json) {
        for warning in &core.info().warnings {
            eprintln!("warning: {warning}");
        }
    }
    Ok(core)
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

    let dir = resolve_data_dir(cli)?;
    let entries = fs::read_dir(&dir).map_err(|err| {
        CliError::data(format!(
            "data directory '{}' unavailable ({err}); pass --pack FILE or set WURDA_DATA",
            dir.display()
        ))
    })?;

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
        return Err(CliError::data(format!(
            "no .wpk pack files found in '{}'; pass --pack FILE or install a pack",
            dir.display()
        )));
    }
    Ok((packs, true))
}

fn resolve_data_dir(cli: &Cli) -> Result<PathBuf, CliError> {
    if let Some(dir) = &cli.data {
        return Ok(dir.clone());
    }
    if let Some(env_dir) = env::var_os("WURDA_DATA")
        && !env_dir.is_empty()
    {
        return Ok(PathBuf::from(env_dir));
    }
    BaseDirs::new()
        .map(|base| base.data_dir().join("wurda"))
        .ok_or_else(|| {
            CliError::data(
                "cannot determine platform data directory; pass --data DIR or --pack FILE",
            )
        })
}

fn verify_pack_signature(
    pack_path: &Path,
    pack_bytes: &[u8],
    pubkey_raw: Option<&str>,
    suppress_warnings: bool,
) -> Result<(), CliError> {
    let mut sig_os = pack_path.as_os_str().to_os_string();
    sig_os.push(".minisig");
    let sig_path = PathBuf::from(sig_os);

    if !sig_path.is_file() {
        if !suppress_warnings {
            eprintln!(
                "warning: unsigned pack '{}' loaded without .minisig signature",
                pack_path.display()
            );
        }
        return Ok(());
    }

    let Some(raw_key) = pubkey_raw else {
        if !suppress_warnings {
            eprintln!(
                "warning: signature '{}' present, but no release public key is built into this CLI",
                sig_path.display()
            );
        }
        return Ok(());
    };

    let pubkey = ReleasePublicKey::parse(raw_key)
        .map_err(|err| CliError::signature(format!("invalid release public key: {err}")))?;
    let sig_text = fs::read_to_string(&sig_path).map_err(|err| {
        CliError::signature(format!(
            "failed to read signature '{}': {err}",
            sig_path.display()
        ))
    })?;
    pubkey.verify_bytes(pack_bytes, &sig_text).map_err(|err| {
        CliError::signature(format!(
            "signature check failed for '{}': {err}",
            pack_path.display()
        ))
    })?;
    Ok(())
}
