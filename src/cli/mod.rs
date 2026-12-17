//! Command-line interface and exit code mapping for `wurda`.

mod dict;
mod loader;
mod output;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use wurda::{Core, ErrorCode, WurdaError};

use self::dict::{AnalyseArgs, EntryArgs, FormsArgs, SearchArgs};
use self::output::print_json_error;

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

    /// Language-to-script pairing ID (defaults to language pairing).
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
}

impl Commands {
    const fn name(&self) -> &'static str {
        match self {
            Self::Search(_) => "search",
            Self::Entry(_) => "entry",
            Self::Forms(_) => "forms",
            Self::Analyse(_) => "analyse",
        }
    }
}

pub enum CliError {
    Sdk { exit: u8, err: WurdaError },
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

    pub fn input(message: impl Into<String>) -> Self {
        Self::Sdk {
            exit: 3,
            err: sdk_error(ErrorCode::InvalidInput, message),
        }
    }

    pub fn signature(message: impl Into<String>) -> Self {
        Self::Sdk {
            exit: 6,
            err: sdk_error(ErrorCode::Signature, message),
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
        ErrorCode::Signature | ErrorCode::Manifest | ErrorCode::Incompatible => 6,
        ErrorCode::Pack if err.details.pack_code.as_deref() == Some("pack_hash") => 6,
        ErrorCode::Pack
        | ErrorCode::RulePack
        | ErrorCode::TablePack
        | ErrorCode::DuplicateLanguage
        | ErrorCode::NotAvailable => 4,
        _ => 4,
    }
}

pub fn run() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            let is_usage = err.use_stderr();
            let _ = err.print();
            return if is_usage {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            };
        }
    };

    let cmd_name = cli.command.name();
    match dispatch(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(CliError::Sdk { exit, err }) => {
            if cli.json {
                print_json_error(cmd_name, &err);
            } else {
                eprintln!("error: {}", err.message);
            }
            ExitCode::from(exit)
        }
    }
}

fn dispatch(cli: &Cli) -> Result<(), CliError> {
    let core: Core = loader::load_core(cli)?;
    match &cli.command {
        Commands::Search(args) => dict::run_search(&core, cli, args),
        Commands::Entry(args) => dict::run_entry(&core, cli, args),
        Commands::Forms(args) => dict::run_forms(&core, cli, args),
        Commands::Analyse(args) => dict::run_analyse(&core, cli, args),
    }
}
