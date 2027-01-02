//! Name builder subcommand: `wurda name FIRST SECOND [--female]` and `wurda name --elements`.

use clap::Args;
use wurda::{
    Core, ErrorCode, Gender, Label, LabelKind, NameElementPartInfo, NameElementsResponse,
    NameEvidenceInfo, NameLabelKind, NamePartOrigin, NameRequest, NameResponse, ParadigmResponse,
    Pos,
};

use super::output::{Styler, format_paradigm_lines, print_json_ok, print_write_trace};
use super::{Cli, CliError, write_stdout_line};

#[derive(Debug, Args)]
pub struct NameArgs {
    /// First element (lemma, entry ID, or bare attested form such as `hlewa`).
    pub first: Option<String>,
    /// Second element (lemma, entry ID, or name-ending form).
    pub second: Option<String>,
    /// Build a feminine name form using attested endings or the female rule table.
    #[arg(long)]
    pub female: bool,
    /// List attested first and second name elements from the loaded lexicon pack.
    #[arg(long)]
    pub elements: bool,
}

pub fn run_name(core: &Core, cli: &Cli, args: &NameArgs) -> Result<(), CliError> {
    if args.elements {
        let res = core
            .name_elements(cli.lang.as_deref())
            .map_err(|err| map_name_error(cli, err))?;
        if cli.json {
            return print_json_ok("name_elements", &res);
        }
        let styler = Styler::new(cli.color);
        return print_name_elements(&res, &styler);
    }

    let (Some(first), Some(second)) = (args.first.as_deref(), args.second.as_deref()) else {
        return Err(CliError::Sdk {
            exit: 2,
            err: super::sdk_error(
                ErrorCode::InvalidInput,
                "usage: wurda name FIRST SECOND [--female]  (or: wurda name --elements)",
            ),
        });
    };

    let req = NameRequest {
        first: first.to_owned(),
        second: second.to_owned(),
        female: args.female,
        language: cli.lang.clone(),
        pairing: cli.pairing.clone(),
    };
    let res = core
        .build_name(&req)
        .map_err(|err| map_name_error(cli, err))?;
    if cli.json {
        print_json_ok("name", &res)
    } else {
        let styler = Styler::new(cli.color);
        print_name_result(&res, &styler)
    }
}

fn map_name_error(cli: &Cli, err: wurda::WurdaError) -> CliError {
    if !cli.json && err.code == ErrorCode::NotAvailable && err.message.contains("NAME_ELEMENTS") {
        return CliError::Sdk {
            exit: 4,
            err: super::sdk_error(
                ErrorCode::NotAvailable,
                "the installed lexicon pack has no name data (requires format 2.1 with NAME_ELEMENTS). Update by downloading wurda-lexicon-gem-pro-2026.10.01-2.wpk and its .minisig from https://github.com/wurdanet/wurda-lexicon-data/releases/tag/2026.10.01-2 and running `wurda data install wurda-lexicon-gem-pro-2026.10.01-2.wpk`.",
            ),
        };
    }
    CliError::from_sdk(err)
}

fn gender_word(g: Gender) -> &'static str {
    match g {
        Gender::Masc => "masculine",
        Gender::Fem => "feminine",
        Gender::Neut => "neuter",
    }
}

fn label_word(l: NameLabelKind) -> &'static str {
    match l {
        NameLabelKind::Attested => "attested",
        NameLabelKind::Known => "known",
        NameLabelKind::New => "new",
        NameLabelKind::Guessed => "guessed",
    }
}

fn format_part_origin(part: &NameElementPartInfo, is_first: bool) -> String {
    match &part.origin {
        NamePartOrigin::Attested => {
            let ins_list: Vec<String> = part
                .evidence
                .iter()
                .filter_map(|e| match e {
                    NameEvidenceInfo::Inscription {
                        inscription_id,
                        signum,
                        ..
                    } => Some(
                        signum
                            .clone()
                            .unwrap_or_else(|| inscription_id.to_uppercase()),
                    ),
                    NameEvidenceInfo::Entry { .. } => None,
                })
                .collect();
            let base = if is_first {
                "attested first-part form"
            } else {
                "attested name ending"
            };
            if is_first && !ins_list.is_empty() {
                format!("{base} ({})", ins_list.join(", "))
            } else {
                base.to_owned()
            }
        }
        NamePartOrigin::Rule {
            rule_id,
            weak_evidence,
        } => {
            if *weak_evidence {
                format!("guessed by rule {rule_id} (weak evidence)")
            } else {
                format!("guessed by rule {rule_id}")
            }
        }
    }
}

fn print_name_result(res: &NameResponse, styler: &Styler) -> Result<(), CliError> {
    write_stdout_line(&format!(
        "{}  {}, {}",
        styler.wrap("1", &res.name),
        gender_word(res.gender),
        res.class_label
    ))?;

    for w in &res.warnings {
        write_stdout_line(&format!("warning  {}", w.message))?;
    }

    if !res.inscriptions.is_empty() {
        for c in &res.inscriptions {
            let mut parts = vec![c.signum.clone()];
            if let Some(obj) = &c.object {
                parts.push(obj.clone());
            }
            if let Some(place) = &c.find_place {
                parts.push(place.clone());
            }
            if let Some(dating) = &c.dating {
                parts.push(dating.clone());
            }
            write_stdout_line(&format!(
                "{}  {}, carved: {}",
                label_word(NameLabelKind::Attested),
                parts.join(", "),
                c.carved_form
            ))?;
        }
        if let Some(id) = &res.wiktionary_entry_id {
            write_stdout_line(&format!("known     {id}"))?;
        }
    } else if res.label == NameLabelKind::Known {
        if let Some(id) = &res.wiktionary_entry_id {
            write_stdout_line(&format!("known     {id}"))?;
        }
    } else {
        write_stdout_line(label_word(res.label))?;
    }

    let first_form = format!("{}-", res.first.form);
    let second_form = format!("-{}", res.second.form);
    let first_gloss = if res.first.gloss_preview.is_empty() {
        String::new()
    } else {
        format!(" \"{}\"", res.first.gloss_preview)
    };
    let second_gloss = if res.second.gloss_preview.is_empty() {
        String::new()
    } else {
        format!(" \"{}\"", res.second.gloss_preview)
    };
    write_stdout_line(&format!(
        "{:<8} *{}{first_gloss}   {}",
        first_form,
        res.first.lemma,
        format_part_origin(&res.first, true)
    ))?;
    write_stdout_line(&format!(
        "{:<8} *{}{second_gloss}   {}",
        second_form,
        res.second.lemma,
        format_part_origin(&res.second, false)
    ))?;
    write_stdout_line(&format!("runes    {}", res.runes.text))?;

    if !res.runes.trace.is_empty() {
        let letters: Vec<String> = res.runes.text.chars().map(|c| c.to_string()).collect();
        print_write_trace(&res.runes.trace, &letters, None, styler)?;
    }

    if !res.paradigm.is_empty() {
        let pr = ParadigmResponse {
            other_forms: Vec::new(),
            text: None,
            entry_id: res
                .wiktionary_entry_id
                .clone()
                .unwrap_or_else(|| res.nominative.clone()),
            language: res.language.clone(),
            lemma: res.nominative.clone(),
            pos: Pos::Propn,
            gender: Some(res.gender),
            class: Some(res.class.clone()),
            no_table_reason: None,
            rows: res.paradigm.clone(),
            text_evidence: None,
            label: Label {
                kind: if !res.inscriptions.is_empty() {
                    LabelKind::Attested
                } else {
                    LabelKind::Reconstructed
                },
                inscriptions: Vec::new(),
                checked_against: None,
                dictionary_sources: Vec::new(),
            },
        };
        let table_lines: Vec<String> = format_paradigm_lines(&pr, styler, false)
            .into_iter()
            .skip(2)
            .collect();
        if !table_lines.is_empty() {
            write_stdout_line("")?;
            write_stdout_line(&styler.wrap("1", "Paradigm"))?;
            for line in table_lines {
                write_stdout_line(&line)?;
            }
        }
    }

    if let Some(attr) = &res.inscriptions_attribution {
        write_stdout_line("")?;
        write_stdout_line(attr)?;
    }
    Ok(())
}

fn print_name_elements(res: &NameElementsResponse, styler: &Styler) -> Result<(), CliError> {
    write_stdout_line(&format!(
        "{} ({}, {} first, {} second)",
        styler.wrap("1", "Name elements"),
        res.language,
        res.first_elements.len(),
        res.second_elements.len()
    ))?;
    write_stdout_line("")?;
    write_stdout_line(&styler.wrap("1", "First elements"))?;
    for el in &res.first_elements {
        let forms = el
            .forms
            .iter()
            .map(|f| format!("{f}-"))
            .collect::<Vec<_>>()
            .join(", ");
        write_stdout_line(&format!(
            "  {:<12} {:<24} *{:<14} \"{}\"",
            forms, el.entry_id, el.lemma, el.gloss_preview
        ))?;
    }
    write_stdout_line("")?;
    write_stdout_line(&styler.wrap("1", "Second elements"))?;
    for el in &res.second_elements {
        let fem = el
            .female_ending
            .as_deref()
            .map(|f| format!(" (f. -{f})"))
            .unwrap_or_default();
        write_stdout_line(&format!(
            "  -{:<11} {:<24} {:<11} *{:<12} \"{}\"{fem}",
            el.ending_form, el.entry_id, el.class, el.lemma, el.gloss_preview
        ))?;
    }
    if let Some(attr) = &res.inscriptions_attribution {
        write_stdout_line("")?;
        write_stdout_line(attr)?;
    }
    Ok(())
}
