//! Dictionary subcommands: `search`, `entry`, `forms`, and `analyse`.

use clap::{Args, ValueEnum};
use wurda::{
    AnalyseRequest, CompareRequest, Core, EntryRequest, EntryResponse, ErrorCode, ErrorDetails,
    SearchMode, SearchRequest, WurdaError, limits::is_entry_id,
};

use super::output::{
    EntryPrintOptions, Styler, print_analyse, print_compare, print_entry, print_json_ok,
    print_paradigm, print_search,
};
use super::{Cli, CliError};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliSearchMode {
    Auto,
    Headword,
    Gloss,
}

impl From<CliSearchMode> for SearchMode {
    fn from(mode: CliSearchMode) -> Self {
        match mode {
            CliSearchMode::Auto => Self::Auto,
            CliSearchMode::Headword => Self::Headword,
            CliSearchMode::Gloss => Self::Gloss,
        }
    }
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// Search query (headword, form, or English gloss; optional with --attested-only).
    #[arg(required_unless_present = "attested_only", default_value = "")]
    pub query: String,
    /// Search routing mode.
    #[arg(long, value_enum, default_value_t = CliSearchMode::Auto)]
    pub mode: CliSearchMode,
    /// Maximum results to return (default 20, max 100).
    #[arg(long, default_value_t = 0, value_name = "N")]
    pub limit: u16,
    /// Disable typo tolerance on headword search.
    #[arg(long)]
    pub no_typos: bool,
    /// Restrict results to entries attested in the loaded inscriptions pack.
    #[arg(long)]
    pub attested_only: bool,
}

#[derive(Debug, Args)]
pub struct EntryArgs {
    /// Stable entry ID (<lang>/<slug>-<n>) or headword lemma.
    pub id_or_lemma: String,
    /// Omit rune rendering from the entry output.
    #[arg(long)]
    pub no_runes: bool,
    /// Print the full nested descendant tree instead of the flat first-level line.
    #[arg(long)]
    pub tree: bool,
    /// Limit descendant tree depth (N >= 1; requires --tree).
    #[arg(
        long,
        value_name = "N",
        requires = "tree",
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    pub depth: Option<u32>,
}

#[derive(Debug, Args)]
pub struct FormsArgs {
    /// Stable entry ID (<lang>/<slug>-<n>) or headword lemma.
    pub id_or_lemma: String,
}

#[derive(Debug, Args)]
pub struct AnalyseArgs {
    /// Inflected surface form to analyse.
    pub form: String,
}

pub(super) fn lang_display_name(lang: &str) -> &str {
    match lang {
        "gem-pro" => "Proto-Germanic",
        "non" => "Old Norse",
        "gmq-ogt" => "Old Gutnish",
        other => other,
    }
}

fn find_in_other_language(core: &Core, current_lang: &str, query: &str) -> Option<String> {
    let mut langs = std::collections::BTreeSet::new();
    for pack in core.info().packs {
        for l in pack.languages {
            if l != current_lang {
                langs.insert(l);
            }
        }
    }
    for other_lang in langs {
        if let Ok(res) = core.search(&SearchRequest {
            query: query.to_owned(),
            language: Some(other_lang.clone()),
            mode: SearchMode::Auto,
            limit: 1,
            typos: false,
            attested_only: false,
        }) && !res.hits.is_empty()
        {
            return Some(other_lang);
        }
    }
    None
}

pub fn run_search(core: &Core, cli: &Cli, args: &SearchArgs) -> Result<(), CliError> {
    let lang = cli.lang.as_deref().unwrap_or("gem-pro");
    let req = SearchRequest {
        query: args.query.clone(),
        language: Some(lang.to_owned()),
        mode: args.mode.into(),
        limit: args.limit,
        typos: !args.no_typos,
        attested_only: args.attested_only,
    };
    let res = core.search(&req).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("search", &res)
    } else {
        let info = core.info();
        let styler = Styler::new(cli.color);
        print_search(&res, lang, &info, &styler, cli.quiet)?;
        if !cli.quiet
            && res.hits.is_empty()
            && !args.query.trim().is_empty()
            && let Some(other) = find_in_other_language(core, lang, &args.query)
        {
            super::write_stdout_line(&format!(
                "Not found in {}; found in {} (try --lang {other}).",
                lang_display_name(lang),
                lang_display_name(&other)
            ))?;
        }
        Ok(())
    }
}

pub fn run_entry(core: &Core, cli: &Cli, args: &EntryArgs) -> Result<(), CliError> {
    let trimmed = args.id_or_lemma.trim();
    let language = if is_entry_id(trimmed) && cli.lang.is_none() {
        None
    } else {
        Some(cli.lang.as_deref().unwrap_or("gem-pro").to_owned())
    };
    let req = EntryRequest {
        id_or_lemma: args.id_or_lemma.clone(),
        language: language.clone(),
        with_runes: !args.no_runes,
    };
    let res = match core.entry_full(&req) {
        Ok(r) => r,
        Err(err) => {
            if !cli.json
                && !cli.quiet
                && err.code == ErrorCode::NotFound
                && !is_entry_id(trimmed)
                && let Some(cur_lang) = language.as_deref()
                && let Some(other) = find_in_other_language(core, cur_lang, trimmed)
            {
                eprintln!(
                    "Not found in {}; found in {} (try --lang {other}).",
                    lang_display_name(cur_lang),
                    lang_display_name(&other)
                );
            }
            return Err(CliError::from_sdk(err));
        }
    };
    if cli.json {
        print_json_ok("entry", &res)
    } else {
        let info = core.info();
        let styler = Styler::new(cli.color);
        let opts = EntryPrintOptions {
            tree: args.tree,
            depth: args.depth.map(|d| d as usize),
        };
        print_entry(&res, core, &info, &styler, cli.quiet, opts)
    }
}

pub(crate) fn resolve_forms_paradigm(
    core: &Core,
    id_or_lemma: &str,
    lang: Option<&str>,
    print_hint: bool,
) -> Result<wurda::ParadigmResponse, CliError> {
    let trimmed = id_or_lemma.trim();
    let entry_id = if is_entry_id(trimmed) {
        trimmed.to_owned()
    } else {
        let lang = lang.unwrap_or("gem-pro").to_owned();
        let res = match core.entry(&EntryRequest {
            id_or_lemma: id_or_lemma.to_owned(),
            language: Some(lang.clone()),
            with_runes: false,
        }) {
            Ok(r) => r,
            Err(err) => {
                if print_hint
                    && err.code == ErrorCode::NotFound
                    && let Some(other) = find_in_other_language(core, &lang, trimmed)
                {
                    eprintln!(
                        "Not found in {}; found in {} (try --lang {other}).",
                        lang_display_name(&lang),
                        lang_display_name(&other)
                    );
                }
                return Err(CliError::from_sdk(err));
            }
        };
        match res {
            EntryResponse::Found(detail) => detail.id,
            EntryResponse::Ambiguous(choices) => {
                let ids: Vec<String> = choices.into_iter().map(|c| c.id).collect();
                return Err(CliError::Sdk {
                    exit: 3,
                    err: WurdaError {
                        code: ErrorCode::InvalidInput,
                        message: format!(
                            "ambiguous lemma '{}'; specify an entry ID ({})",
                            trimmed,
                            ids.join(", ")
                        ),
                        details: Box::new(ErrorDetails {
                            field: Some("id_or_lemma".to_owned()),
                            candidates: Some(ids),
                            ..ErrorDetails::default()
                        }),
                    },
                });
            }
        }
    };

    core.paradigm(&entry_id).map_err(CliError::from_sdk)
}

pub fn run_forms(core: &Core, cli: &Cli, args: &FormsArgs) -> Result<(), CliError> {
    let paradigm = resolve_forms_paradigm(
        core,
        &args.id_or_lemma,
        cli.lang.as_deref(),
        !cli.json && !cli.quiet,
    )?;
    if cli.json {
        print_json_ok("forms", &paradigm)
    } else {
        let attestations = core.attestations(&paradigm.entry_id).unwrap_or_default();
        let attribution = core
            .info()
            .inscriptions_pack
            .map(|ip| ip.source.attribution);
        let styler = Styler::new(cli.color);
        print_paradigm(
            &paradigm,
            &attestations,
            attribution.as_deref(),
            &styler,
            cli.quiet,
        )
    }
}

#[derive(Debug, Args)]
pub struct CompareArgs {
    /// Two to eight lemmas or entry IDs to compare side by side.
    #[arg(required = true, num_args = 2..=8, value_name = "WORD", allow_hyphen_values = true)]
    pub words: Vec<String>,
}

pub fn run_compare(core: &Core, cli: &Cli, args: &CompareArgs) -> Result<(), CliError> {
    let req = CompareRequest {
        words: args.words.clone(),
        language: cli.lang.clone(),
    };
    let res = core.compare(&req).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("compare", &res)
    } else {
        let styler = Styler::new(cli.color);
        print_compare(&res, &styler, cli.quiet)
    }
}

pub fn run_analyse(core: &Core, cli: &Cli, args: &AnalyseArgs) -> Result<(), CliError> {
    let lang = cli.lang.as_deref().unwrap_or("gem-pro");
    let req = AnalyseRequest {
        form: args.form.clone(),
        language: Some(lang.to_owned()),
    };
    let res = core.analyse(&req).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("analyse", &res)
    } else {
        let styler = Styler::new(cli.color);
        print_analyse(&res, lang, &styler, cli.quiet)
    }
}
