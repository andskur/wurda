//! Prosody subcommands: `alliterate` and `rhyme`.

use clap::{Args, ValueEnum};
use wurda::{AlliterateRequest, Core, Pos, RhymeRequest};

use super::output::{Styler, print_alliterate, print_json_ok, print_rhyme};
use super::{Cli, CliError};

/// Part-of-speech filter value accepted by `--pos`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliPos {
    Noun,
    Propn,
    Verb,
    Adj,
    Adv,
    Pron,
    Det,
    Num,
    Adp,
    Cconj,
    Part,
    Intj,
    X,
}

impl From<CliPos> for Pos {
    fn from(pos: CliPos) -> Self {
        match pos {
            CliPos::Noun => Self::Noun,
            CliPos::Propn => Self::Propn,
            CliPos::Verb => Self::Verb,
            CliPos::Adj => Self::Adj,
            CliPos::Adv => Self::Adv,
            CliPos::Pron => Self::Pron,
            CliPos::Det => Self::Det,
            CliPos::Num => Self::Num,
            CliPos::Adp => Self::Adp,
            CliPos::Cconj => Self::Cconj,
            CliPos::Part => Self::Part,
            CliPos::Intj => Self::Intj,
            CliPos::X => Self::X,
        }
    }
}

#[derive(Debug, Args)]
pub struct AlliterateArgs {
    /// Query word (does not have to be in the lexicon).
    #[arg(allow_hyphen_values = true)]
    pub word: String,
    /// Filter results by part of speech (repeatable or comma-separated).
    #[arg(long, value_enum, value_delimiter = ',', value_name = "POS")]
    pub pos: Vec<CliPos>,
    /// Maximum results to return (default 50, max 1000).
    #[arg(long, default_value_t = 0, value_name = "N")]
    pub limit: u16,
    /// Require vowel staves to match the same base vowel or diphthong.
    #[arg(long)]
    pub same_vowel: bool,
    /// Treat initial j before a vowel as lost (Old Norse rule).
    #[arg(long)]
    pub norse: bool,
    /// Disable unstressed prefix skipping for query and candidates.
    #[arg(long)]
    pub no_prefix_skip: bool,
    /// Include hits that share the query's root syllable.
    #[arg(long)]
    pub same_root: bool,
}

#[derive(Debug, Args)]
pub struct RhymeArgs {
    /// Query word (does not have to be in the lexicon).
    #[arg(allow_hyphen_values = true)]
    pub word: String,
    /// Filter results by part of speech (repeatable or comma-separated).
    #[arg(long, value_enum, value_delimiter = ',', value_name = "POS")]
    pub pos: Vec<CliPos>,
    /// Maximum results to return (default 50, max 1000).
    #[arg(long, default_value_t = 0, value_name = "N")]
    pub limit: u16,
    /// Match skothending (half rhyme) instead of aðalhending (full rhyme).
    #[arg(long)]
    pub half: bool,
    /// Ignore vowel length/circumflex and compare only the first coda consonant.
    #[arg(long)]
    pub loose: bool,
    /// Disable unstressed prefix skipping for query and candidates.
    #[arg(long)]
    pub no_prefix_skip: bool,
    /// Include hits that share the query's root syllable.
    #[arg(long)]
    pub same_root: bool,
}

pub fn run_alliterate(core: &Core, cli: &Cli, args: &AlliterateArgs) -> Result<(), CliError> {
    let req = AlliterateRequest {
        word: args.word.clone(),
        language: Some(cli.lang.as_deref().unwrap_or("gem-pro").to_owned()),
        pos: args.pos.iter().copied().map(Into::into).collect(),
        limit: args.limit,
        prefix_skip: !args.no_prefix_skip,
        same_vowel: args.same_vowel,
        norse: args.norse,
        same_root: args.same_root,
    };
    let res = core.alliterate(&req).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("alliterate", &res)
    } else {
        let info = core.info();
        let styler = Styler::new(cli.color);
        print_alliterate(&res, &info, &styler, cli.quiet)
    }
}

pub fn run_rhyme(core: &Core, cli: &Cli, args: &RhymeArgs) -> Result<(), CliError> {
    let req = RhymeRequest {
        word: args.word.clone(),
        language: Some(cli.lang.as_deref().unwrap_or("gem-pro").to_owned()),
        pos: args.pos.iter().copied().map(Into::into).collect(),
        limit: args.limit,
        prefix_skip: !args.no_prefix_skip,
        half: args.half,
        loose: args.loose,
        same_root: args.same_root,
    };
    let res = core.rhyme(&req).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("rhyme", &res)
    } else {
        let info = core.info();
        let styler = Styler::new(cli.color);
        print_rhyme(&res, &info, &styler, cli.quiet)
    }
}
