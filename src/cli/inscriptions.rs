//! Inscriptions subcommands: `attests` and `inscription`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use clap::Args;
use serde::Serialize;
use wurda::{Core, ErrorCode, InscriptionDetailWithSpans};

use super::output::{Styler, print_attests, print_inscription, print_json_ok};
use super::photos::{PhotoEntry, PhotoIndex, load_photo_index};
use super::{Cli, CliError};

#[derive(Debug, Args)]
pub struct AttestsArgs {
    /// Headword lemma or stable entry ID (<lang>/<slug>-<n>).
    pub lemma_or_id: String,
    /// Print the compact one-line-per-inscription layout without full inscription texts.
    #[arg(long)]
    pub short: bool,
}

#[derive(Debug, Args)]
pub struct InscriptionArgs {
    /// Inscription signum (for example "DR 207") or stable ID (for example dr-207).
    pub signum_or_id: String,
    /// Photo index file (defaults to inscription-photos.json in the data directory, if present).
    #[arg(long, value_name = "FILE")]
    pub photos: Option<PathBuf>,
}

/// The inscription, plus photo credits by inscription ID when a photo index is loaded.
#[derive(Serialize)]
struct InscriptionOutput<'a> {
    #[serde(flatten)]
    detail: &'a InscriptionDetailWithSpans,
    #[serde(skip_serializing_if = "Option::is_none")]
    photos: Option<BTreeMap<&'a str, &'a PhotoEntry>>,
}

fn photos_for<'a>(
    index: &'a PhotoIndex,
    detail: &'a InscriptionDetailWithSpans,
) -> BTreeMap<&'a str, &'a PhotoEntry> {
    std::iter::once(detail)
        .chain(&detail.additional_matches)
        .filter_map(|d| Some((d.id.as_str(), index.get(&d.id)?)))
        .collect()
}

pub fn run_attests(core: &Core, cli: &Cli, args: &AttestsArgs) -> Result<(), CliError> {
    let response = core
        .attests_full(&args.lemma_or_id, cli.lang.as_deref())
        .map_err(|err| {
            if err.code == ErrorCode::NotAvailable {
                CliError::Sdk {
                    exit: 4,
                    err: super::sdk_error(
                        ErrorCode::NotAvailable,
                        "no inscriptions pack loaded; pass --pack FILE or install one in WURDA_DATA",
                    ),
                }
            } else {
                CliError::from_sdk(err)
            }
        })?;

    if cli.json {
        print_json_ok("attests", &response)
    } else {
        let styler = Styler::new(cli.color);
        print_attests(&response, core, &styler, args.short)
    }
}

pub fn run_inscription(core: &Core, cli: &Cli, args: &InscriptionArgs) -> Result<(), CliError> {
    let detail = core
        .inscription_full(&args.signum_or_id)
        .map_err(CliError::from_sdk)?;
    let index = load_photo_index(cli, args.photos.as_deref())?;
    let photos = index.as_ref().map(|index| photos_for(index, &detail));
    if cli.json {
        let output = InscriptionOutput {
            detail: &detail,
            photos,
        };
        print_json_ok("inscription", &output)
    } else {
        let styler = Styler::new(cli.color);
        print_inscription(&detail, &photos.unwrap_or_default(), &styler)
    }
}
