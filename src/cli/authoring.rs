//! Authoring and release-maintenance subcommands: `data`, `build`, `validate`, `diff`.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::{Args, Subcommand, ValueEnum};
use serde_json::json;
use wurda::ErrorCode;
use wurda_alphabet::Alphabet;
use wurda_alphabet::authoring::{compile_rule_pack_from_dir, parse_pack};
use wurda_lexicon::{
    Fact, Pack, PackError, ResolvedDescendant, ResolvedReview, ResolvedSource, ReviewId, SourceId,
    sha256_hex,
};
use wurda_lexicon_builder::{
    BuildConfig, BuildError, BuildMode, BuildReport, BuildRequest, CuratedChange, CuratedFile,
    CuratedReview, CuratedSource, DataRepoLayout, DescendantInput, EntryInput, EtymologyInput,
    EtymologyLinkInput, ExtractError, FactInput, FormInput, FormOverrideInput, GlossInput, IdMap,
    ReviewInput, ReviewersFile, SenseInput, SourceInput, WorksFile, extract_gz_to_zst,
    load_curated_dir, run_build, sha256_file, validate_language_tag,
};
use wurda_morphology::Morphology;
use wurda_morphology::authoring::compile_data_dir;
use wurda_morphology::tags::Slot;

use super::inscriptions_build::{BuildInscriptionsArgs, run_build_inscriptions};
use super::loader::{BUILTIN_RELEASE_PUBKEY, resolve_data_dir, verify_pack_signature_action};
use super::output::{json_path, print_json_ok};
use super::{Cli, CliError, write_stdout_line};

#[derive(Debug, Args)]
pub struct DataArgs {
    #[command(subcommand)]
    pub command: DataCommands,
}

#[derive(Debug, Subcommand)]
pub enum DataCommands {
    /// Filter a raw wiktextract .jsonl.gz dump into a deterministic .jsonl.zst extract.
    Extract(DataExtractArgs),
    /// Verify a .wpk pack (and .minisig if present) and install it into the data directory.
    Install(DataInstallArgs),
}

#[derive(Debug, Args)]
pub struct DataExtractArgs {
    #[arg(long, value_name = "FILE")]
    pub dump: PathBuf,
    #[arg(long, value_name = "CODE")]
    pub lang: Option<String>,
    #[arg(long, value_name = "FILE")]
    pub out: PathBuf,
}

#[derive(Debug, Args)]
pub struct DataInstallArgs {
    pub file: PathBuf,
}

#[derive(Debug, Args)]
pub struct BuildArgs {
    #[command(subcommand)]
    pub command: BuildCommands,
}

#[derive(Debug, Subcommand)]
pub enum BuildCommands {
    /// Build a lexicon pack, exports, draft manifest, SHA256SUMS, and diff report.
    Lexicon(BuildLexiconArgs),
    /// Validate an inscriptions corpus and build a WURDAIP inscriptions pack.
    Inscriptions(BuildInscriptionsArgs),
}

#[derive(Debug, Args)]
pub struct BuildLexiconArgs {
    #[arg(long, value_name = "FILE", default_value = "config/build.toml")]
    pub config: PathBuf,
    #[arg(long, conflicts_with = "preview")]
    pub release: bool,
    #[arg(long, conflicts_with = "release")]
    pub preview: bool,
    #[arg(long, value_name = "DIR")]
    pub out: PathBuf,
    #[arg(long, value_name = "FILE")]
    pub extract: Option<PathBuf>,
    #[arg(long, value_name = "VERSION")]
    pub data_version: Option<String>,
    #[arg(long, value_name = "DATE")]
    pub build_date: Option<String>,
    #[arg(long, value_name = "FILE")]
    pub prev_pack: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidateScope {
    Rules,
    Tables,
    Curated,
    Config,
    All,
}

#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// Optional scope (rules, tables, curated, config, all) or directory/config path.
    #[arg(value_name = "SCOPE_OR_PATH")]
    pub first: Option<String>,
    /// Optional directory or config path when scope is given first.
    #[arg(value_name = "PATH")]
    pub second: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DiffFormat {
    Md,
    Json,
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    pub old: PathBuf,
    pub new: PathBuf,
    #[arg(long, value_enum, default_value_t = DiffFormat::Md)]
    pub format: DiffFormat,
}

fn data_err(ctx: &str) -> impl FnOnce(std::io::Error) -> CliError + '_ {
    move |err| CliError::data(format!("{ctx}: {err}"))
}

fn read_input_bytes(path: &Path) -> Result<Vec<u8>, CliError> {
    fs::read(path)
        .map_err(|err| CliError::data(format!("missing file '{}': {err}", path.display())))
}

fn val_err<E: Display>(path: &Path) -> impl FnOnce(E) -> CliError + '_ {
    move |err| CliError::validation(format!("{}: {err}", path.display()))
}

fn write_lines(lines: &[String]) -> Result<(), CliError> {
    lines.iter().try_for_each(|l| write_stdout_line(l))
}

pub fn run_data(cli: &Cli, args: &DataArgs) -> Result<(), CliError> {
    match &args.command {
        DataCommands::Extract(a) => run_data_extract(cli, a),
        DataCommands::Install(a) => run_data_install(cli, a),
    }
}

fn run_data_extract(cli: &Cli, args: &DataExtractArgs) -> Result<(), CliError> {
    let lang = args
        .lang
        .as_deref()
        .or(cli.lang.as_deref())
        .unwrap_or("gem-pro");
    validate_language_tag(lang)
        .map_err(|msg| CliError::with_id(3, ErrorCode::UnknownLanguage, msg, lang))?;
    if !args.dump.is_file() {
        return Err(CliError::data(format!(
            "missing file '{}'",
            args.dump.display()
        )));
    }
    if let Some(parent) = args.out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(data_err("failed creating output directory"))?;
    }
    let summary = extract_gz_to_zst(&args.dump, &args.out, lang).map_err(|err| match err {
        ExtractError::Io(e) => CliError::data(format!(
            "missing/unreadable file '{}': {e}",
            args.dump.display()
        )),
        ExtractError::HashMismatch { expected, actual } => CliError::hash(format!(
            "extract SHA-256 mismatch: expected {expected}, got {actual}"
        )),
        other => CliError::build("extract_error", other.to_string()),
    })?;
    let out_str = json_path(&args.out);
    if cli.json {
        return print_json_ok(
            "data extract",
            &json!({
                "language": lang, "output": out_str, "total_read": summary.extract.total_read,
                "matched_records": summary.extract.matched_records,
                "extract_sha256": summary.compressed_sha256_hex,
                "extract_content_sha256": summary.extract.sha256_hex,
            }),
        );
    }
    write_lines(&[
        format!("output: {out_str}"),
        format!("language: {lang}"),
        format!(
            "records: {} matched (of {} lines)",
            summary.extract.matched_records, summary.extract.total_read
        ),
        format!("extract_sha256: {}", summary.compressed_sha256_hex),
        format!("extract_content_sha256: {}", summary.extract.sha256_hex),
    ])
}

fn run_data_install(cli: &Cli, args: &DataInstallArgs) -> Result<(), CliError> {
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
    if bytes.starts_with(&wurda::inscriptions::INSCRIPTIONS_PACK_MAGIC) {
        wurda::inscriptions::InscriptionsPack::verify_bytes(&bytes).map_err(CliError::from_sdk)?;
        let opened = wurda::inscriptions::InscriptionsPack::open(Arc::from(bytes.clone()))
            .map_err(CliError::from_sdk)?;
        let data_version = opened.meta().data_version.clone();
        let (dest_dir, _) = resolve_data_dir(cli)?;
        fs::create_dir_all(&dest_dir).map_err(data_err("failed creating data directory"))?;
        let dest = dest_dir.join(file_name);
        let tmp = dest_dir.join(format!(".{file_name}.tmp.{}", std::process::id()));
        fs::write(&tmp, &bytes)
            .and_then(|()| fs::rename(&tmp, &dest))
            .map_err(|err| {
                let _ = fs::remove_file(&tmp);
                CliError::data(format!("failed installing inscriptions pack: {err}"))
            })?;
        let mut sig_dest_os = dest.as_os_str().to_os_string();
        sig_dest_os.push(".minisig");
        let sig_dest = PathBuf::from(sig_dest_os);
        if let Some(sig) = &sig_text {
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
                    "replaced": [],
                }),
            );
        }
        write_stdout_line(&format!(
            "Installed inscriptions {data_version} -> {dest_str}"
        ))?;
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
    let tmp = dest_dir.join(format!(".{file_name}.tmp.{}", std::process::id()));
    fs::write(&tmp, &*pack_arc)
        .and_then(|()| fs::rename(&tmp, &dest))
        .map_err(|err| {
            let _ = fs::remove_file(&tmp);
            CliError::data(format!("failed installing pack: {err}"))
        })?;

    let mut sig_dest_os = dest.as_os_str().to_os_string();
    sig_dest_os.push(".minisig");
    let sig_dest = PathBuf::from(sig_dest_os);
    if let Some(sig) = &sig_text {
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
        let Ok(existing) = Pack::open(Arc::from(bytes)) else {
            continue;
        };
        if existing
            .meta()
            .languages
            .iter()
            .any(|l| languages.contains(l))
        {
            fs::remove_file(&path).map_err(data_err("failed removing older pack"))?;
            let mut sig_os = path.as_os_str().to_os_string();
            sig_os.push(".minisig");
            let sig_path = PathBuf::from(sig_os);
            if sig_path.exists() {
                let _ = fs::remove_file(&sig_path);
            }
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                replaced.push(name.to_owned());
            }
        }
    }
    Ok(replaced)
}

pub fn run_build_cmd(cli: &Cli, args: &BuildArgs) -> Result<(), CliError> {
    let args = match &args.command {
        BuildCommands::Lexicon(a) => a,
        BuildCommands::Inscriptions(a) => return run_build_inscriptions(cli, a),
    };
    if !args.config.is_file() {
        return Err(CliError::data(format!(
            "missing file '{}'",
            args.config.display()
        )));
    }
    let cfg = BuildConfig::from_path(&args.config).map_err(|err| match err {
        ExtractError::Io(e) => CliError::data(format!(
            "missing/unreadable file '{}': {e}",
            args.config.display()
        )),
        other => CliError::build(
            "invalid_config",
            format!("{}: {other}", args.config.display()),
        ),
    })?;
    let repo_root = repo_root_from_config(&args.config);
    let language = select_build_language(cli.lang.as_deref(), &cfg)?;
    let data_version = args
        .data_version
        .clone()
        .unwrap_or_else(|| format!("{}-1", cfg.source.dump_date.replace('-', ".")));
    let build_date = args
        .build_date
        .clone()
        .unwrap_or_else(|| cfg.source.extracted.clone());
    let extract_path =
        resolve_extract_path(args.extract.as_deref(), &repo_root, &cfg.source.extract);
    if !extract_path.is_file() {
        return Err(CliError::data(format!(
            "missing file '{}'",
            extract_path.display()
        )));
    }
    let prev_bytes = args
        .prev_pack
        .as_deref()
        .map(read_input_bytes)
        .transpose()?;

    let mode = if args.release {
        BuildMode::Release
    } else {
        BuildMode::Preview
    };
    let mut repo = DataRepoLayout::from_root(&repo_root, &language);
    repo.config_path = args.config.clone();

    let out = run_build(&BuildRequest {
        language: &language,
        data_version: &data_version,
        build_date: &build_date,
        mode,
        repo: &repo,
        extract_path: &extract_path,
        output_dir: &args.out,
        previous_pack_bytes: prev_bytes.as_deref(),
        download_base_url: None,
        alphabet: None,
        morphology: None,
    })
    .map_err(|err| match err {
        BuildError::Extract(ExtractError::HashMismatch { expected, actual }) => CliError::hash(
            format!("extract checksum mismatch: expected {expected}, got {actual}"),
        ),
        BuildError::Extract(ExtractError::Io(e)) => CliError::data(format!(
            "missing/unreadable file '{}': {e}",
            extract_path.display()
        )),
        BuildError::ReleaseBlocked(r) => CliError::build(
            r.errors
                .first()
                .map_or("validation_error", |d| d.code.as_str()),
            format!(
                "release build blocked with {} error(s); see {}",
                r.errors.len(),
                args.out.join("report.md").display()
            ),
        ),
        other => CliError::build(other.code(), other.to_string()),
    })?;

    let mut id_map_out_path = None;
    if mode == BuildMode::Release
        && let Some(id_map) = &out.updated_id_map
    {
        let out_ids = args.out.join("ids");
        fs::create_dir_all(&out_ids).map_err(data_err("failed creating output ids directory"))?;
        let target = out_ids.join(format!("{language}.tsv"));
        id_map
            .write_path(&target)
            .map_err(|e| CliError::build("id_map_error", e.to_string()))?;
        id_map_out_path = Some(target);
    }

    let sums_path = write_sha256sums(
        &args.out,
        &[
            &out.pack_path,
            &out.sqlite_zst_path,
            &out.jsonl_zst_path,
            &out.manifest_path,
        ],
    )?;
    let mode_str = if mode == BuildMode::Release {
        "release"
    } else {
        "preview"
    };
    if cli.json {
        return print_json_ok(
            "build lexicon",
            &json!({
                "mode": mode_str, "data_version": data_version, "language": language,
                "pack_path": json_path(&out.pack_path), "pack_sha256": out.pack_sha256,
                "manifest_path": json_path(&out.manifest_path),
                "sha256sums_path": json_path(&sums_path),
                "id_map_path": id_map_out_path.as_deref().map(json_path),
                "report_json_path": json_path(&out.report_json_path),
                "report_md_path": json_path(&out.report_md_path),
                "entries": out.report.counts.entries, "senses": out.report.counts.senses,
                "forms": out.report.counts.forms, "blocking_errors": out.report.errors.len(),
            }),
        );
    }
    let mut lines = vec![
        format!("Built {data_version} ({language}, {mode_str})"),
        format!("pack: {}", out.pack_path.display()),
        format!("sha256: {}", out.pack_sha256),
        format!("manifest: {}", out.manifest_path.display()),
        format!("SHA256SUMS: {}", sums_path.display()),
    ];
    if let Some(id_path) = &id_map_out_path {
        lines.push(format!("id_map: {}", id_path.display()));
    }
    lines.push(format!(
        "counts: {} entries, {} senses, {} forms, {} blocking errors",
        out.report.counts.entries,
        out.report.counts.senses,
        out.report.counts.forms,
        out.report.errors.len()
    ));
    write_lines(&lines)
}

fn parse_validate_scope_and_path(
    args: &ValidateArgs,
) -> Result<(ValidateScope, PathBuf), CliError> {
    let parse_scope = |s: &str| match s {
        "rules" => Some(ValidateScope::Rules),
        "tables" => Some(ValidateScope::Tables),
        "curated" => Some(ValidateScope::Curated),
        "config" => Some(ValidateScope::Config),
        "all" => Some(ValidateScope::All),
        _ => None,
    };
    match (args.first.as_deref(), &args.second) {
        (None, None) => Ok((ValidateScope::All, PathBuf::from("."))),
        (Some(first), Some(second)) => match parse_scope(first) {
            Some(scope) => Ok((scope, second.clone())),
            None => Err(CliError::usage(format!(
                "unknown validation scope '{first}'; expected rules, tables, curated, config, or all"
            ))),
        },
        (Some(first), None) => match parse_scope(first) {
            Some(scope) => Ok((scope, PathBuf::from("."))),
            None => Ok((ValidateScope::All, PathBuf::from(first))),
        },
        (None, Some(second)) => Ok((ValidateScope::All, second.clone())),
    }
}

pub fn run_validate(cli: &Cli, args: &ValidateArgs) -> Result<(), CliError> {
    let (scope, path) = parse_validate_scope_and_path(args)?;
    let mut checked = Vec::new();
    let rules_dir = if path.join("pack.toml").is_file() {
        path.clone()
    } else {
        path.join("data")
    };
    let tables_dir = if path.join("manifest.toml").is_file() {
        path.clone()
    } else {
        path.join("data")
    };
    match scope {
        ValidateScope::Rules => checked.push(validate_rules_dir(&rules_dir)?),
        ValidateScope::Tables => checked.push(validate_tables_dir(&tables_dir)?),
        ValidateScope::Config => validate_config_path(&path, &mut checked)?,
        ValidateScope::Curated => validate_curated_root(&path, &mut checked)?,
        ValidateScope::All => {
            if rules_dir.join("pack.toml").is_file() {
                checked.push(validate_rules_dir(&rules_dir)?);
            }
            if tables_dir.join("manifest.toml").is_file() && tables_dir.join("tags.toml").is_file()
            {
                checked.push(validate_tables_dir(&tables_dir)?);
            }
            if path.is_file() || path.join("config/build.toml").is_file() {
                validate_config_path(&path, &mut checked)?;
            }
            if path.join("curated").is_dir() || path.join("reviewers.yaml").is_file() {
                validate_curated_root(&path, &mut checked)?;
            }
            if checked.is_empty() {
                return Err(CliError::validation(format!(
                    "no rules, tables, config, or curated files found at '{}'",
                    path.display()
                )));
            }
        }
    }
    if cli.json {
        return print_json_ok(
            "validate",
            &json!({ "path": json_path(&path), "checked": checked }),
        );
    }
    for item in &checked {
        write_stdout_line(&format!("ok: {item}"))?;
    }
    Ok(())
}

pub fn run_diff(cli: &Cli, args: &DiffArgs) -> Result<(), CliError> {
    let old_pack = open_verified_bytes(read_input_bytes(&args.old)?)?;
    let new_pack = open_verified_bytes(read_input_bytes(&args.new)?)?;
    let entries = unpack_entries(&new_pack).map_err(|e| CliError::from_sdk(e.into()))?;
    let mut report = BuildReport {
        data_version: new_pack.meta().data_version.clone(),
        alphabet_rule_pack: new_pack.meta().alphabet_rule_pack.clone(),
        ..BuildReport::default()
    };
    report
        .compute_diff(
            &entries,
            &BTreeMap::new(),
            &[],
            Some(&old_pack),
            Some(Alphabet::builtin()),
        )
        .map_err(|e| CliError::from_sdk(e.into()))?;

    if cli.json {
        return print_json_ok("diff", &report);
    }
    if args.format == DiffFormat::Json {
        let json = serde_json::to_string_pretty(&report)
            .map_err(|e| CliError::data(format!("JSON failed: {e}")))?;
        return write_stdout_line(&json);
    }
    report.to_markdown().lines().try_for_each(write_stdout_line)
}

fn repo_root_from_config(cfg_path: &Path) -> PathBuf {
    let parent = cfg_path.parent().unwrap_or_else(|| Path::new("."));
    let root = if parent.file_name().and_then(|n| n.to_str()) == Some("config") {
        parent.parent().unwrap_or_else(|| Path::new("."))
    } else {
        parent
    };
    if root.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        root.to_path_buf()
    }
}

fn select_build_language(explicit: Option<&str>, cfg: &BuildConfig) -> Result<String, CliError> {
    if let Some(lang) = explicit {
        return cfg
            .language
            .contains_key(lang)
            .then(|| lang.to_owned())
            .ok_or_else(|| {
                CliError::with_id(
                    3,
                    ErrorCode::UnknownLanguage,
                    format!("language '{lang}' not configured in build.toml"),
                    lang,
                )
            });
    }
    if cfg.language.len() == 1
        && let Some(only) = cfg.language.keys().next()
    {
        return Ok(only.clone());
    }
    cfg.language
        .contains_key("gem-pro")
        .then(|| "gem-pro".to_owned())
        .ok_or_else(|| {
            CliError::build(
                "invalid_config",
                "multiple languages configured in build.toml; pass --lang CODE",
            )
        })
}

fn resolve_extract_path(override_path: Option<&Path>, repo_root: &Path, name: &str) -> PathBuf {
    if let Some(p) = override_path {
        return p.to_path_buf();
    }
    let direct = repo_root.join(name);
    if direct.is_file() {
        return direct;
    }
    let in_extracts = repo_root.join("extracts").join(name);
    if in_extracts.is_file() {
        in_extracts
    } else {
        direct
    }
}

fn write_sha256sums(out_dir: &Path, files: &[&PathBuf]) -> Result<PathBuf, CliError> {
    let mut lines = Vec::with_capacity(files.len());
    for path in files {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("artifact");
        lines.push(format!(
            "{}  {name}",
            sha256_file(path).map_err(|e| CliError::data(format!("hashing failed: {e}")))?
        ));
    }
    let sums = out_dir.join("SHA256SUMS");
    fs::write(&sums, format!("{}\n", lines.join("\n")))
        .map_err(data_err("failed writing SHA256SUMS"))?;
    Ok(sums)
}

fn validate_rules_dir(dir: &Path) -> Result<String, CliError> {
    let pack_path = dir.join("pack.toml");
    let pack_toml = fs::read_to_string(&pack_path).map_err(val_err(&pack_path))?;
    let meta = parse_pack("pack.toml", &pack_toml).map_err(val_err(&pack_path))?;
    compile_rule_pack_from_dir(dir, &meta.content_version).map_err(val_err(dir))?;
    Ok(format!(
        "rules {} ({})",
        meta.content_version,
        json_path(dir)
    ))
}

fn validate_tables_dir(dir: &Path) -> Result<String, CliError> {
    compile_data_dir(dir).map_err(val_err(dir))?;
    Ok(format!("tables ({})", json_path(dir)))
}

fn validate_config_path(path: &Path, checked: &mut Vec<String>) -> Result<(), CliError> {
    let cfg_path = if path.is_file() {
        path.to_path_buf()
    } else {
        path.join("config/build.toml")
    };
    let cfg = BuildConfig::from_path(&cfg_path).map_err(val_err(&cfg_path))?;
    checked.push(format!("config ({})", json_path(&cfg_path)));
    let repo_root = repo_root_from_config(&cfg_path);
    for lang in cfg.language.keys() {
        let id_path = repo_root.join("ids").join(format!("{lang}.tsv"));
        if id_path.is_file() {
            IdMap::from_path(&id_path).map_err(val_err(&id_path))?;
            checked.push(format!("id map ({})", json_path(&id_path)));
        }
    }
    Ok(())
}

fn validate_curated_root(path: &Path, checked: &mut Vec<String>) -> Result<(), CliError> {
    let repo_root = if path.file_name().and_then(|n| n.to_str()) == Some("curated") {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    let reviewers_path = repo_root.join("reviewers.yaml");
    let reviewers = if reviewers_path.is_file() {
        let rf = ReviewersFile::from_path(&reviewers_path).map_err(val_err(&reviewers_path))?;
        checked.push(format!("reviewers ({})", json_path(&reviewers_path)));
        Some(rf)
    } else {
        None
    };
    let works_path = repo_root.join("sources/works.yaml");
    let works = if works_path.is_file() {
        let wf = WorksFile::from_path(&works_path).map_err(val_err(&works_path))?;
        checked.push(format!("works ({})", json_path(&works_path)));
        Some(wf)
    } else {
        None
    };

    let base = if path.join("curated").is_dir() {
        path.join("curated")
    } else {
        path.to_path_buf()
    };
    if base.is_dir() {
        let mut dirs: Vec<PathBuf> = fs::read_dir(&base)
            .map_err(val_err(&base))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(val_err(&base))?
            .into_iter()
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| validate_language_tag(n).is_ok())
            })
            .collect();
        dirs.sort();
        for dir in dirs {
            let lang = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let files = load_curated_dir(&dir, lang).map_err(val_err(&dir))?;
            let id_path = repo_root.join("ids").join(format!("{lang}.tsv"));
            let id_map = if id_path.is_file() {
                Some(IdMap::from_path(&id_path).map_err(val_err(&id_path))?)
            } else {
                None
            };
            validate_curated_cross_refs(
                lang,
                &files,
                reviewers.as_ref(),
                works.as_ref(),
                id_map.as_ref(),
            )?;
            checked.push(format!("curated {lang} ({} file(s))", files.len()));
        }
    }
    if checked.is_empty() {
        return Err(CliError::validation(format!(
            "no curated data found at '{}'",
            path.display()
        )));
    }
    Ok(())
}

fn validate_curated_cross_refs(
    lang: &str,
    files: &[CuratedFile],
    reviewers: Option<&ReviewersFile>,
    works: Option<&WorksFile>,
    id_map: Option<&IdMap>,
) -> Result<(), CliError> {
    let morph = Morphology::builtin();
    let check_rev = |id: &str, rev: &CuratedReview| -> Result<(), CliError> {
        if let Some(by) = &rev.by
            && reviewers.is_none_or(|r| !r.reviewers.contains_key(by))
        {
            return Err(CliError::validation(format!(
                "curated '{id}' references unknown reviewer '{by}'"
            )));
        }
        Ok(())
    };
    let check_src = |id: &str, src: &CuratedSource| -> Result<(), CliError> {
        if let CuratedSource::Work(w) = src
            && works.is_none_or(|wf| !wf.works.contains_key(&w.work))
        {
            return Err(CliError::validation(format!(
                "curated '{id}' references unknown work '{}'",
                w.work
            )));
        }
        Ok(())
    };
    let check_class = |id: &str, cls: &str| -> Result<(), CliError> {
        if morph.classes(lang).is_ok() && morph.class(lang, cls).is_err() {
            return Err(CliError::validation(format!(
                "curated '{id}' references unknown morphology class '{cls}'"
            )));
        }
        Ok(())
    };

    for file in files {
        let is_add = file
            .changes
            .iter()
            .any(|c| matches!(c, CuratedChange::EntryAdd { .. }));
        if let Some(map) = id_map
            && !is_add
            && map.get(&file.id).is_none()
        {
            return Err(CliError::validation(format!(
                "curated entry ID '{}' not found in ids/{lang}.tsv",
                file.id
            )));
        }
        for ch in &file.changes {
            match ch {
                CuratedChange::EntryAdd {
                    class,
                    senses,
                    sources,
                    review,
                    ..
                } => {
                    check_rev(&file.id, review)?;
                    if let Some(cls) = class {
                        check_class(&file.id, cls)?;
                    }
                    for s in sources {
                        check_src(&file.id, s)?;
                    }
                    for sense in senses {
                        for g in &sense.glosses {
                            check_src(&file.id, &g.source)?;
                            check_rev(&file.id, &g.review)?;
                        }
                    }
                }
                CuratedChange::EntryMove { review, .. }
                | CuratedChange::EntryRetire { review, .. }
                | CuratedChange::GlossRemove { review, .. }
                | CuratedChange::EtymologyRemove { review, .. } => check_rev(&file.id, review)?,
                CuratedChange::GlossAdd { source, review, .. }
                | CuratedChange::GlossReplace { source, review, .. }
                | CuratedChange::GenderSet { source, review, .. }
                | CuratedChange::StemsSet { source, review, .. }
                | CuratedChange::EtymologyAdd { source, review, .. }
                | CuratedChange::DescendantAdd { source, review, .. } => {
                    check_src(&file.id, source)?;
                    check_rev(&file.id, review)?;
                }
                CuratedChange::ClassSet {
                    class,
                    source,
                    review,
                } => {
                    check_class(&file.id, class)?;
                    check_src(&file.id, source)?;
                    check_rev(&file.id, review)?;
                }
                CuratedChange::OverridesSet { overrides, review } => {
                    check_rev(&file.id, review)?;
                    for ov in overrides {
                        Slot::parse(&ov.slot).map_err(|e| {
                            CliError::validation(format!(
                                "curated '{}' has invalid slot '{}': {e}",
                                file.id, ov.slot
                            ))
                        })?;
                        check_src(&file.id, &ov.source)?;
                        if let Some(r) = &ov.review {
                            check_rev(&file.id, r)?;
                        }
                    }
                }
                CuratedChange::NameSet {
                    source,
                    sources,
                    review,
                    ..
                } => {
                    check_rev(&file.id, review)?;
                    if let Some(s) = source {
                        check_src(&file.id, s)?;
                    }
                    for s in sources {
                        check_src(&file.id, s)?;
                    }
                }
                CuratedChange::ReviewSet { target, review, .. } => {
                    check_rev(&file.id, review)?;
                    if let Some(slot) = target.strip_prefix("overrides.") {
                        Slot::parse(slot).map_err(|e| {
                            CliError::validation(format!(
                                "curated '{}' has invalid review target slot '{slot}': {e}",
                                file.id
                            ))
                        })?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn open_verified_bytes(bytes: Vec<u8>) -> Result<Pack, CliError> {
    let arc: Arc<[u8]> = Arc::from(bytes);
    Pack::verify_bytes(&arc).map_err(|e| CliError::from_sdk(e.into()))?;
    Pack::open(arc).map_err(|e| CliError::from_sdk(e.into()))
}

fn resolve_sr(
    pack: &Pack,
    src: SourceId,
    rev: ReviewId,
) -> Result<(SourceInput, ReviewInput), PackError> {
    Ok((
        map_source(pack.resolve_source_id(src)?),
        map_review(pack.resolve_review_id(rev)?),
    ))
}

fn opt_fact<T, U>(
    pack: &Pack,
    fact: Option<&Fact<T>>,
    f: impl FnOnce(&T) -> Result<U, PackError>,
) -> Result<Option<FactInput<U>>, PackError> {
    fact.map(|item| {
        let (source, review) = resolve_sr(pack, item.source, item.review)?;
        Ok(FactInput {
            value: f(&item.value)?,
            source,
            review,
        })
    })
    .transpose()
}

fn unpack_entries(pack: &Pack) -> Result<Vec<EntryInput>, PackError> {
    (0..pack.entry_count())
        .map(|idx| {
            let view = pack.entry_by_index_result(idx)?;
            let rec = view.record();
            let forms_view = pack.forms_by_index_result(idx)?;
            let etym_rec = pack.etymology_by_index_result(idx)?;
            let etym_owned = etym_rec.etymology();

            let sources = rec
                .sources
                .iter()
                .map(|&s| Ok(map_source(pack.resolve_source_id(s)?)))
                .collect::<Result<Vec<_>, PackError>>()?;
            let senses = rec
                .senses
                .iter()
                .map(|s| {
                    let glosses = s
                        .glosses
                        .iter()
                        .map(|g| {
                            let (source, review) = resolve_sr(pack, g.source, g.review)?;
                            Ok(GlossInput {
                                lang: pack.string_result(g.lang)?,
                                text: pack.string_result(g.text)?,
                                source,
                                review,
                            })
                        })
                        .collect::<Result<Vec<_>, PackError>>()?;
                    let tags = s
                        .tags
                        .iter()
                        .map(|&t| pack.string_result(t))
                        .collect::<Result<Vec<_>, PackError>>()?;
                    Ok(SenseInput {
                        id: pack.string_result(s.id)?,
                        glosses,
                        tags,
                    })
                })
                .collect::<Result<Vec<_>, PackError>>()?;
            let overrides = rec
                .overrides
                .iter()
                .map(|ov| {
                    let (source, review) = resolve_sr(pack, ov.source, ov.review)?;
                    Ok(FormOverrideInput {
                        kind: ov.kind,
                        slot: pack.string_result(ov.slot)?,
                        form: ov.form.map(|sid| pack.string_result(sid)).transpose()?,
                        source,
                        review,
                    })
                })
                .collect::<Result<Vec<_>, PackError>>()?;
            let links = etym_owned
                .links
                .iter()
                .map(|l| {
                    let (source, review) = resolve_sr(pack, l.source, l.review)?;
                    Ok(EtymologyLinkInput {
                        relation: l.relation,
                        lang: pack.string_result(l.lang)?,
                        term: l.term.map(|sid| pack.string_result(sid)).transpose()?,
                        gloss: l.gloss.map(|sid| pack.string_result(sid)).transpose()?,
                        target_id: l.target_id.map(|sid| pack.string_result(sid)).transpose()?,
                        source,
                        review,
                    })
                })
                .collect::<Result<Vec<_>, PackError>>()?;
            let forms = forms_view
                .forms()
                .rows
                .iter()
                .map(|r| {
                    Ok(FormInput {
                        slot: pack.string_result(r.slot)?,
                        form: pack.string_result(r.form)?,
                        origin: r.origin,
                        rune_keys: Vec::new(),
                    })
                })
                .collect::<Result<Vec<_>, PackError>>()?;
            let descendants = etym_rec
                .descendants_tree_bounded(usize::MAX)?
                .0
                .into_iter()
                .map(map_descendant)
                .collect();
            let rune_keys = rec
                .rune_keys
                .iter()
                .map(|&rk| pack.resolve_rune_key(rk))
                .collect::<Result<Vec<_>, PackError>>()?;

            Ok(EntryInput {
                id: view.id().to_owned(),
                lang: pack.string_result(rec.lang)?,
                lemma: view.lemma().to_owned(),
                pos: rec.pos,
                affix: rec.affix,
                gender: opt_fact(pack, rec.gender.as_ref(), |v| Ok(*v))?,
                class: opt_fact(pack, rec.class.as_ref(), |&c| pack.string_result(c))?,
                stems: opt_fact(pack, rec.stems.as_ref(), |stems| {
                    stems.iter().map(|&s| pack.string_result(s)).collect()
                })?,
                overrides,
                senses,
                name: None,
                wiktionary_forms: Vec::new(),
                rune_keys,
                sources,
                review: map_review(pack.resolve_review_id(rec.review)?),
                forms,
                etymology: EtymologyInput {
                    text: etym_owned
                        .text
                        .map(|sid| pack.string_result(sid))
                        .transpose()?,
                    links,
                    descendants,
                },
            })
        })
        .collect()
}

fn map_source(src: ResolvedSource) -> SourceInput {
    match src {
        ResolvedSource::Wiktionary {
            page,
            url,
            dump_date,
        } => SourceInput::Wiktionary {
            page,
            url,
            dump_date,
        },
        ResolvedSource::Work { work, locator } => SourceInput::Work { work, locator },
        ResolvedSource::Inscription { inscription } => SourceInput::Inscription { inscription },
    }
}

fn map_review(rev: ResolvedReview) -> ReviewInput {
    ReviewInput {
        status: rev.status,
        by: rev.by,
        date: rev.date,
    }
}

fn map_descendant(node: ResolvedDescendant) -> DescendantInput {
    DescendantInput {
        lang: node.lang,
        term: node.term,
        target_id: node.target_id,
        uncertain: node.uncertain,
        source: map_source(node.source),
        review: map_review(node.review),
        children: node.children.into_iter().map(map_descendant).collect(),
    }
}
