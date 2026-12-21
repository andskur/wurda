//! Inscriptions subcommands: `attests` and `inscription`.

use clap::Args;
use wurda::{Core, ErrorCode};

use super::output::{Styler, print_attests, print_inscription, print_json_ok};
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
    if cli.json {
        print_json_ok("inscription", &detail)
    } else {
        let styler = Styler::new(cli.color);
        print_inscription(&detail, &styler)
    }
}
