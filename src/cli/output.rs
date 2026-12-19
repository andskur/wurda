//! JSON envelope and human-readable CLI output formatting.

use std::collections::BTreeMap;
use std::env;
use std::io::IsTerminal;
use std::path::Path;

use serde::Serialize;
use wurda::{
    AlliterateResponse, AnalyseResponse, AnalysisSource, BasisKind, CandidateSourceKind, Core,
    CoreInfo, Direction, EntryDetail, EntryResponse, EtymologyLinkInfo, EtymologyRelation, Gender,
    JsonEnvelope, Label, LabelKind, ParadigmResponse, Pos, ProfileSummary, ProfilesResponse,
    ProsodyHit, ReadCandidate, ReadResponse, ReviewStatus, RhymeKindInfo, RhymeResponse,
    RuleToggleInfo, ScriptSummary, SearchResponse, Separator, SourceInfo, StaveInfo, TraceStage,
    TraceStepInfo, TranslitResponse, WriteResponse, WurdaError,
};

use super::{CliError, ColorMode, write_stdout_line};

pub(crate) fn json_path(path: &Path) -> String {
    json_path_str(&path.to_string_lossy())
}

pub(crate) fn json_path_str(raw: &str) -> String {
    raw.replace('\\', "/")
}

pub fn print_json_ok<T: Serialize>(command: &str, result: &T) -> Result<(), CliError> {
    let env = JsonEnvelope::ok(command, result);
    let json = serde_json::to_string_pretty(&env)
        .map_err(|err| CliError::data(format!("JSON serialization failed: {err}")))?;
    write_stdout_line(&json)
}

pub fn print_json_error(command: &str, err: &WurdaError) -> Result<(), CliError> {
    let env = JsonEnvelope::error(command, err);
    let json = serde_json::to_string_pretty(&env)
        .map_err(|e| CliError::data(format!("JSON serialization failed: {e}")))?;
    write_stdout_line(&json)
}

pub struct Styler {
    color: bool,
}

impl Styler {
    pub fn new(mode: ColorMode) -> Self {
        let color = match mode {
            ColorMode::Always => true,
            ColorMode::Never => false,
            ColorMode::Auto => std::io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none(),
        };
        Self { color }
    }

    pub fn wrap(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
}

pub fn print_search(
    res: &SearchResponse,
    info: &CoreInfo,
    styler: &Styler,
    quiet: bool,
) -> Result<(), CliError> {
    let rows: Vec<[String; 5]> = res
        .hits
        .iter()
        .map(|h| {
            [
                display_lemma(&h.lemma, &h.label),
                h.entry_id.clone(),
                human_pos_gender_class(h.pos, h.gender, h.class.as_deref()),
                h.gloss_preview.clone(),
                label_word(&h.label).to_owned(),
            ]
        })
        .collect();
    print_aligned_rows_styled(&rows, styler)?;

    let attr = if info.attribution.is_empty() {
        String::new()
    } else {
        format!("Data: {}", info.attribution.join("; "))
    };
    if quiet {
        if !res.hits.is_empty() && !attr.is_empty() {
            write_stdout_line(&attr)?;
        }
    } else {
        let noun = if res.hits.len() == 1 {
            "result"
        } else {
            "results"
        };
        let trunc = if res.truncated { " (truncated)" } else { "" };
        if attr.is_empty() {
            write_stdout_line(&format!("{} {noun}{trunc}.", res.hits.len()))?;
        } else {
            write_stdout_line(&format!("{} {noun}{trunc}. {attr}", res.hits.len()))?;
        }
    }
    Ok(())
}

pub fn print_entry(res: &EntryResponse, styler: &Styler, quiet: bool) -> Result<(), CliError> {
    match res {
        EntryResponse::Found(d) => print_entry_detail(d, styler),
        EntryResponse::Ambiguous(choices) => {
            if !quiet {
                write_stdout_line(
                    &styler.wrap("1", &format!("Multiple entries match ({}):", choices.len())),
                )?;
            }
            let rows: Vec<[String; 5]> = choices
                .iter()
                .map(|c| {
                    [
                        display_lemma(&c.lemma, &c.label),
                        c.id.clone(),
                        human_pos_gender_class(c.pos, c.gender, c.class.as_deref()),
                        c.gloss_preview.clone(),
                        label_word(&c.label).to_owned(),
                    ]
                })
                .collect();
            print_aligned_rows(&rows)
        }
    }
}

fn print_entry_detail(d: &EntryDetail, styler: &Styler) -> Result<(), CliError> {
    let head = display_lemma(&d.lemma, &d.label);
    let desc = human_pos_gender_class(d.pos, d.gender, d.class.as_deref());
    write_stdout_line(&format!(
        "{} ({})  {desc}  {}",
        styler.wrap("1", &head),
        d.id,
        label_note(&d.label)
    ))?;
    if let Some(runes) = &d.runes {
        write_stdout_line(&format!(
            "Runes: {} ({})",
            runes.text, runes.transliteration
        ))?;
    }
    for (idx, sense) in d.senses.iter().enumerate() {
        let glosses: Vec<&str> = sense.glosses.iter().map(|g| g.text.as_str()).collect();
        if !glosses.is_empty() {
            write_stdout_line(&format!("{}. {}", idx + 1, glosses.join("; ")))?;
        }
    }
    if let Some(text) = &d.etymology.text {
        write_stdout_line(&format!("Etymology: {text}"))?;
    }
    if !d.etymology.links.is_empty() {
        let links: Vec<String> = d.etymology.links.iter().map(format_etym_link).collect();
        write_stdout_line(&format!("Links: {}", links.join(", ")))?;
    }
    if !d.etymology.descendants.is_empty() {
        let desc_list: Vec<String> = d
            .etymology
            .descendants
            .iter()
            .map(|x| format!("{}: {}", x.lang, x.term))
            .collect();
        write_stdout_line(&format!("Descendants: {}", desc_list.join(", ")))?;
    }
    if !d.sources.is_empty() {
        let sources: Vec<String> = d.sources.iter().map(format_source).collect();
        let rev = match d.review.status {
            ReviewStatus::Imported => "imported",
            ReviewStatus::Reviewed => "reviewed",
            ReviewStatus::Verified => "verified",
        };
        write_stdout_line(&format!("Sources: {} ({rev})", sources.join("; ")))?;
    }
    Ok(())
}

pub fn print_paradigm(p: &ParadigmResponse, styler: &Styler, quiet: bool) -> Result<(), CliError> {
    for line in format_paradigm_lines(p, styler, quiet) {
        write_stdout_line(&line)?;
    }
    Ok(())
}

pub(crate) fn format_paradigm_lines(
    p: &ParadigmResponse,
    styler: &Styler,
    quiet: bool,
) -> Vec<String> {
    format_paradigm_lines_with_leftovers(p, styler, quiet).0
}

fn format_paradigm_lines_with_leftovers(
    p: &ParadigmResponse,
    styler: &Styler,
    quiet: bool,
) -> (Vec<String>, usize) {
    let head = display_lemma(&p.lemma, &p.label);
    let desc = human_pos_gender_class(p.pos, p.gender, p.class.as_deref());
    let mut lines = vec![format!(
        "{} ({})",
        styler.wrap("1", &format!("{head}, {desc}")),
        p.entry_id
    )];
    if p.rows.is_empty() {
        if !quiet {
            lines.push("(no stored forms)".to_owned());
        }
        return (lines, 0);
    }
    lines.push(String::new());
    if let Some((cases, has_dual)) = extract_nominal_grid(p) {
        let mut rows: Vec<Vec<String>> = Vec::with_capacity(cases.len() + 1);
        if has_dual {
            rows.push(vec![
                "".into(),
                "Singular".into(),
                "Dual".into(),
                "Plural".into(),
            ]);
            for row in cases {
                rows.push(row.to_vec());
            }
        } else {
            rows.push(vec!["".into(), "Singular".into(), "Plural".into()]);
            for [c, s, _, pl] in cases {
                rows.push(vec![c, s, pl]);
            }
        }
        lines.extend(format_dynamic_rows_with_gap(&rows, 3, None));
        (lines, 0)
    } else if let Some((verb_lines, leftovers)) = extract_verb_layout(p, styler) {
        lines.extend(verb_lines);
        (lines, leftovers)
    } else if let Some((adj_lines, leftovers)) = extract_adj_layout(p, styler) {
        lines.extend(adj_lines);
        (lines, leftovers)
    } else if let Some((gn_lines, leftovers)) = extract_gender_number_layout(p) {
        lines.extend(gn_lines);
        (lines, leftovers)
    } else if let Some((case_lines, leftovers)) = extract_case_only_layout(p) {
        lines.extend(case_lines);
        (lines, leftovers)
    } else {
        lines.extend(format_slot_list_rows(&p.rows));
        (lines, p.rows.len())
    }
}

pub fn print_analyse(res: &AnalyseResponse, styler: &Styler, quiet: bool) -> Result<(), CliError> {
    if res.analyses.is_empty() {
        if !quiet {
            write_stdout_line(&format!("No analyses found for '{}'.", res.form))?;
        }
        return Ok(());
    }
    let rows: Vec<[String; 4]> = res
        .analyses
        .iter()
        .map(|a| {
            let src = match a.source {
                AnalysisSource::Pack => "from the pack",
                AnalysisSource::Analyser => "from analyser",
                AnalysisSource::Guess => "guess",
            };
            [
                display_lemma(&a.lemma, &a.label),
                a.entry_id.as_deref().unwrap_or("-").to_owned(),
                format!("{} ({})", human_slot(&a.slot), a.slot),
                src.to_owned(),
            ]
        })
        .collect();
    print_aligned_rows_styled(&rows, styler)
}

pub fn print_alliterate(
    res: &AlliterateResponse,
    info: &CoreInfo,
    styler: &Styler,
    quiet: bool,
) -> Result<(), CliError> {
    let word_disp = match &res.skipped_prefix {
        Some(p) => format!("{p}-{}", res.stressed),
        None => res.stressed.clone(),
    };
    let stave_str = match &res.stave {
        StaveInfo::Consonant(c) | StaveInfo::Vowel(c) => c.as_str(),
    };
    write_stdout_line(&styler.wrap("1", &format!("Stave {stave_str}- ({word_disp})")))?;
    print_prosody_hits(
        &res.hits,
        res.total,
        res.truncated,
        res.same_root_hidden,
        info,
        styler,
        quiet,
    )
}

pub fn print_rhyme(
    res: &RhymeResponse,
    info: &CoreInfo,
    styler: &Styler,
    quiet: bool,
) -> Result<(), CliError> {
    let mode = match res.kind {
        RhymeKindInfo::Full => "aðalhending",
        RhymeKindInfo::Half => "skothending",
    };
    let loose_suffix = if res.loose { ", loose" } else { "" };
    let rime_str = match res.kind {
        RhymeKindInfo::Full => format!("-{}{}-", res.rime.nucleus, res.rime.coda),
        RhymeKindInfo::Half if res.rime.coda.is_empty() => "(no coda)".to_owned(),
        RhymeKindInfo::Half => format!("-{}-", res.rime.coda),
    };
    write_stdout_line(&styler.wrap("1", &format!("Rhyme {rime_str} ({mode}{loose_suffix})")))?;
    print_prosody_hits(
        &res.hits,
        res.total,
        res.truncated,
        res.same_root_hidden,
        info,
        styler,
        quiet,
    )
}

fn print_prosody_hits(
    hits: &[ProsodyHit],
    total: usize,
    truncated: bool,
    same_root_hidden: usize,
    info: &CoreInfo,
    styler: &Styler,
    quiet: bool,
) -> Result<(), CliError> {
    let base_rows: Vec<[String; 5]> = hits
        .iter()
        .map(|h| {
            [
                display_lemma(&h.lemma, &h.label),
                h.entry_id.clone(),
                human_pos_gender_class(h.pos, h.gender, h.class.as_deref()),
                h.gloss_preview.clone(),
                label_word(&h.label).to_owned(),
            ]
        })
        .collect();
    if !base_rows.is_empty() {
        let mut widths = [0usize; 5];
        for row in &base_rows {
            for (i, cell) in row.iter().enumerate() {
                widths[i] = widths[i].max(display_width(cell));
            }
        }
        for (row, hit) in base_rows.iter().zip(hits.iter()) {
            let mut line = String::new();
            for (i, cell) in row.iter().enumerate() {
                if i > 0 {
                    line.push_str("   ");
                }
                let formatted = if i < 4 || hit.skipped_prefix.is_some() {
                    pad_display(cell, widths[i])
                } else {
                    cell.clone()
                };
                if i == 0 {
                    line.push_str(&styler.wrap("1", &formatted));
                } else {
                    line.push_str(&formatted);
                }
            }
            if let Some(p) = &hit.skipped_prefix {
                line.push_str(&format!("   {p}- skipped"));
            }
            write_stdout_line(&line)?;
        }
    }

    let attr = if info.attribution.is_empty() {
        String::new()
    } else {
        format!("Data: {}", info.attribution.join("; "))
    };
    if quiet {
        if !hits.is_empty() && !attr.is_empty() {
            write_stdout_line(&attr)?;
        }
    } else {
        let noun = if hits.len() == 1 { "result" } else { "results" };
        let count_part = match (truncated, same_root_hidden) {
            (false, 0) => format!("{} {noun}.", hits.len()),
            (false, hidden) => format!(
                "{} {noun} ({hidden} same-root hidden, --same-root to show).",
                hits.len()
            ),
            (true, 0) => format!("{} {noun} ({} of {}).", hits.len(), hits.len(), total),
            (true, hidden) => format!(
                "{} {noun} ({} of {}; {hidden} same-root hidden, --same-root to show).",
                hits.len(),
                hits.len(),
                total
            ),
        };
        if attr.is_empty() {
            write_stdout_line(&count_part)?;
        } else {
            write_stdout_line(&format!("{count_part} {attr}"))?;
        }
    }
    Ok(())
}

pub fn print_write(
    res: &WriteResponse,
    core: &Core,
    styler: &Styler,
    quiet: bool,
) -> Result<(), CliError> {
    let head = if let Some(id) = &res.entry_id {
        format!("{} ({id})", styler.wrap("1", &res.text))
    } else {
        styler.wrap("1", &res.text)
    };
    write_stdout_line(&format!(
        "{head}   {}   {}",
        res.transliteration,
        label_note(&res.label)
    ))?;
    if !quiet {
        for w in &res.warnings {
            write_stdout_line(&format!("Warning: {}", w.message))?;
        }
    }
    if !res.trace.is_empty() {
        write_stdout_line("")?;
        write_stdout_line(&styler.wrap("1", "Trace"))?;
        let orig_text = res
            .trace
            .iter()
            .find(|t| t.stage == TraceStage::Segment)
            .map(|t| t.before.as_str());
        let mut trace_rows: Vec<[String; 2]> = Vec::new();
        for t in &res.trace {
            if t.rule.ends_with(".letters") {
                continue;
            }
            if t.stage == TraceStage::Segment {
                trace_rows.push([format!("  {}", t.after), t.note.clone()]);
            } else {
                trace_rows.push([format!("  {}", t.rule), format_trace_note(t, orig_text)]);
            }
        }
        let letters: Vec<String> = res
            .glyphs
            .iter()
            .filter_map(|g| g.char.map(|c| c.to_string()))
            .collect();
        if !letters.is_empty() {
            trace_rows.push([format!("  {}", letters.join(" ")), "letters".to_owned()]);
        }
        print_aligned_rows(&trace_rows)?;
    }
    if !res.alternatives.is_empty() {
        write_stdout_line("")?;
        let heading = if res.alternatives.len() == 1 {
            "Alternative"
        } else {
            "Alternatives"
        };
        write_stdout_line(&styler.wrap("1", heading))?;
        let alt_rows: Vec<[String; 3]> = res
            .alternatives
            .iter()
            .map(|a| {
                let toggled: Vec<String> = a.toggled.iter().map(format_toggle).collect();
                [
                    format!("  {}", a.text),
                    a.transliteration.clone(),
                    toggled.join(", "),
                ]
            })
            .collect();
        print_aligned_rows(&alt_rows)?;
    }
    if !quiet {
        write_stdout_line("")?;
        let pver = &res.pairing.phonology.version;
        let over = &res.pairing.orthography.version;
        let tver = &res.pairing.transliteration.version;
        let versions = if pver == over && over == tver {
            format!("profiles {pver}")
        } else {
            format!("profiles {pver}/{over}/{tver}")
        };
        write_stdout_line(&format!(
            "Basis: {}. Pairing {}, {versions}.",
            format_basis_summary(res, core),
            res.pairing.id
        ))?;
    }
    Ok(())
}

pub fn print_read(
    res: &ReadResponse,
    core: &Core,
    show_all: bool,
    styler: &Styler,
    quiet: bool,
) -> Result<(), CliError> {
    write_stdout_line(&styler.wrap("1", &res.transliteration))?;
    if !quiet {
        for w in &res.warnings {
            write_stdout_line(&format!("Warning: {}", w.message))?;
        }
    }
    let multi = res.words.len() > 1;
    for word in &res.words {
        if multi {
            write_stdout_line(&format!("{} ({}):", word.runes, word.transliteration))?;
        }
        let has_known = word
            .candidates
            .iter()
            .any(|c| c.source != CandidateSourceKind::Unknown);
        let visible: Vec<&ReadCandidate> = if show_all || !has_known {
            word.candidates.iter().collect()
        } else {
            word.candidates
                .iter()
                .filter(|c| c.source != CandidateSourceKind::Unknown)
                .collect()
        };
        let hidden = word.candidates.len().saturating_sub(visible.len());
        let rows: Vec<[String; 4]> = visible
            .into_iter()
            .map(|c| {
                let src = match c.source {
                    CandidateSourceKind::RuneKeyInscription => "inscription",
                    CandidateSourceKind::RuneKeyLemma | CandidateSourceKind::RuneKeyForm => {
                        "rune key"
                    }
                    CandidateSourceKind::Known => "known form",
                    CandidateSourceKind::Unknown => "unknown",
                };
                [
                    format!("  {}", display_lemma(&c.text, &c.label)),
                    c.entry_id.as_deref().unwrap_or("-").to_owned(),
                    format_read_detail(core, c),
                    src.to_owned(),
                ]
            })
            .collect();
        print_aligned_rows(&rows)?;
        if !quiet {
            if hidden > 0 {
                write_stdout_line(&format!(
                    "  ({hidden} unverified expansions hidden; pass --all to show)"
                ))?;
            } else if word.truncated {
                write_stdout_line("  (candidates truncated)")?;
            }
        }
    }
    Ok(())
}

pub fn print_translit(res: &TranslitResponse) -> Result<(), CliError> {
    write_stdout_line(&res.output)
}

pub fn print_scripts(scripts: &[ScriptSummary], styler: &Styler) -> Result<(), CliError> {
    let rows: Vec<[String; 4]> = scripts
        .iter()
        .map(|s| {
            let mut chars = s
                .letters
                .iter()
                .filter_map(|l| l.char.as_deref().and_then(|c| c.chars().next()));
            let range = if let Some(first) = chars.next() {
                let (mut lo, mut hi) = (first as u32, first as u32);
                for ch in chars {
                    lo = lo.min(ch as u32);
                    hi = hi.max(ch as u32);
                }
                format!("U+{lo:04X}..U+{hi:04X}")
            } else {
                "-".to_owned()
            };
            let orders: String = s.row_orders.keys().cloned().collect::<Vec<_>>().join(", ");
            [
                s.id.clone(),
                s.name.clone(),
                format!("{} letters ({range})", s.letters.len()),
                format!(
                    "rule pack {}{}",
                    s.rule_pack_version,
                    if orders.is_empty() {
                        String::new()
                    } else {
                        format!("; rows: {orders}")
                    }
                ),
            ]
        })
        .collect();
    print_aligned_rows_styled(&rows, styler)
}

pub fn print_profiles(res: &ProfilesResponse, styler: &Styler) -> Result<(), CliError> {
    write_stdout_line(&format!("Rule pack: {}", res.rule_pack_version))?;
    if !res.pairings.is_empty() {
        write_stdout_line("")?;
        write_stdout_line(&styler.wrap("1", "Pairings"))?;
        let rows: Vec<[String; 4]> = res
            .pairings
            .iter()
            .map(|p| {
                let dir = match p.default_direction {
                    Direction::Ltr => "ltr",
                    Direction::Rtl => "rtl",
                    Direction::Boustrophedon => "boustrophedon",
                };
                let sep = match p.default_separator {
                    Separator::None => "none",
                    Separator::Space => "space",
                    Separator::SingleDot => "dot",
                    Separator::DoubleDot => "double",
                    Separator::Cross => "cross",
                };
                let basis = match p.basis.kind {
                    BasisKind::Convention => "convention",
                    BasisKind::Inscriptions => "inscriptions",
                };
                [
                    format!("  {}", p.id),
                    format!(
                        "phon={}, orth={}, translit={}",
                        p.phonology.id, p.orthography.id, p.transliteration.id
                    ),
                    format!("dir={dir}, sep={sep}"),
                    format!("basis={basis} ({})", p.basis.text_id),
                ]
            })
            .collect();
        print_aligned_rows(&rows)?;
    }
    print_profile_group("Phonology profiles", &res.phonology, styler)?;
    print_profile_group("Orthography profiles", &res.orthography, styler)?;
    print_profile_group("Transliteration profiles", &res.transliteration, styler)?;
    Ok(())
}

fn print_profile_group(
    title: &str,
    items: &[ProfileSummary],
    styler: &Styler,
) -> Result<(), CliError> {
    if items.is_empty() {
        return Ok(());
    }
    write_stdout_line("")?;
    write_stdout_line(&styler.wrap("1", title))?;
    let rows: Vec<[String; 4]> = items
        .iter()
        .map(|p| {
            [
                format!("  {}", p.id),
                p.version.clone(),
                p.target.clone(),
                if p.sources.is_empty() {
                    "-".to_owned()
                } else {
                    p.sources.join(", ")
                },
            ]
        })
        .collect();
    print_aligned_rows(&rows)
}

pub fn print_info(info: &CoreInfo, styler: &Styler) -> Result<(), CliError> {
    write_stdout_line(&format!(
        "{} {} (alphabet {}, morphology {}, lexicon {})",
        styler.wrap("1", "wurda"),
        info.sdk_version,
        info.alphabet_version,
        info.morphology_version,
        info.lexicon_version
    ))?;
    write_stdout_line(&format!(
        "Rule/table packs: alphabet rules {}, morphology tables {}",
        info.alphabet_rule_pack_version, info.morphology_table_pack_version
    ))?;
    if info.packs.is_empty() {
        write_stdout_line("Packs: (none loaded)")?;
    } else {
        write_stdout_line(&styler.wrap("1", "Packs"))?;
        let rows: Vec<[String; 4]> = info
            .packs
            .iter()
            .map(|p| {
                [
                    format!("  {}", p.data_version),
                    p.languages.join(","),
                    format!(
                        "{} entries, {} senses, {} forms",
                        p.counts.entries, p.counts.senses, p.counts.forms
                    ),
                    p.licence.clone(),
                ]
            })
            .collect();
        print_aligned_rows(&rows)?;
    }
    if !info.licences.is_empty() {
        write_stdout_line(&format!("Licences: {}", info.licences.join("; ")))?;
    }
    if !info.attribution.is_empty() {
        write_stdout_line(&format!("Attribution: {}", info.attribution.join("; ")))?;
    }
    Ok(())
}

fn format_trace_note(t: &TraceStepInfo, orig_text: Option<&str>) -> String {
    let note = t.note.trim_end_matches('.');
    if t.after.is_empty() {
        let next_ch = orig_text
            .and_then(|s| s.get(t.span.end..))
            .and_then(|rest| rest.chars().next());
        if note.to_ascii_lowercase().contains("not written")
            && let Some(next) = next_ch
        {
            return format!("{} before {next} is not written", t.before);
        }
        return format!("{} omitted ({note})", t.before);
    }
    if note.contains(&t.before) {
        note.to_owned()
    } else {
        format!("{} -> {} ({note})", t.before, t.after)
    }
}

fn format_toggle(t: &RuleToggleInfo) -> String {
    if t.rule == "eld.nasal-stop-written" && t.active {
        return format!("with the nasal written ({})", t.rule);
    }
    let base = t
        .rule
        .split('.')
        .next_back()
        .unwrap_or(&t.rule)
        .replace('-', " ");
    let prefix = if t.active { "with" } else { "without" };
    format!("{prefix} {base} ({})", t.rule)
}

fn format_basis_summary(res: &WriteResponse, core: &Core) -> String {
    let (lang_code, script_code) = res
        .pairing
        .id
        .split_once('.')
        .unwrap_or((&res.pairing.id, ""));
    let lang_name = match lang_code {
        "gem-pro" => "Proto-Germanic",
        other => other,
    };
    let scripts = core.scripts();
    let script_name = scripts
        .iter()
        .find(|s| s.id == script_code)
        .map(|s| s.name.as_str())
        .unwrap_or(script_code);
    let kind_phrase = match res.basis.kind {
        BasisKind::Convention => "a convention",
        BasisKind::Inscriptions => "inscriptions",
    };
    if let Some(after_from) = res.basis.text.find("from the ")
        && let Some(rel_end) = res.basis.text[after_from..].find("century")
    {
        let raw_period =
            &res.basis.text[after_from + "from the ".len()..after_from + rel_end + "century".len()];
        let period = raw_period.replace("to the ", "to ");
        return format!(
            "{lang_name} in {script_name}, {kind_phrase} based on inscriptions of the {period}"
        );
    }
    let first_sentence = res
        .basis
        .text
        .split('.')
        .next()
        .unwrap_or(&res.basis.text)
        .trim();
    format!("{lang_name} in {script_name} ({kind_phrase}): {first_sentence}")
}

fn format_read_detail(core: &Core, candidate: &ReadCandidate) -> String {
    if let Some(raw) = candidate.detail.as_deref().filter(|s| !s.is_empty())
        && raw.contains('=')
    {
        return format_ud_slots(raw);
    }
    if let Some(entry_id) = candidate.entry_id.as_deref()
        && let Ok(paradigm) = core.paradigm(entry_id)
    {
        let target = candidate.text.trim_start_matches('*');
        let matched: Vec<String> = paradigm
            .rows
            .iter()
            .filter(|row| {
                row.forms
                    .iter()
                    .any(|f| f.form.trim_start_matches('*') == target)
            })
            .map(|row| human_slot(&row.slot))
            .collect();
        if !matched.is_empty() {
            return matched.join(", ");
        }
    }
    candidate
        .detail
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("-")
        .to_owned()
}

fn format_ud_slots(raw: &str) -> String {
    raw.split(", ")
        .map(|part| {
            if part.contains('=') {
                human_slot(part)
            } else {
                part.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

type NominalRow = [String; 4];

fn extract_nominal_grid(p: &ParadigmResponse) -> Option<(Vec<NominalRow>, bool)> {
    let mut order = Vec::new();
    let mut grid: BTreeMap<String, [String; 3]> = BTreeMap::new();
    let mut has_dual = false;
    for row in &p.rows {
        let (mut case, mut num) = (None, None);
        for part in row.slot.split('|') {
            match part.split_once('=')? {
                ("Case", v) => case = Some(human_case(v)),
                ("Number", v) => num = Some(v),
                _ => return None,
            }
        }
        let (Some(c), Some(n)) = (case, num) else {
            return None;
        };
        let col = match n {
            "Sing" => 0,
            "Dual" => {
                has_dual = true;
                1
            }
            "Plur" => 2,
            _ => return None,
        };
        if !grid.contains_key(&c) {
            order.push(c.clone());
        }
        let forms: Vec<&str> = row.forms.iter().map(|f| f.form.as_str()).collect();
        grid.entry(c).or_default()[col] = forms.join(", ");
    }
    (!order.is_empty()).then(|| {
        let rows = order
            .into_iter()
            .filter_map(|c| {
                grid.remove(&c)
                    .map(|[s, d, pl]| [c, dash(s), dash(d), dash(pl)])
            })
            .collect();
        (rows, has_dual)
    })
}

const EMPTY_CELL: &str = "\u{2013}";

const VERB_PERSON_ROWS: &[(&str, &str, &str)] = &[
    ("1st sg", "1", "Sing"),
    ("2nd sg", "2", "Sing"),
    ("3rd sg", "3", "Sing"),
    ("1st du", "1", "Dual"),
    ("2nd du", "2", "Dual"),
    ("1st pl", "1", "Plur"),
    ("2nd pl", "2", "Plur"),
    ("3rd pl", "3", "Plur"),
];

const ADJ_CASE_ROWS: &[(&str, &str, &str)] = &[
    ("Nominative sg", "Nom", "Sing"),
    ("Accusative sg", "Acc", "Sing"),
    ("Genitive sg", "Gen", "Sing"),
    ("Dative sg", "Dat", "Sing"),
    ("Instrumental sg", "Ins", "Sing"),
    ("Nominative pl", "Nom", "Plur"),
    ("Accusative pl", "Acc", "Plur"),
    ("Genitive pl", "Gen", "Plur"),
    ("Dative pl", "Dat", "Plur"),
    ("Instrumental pl", "Ins", "Plur"),
];

fn parse_ud_pairs(slot: &str) -> Option<Vec<(&str, &str)>> {
    let mut pairs = Vec::new();
    for part in slot.split('|') {
        let (k, v) = part.split_once('=')?;
        if k.is_empty() || v.is_empty() {
            return None;
        }
        pairs.push((k, v));
    }
    (!pairs.is_empty()).then_some(pairs)
}

fn ud_get<'a>(pairs: &[(&'a str, &'a str)], key: &str) -> Option<&'a str> {
    let mut found = None;
    for &(k, v) in pairs {
        if k == key {
            if found.is_some() {
                return None;
            }
            found = Some(v);
        }
    }
    found
}

fn extract_verb_layout(p: &ParadigmResponse, styler: &Styler) -> Option<(Vec<String>, usize)> {
    let mut used = vec![false; p.rows.len()];
    let mut matched_any = false;

    let mut non_finite: [Vec<&str>; 3] = Default::default();
    // Block 0: Present active (Ind, Sub, Imp)
    // Block 1: Past active (Ind, Sub)
    // Block 2: Present passive (Ind, Sub)
    let mut pres_act: [[Vec<&str>; 3]; 8] = Default::default();
    let mut past_act: [[Vec<&str>; 2]; 8] = Default::default();
    let mut pres_pass: [[Vec<&str>; 2]; 8] = Default::default();

    for (idx, row) in p.rows.iter().enumerate() {
        let Some(pairs) = parse_ud_pairs(&row.slot) else {
            continue;
        };
        let forms = row.forms.iter().map(|f| f.form.as_str());
        if pairs.len() == 1 && ud_get(&pairs, "VerbForm") == Some("Inf") {
            non_finite[0].extend(forms);
            used[idx] = true;
            matched_any = true;
            continue;
        }
        if pairs.len() == 2 && ud_get(&pairs, "VerbForm") == Some("Part") {
            match ud_get(&pairs, "Tense") {
                Some("Pres") => {
                    non_finite[1].extend(forms);
                    used[idx] = true;
                    matched_any = true;
                    continue;
                }
                Some("Past") => {
                    non_finite[2].extend(forms);
                    used[idx] = true;
                    matched_any = true;
                    continue;
                }
                _ => {}
            }
        }
        if pairs.len() == 6 && ud_get(&pairs, "VerbForm") == Some("Fin") {
            let (Some(tense), Some(voice), Some(mood), Some(person), Some(num)) = (
                ud_get(&pairs, "Tense"),
                ud_get(&pairs, "Voice"),
                ud_get(&pairs, "Mood"),
                ud_get(&pairs, "Person"),
                ud_get(&pairs, "Number"),
            ) else {
                continue;
            };
            let Some(row_idx) = VERB_PERSON_ROWS
                .iter()
                .position(|&(_, p_val, n_val)| p_val == person && n_val == num)
            else {
                continue;
            };
            match (tense, voice, mood) {
                ("Pres", "Act", "Ind") => pres_act[row_idx][0].extend(forms),
                ("Pres", "Act", "Sub") => pres_act[row_idx][1].extend(forms),
                ("Pres", "Act", "Imp") => pres_act[row_idx][2].extend(forms),
                ("Past", "Act", "Ind") => past_act[row_idx][0].extend(forms),
                ("Past", "Act", "Sub") => past_act[row_idx][1].extend(forms),
                ("Pres", "Pass", "Ind") => pres_pass[row_idx][0].extend(forms),
                ("Pres", "Pass", "Sub") => pres_pass[row_idx][1].extend(forms),
                _ => continue,
            }
            used[idx] = true;
            matched_any = true;
        }
    }

    if !matched_any {
        return None;
    }

    let mut sections: Vec<Vec<String>> = Vec::new();
    let nf_labels = ["Infinitive", "Present participle", "Past participle"];
    let nf_parts: Vec<String> = nf_labels
        .iter()
        .zip(non_finite.iter())
        .filter(|(_, forms)| !forms.is_empty())
        .map(|(label, forms)| format!("{label} {}", forms.join(", ")))
        .collect();
    if !nf_parts.is_empty() {
        sections.push(vec![nf_parts.join("   ")]);
    }

    let pres_act_rows: Vec<(&str, Vec<String>)> = VERB_PERSON_ROWS
        .iter()
        .zip(pres_act.iter())
        .filter(|(_, cells)| cells.iter().any(|c| !c.is_empty()))
        .map(|(&(label, _, _), cells)| (label, cells.iter().map(|c| join_cell(c)).collect()))
        .collect();
    if !pres_act_rows.is_empty() {
        sections.push(format_paradigm_block(
            "Present active",
            &["Indicative", "Subjunctive", "Imperative"],
            &pres_act_rows,
            styler,
        ));
    }

    let past_act_rows: Vec<(&str, Vec<String>)> = VERB_PERSON_ROWS
        .iter()
        .zip(past_act.iter())
        .filter(|(_, cells)| cells.iter().any(|c| !c.is_empty()))
        .map(|(&(label, _, _), cells)| (label, cells.iter().map(|c| join_cell(c)).collect()))
        .collect();
    if !past_act_rows.is_empty() {
        sections.push(format_paradigm_block(
            "Past active",
            &["Indicative", "Subjunctive"],
            &past_act_rows,
            styler,
        ));
    }

    let pres_pass_rows: Vec<(&str, Vec<String>)> = VERB_PERSON_ROWS
        .iter()
        .zip(pres_pass.iter())
        .filter(|(_, cells)| cells.iter().any(|c| !c.is_empty()))
        .map(|(&(label, _, _), cells)| (label, cells.iter().map(|c| join_cell(c)).collect()))
        .collect();
    if !pres_pass_rows.is_empty() {
        sections.push(format_paradigm_block(
            "Present passive",
            &["Indicative", "Subjunctive"],
            &pres_pass_rows,
            styler,
        ));
    }

    let leftover: Vec<_> = p
        .rows
        .iter()
        .enumerate()
        .filter(|(idx, _)| !used[*idx])
        .map(|(_, row)| row)
        .collect();
    let leftover_count = leftover.len();
    if !leftover.is_empty() {
        sections.push(format_slot_list_row_refs(&leftover));
    }

    Some((join_sections(sections), leftover_count))
}

fn extract_adj_layout(p: &ParadigmResponse, styler: &Styler) -> Option<(Vec<String>, usize)> {
    let mut used = vec![false; p.rows.len()];
    let mut matched_any = false;

    let mut degrees: [Vec<&str>; 2] = Default::default();
    let mut strong: [[Vec<&str>; 3]; 10] = Default::default();
    let mut weak: [[Vec<&str>; 3]; 10] = Default::default();

    for (idx, row) in p.rows.iter().enumerate() {
        let Some(pairs) = parse_ud_pairs(&row.slot) else {
            continue;
        };
        let forms = row.forms.iter().map(|f| f.form.as_str());
        if pairs.len() == 1 {
            match ud_get(&pairs, "Degree") {
                Some("Cmp") => {
                    degrees[0].extend(forms);
                    used[idx] = true;
                    matched_any = true;
                    continue;
                }
                Some("Sup") => {
                    degrees[1].extend(forms);
                    used[idx] = true;
                    matched_any = true;
                    continue;
                }
                _ => {}
            }
        }
        if pairs.len() == 4 {
            let (Some(case), Some(gender), Some(num), Some(strength)) = (
                ud_get(&pairs, "Case"),
                ud_get(&pairs, "Gender"),
                ud_get(&pairs, "Number"),
                ud_get(&pairs, "Strength"),
            ) else {
                continue;
            };
            let Some(row_idx) = ADJ_CASE_ROWS
                .iter()
                .position(|&(_, c_val, n_val)| c_val == case && n_val == num)
            else {
                continue;
            };
            let col_idx = match gender {
                "Masc" => 0,
                "Fem" => 1,
                "Neut" => 2,
                _ => continue,
            };
            match strength {
                "Strong" => strong[row_idx][col_idx].extend(forms),
                "Weak" => weak[row_idx][col_idx].extend(forms),
                _ => continue,
            }
            used[idx] = true;
            matched_any = true;
        }
    }

    if !matched_any {
        return None;
    }

    let mut sections: Vec<Vec<String>> = Vec::new();
    let deg_labels = ["Comparative", "Superlative"];
    let deg_parts: Vec<String> = deg_labels
        .iter()
        .zip(degrees.iter())
        .filter(|(_, forms)| !forms.is_empty())
        .map(|(label, forms)| format!("{label} {}", forms.join(", ")))
        .collect();
    if !deg_parts.is_empty() {
        sections.push(vec![deg_parts.join("   ")]);
    }

    for (title, table) in [("Strong", &strong), ("Weak", &weak)] {
        let rows: Vec<(&str, Vec<String>)> = ADJ_CASE_ROWS
            .iter()
            .zip(table.iter())
            .filter(|(_, cells)| cells.iter().any(|c| !c.is_empty()))
            .map(|(&(label, _, _), cells)| (label, cells.iter().map(|c| join_cell(c)).collect()))
            .collect();
        if !rows.is_empty() {
            sections.push(format_paradigm_block(
                title,
                &["Masculine", "Feminine", "Neuter"],
                &rows,
                styler,
            ));
        }
    }

    let leftover: Vec<_> = p
        .rows
        .iter()
        .enumerate()
        .filter(|(idx, _)| !used[*idx])
        .map(|(_, row)| row)
        .collect();
    let leftover_count = leftover.len();
    if !leftover.is_empty() {
        sections.push(format_slot_list_row_refs(&leftover));
    }

    Some((join_sections(sections), leftover_count))
}

/// Lay out `Case+Gender+Number` rows without `Strength` (e.g. `sa`, `bai`, `hwaz`)
/// as a single Masculine/Feminine/Neuter block without a heading.
fn extract_gender_number_layout(p: &ParadigmResponse) -> Option<(Vec<String>, usize)> {
    let mut used = vec![false; p.rows.len()];
    let mut matched_any = false;
    let mut table: [[Vec<&str>; 3]; 10] = Default::default();

    for (idx, row) in p.rows.iter().enumerate() {
        let Some(pairs) = parse_ud_pairs(&row.slot) else {
            continue;
        };
        if pairs.len() != 3 {
            continue;
        }
        let (Some(case), Some(gender), Some(num)) = (
            ud_get(&pairs, "Case"),
            ud_get(&pairs, "Gender"),
            ud_get(&pairs, "Number"),
        ) else {
            continue;
        };
        let Some(row_idx) = ADJ_CASE_ROWS
            .iter()
            .position(|&(_, c_val, n_val)| c_val == case && n_val == num)
        else {
            continue;
        };
        let col_idx = match gender {
            "Masc" => 0,
            "Fem" => 1,
            "Neut" => 2,
            _ => continue,
        };
        table[row_idx][col_idx].extend(row.forms.iter().map(|f| f.form.as_str()));
        used[idx] = true;
        matched_any = true;
    }

    if !matched_any {
        return None;
    }

    let mut table_rows: Vec<Vec<String>> = vec![vec![
        String::new(),
        "Masculine".to_owned(),
        "Feminine".to_owned(),
        "Neuter".to_owned(),
    ]];
    for (&(label, _, _), cells) in ADJ_CASE_ROWS.iter().zip(table.iter()) {
        if cells.iter().any(|c| !c.is_empty()) {
            let mut r = Vec::with_capacity(4);
            r.push(label.to_owned());
            r.extend(cells.iter().map(|c| join_cell(c)));
            table_rows.push(r);
        }
    }

    let mut sections = vec![format_dynamic_rows_with_gap(&table_rows, 2, None)];
    let leftover: Vec<_> = p
        .rows
        .iter()
        .enumerate()
        .filter(|(idx, _)| !used[*idx])
        .map(|(_, row)| row)
        .collect();
    let leftover_count = leftover.len();
    if !leftover.is_empty() {
        sections.push(format_slot_list_row_refs(&leftover));
    }
    Some((join_sections(sections), leftover_count))
}

/// Lay out `Case`-only rows (e.g. reflexive `se-`) as a two-column case and form table.
fn extract_case_only_layout(p: &ParadigmResponse) -> Option<(Vec<String>, usize)> {
    const CASE_ORDER: &[&str] = &["Nom", "Voc", "Acc", "Gen", "Dat", "Ins"];
    let mut used = vec![false; p.rows.len()];
    let mut matched_any = false;
    let mut cells: [Vec<&str>; 6] = Default::default();

    for (idx, row) in p.rows.iter().enumerate() {
        let Some(pairs) = parse_ud_pairs(&row.slot) else {
            continue;
        };
        if pairs.len() != 1 {
            continue;
        }
        let Some(case) = ud_get(&pairs, "Case") else {
            continue;
        };
        let Some(case_idx) = CASE_ORDER.iter().position(|&c| c == case) else {
            continue;
        };
        cells[case_idx].extend(row.forms.iter().map(|f| f.form.as_str()));
        used[idx] = true;
        matched_any = true;
    }

    if !matched_any {
        return None;
    }

    let mut table_rows: Vec<Vec<String>> = vec![vec![String::new(), "Form".to_owned()]];
    for (&case_code, forms) in CASE_ORDER.iter().zip(cells.iter()) {
        if !forms.is_empty() {
            table_rows.push(vec![human_case(case_code), forms.join(", ")]);
        }
    }

    let mut sections = vec![format_dynamic_rows_with_gap(&table_rows, 2, None)];
    let leftover: Vec<_> = p
        .rows
        .iter()
        .enumerate()
        .filter(|(idx, _)| !used[*idx])
        .map(|(_, row)| row)
        .collect();
    let leftover_count = leftover.len();
    if !leftover.is_empty() {
        sections.push(format_slot_list_row_refs(&leftover));
    }
    Some((join_sections(sections), leftover_count))
}

fn format_paradigm_block(
    title: &str,
    headers: &[&str],
    body: &[(&str, Vec<String>)],
    styler: &Styler,
) -> Vec<String> {
    let mut table_rows: Vec<Vec<String>> = Vec::with_capacity(body.len() + 1);
    let mut header_row = Vec::with_capacity(headers.len() + 1);
    header_row.push(String::new());
    header_row.extend(headers.iter().map(|h| (*h).to_owned()));
    table_rows.push(header_row);
    for (label, cells) in body {
        let mut r = Vec::with_capacity(cells.len() + 1);
        r.push((*label).to_owned());
        r.extend(cells.iter().cloned());
        table_rows.push(r);
    }
    let mut out = Vec::with_capacity(table_rows.len() + 1);
    out.push(styler.wrap("1", title));
    out.extend(format_dynamic_rows_with_gap(&table_rows, 2, None));
    out
}

fn join_cell(forms: &[&str]) -> String {
    if forms.is_empty() {
        EMPTY_CELL.to_owned()
    } else {
        forms.join(", ")
    }
}

fn join_sections(sections: Vec<Vec<String>>) -> Vec<String> {
    let mut out = Vec::new();
    for (idx, sec) in sections.into_iter().enumerate() {
        if idx > 0 {
            out.push(String::new());
        }
        out.extend(sec);
    }
    out
}

fn format_slot_list_rows(rows: &[wurda::ParadigmRow]) -> Vec<String> {
    let refs: Vec<&wurda::ParadigmRow> = rows.iter().collect();
    format_slot_list_row_refs(&refs)
}

fn format_slot_list_row_refs(rows: &[&wurda::ParadigmRow]) -> Vec<String> {
    let dyn_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let forms: Vec<&str> = r.forms.iter().map(|f| f.form.as_str()).collect();
            vec![human_slot(&r.slot), forms.join(", ")]
        })
        .collect();
    format_dynamic_rows_with_gap(&dyn_rows, 3, None)
}

fn dash(s: String) -> String {
    if s.is_empty() { "-".to_owned() } else { s }
}

fn print_aligned_rows<const N: usize>(rows: &[[String; N]]) -> Result<(), CliError> {
    let dyn_rows: Vec<Vec<String>> = rows.iter().map(|r| r.to_vec()).collect();
    print_dynamic_rows(&dyn_rows, None)
}

fn print_aligned_rows_styled<const N: usize>(
    rows: &[[String; N]],
    styler: &Styler,
) -> Result<(), CliError> {
    let dyn_rows: Vec<Vec<String>> = rows.iter().map(|r| r.to_vec()).collect();
    print_dynamic_rows(&dyn_rows, Some(styler))
}

fn print_dynamic_rows(rows: &[Vec<String>], bold_col0: Option<&Styler>) -> Result<(), CliError> {
    for line in format_dynamic_rows_with_gap(rows, 3, bold_col0) {
        write_stdout_line(&line)?;
    }
    Ok(())
}

fn format_dynamic_rows_with_gap(
    rows: &[Vec<String>],
    gap: usize,
    bold_col0: Option<&Styler>,
) -> Vec<String> {
    let Some(cols) = rows.first().map(Vec::len) else {
        return Vec::new();
    };
    let mut widths = vec![0usize; cols];
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(display_width(cell));
        }
    }
    let sep = " ".repeat(gap);
    rows.iter()
        .map(|row| {
            let line: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let padded = if i + 1 == cols {
                        c.clone()
                    } else {
                        pad_display(c, widths[i])
                    };
                    if i == 0
                        && let Some(s) = bold_col0
                    {
                        s.wrap("1", &padded)
                    } else {
                        padded
                    }
                })
                .collect();
            line.join(&sep)
        })
        .collect()
}

pub(crate) fn display_width(s: &str) -> usize {
    s.chars().filter(|&ch| !is_zero_width(ch)).count()
}

fn is_zero_width(ch: char) -> bool {
    matches!(
        ch,
        '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
            | '\u{200B}'..='\u{200D}'
            | '\u{FEFF}'
    )
}

fn pad_display(s: &str, width: usize) -> String {
    let len = display_width(s);
    if len >= width {
        s.to_owned()
    } else {
        format!("{s}{}", " ".repeat(width - len))
    }
}

fn display_lemma(lemma: &str, label: &Label) -> String {
    if label.kind == LabelKind::Reconstructed && !lemma.starts_with('*') {
        format!("*{lemma}")
    } else {
        lemma.to_owned()
    }
}

const fn label_word(label: &Label) -> &'static str {
    match label.kind {
        LabelKind::Attested => "attested",
        LabelKind::Reconstructed => "reconstructed",
    }
}

fn label_note(label: &Label) -> String {
    match (label.kind, &label.checked_against) {
        (LabelKind::Attested, _) => "attested".to_owned(),
        (LabelKind::Reconstructed, None) => "reconstructed, no inscriptions checked yet".to_owned(),
        (LabelKind::Reconstructed, Some(ver)) => format!("reconstructed (checked {ver})"),
    }
}

fn format_source(src: &SourceInfo) -> String {
    match src {
        SourceInfo::Wiktionary {
            page,
            url,
            dump_date,
        } => format!("Wiktionary: {page} ({url}, dump {dump_date})"),
        SourceInfo::Work { work, locator } => format!("{work}, {locator}"),
        SourceInfo::Inscription { inscription } => format!("Inscription: {inscription}"),
    }
}

fn format_etym_link(link: &EtymologyLinkInfo) -> String {
    let rel = match link.relation {
        EtymologyRelation::Inherited => "inherited",
        EtymologyRelation::Derived => "derived",
        EtymologyRelation::Borrowed => "borrowed",
        EtymologyRelation::Cognate => "cognate",
        EtymologyRelation::Uncertain => "uncertain",
    };
    match (&link.term, &link.gloss) {
        (Some(term), _) => format!("{}: {term}", link.lang),
        (None, Some(gloss)) => format!("{} ({rel}, \"{gloss}\")", link.lang),
        (None, None) => format!("{} ({rel})", link.lang),
    }
}

fn human_pos_gender_class(pos: Pos, gender: Option<Gender>, class: Option<&str>) -> String {
    let pos_str = match pos {
        Pos::Noun => "noun",
        Pos::Propn => "proper noun",
        Pos::Verb => "verb",
        Pos::Adj => "adjective",
        Pos::Adv => "adverb",
        Pos::Pron => "pronoun",
        Pos::Det => "determiner",
        Pos::Num => "numeral",
        Pos::Adp => "adposition",
        Pos::Cconj => "conjunction",
        Pos::Part => "particle",
        Pos::Intj => "interjection",
        Pos::X => "other",
    };
    let mut parts = vec![pos_str.to_owned()];
    if let Some(g) = gender {
        parts.push(match g {
            Gender::Masc => "masculine".to_owned(),
            Gender::Fem => "feminine".to_owned(),
            Gender::Neut => "neuter".to_owned(),
        });
    }
    if let Some(cls) = class
        && let Some(readable) = human_class(cls)
    {
        parts.push(readable);
    }
    parts.join(", ")
}

fn human_class(cls: &str) -> Option<String> {
    if let Some(rest) = cls.strip_prefix("noun.") {
        if let Some(sub) = rest.strip_prefix("root.") {
            return Some(format!("root-{sub} stem"));
        }
        if rest == "root" {
            return Some("root stem".to_owned());
        }
        let stem = rest
            .strip_suffix(".m")
            .or_else(|| rest.strip_suffix(".f"))
            .or_else(|| rest.strip_suffix(".n"))
            .unwrap_or(rest);
        return Some(format!("{stem}-stem"));
    }
    if let Some(rest) = cls.strip_prefix("adj.") {
        return Some(format!("{rest}-stem"));
    }
    if let Some(rest) = cls.strip_prefix("verb.") {
        if let Some(num) = rest.strip_prefix("st.") {
            return Some(format!("strong class {num}"));
        }
        if let Some(num) = rest.strip_prefix("st-j.")
            && !num.is_empty()
        {
            return Some(format!("strong class {num}, j-present"));
        }
        if let Some(num) = rest.strip_prefix("wk.") {
            return Some(format!("weak class {num}"));
        }
        return Some(match rest {
            "pp" => "preterite-present".to_owned(),
            "irreg" => "irregular".to_owned(),
            other => other.to_owned(),
        });
    }
    if cls == "pron" {
        return None;
    }
    Some(cls.strip_prefix("pron.").unwrap_or(cls).to_owned())
}

fn human_case(val: &str) -> String {
    match val {
        "Nom" => "Nominative",
        "Voc" => "Vocative",
        "Acc" => "Accusative",
        "Gen" => "Genitive",
        "Dat" => "Dative",
        "Ins" => "Instrumental",
        other => other,
    }
    .to_owned()
}

pub fn human_slot(slot: &str) -> String {
    let table: &[(&str, &str, &str)] = &[
        ("Strength", "Strong", "strong"),
        ("Strength", "Weak", "weak"),
        ("Degree", "Pos", "positive"),
        ("Degree", "Cmp", "comparative"),
        ("Degree", "Sup", "superlative"),
        ("Gender", "Masc", "masculine"),
        ("Gender", "Fem", "feminine"),
        ("Gender", "Neut", "neuter"),
        ("Case", "Nom", "nominative"),
        ("Case", "Voc", "vocative"),
        ("Case", "Acc", "accusative"),
        ("Case", "Gen", "genitive"),
        ("Case", "Dat", "dative"),
        ("Case", "Ins", "instrumental"),
        ("Person", "1", "1st person"),
        ("Person", "2", "2nd person"),
        ("Person", "3", "3rd person"),
        ("Number", "Sing", "singular"),
        ("Number", "Dual", "dual"),
        ("Number", "Plur", "plural"),
        ("Tense", "Pres", "present"),
        ("Tense", "Past", "past"),
        ("Mood", "Ind", "indicative"),
        ("Mood", "Sub", "subjunctive"),
        ("Mood", "Imp", "imperative"),
        ("Voice", "Act", "active"),
        ("Voice", "Pass", "passive"),
        ("VerbForm", "Inf", "infinitive"),
        ("VerbForm", "Part", "participle"),
    ];
    let pairs: Vec<(&str, &str)> = slot.split('|').filter_map(|p| p.split_once('=')).collect();
    if pairs.is_empty() {
        return slot.to_owned();
    }
    let mut words = Vec::new();
    for &(tk, tv, label) in table {
        if pairs.iter().any(|&(k, v)| k == tk && v == tv) {
            words.push(label);
        }
    }
    if words.is_empty() {
        slot.to_owned()
    } else {
        words.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Styler, display_width, format_paradigm_lines, format_paradigm_lines_with_leftovers,
        human_class, human_pos_gender_class, json_path_str,
    };
    use crate::cli::ColorMode;
    use wurda::{FormOrigin, Label, ParadigmForm, ParadigmResponse, ParadigmRow, Pos};

    fn make_form(form: &str) -> ParadigmForm {
        ParadigmForm {
            form: form.to_owned(),
            origin: FormOrigin::Generated,
            rune_keys: vec![],
            label: Label::reconstructed(),
        }
    }

    fn make_row(slot: &str, forms: &[&str]) -> ParadigmRow {
        ParadigmRow {
            slot: slot.to_owned(),
            forms: forms.iter().map(|f| make_form(f)).collect(),
        }
    }

    fn make_paradigm(
        entry_id: &str,
        lemma: &str,
        pos: Pos,
        class: Option<&str>,
        rows: Vec<ParadigmRow>,
    ) -> ParadigmResponse {
        ParadigmResponse {
            entry_id: entry_id.to_owned(),
            language: "gem-pro".to_owned(),
            lemma: lemma.to_owned(),
            pos,
            gender: None,
            class: class.map(str::to_owned),
            rows,
            label: Label::reconstructed(),
        }
    }

    #[test]
    fn json_path_normalizes_backslashes_to_forward_slashes() {
        assert_eq!(
            json_path_str(r"out\build\manifest.json"),
            "out/build/manifest.json"
        );
        assert_eq!(
            json_path_str("out/build/manifest.json"),
            "out/build/manifest.json"
        );
    }

    #[test]
    fn human_class_formats_strong_j_present_verbs() {
        assert_eq!(
            human_class("verb.st-j.5").as_deref(),
            Some("strong class 5, j-present")
        );
        assert_eq!(
            human_class("verb.st-j.6").as_deref(),
            Some("strong class 6, j-present")
        );
        assert_eq!(
            human_class("verb.st-j.7").as_deref(),
            Some("strong class 7, j-present")
        );
        assert_eq!(
            human_pos_gender_class(Pos::Verb, None, Some("verb.st-j.6")),
            "verb, strong class 6, j-present"
        );
    }

    #[test]
    fn display_width_ignores_combining_marks() {
        assert_eq!(display_width("ǫ̂"), 1);
        assert_eq!(display_width("į̄"), 1);
        assert_eq!(display_width("farnōdēdį̄"), 9);
        assert_eq!(display_width("gōdaizǫ̂"), 7);
        assert_eq!(display_width("farnōdēz"), 8);
    }

    #[test]
    fn verb_paradigm_drops_empty_rows_and_blocks_and_preserves_leftovers() {
        let p = make_paradigm(
            "gem-pro/test-1",
            "testaną",
            Pos::Verb,
            Some("verb.st.1"),
            vec![
                make_row("VerbForm=Inf", &["testaną"]),
                make_row(
                    "Mood=Ind|Number=Sing|Person=1|Tense=Pres|VerbForm=Fin|Voice=Act",
                    &["testō"],
                ),
                make_row(
                    "Mood=Imp|Number=Sing|Person=2|Tense=Pres|VerbForm=Fin|Voice=Act",
                    &["test"],
                ),
                make_row(
                    "Mood=Ind|Number=Sing|Person=1|Tense=Past|VerbForm=Fin|Voice=Pass",
                    &["testa-extra"],
                ),
            ],
        );
        let styler = Styler::new(ColorMode::Never);
        let out = format_paradigm_lines(&p, &styler, false).join("\n");
        let expected = concat!(
            "*testaną, verb, strong class 1 (gem-pro/test-1)\n",
            "\n",
            "Infinitive testaną\n",
            "\n",
            "Present active\n",
            "        Indicative  Subjunctive  Imperative\n",
            "1st sg  testō       \u{2013}            \u{2013}\n",
            "2nd sg  \u{2013}           \u{2013}            test\n",
            "\n",
            "1st person singular past indicative passive   testa-extra",
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn adj_paradigm_strong_only_and_leftover() {
        let p = make_paradigm(
            "gem-pro/testadj-1",
            "mīnaz",
            Pos::Adj,
            Some("adj.a"),
            vec![
                make_row(
                    "Case=Nom|Gender=Masc|Number=Sing|Strength=Strong",
                    &["mīnaz"],
                ),
                make_row("Case=Nom|Gender=Fem|Number=Sing|Strength=Strong", &["mīnō"]),
                make_row(
                    "Case=Gen|Gender=Masc|Number=Plur|Strength=Strong",
                    &["mīnaizǫ̂"],
                ),
                make_row("Case=Voc|Gender=Masc|Number=Sing", &["mīna-voc"]),
            ],
        );
        let styler = Styler::new(ColorMode::Never);
        let out = format_paradigm_lines(&p, &styler, false).join("\n");
        let expected = concat!(
            "*mīnaz, adjective, a-stem (gem-pro/testadj-1)\n",
            "\n",
            "Strong\n",
            "               Masculine  Feminine  Neuter\n",
            "Nominative sg  mīnaz      mīnō      \u{2013}\n",
            "Genitive pl    mīnaizǫ̂    \u{2013}         \u{2013}\n",
            "\n",
            "masculine vocative singular   mīna-voc",
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn verb_combining_mark_columns_align_visually() {
        let p = make_paradigm(
            "gem-pro/farnona-1",
            "farnōną",
            Pos::Verb,
            Some("verb.wk.2"),
            vec![
                make_row(
                    "Mood=Ind|Number=Sing|Person=1|Tense=Past|VerbForm=Fin|Voice=Act",
                    &["farnōdǭ"],
                ),
                make_row(
                    "Mood=Sub|Number=Sing|Person=1|Tense=Past|VerbForm=Fin|Voice=Act",
                    &["farnōdēdį̄"],
                ),
                make_row(
                    "Mood=Ind|Number=Dual|Person=2|Tense=Past|VerbForm=Fin|Voice=Act",
                    &["farnōdēdudiz"],
                ),
                make_row(
                    "Mood=Sub|Number=Dual|Person=2|Tense=Past|VerbForm=Fin|Voice=Act",
                    &["farnōdēdīdiz"],
                ),
            ],
        );
        let styler = Styler::new(ColorMode::Never);
        let lines = format_paradigm_lines(&p, &styler, false);
        let hdr_col = display_width(lines[3].split("Subjunctive").next().unwrap());
        let row1_col = display_width(lines[4].split("farnōdēdį̄").next().unwrap());
        let row2_col = display_width(lines[5].split("farnōdēdīdiz").next().unwrap());
        assert_eq!(hdr_col, row1_col);
        assert_eq!(hdr_col, row2_col);
        for line in &lines {
            assert!(display_width(line) <= 80, "line too wide: {line}");
        }
    }

    fn extract_forms_from_human_lines(lines: &[String], pos: Pos) -> Vec<String> {
        let mut out = Vec::new();
        if lines.len() < 3 {
            return out;
        }
        let mut i = 2;
        let mut in_table = false;
        let mut skip_header = false;
        let mut in_nominal = false;

        while i < lines.len() {
            let line = lines[i].as_str();
            i += 1;
            if line.is_empty() {
                in_table = false;
                skip_header = false;
                continue;
            }
            if i == 3 && line.trim_start().starts_with("Singular") {
                in_nominal = true;
                continue;
            }
            if i == 3 && (line.trim_start().starts_with("Masculine") || line.trim_start() == "Form")
            {
                in_table = true;
                continue;
            }
            if in_nominal {
                for cell in line
                    .split("   ")
                    .map(str::trim)
                    .filter(|c| !c.is_empty())
                    .skip(1)
                {
                    if cell != "-" {
                        for f in cell.split(", ") {
                            out.push(f.to_owned());
                        }
                    }
                }
                continue;
            }
            if matches!(
                line,
                "Present active" | "Past active" | "Present passive" | "Strong" | "Weak"
            ) {
                in_table = true;
                skip_header = true;
                continue;
            }
            if skip_header {
                skip_header = false;
                continue;
            }
            if in_table {
                let mut cols = Vec::new();
                let mut cur = String::new();
                let mut spaces = 0usize;
                for ch in line.chars() {
                    if ch == ' ' {
                        spaces += 1;
                        if spaces == 1 {
                            cur.push(' ');
                        } else if spaces == 2 {
                            cur.pop();
                            cols.push(cur.clone());
                            cur.clear();
                        }
                    } else {
                        spaces = 0;
                        cur.push(ch);
                    }
                }
                if !cur.is_empty() {
                    cols.push(cur);
                }
                for cell in cols.into_iter().skip(1) {
                    let c = cell.trim();
                    if !c.is_empty() && c != "\u{2013}" {
                        for f in c.split(", ") {
                            out.push(f.to_owned());
                        }
                    }
                }
                continue;
            }
            if pos == Pos::Verb
                && (line.starts_with("Infinitive ")
                    || line.starts_with("Present participle ")
                    || line.starts_with("Past participle "))
            {
                for part in line.split("   ") {
                    let val = part
                        .strip_prefix("Infinitive ")
                        .or_else(|| part.strip_prefix("Present participle "))
                        .or_else(|| part.strip_prefix("Past participle "))
                        .expect("non-finite prefix");
                    for f in val.split(", ") {
                        out.push(f.to_owned());
                    }
                }
                continue;
            }
            if matches!(pos, Pos::Adj | Pos::Det | Pos::Num | Pos::Pron)
                && (line.starts_with("Comparative ") || line.starts_with("Superlative "))
            {
                for part in line.split("   ") {
                    let val = part
                        .strip_prefix("Comparative ")
                        .or_else(|| part.strip_prefix("Superlative "))
                        .expect("degree prefix");
                    for f in val.split(", ") {
                        out.push(f.to_owned());
                    }
                }
                continue;
            }
            let parts: Vec<&str> = line
                .split("   ")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            assert!(
                parts.len() >= 2,
                "unexpected paradigm list line for {pos:?}: {line:?}"
            );
            for f in parts.last().expect("forms part").split(", ") {
                out.push(f.to_owned());
            }
        }
        out
    }

    #[test]
    #[ignore = "requires WURDA_FULL_PGMC_PACK pointing to the released Proto-Germanic pack"]
    fn full_pack_paradigm_tables_preserve_all_forms_and_verb_width() {
        use std::collections::BTreeMap;
        use std::sync::Arc;
        use wurda_lexicon::Pack;

        let pack_path = std::env::var("WURDA_FULL_PGMC_PACK")
            .expect("set WURDA_FULL_PGMC_PACK to the released .wpk path");
        let bytes: Arc<[u8]> = Arc::from(std::fs::read(&pack_path).expect("read full pack"));
        let pack = Pack::open(Arc::clone(&bytes)).expect("open full pack");
        let core = wurda::Core::open_builtin(vec![bytes], true).expect("open core");
        let styler = Styler::new(ColorMode::Never);

        let mut checked_entries = 0usize;
        let mut checked_verbs = 0usize;
        let mut max_verb_block_width = 0usize;

        for idx in 0..pack.entry_count() {
            let entry = pack.entry_by_index(idx).expect("entry");
            let entry_id = entry.id();
            let entry_lemma = entry.lemma();
            let paradigm = core.paradigm(entry_id).expect("paradigm");
            if paradigm.rows.is_empty() {
                continue;
            }
            let mut expected_counts: BTreeMap<String, usize> = BTreeMap::new();
            for row in &paradigm.rows {
                for f in &row.forms {
                    *expected_counts.entry(f.form.clone()).or_default() += 1;
                }
            }
            let (lines, leftovers) =
                format_paradigm_lines_with_leftovers(&paradigm, &styler, false);
            assert_eq!(
                leftovers,
                0,
                "entry {entry_id} ({entry_lemma}) fell back to flat slot list for {leftovers} row(s)\n{}",
                lines.join("\n")
            );
            let actual_forms = extract_forms_from_human_lines(&lines, paradigm.pos);
            let mut actual_counts: BTreeMap<String, usize> = BTreeMap::new();
            for f in actual_forms {
                *actual_counts.entry(f).or_default() += 1;
            }
            assert_eq!(
                actual_counts,
                expected_counts,
                "form multiset mismatch for {entry_id} ({entry_lemma})\n{}",
                lines.join("\n")
            );

            if paradigm.pos == Pos::Verb {
                checked_verbs += 1;
                let mut in_block = false;
                for line in &lines {
                    if matches!(
                        line.as_str(),
                        "Present active" | "Past active" | "Present passive"
                    ) {
                        in_block = true;
                        continue;
                    }
                    if line.is_empty() {
                        in_block = false;
                        continue;
                    }
                    if in_block {
                        let w = display_width(line);
                        max_verb_block_width = max_verb_block_width.max(w);
                        assert!(
                            w <= 80,
                            "verb block line > 80 cols ({w}) for {entry_id}: {line}"
                        );
                    }
                }
            }
            checked_entries += 1;
        }

        assert!(
            checked_entries > 5000,
            "unexpected entry count: {checked_entries}"
        );
        assert!(
            checked_verbs > 1800,
            "unexpected verb count: {checked_verbs}"
        );
        eprintln!(
            "Verified {checked_entries} entries ({checked_verbs} verbs); max verb block width = {max_verb_block_width} cols; 0 leftover slot-list rows"
        );
    }

    #[test]
    fn gender_number_without_strength_and_case_only_render_as_tables() {
        let styler = Styler::new(ColorMode::Never);

        let det = make_paradigm(
            "gem-pro/hwaz-1",
            "hwaz",
            Pos::Pron,
            Some("pron.full"),
            vec![
                make_row("Case=Nom|Gender=Masc|Number=Sing", &["hwaz"]),
                make_row("Case=Nom|Gender=Fem|Number=Sing", &["hwō"]),
                make_row("Case=Nom|Gender=Neut|Number=Sing", &["hwat"]),
                make_row("Case=Gen|Gender=Masc|Number=Sing", &["hwas"]),
                make_row("Case=Gen|Gender=Neut|Number=Sing", &["hwas"]),
            ],
        );
        let (det_lines, det_leftovers) = format_paradigm_lines_with_leftovers(&det, &styler, false);
        assert_eq!(det_leftovers, 0);
        assert_eq!(
            det_lines.join("\n"),
            concat!(
                "*hwaz, pronoun, full (gem-pro/hwaz-1)\n",
                "\n",
                "               Masculine  Feminine  Neuter\n",
                "Nominative sg  hwaz       hwō       hwat\n",
                "Genitive sg    hwas       \u{2013}         hwas",
            )
        );

        let refl = make_paradigm(
            "gem-pro/se-1",
            "se-",
            Pos::Pron,
            Some("pron.full"),
            vec![
                make_row("Case=Acc", &["sek"]),
                make_row("Case=Dat", &["siz"]),
                make_row("Case=Ins", &["siz"]),
            ],
        );
        let (refl_lines, refl_leftovers) =
            format_paradigm_lines_with_leftovers(&refl, &styler, false);
        assert_eq!(refl_leftovers, 0);
        assert_eq!(
            refl_lines.join("\n"),
            concat!(
                "*se-, pronoun, full (gem-pro/se-1)\n",
                "\n",
                "              Form\n",
                "Accusative    sek\n",
                "Dative        siz\n",
                "Instrumental  siz",
            )
        );
    }
}
