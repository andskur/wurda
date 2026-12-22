//! Verse metre checker subcommand: `wurda metre`.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use clap::Args;
use wurda::{
    Core, ErrorCode, MetreCheckItem, MetreDivision, MetreLineRole, MetreListResponse, MetreRequest,
    MetreResponse, MetreReviewStatus, MetreRuleStatus, MetreUsage, MetreVerdict, RhymeKindInfo,
};

use super::output::{Styler, print_json_ok};
use super::{Cli, CliError, sdk_error, write_stdout_line};

#[derive(Debug, Args)]
pub struct MetreArgs {
    /// Verse text to check (use newlines or ` / ` between lines).
    #[arg(allow_hyphen_values = true)]
    pub text: Option<String>,
    /// Read verse text from a UTF-8 file.
    #[arg(long, value_name = "PATH")]
    pub file: Option<PathBuf>,
    /// Check a released inscription reading by ID or signum.
    #[arg(long, value_name = "ID")]
    pub inscription: Option<String>,
    /// Select a section or alternative reading (for example `§AP` or `C`) on an inscription.
    #[arg(long, value_name = "LABEL")]
    pub section: Option<String>,
    /// Check only the named metre ID (default: check all loaded metres).
    #[arg(long, value_name = "NAME")]
    pub metre: Option<String>,
    /// List available metres and exit.
    #[arg(long)]
    pub list: bool,
}

pub fn run_metre(core: &Core, cli: &Cli, args: &MetreArgs) -> Result<(), CliError> {
    if args.list {
        let res = core.metres();
        if cli.json {
            return print_json_ok("metres", &res);
        }
        let styler = Styler::new(cli.color);
        return print_metre_list(&res, &styler);
    }

    let text = match (&args.text, &args.file) {
        (Some(_), Some(_)) => {
            return Err(CliError::Sdk {
                exit: 2,
                err: sdk_error(
                    ErrorCode::InvalidInput,
                    "pass either positional TEXT or --file PATH, not both",
                ),
            });
        }
        (Some(t), None) => Some(t.clone()),
        (None, Some(path)) => {
            let content = fs::read_to_string(path).map_err(|err| {
                CliError::data(format!("failed to read file '{}': {err}", path.display()))
            })?;
            Some(content)
        }
        (None, None) => None,
    };

    let req = MetreRequest {
        language: cli.lang.clone(),
        metre: args.metre.clone(),
        text,
        words: None,
        inscription: args.inscription.clone(),
        section: args.section.clone(),
    };
    let res = core.metre(&req).map_err(CliError::from_sdk)?;
    if cli.json {
        print_json_ok("metre", &res)
    } else {
        let stanza_lines: BTreeMap<String, u16> = core
            .metres()
            .metres
            .into_iter()
            .map(|m| (m.id, m.stanza_lines))
            .collect();
        let styler = Styler::new(cli.color);
        print_metre_response(&res, &stanza_lines, &styler, cli.quiet)
    }
}

fn print_metre_list(res: &MetreListResponse, styler: &Styler) -> Result<(), CliError> {
    write_stdout_line(&format!(
        "{} (prosody rule pack {})",
        styler.wrap("1", "Available metres"),
        res.rule_pack_version
    ))?;
    for m in &res.metres {
        let review = match m.review {
            MetreReviewStatus::Checked => "",
            MetreReviewStatus::Pending => " [review: pending]",
        };
        write_stdout_line(&format!(
            "  {:<20} {} ({}, {} lines, native: {}){review}",
            m.id,
            m.name,
            m.period,
            m.stanza_lines,
            m.native_languages.join(", ")
        ))?;
        write_stdout_line(&format!("    {}", m.description))?;
        if let Some(note) = &m.review_note {
            write_stdout_line(&format!("    Note: {note}"))?;
        }
    }
    Ok(())
}

fn verdict_label(v: MetreVerdict) -> &'static str {
    match v {
        MetreVerdict::Fits => "fits",
        MetreVerdict::Close => "close",
        MetreVerdict::DoesNotFit => "does_not_fit",
        MetreVerdict::CannotTell => "cannot_tell",
    }
}

fn format_verdict_text(m: &MetreCheckItem, expected_lines: Option<u16>) -> String {
    if m.fragment {
        match m.verdict {
            MetreVerdict::Fits => {
                if let Some(expected) = expected_lines
                    && !m.lines.is_empty()
                {
                    return format!("Fits so far ({} of {expected} lines)", m.lines.len());
                }
                return "Fits so far (incomplete)".to_owned();
            }
            MetreVerdict::Close => {
                if let Some(expected) = expected_lines
                    && !m.lines.is_empty()
                {
                    return format!("Close so far ({} of {expected} lines)", m.lines.len());
                }
                return "Close so far (incomplete)".to_owned();
            }
            MetreVerdict::DoesNotFit | MetreVerdict::CannotTell => {}
        }
    }
    verdict_label(m.verdict).to_owned()
}

fn role_label(r: MetreLineRole) -> &'static str {
    match r {
        MetreLineRole::OnVerse => "on-verse",
        MetreLineRole::OffVerse => "off-verse",
        MetreLineRole::FullLine => "full-line",
    }
}

fn rhyme_kind_label(k: RhymeKindInfo) -> &'static str {
    match k {
        RhymeKindInfo::Full => "full",
        RhymeKindInfo::Half => "half",
    }
}

fn status_symbol(s: MetreRuleStatus) -> &'static str {
    match s {
        MetreRuleStatus::Pass => "pass",
        MetreRuleStatus::Miss => "miss",
        MetreRuleStatus::Unknown => "unknown",
    }
}

fn print_metre_response(
    res: &MetreResponse,
    stanza_lines: &BTreeMap<String, u16>,
    styler: &Styler,
    quiet: bool,
) -> Result<(), CliError> {
    if let Some(ins) = &res.source.inscription {
        let sec = ins
            .section
            .as_deref()
            .map(|s| format!(" {s}"))
            .unwrap_or_default();
        write_stdout_line(&format!(
            "{}  {}{} ({}, {} reading)",
            styler.wrap("1", "Source"),
            ins.signum,
            sec,
            ins.rundata_signum,
            ins.reading_kind
        ))?;
    } else {
        write_stdout_line(&format!(
            "{}  {}",
            styler.wrap("1", "Source"),
            res.source.label
        ))?;
    }
    write_stdout_line(&format!("Language  {}", res.language))?;

    if !res.not_found_words.is_empty() {
        write_stdout_line(&format!(
            "Not found in lexicon: {}",
            res.not_found_words.join(", ")
        ))?;
    }

    let mut printed_modern_header = false;
    let has_period = res.metres.iter().any(|m| m.usage == MetreUsage::PeriodForm);
    for (idx, m) in res.metres.iter().enumerate() {
        if has_period && !printed_modern_header && m.usage == MetreUsage::ModernUse {
            printed_modern_header = true;
            write_stdout_line("")?;
            write_stdout_line(&styler.wrap("1", "Later Norse metres (modern use)"))?;
        } else if idx > 0 {
            write_stdout_line("")?;
        }
        let expected = stanza_lines.get(&m.metre_id).copied();
        print_metre_item(m, expected, styler)?;
    }

    if !res.suggestions.is_empty() {
        write_stdout_line("")?;
        write_stdout_line(&styler.wrap("1", "Suggestions"))?;
        for s in &res.suggestions {
            write_stdout_line(&format!("  {}", s.reason))?;
        }
    }

    if !quiet && let Some(ins) = &res.source.inscription {
        write_stdout_line("")?;
        write_stdout_line(&ins.attribution)?;
    }
    Ok(())
}

fn print_metre_item(
    m: &MetreCheckItem,
    expected_lines: Option<u16>,
    styler: &Styler,
) -> Result<(), CliError> {
    let mut tags = Vec::new();
    if m.usage == MetreUsage::ModernUse {
        tags.push("modern_use".to_owned());
    }
    if m.review == MetreReviewStatus::Pending {
        tags.push("review: pending".to_owned());
    }
    if m.fragment {
        tags.push("incomplete".to_owned());
    }
    if m.division == MetreDivision::ChosenByWurda {
        tags.push("division: chosen_by_wurda".to_owned());
    }
    let suffix = if tags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", tags.join(", "))
    };
    write_stdout_line(&format!(
        "{} ({}): {}{suffix}",
        styler.wrap("1", &m.metre_name),
        m.metre_id,
        format_verdict_text(m, expected_lines)
    ))?;
    if let Some(note) = &m.usage_note {
        write_stdout_line(&format!("  Usage: {note}"))?;
    }
    if let Some(note) = &m.review_note {
        write_stdout_line(&format!("  Review: {note}"))?;
    }
    let mut assumed_words: Vec<String> = Vec::new();
    for a in &m.assumptions {
        if a.code == "assumed_stressed" {
            let word = extract_assumed_stressed_word(&a.detail).unwrap_or(a.detail.as_str());
            if !assumed_words.iter().any(|w| w == word) {
                assumed_words.push(word.to_owned());
            }
            continue;
        }
        let loc = a
            .line_index
            .map(|i| format!("line {}: ", i + 1))
            .unwrap_or_default();
        write_stdout_line(&format!("  Note ({}): {loc}{}", a.code, a.detail))?;
    }
    if !assumed_words.is_empty() {
        write_stdout_line(&format!(
            "  Note (assumed_stressed): No part of speech given; assumed stressed: {}",
            assumed_words.join(", ")
        ))?;
    }
    for line in &m.lines {
        let syll_info = if line.raw_syllables != line.resolved_syllables {
            format!(
                "{} raw / {} res",
                line.raw_syllables, line.resolved_syllables
            )
        } else {
            format!("{} syll", line.raw_syllables)
        };
        let staves: Vec<String> = line
            .staves
            .iter()
            .map(|s| {
                let head = if s.is_head_stave { " head" } else { "" };
                let prom = if s.promoted { " promoted" } else { "" };
                format!("{}({}{head}{prom})", s.word, s.stave)
            })
            .collect();
        let stave_part = if staves.is_empty() {
            String::new()
        } else {
            format!(" | staves: {}", staves.join(", "))
        };
        let rhyme_part = if line.rhymes.is_empty() {
            String::new()
        } else {
            let pairs: Vec<String> = line
                .rhymes
                .iter()
                .map(|r| {
                    format!(
                        "{}:{} ({})",
                        r.first_segment,
                        r.second_segment,
                        rhyme_kind_label(r.kind)
                    )
                })
                .collect();
            format!(" | rhymes: {}", pairs.join(", "))
        };
        write_stdout_line(&format!(
            "  L{} {}: {} [{syll_info}{stave_part}{rhyme_part}]",
            line.index + 1,
            role_label(line.role),
            line.words.join(" ")
        ))?;
        for r in &line.rules {
            write_stdout_line(&format!(
                "    - {} [{}] ({}): {}",
                r.rule,
                status_symbol(r.status),
                r.reason_code,
                r.detail
            ))?;
        }
    }
    Ok(())
}

fn extract_assumed_stressed_word(detail: &str) -> Option<&str> {
    let rest = detail.strip_prefix("No part of speech given for '")?;
    rest.strip_suffix("'; assumed stressed.")
}
