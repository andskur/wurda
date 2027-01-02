//! Command-line interface and exit code mapping for `wurda`.

#[cfg(feature = "authoring")]
mod authoring;
mod data;
mod dict;
mod inscriptions;
#[cfg(feature = "authoring")]
mod inscriptions_build;
mod loader;
mod metre;
mod names;
mod output;
mod photos;
mod prosody;
mod rune_lore;
#[cfg(feature = "authoring")]
mod rune_lore_build;
mod runes;
#[cfg(feature = "authoring")]
mod signing;
#[cfg(feature = "authoring")]
mod vectors;
mod voice;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use wurda::{Core, ErrorCode, ErrorDetails, WurdaError};

#[cfg(feature = "authoring")]
use self::authoring::{BuildArgs, DiffArgs, ValidateArgs};
use self::data::DataArgs;
use self::dict::{AnalyseArgs, CompareArgs, EntryArgs, FormsArgs, SearchArgs};
use self::inscriptions::{AttestsArgs, InscriptionArgs};
use self::metre::MetreArgs;
use self::names::NameArgs;
use self::output::print_json_error;
use self::prosody::{AlliterateArgs, RhymeArgs};
use self::rune_lore::{KenningsArgs, PoemArgs, RuneArgs};
use self::runes::{BindrunesArgs, ReadArgs, TranslitArgs, WriteArgs};
#[cfg(feature = "authoring")]
use self::signing::{SignArgs, VerifyArgs};
#[cfg(feature = "authoring")]
use self::vectors::VectorsArgs;
use self::voice::{PronounceArgs, SpeakArgs};

/// Terminal color preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorMode {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Parser)]
#[command(
    name = "wurda",
    version,
    about = "Wurda dictionary and runic script CLI"
)]
pub struct Cli {
    /// Print JSON envelope output instead of human-readable text.
    #[arg(long, global = true)]
    pub json: bool,

    /// Data directory containing .wpk packs (defaults to WURDA_DATA or platform data folder).
    #[arg(long, global = true, value_name = "DIR")]
    pub data: Option<PathBuf>,

    /// Load an explicit .wpk pack file (repeatable; replaces --data discovery).
    #[arg(long, global = true, value_name = "FILE")]
    pub pack: Vec<PathBuf>,

    /// Target language code (defaults to gem-pro).
    #[arg(long, global = true, value_name = "CODE")]
    pub lang: Option<String>,

    /// Orthography pairing ID (for write, read, and translit; 'none' for translit-only read).
    #[arg(long, global = true, value_name = "ID")]
    pub pairing: Option<String>,

    /// Control terminal ANSI colors.
    #[arg(long, global = true, value_enum, default_value_t = ColorMode::Auto, value_name = "WHEN")]
    pub color: ColorMode,

    /// Suppress informational summaries and warnings.
    #[arg(short = 'q', long, global = true)]
    pub quiet: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Search headwords, inflected forms, and English glosses.
    Search(SearchArgs),
    /// Show a dictionary entry by ID or lemma.
    Entry(EntryArgs),
    /// Show stored paradigm forms for an entry ID or lemma.
    Forms(FormsArgs),
    /// Analyse an inflected surface form into lemmas and slots.
    Analyse(AnalyseArgs),
    /// List runic inscriptions attesting a lemma or entry ID.
    Attests(AttestsArgs),
    /// Show an inscription record, runes, readings, and linked tokens.
    Inscription(InscriptionArgs),
    /// Build a dithematic Proto-Germanic personal name from two elements.
    Name(NameArgs),
    /// Compare 2 to 8 words side by side.
    Compare(CompareArgs),
    /// Find lexicon lemmas that alliterate with a word.
    Alliterate(AlliterateArgs),
    /// Find lexicon lemmas that rhyme (hending) with a word.
    Rhyme(RhymeArgs),
    /// Check verse metre for text, a file, or a released inscription reading.
    Metre(MetreArgs),
    /// Write text or an entry ID into runes with trace and alternatives.
    Write(WriteArgs),
    /// Read runes into transliteration and ranked candidate readings.
    Read(ReadArgs),
    /// Transliterate runes to Latin or Latin to runes.
    Translit(TranslitArgs),
    /// Look up one rune across alphabets, with names, meanings, poems, kennings, and links.
    Rune(RuneArgs),
    /// List rune poems or display one poem in full.
    Poem(PoemArgs),
    /// Look up kennings (and optionally descriptions) for a rune.
    Kennings(KenningsArgs),
    /// Pronounce text or a word into reconstructed phonetic spelling (IPA).
    Pronounce(PronounceArgs),
    /// Speak text or phonetic spelling offline (requires `--features speak` and voice pack).
    Speak(SpeakArgs),
    /// List available historical scripts (versions, letter counts, and code-point ranges).
    Scripts,
    /// List attested bindrune combinations for a script.
    Bindrunes(BindrunesArgs),
    /// List language-to-script pairings and rule profiles.
    Profiles,
    /// Show crate versions, rule/table packs, loaded packs, and attribution.
    Info,
    /// Verify and install packs into the data directory (or extract dumps with `authoring`).
    Data(DataArgs),
    /// Build a lexicon pack and release exports.
    #[cfg(feature = "authoring")]
    Build(BuildArgs),
    /// Validate rule files, morphology tables, curated YAML, or build config.
    #[cfg(feature = "authoring")]
    Validate(ValidateArgs),
    /// Compare two lexicon packs and print a Markdown or JSON diff report.
    #[cfg(feature = "authoring")]
    Diff(DiffArgs),
    /// Sign a pack or manifest with an encrypted minisign key.
    #[cfg(feature = "authoring")]
    Sign(SignArgs),
    /// Verify a pack or manifest signature and hashes.
    #[cfg(feature = "authoring")]
    Verify(VerifyArgs),
    /// Generate or verify deterministic conformance vectors.
    #[cfg(feature = "authoring")]
    Vectors(VectorsArgs),
}

impl Commands {
    const fn name(&self) -> &'static str {
        match self {
            Self::Search(_) => "search",
            Self::Entry(_) => "entry",
            Self::Forms(_) => "forms",
            Self::Analyse(_) => "analyse",
            Self::Attests(_) => "attests",
            Self::Inscription(_) => "inscription",
            Self::Name(n) => {
                if n.elements {
                    "name_elements"
                } else {
                    "name"
                }
            }
            Self::Compare(_) => "compare",
            Self::Alliterate(_) => "alliterate",
            Self::Rhyme(_) => "rhyme",
            Self::Metre(m) => {
                if m.list {
                    "metres"
                } else {
                    "metre"
                }
            }
            Self::Write(_) => "write",
            Self::Read(_) => "read",
            Self::Translit(_) => "translit",
            Self::Rune(_) => "rune",
            Self::Poem(_) => "poem",
            Self::Kennings(_) => "kennings",
            Self::Pronounce(_) => "pronounce",
            Self::Speak(_) => "speak",
            Self::Scripts => "scripts",
            Self::Bindrunes(_) => "bindrunes",
            Self::Profiles => "profiles",
            Self::Info => "info",
            Self::Data(d) => match &d.command {
                #[cfg(feature = "authoring")]
                data::DataCommands::Extract(_) => "data extract",
                #[cfg(not(feature = "authoring"))]
                data::DataCommands::Extract { .. } => "data extract",
                data::DataCommands::Install(_) => "data install",
                data::DataCommands::InstallVoice(_) => "data install-voice",
                data::DataCommands::VerifyVoice(_) => "data verify-voice",
                data::DataCommands::ClearVoiceCache(_) => "data clear-voice-cache",
            },
            #[cfg(feature = "authoring")]
            Self::Build(b) => match &b.command {
                authoring::BuildCommands::Lexicon(_) => "build lexicon",
                authoring::BuildCommands::Inscriptions(_) => "build inscriptions",
                authoring::BuildCommands::RuneLore(_) => "build rune-lore",
            },
            #[cfg(feature = "authoring")]
            Self::Validate(_) => "validate",
            #[cfg(feature = "authoring")]
            Self::Diff(_) => "diff",
            #[cfg(feature = "authoring")]
            Self::Sign(_) => "sign",
            #[cfg(feature = "authoring")]
            Self::Verify(_) => "verify",
            #[cfg(feature = "authoring")]
            Self::Vectors(v) => match &v.command {
                vectors::VectorsCommands::Generate(_) => "vectors generate",
                vectors::VectorsCommands::Check(_) => "vectors check",
            },
        }
    }
}

#[derive(Debug)]
pub enum CliError {
    Sdk { exit: u8, err: WurdaError },
    BrokenPipe,
}

impl CliError {
    pub fn from_sdk(err: WurdaError) -> Self {
        Self::Sdk {
            exit: exit_code_for_error(&err),
            err,
        }
    }

    pub fn data(message: impl Into<String>) -> Self {
        Self::Sdk {
            exit: 4,
            err: sdk_error(ErrorCode::Pack, message),
        }
    }

    pub fn signature(message: impl Into<String>) -> Self {
        Self::Sdk {
            exit: 6,
            err: sdk_error(ErrorCode::Signature, message),
        }
    }

    #[cfg(feature = "authoring")]
    pub fn build(code_detail: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Sdk {
            exit: 5,
            err: WurdaError {
                code: ErrorCode::BuildFailed,
                message: message.into(),
                details: Box::new(ErrorDetails {
                    detail: Some(code_detail.into()),
                    ..ErrorDetails::default()
                }),
            },
        }
    }

    #[cfg(feature = "authoring")]
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Sdk {
            exit: 5,
            err: sdk_error(ErrorCode::ValidationFailed, message),
        }
    }

    pub fn hash(message: impl Into<String>) -> Self {
        Self::Sdk {
            exit: 6,
            err: sdk_error(ErrorCode::PackHash, message),
        }
    }

    #[cfg(feature = "authoring")]
    pub fn usage(message: impl Into<String>) -> Self {
        Self::Sdk {
            exit: 2,
            err: sdk_error(ErrorCode::InvalidInput, message),
        }
    }

    pub fn with_id(
        exit: u8,
        code: ErrorCode,
        message: impl Into<String>,
        id: impl Into<String>,
    ) -> Self {
        Self::Sdk {
            exit,
            err: WurdaError {
                code,
                message: message.into(),
                details: Box::new(ErrorDetails {
                    id: Some(id.into()),
                    ..ErrorDetails::default()
                }),
            },
        }
    }
}

pub fn sdk_error(code: ErrorCode, message: impl Into<String>) -> WurdaError {
    WurdaError {
        code,
        message: message.into(),
        details: Box::default(),
    }
}

pub fn write_stdout_line(line: &str) -> Result<(), CliError> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{line}").map_err(|err| {
        if err.kind() == std::io::ErrorKind::BrokenPipe {
            CliError::BrokenPipe
        } else {
            CliError::data(format!("failed writing to stdout: {err}"))
        }
    })
}

pub fn exit_code_for_error(err: &WurdaError) -> u8 {
    match err.code {
        ErrorCode::InvalidInput
        | ErrorCode::InputTooLong
        | ErrorCode::NotFound
        | ErrorCode::Retired
        | ErrorCode::UnknownLanguage
        | ErrorCode::UnknownPairing
        | ErrorCode::UnknownScript
        | ErrorCode::UnmappedInput
        | ErrorCode::UnmappedSound
        | ErrorCode::UnknownCharacter
        | ErrorCode::LemmaClassMismatch
        | ErrorCode::MissingStems => 3,
        ErrorCode::Signature
        | ErrorCode::Manifest
        | ErrorCode::Incompatible
        | ErrorCode::PackHash => 6,
        ErrorCode::Pack if err.details.pack_code.as_deref() == Some("pack_hash") => 6,
        ErrorCode::BuildFailed | ErrorCode::ValidationFailed => 5,
        ErrorCode::Pack
        | ErrorCode::RulePack
        | ErrorCode::TablePack
        | ErrorCode::DuplicateLanguage
        | ErrorCode::NotAvailable => 4,
        // `ErrorCode` is `#[non_exhaustive]` across crate boundaries.
        _ => 4,
    }
}

pub fn run() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            if !err.use_stderr() {
                let _ = err.print();
                return ExitCode::SUCCESS;
            }
            let wants_json = std::env::args_os().any(|a| a == "--json");
            if wants_json {
                let cmd = infer_command_from_args().unwrap_or("wurda");
                let _ = print_json_error(
                    cmd,
                    &sdk_error(ErrorCode::InvalidInput, err.to_string().trim()),
                );
            } else {
                let _ = err.print();
            }
            return ExitCode::from(2);
        }
    };

    let cmd_name = cli.command.name();
    match dispatch(&cli) {
        Ok(()) | Err(CliError::BrokenPipe) => ExitCode::SUCCESS,
        Err(CliError::Sdk { exit, err }) => {
            if cli.json {
                if matches!(print_json_error(cmd_name, &err), Err(CliError::BrokenPipe)) {
                    return ExitCode::SUCCESS;
                }
            } else {
                eprintln!("error: {}", err.message);
            }
            ExitCode::from(exit)
        }
    }
}

fn infer_command_from_args() -> Option<&'static str> {
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "search" => return Some("search"),
            "entry" => return Some("entry"),
            "forms" => return Some("forms"),
            "analyse" => return Some("analyse"),
            "attests" => return Some("attests"),
            "inscription" => return Some("inscription"),
            "name" => {
                if std::env::args().skip(2).any(|a| a == "--elements") {
                    return Some("name_elements");
                }
                return Some("name");
            }
            "compare" => return Some("compare"),
            "alliterate" => return Some("alliterate"),
            "rhyme" => return Some("rhyme"),
            "metre" => {
                if std::env::args().skip(2).any(|a| a == "--list") {
                    return Some("metres");
                }
                return Some("metre");
            }
            "write" => return Some("write"),
            "read" => return Some("read"),
            "translit" => return Some("translit"),
            "rune" => return Some("rune"),
            "poem" => return Some("poem"),
            "kennings" => return Some("kennings"),
            "pronounce" => return Some("pronounce"),
            "speak" => return Some("speak"),
            "scripts" => return Some("scripts"),
            "bindrunes" => return Some("bindrunes"),
            "profiles" => return Some("profiles"),
            "info" => return Some("info"),
            "data" => {
                let mut rest = std::env::args().skip(2);
                if rest.any(|a| a == "extract") {
                    return Some("data extract");
                }
                if std::env::args().skip(2).any(|a| a == "verify-voice") {
                    return Some("data verify-voice");
                }
                if std::env::args().skip(2).any(|a| a == "clear-voice-cache") {
                    return Some("data clear-voice-cache");
                }
                if std::env::args().skip(2).any(|a| a == "install-voice") {
                    return Some("data install-voice");
                }
                if std::env::args().skip(2).any(|a| a == "install") {
                    return Some("data install");
                }
                return Some("data");
            }
            #[cfg(feature = "authoring")]
            "build" => {
                if std::env::args().skip(2).any(|a| a == "lexicon") {
                    return Some("build lexicon");
                }
                if std::env::args().skip(2).any(|a| a == "inscriptions") {
                    return Some("build inscriptions");
                }
                if std::env::args().skip(2).any(|a| a == "rune-lore") {
                    return Some("build rune-lore");
                }
                return Some("build");
            }
            #[cfg(feature = "authoring")]
            "validate" => return Some("validate"),
            #[cfg(feature = "authoring")]
            "diff" => return Some("diff"),
            #[cfg(feature = "authoring")]
            "sign" => return Some("sign"),
            #[cfg(feature = "authoring")]
            "verify" => return Some("verify"),
            #[cfg(feature = "authoring")]
            "vectors" => {
                if std::env::args().skip(2).any(|a| a == "generate") {
                    return Some("vectors generate");
                }
                if std::env::args().skip(2).any(|a| a == "check") {
                    return Some("vectors check");
                }
                return Some("vectors");
            }
            _ => {}
        }
    }
    None
}

fn dispatch(cli: &Cli) -> Result<(), CliError> {
    if let Commands::Data(args) = &cli.command {
        return data::run_data(cli, args);
    }
    #[cfg(feature = "authoring")]
    match &cli.command {
        Commands::Build(args) => return authoring::run_build_cmd(cli, args),
        Commands::Validate(args) => return authoring::run_validate(cli, args),
        Commands::Diff(args) => return authoring::run_diff(cli, args),
        Commands::Sign(args) => return signing::run_sign(cli, args),
        Commands::Verify(args) => return signing::run_verify(cli, args),
        Commands::Vectors(args) => return vectors::run_vectors(cli, args),
        _ => {}
    }

    match &cli.command {
        Commands::Pronounce(args) => {
            let core = loader::load_core_optional(cli)?;
            return voice::run_pronounce(core.as_ref(), cli, args);
        }
        Commands::Speak(args) => {
            return voice::run_speak(None, cli, args);
        }
        _ => {}
    }

    let core: Core = loader::load_core(cli)?;
    if let Some(pairing_id) = &cli.pairing {
        let is_read_none = matches!(cli.command, Commands::Read(_)) && pairing_id == "none";
        if !is_read_none && !core.pairings().iter().any(|p| p.id == *pairing_id) {
            return Err(CliError::with_id(
                3,
                ErrorCode::UnknownPairing,
                format!("unknown pairing '{pairing_id}'"),
                pairing_id,
            ));
        }
    }
    match &cli.command {
        Commands::Search(args) => dict::run_search(&core, cli, args),
        Commands::Entry(args) => dict::run_entry(&core, cli, args),
        Commands::Forms(args) => dict::run_forms(&core, cli, args),
        Commands::Analyse(args) => dict::run_analyse(&core, cli, args),
        Commands::Attests(args) => inscriptions::run_attests(&core, cli, args),
        Commands::Inscription(args) => inscriptions::run_inscription(&core, cli, args),
        Commands::Name(args) => names::run_name(&core, cli, args),
        Commands::Compare(args) => dict::run_compare(&core, cli, args),
        Commands::Alliterate(args) => prosody::run_alliterate(&core, cli, args),
        Commands::Rhyme(args) => prosody::run_rhyme(&core, cli, args),
        Commands::Metre(args) => metre::run_metre(&core, cli, args),
        Commands::Write(args) => runes::run_write(&core, cli, args),
        Commands::Read(args) => runes::run_read(&core, cli, args),
        Commands::Translit(args) => runes::run_translit(&core, cli, args),
        Commands::Rune(args) => rune_lore::run_rune(&core, cli, args),
        Commands::Poem(args) => rune_lore::run_poem(&core, cli, args),
        Commands::Kennings(args) => rune_lore::run_kennings(&core, cli, args),
        Commands::Pronounce(_) | Commands::Speak(_) => Ok(()),
        Commands::Scripts => runes::run_scripts(&core, cli),
        Commands::Bindrunes(args) => runes::run_bindrunes(&core, cli, args),
        Commands::Profiles => runes::run_profiles(&core, cli),
        Commands::Info => runes::run_info(&core, cli),
        Commands::Data(_) => Ok(()),
        #[cfg(feature = "authoring")]
        Commands::Build(_)
        | Commands::Validate(_)
        | Commands::Diff(_)
        | Commands::Sign(_)
        | Commands::Verify(_)
        | Commands::Vectors(_) => Ok(()),
    }
}
