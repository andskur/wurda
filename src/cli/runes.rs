//! Runic and metadata subcommands: `write`, `read`, `translit`, `scripts`, `profiles`, `info`.

use clap::{Args, ValueEnum, value_parser};
use wurda::{
    Core, Direction, ErrorCode, ReadRequest, Separator, TranslitRequest, WriteRequest,
    limits::is_entry_id,
};

use super::output::{
    Styler, print_bindrunes, print_info, print_json_ok, print_profiles, print_read, print_scripts,
    print_translit, print_write,
};
use super::{Cli, CliError};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliSeparator {
    None,
    Space,
    Dot,
    Double,
    Cross,
}

impl From<CliSeparator> for Separator {
    fn from(sep: CliSeparator) -> Self {
        match sep {
            CliSeparator::None => Self::None,
            CliSeparator::Space => Self::Space,
            CliSeparator::Dot => Self::SingleDot,
            CliSeparator::Double => Self::DoubleDot,
            CliSeparator::Cross => Self::Cross,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliDirection {
    Ltr,
    Rtl,
    Boustrophedon,
}

impl From<CliDirection> for Direction {
    fn from(dir: CliDirection) -> Self {
        match dir {
            CliDirection::Ltr => Self::Ltr,
            CliDirection::Rtl => Self::Rtl,
            CliDirection::Boustrophedon => Self::Boustrophedon,
        }
    }
}

#[derive(Debug, Args)]
pub struct WriteArgs {
    /// Text in phonological notation or a stable entry ID (<lang>/<slug>-<n>).
    pub text_or_id: String,
    /// Optional morphological slot tag when `text_or_id` is an entry ID.
    #[arg(long, value_name = "SLOT")]
    pub slot: Option<String>,
    /// Word separator override.
    #[arg(long, value_enum)]
    pub separator: Option<CliSeparator>,
    /// Writing direction override.
    #[arg(long, value_enum)]
    pub direction: Option<CliDirection>,
    /// Maximum alternative spellings to render (0..=16).
    #[arg(long, default_value_t = 4, value_name = "N", value_parser = value_parser!(u8).range(0..=16))]
    pub alternatives: u8,
    /// Omit the rewrite step trace.
    #[arg(long)]
    pub no_trace: bool,
    /// Join eligible neighbouring rune pairs as bindrunes using U+200D.
    #[arg(long)]
    pub bindrunes: bool,
}

#[derive(Debug, Args)]
pub struct BindrunesArgs {
    /// Script identifier (e.g. elder-futhark, younger-futhark, medieval-runes).
    pub script: String,
}

#[derive(Debug, Args)]
pub struct ReadArgs {
    /// Runic text to transliterate and read.
    pub runes: String,
    /// Maximum ranked candidates per word (0 uses default 20, max 50).
    #[arg(long, default_value_t = 0, value_name = "N", value_parser = value_parser!(u8).range(0..=50))]
    pub max: u8,
    /// Show unverified expansion candidates even when pack hits are found.
    #[arg(long)]
    pub all: bool,
}

#[derive(Debug, Args)]
pub struct TranslitArgs {
    /// Runic text to transliterate to Latin, or Latin text with --reverse.
    pub text: String,
    /// Convert standard Latin transliteration into runes.
    #[arg(long)]
    pub reverse: bool,
}

pub fn run_write(core: &Core, cli: &Cli, args: &WriteArgs) -> Result<(), CliError> {
    let trimmed = args.text_or_id.trim();
    let lang_pairing = match &cli.lang {
        Some(lang) if !is_entry_id(trimmed) => Some(resolve_pairing_for_lang(core, lang, trimmed)?),
        _ => None,
    };
    let pairing = cli.pairing.clone().or(lang_pairing);
    let req = WriteRequest {
        text_or_id: args.text_or_id.clone(),
        slot: args.slot.clone(),
        pairing,
        separator: args.separator.map(Into::into),
        direction: args.direction.map(Into::into),
        max_alternatives: args.alternatives,
        trace: !args.no_trace,
        bindrunes: args.bindrunes,
    };
    let res = core.write(&req).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("write", &res)
    } else {
        print_write(&res, core, &Styler::new(cli.color), cli.quiet)
    }
}

pub fn run_read(core: &Core, cli: &Cli, args: &ReadArgs) -> Result<(), CliError> {
    let lang_pairing = match &cli.lang {
        Some(lang) => Some(resolve_pairing_for_lang(core, lang, &args.runes)?),
        None => None,
    };
    let pairing = match &cli.pairing {
        Some(p) if p == "none" => None,
        Some(p) => Some(p.clone()),
        None => lang_pairing.or_else(|| core.pairings().into_iter().next().map(|p| p.id)),
    };
    let req = ReadRequest {
        runes: args.runes.clone(),
        pairing,
        max_candidates: args.max,
    };
    let res = core.read(&req).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("read", &res)
    } else {
        print_read(&res, core, args.all, &Styler::new(cli.color), cli.quiet)
    }
}

pub fn run_translit(core: &Core, cli: &Cli, args: &TranslitArgs) -> Result<(), CliError> {
    let lang_pairing = match &cli.lang {
        Some(lang) => Some(resolve_pairing_for_lang(core, lang, &args.text)?),
        None => None,
    };
    let script = if let Some(pairing_id) = &cli.pairing {
        Some(script_for_pairing(core, pairing_id)?)
    } else if let Some(lp) = lang_pairing {
        Some(script_for_pairing(core, &lp)?)
    } else {
        None
    };
    let req = TranslitRequest {
        text: args.text.clone(),
        script,
        reverse: args.reverse,
    };
    let res = core.transliterate(&req).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("translit", &res)
    } else {
        print_translit(&res)
    }
}

pub fn run_scripts(core: &Core, cli: &Cli) -> Result<(), CliError> {
    let res = core.scripts();
    if cli.json {
        print_json_ok("scripts", &res)
    } else {
        print_scripts(&res, &Styler::new(cli.color))
    }
}

pub fn run_bindrunes(core: &Core, cli: &Cli, args: &BindrunesArgs) -> Result<(), CliError> {
    let res = core.bindrunes(&args.script).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("bindrunes", &res)
    } else {
        print_bindrunes(&res, &Styler::new(cli.color))
    }
}

pub fn run_profiles(core: &Core, cli: &Cli) -> Result<(), CliError> {
    let res = core.profiles();
    if cli.json {
        print_json_ok("profiles", &res)
    } else {
        print_profiles(&res, &Styler::new(cli.color))
    }
}

pub fn run_info(core: &Core, cli: &Cli) -> Result<(), CliError> {
    let res = core.info();
    if cli.json {
        print_json_ok("info", &res)
    } else {
        print_info(&res, &Styler::new(cli.color))
    }
}

fn resolve_pairing_for_lang(core: &Core, lang: &str, text: &str) -> Result<String, CliError> {
    core.pairing_for_text(lang, text).ok_or_else(|| {
        CliError::with_id(
            3,
            ErrorCode::UnknownLanguage,
            format!("unknown language '{lang}'"),
            lang,
        )
    })
}

fn script_for_pairing(core: &Core, pairing_id: &str) -> Result<String, CliError> {
    let profiles = core.profiles();
    let pairing = profiles
        .pairings
        .iter()
        .find(|p| p.id == pairing_id)
        .ok_or_else(|| {
            CliError::with_id(
                3,
                ErrorCode::UnknownPairing,
                format!("unknown pairing '{pairing_id}'"),
                pairing_id,
            )
        })?;
    profiles
        .orthography
        .iter()
        .find(|o| o.id == pairing.orthography.id)
        .map(|o| o.target.clone())
        .ok_or_else(|| {
            CliError::with_id(
                3,
                ErrorCode::UnknownPairing,
                format!("orthography profile missing for pairing '{pairing_id}'"),
                pairing_id,
            )
        })
}
