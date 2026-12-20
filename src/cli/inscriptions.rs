//! Inscriptions subcommands: `attests` and `inscription`.

use clap::Args;
use wurda::{
    AttestsResponse, Core, EntryRequest, EntryResponse, ErrorCode, ErrorDetails, WurdaError,
    limits::is_entry_id,
};

use super::output::{Styler, print_attests, print_inscription, print_json_ok};
use super::{Cli, CliError};

#[derive(Debug, Args)]
pub struct AttestsArgs {
    /// Headword lemma or stable entry ID (<lang>/<slug>-<n>).
    pub lemma_or_id: String,
}

#[derive(Debug, Args)]
pub struct InscriptionArgs {
    /// Inscription signum (for example "DR 207") or stable ID (for example dr-207).
    pub signum_or_id: String,
}

pub fn run_attests(core: &Core, cli: &Cli, args: &AttestsArgs) -> Result<(), CliError> {
    let info = core.info();
    let Some(ip_summary) = info.inscriptions_pack.as_ref() else {
        return Err(CliError::Sdk {
            exit: 4,
            err: super::sdk_error(
                ErrorCode::NotAvailable,
                "no inscriptions pack loaded; pass --pack FILE or install one in WURDA_DATA",
            ),
        });
    };

    let trimmed = args.lemma_or_id.trim();
    let language = if is_entry_id(trimmed) && cli.lang.is_none() {
        None
    } else {
        Some(cli.lang.as_deref().unwrap_or("gem-pro").to_owned())
    };
    let res = core
        .entry(&EntryRequest {
            id_or_lemma: args.lemma_or_id.clone(),
            language,
            with_runes: false,
        })
        .map_err(CliError::from_sdk)?;

    let detail = match res {
        EntryResponse::Found(d) => *d,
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
                        field: Some("lemma_or_id".to_owned()),
                        candidates: Some(ids),
                        ..ErrorDetails::default()
                    }),
                },
            });
        }
    };

    let gloss_preview = detail
        .senses
        .iter()
        .flat_map(|s| s.glosses.iter().map(|g| g.text.as_str()))
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("; ");
    let attestations = core.attestations(&detail.id).map_err(CliError::from_sdk)?;
    let response = AttestsResponse {
        entry_id: detail.id,
        lemma: detail.lemma,
        pos: detail.pos,
        gloss_preview,
        label: detail.label,
        attestations,
        source: ip_summary.source.clone(),
    };

    if cli.json {
        print_json_ok("attests", &response)
    } else {
        let styler = Styler::new(cli.color);
        print_attests(&response, core, &styler)
    }
}

pub fn run_inscription(core: &Core, cli: &Cli, args: &InscriptionArgs) -> Result<(), CliError> {
    let detail = core
        .inscription(&args.signum_or_id)
        .map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("inscription", &detail)
    } else {
        let styler = Styler::new(cli.color);
        print_inscription(&detail, &styler)
    }
}
