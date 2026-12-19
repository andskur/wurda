//! JSON envelope and human-readable CLI output formatting.

use std::collections::BTreeMap;
use std::env;
use std::io::IsTerminal;
use std::path::Path;

use serde::Serialize;
use wurda::{
    AlliterateResponse, AnalyseResponse, AnalysisSource, BasisKind, CandidateSourceKind, Core,
    CoreInfo, Direction, EntryDetail, EntryResponse, EtymologyLinkInfo, EtymologyRelation, Gender,
    Label, LabelKind, ParadigmResponse, Pos, ProfileSummary, ProfilesResponse, ProsodyHit,
    ReadCandidate, ReadResponse, ReviewStatus, RhymeKindInfo, RhymeResponse, RuleToggleInfo,
    ScriptSummary, SearchResponse, Separator, SourceInfo, StaveInfo, TraceStage, TraceStepInfo,
    TranslitResponse, WriteResponse, WurdaError,
};

use super::{CliError, ColorMode, write_stdout_line};

#[derive(Serialize)]
struct JsonEnvelope<'a, T: Serialize> {
    format: u8,
    wurda: &'static str,
    command: &'a str,
    ok: bool,
    result: Option<T>,
    error: Option<&'a WurdaError>,
}

pub(crate) fn json_path(path: &Path) -> String {
    json_path_str(&path.to_string_lossy())
}

pub(crate) fn json_path_str(raw: &str) -> String {
    raw.replace('\\', "/")
}

pub fn print_json_ok<T: Serialize>(command: &str, result: &T) -> Result<(), CliError> {
    let env = JsonEnvelope {
        format: 1,
        wurda: wurda::version(),
        command,
        ok: true,
        result: Some(result),
        error: None,
    };
    let json = serde_json::to_string_pretty(&env)
        .map_err(|err| CliError::data(format!("JSON serialization failed: {err}")))?;
    write_stdout_line(&json)
}

pub fn print_json_error(command: &str, err: &WurdaError) -> Result<(), CliError> {
    let env: JsonEnvelope<'_, ()> = JsonEnvelope {
        format: 1,
        wurda: wurda::version(),
        command,
        ok: false,
        result: None,
        error: Some(err),
    };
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
    let head = display_lemma(&p.lemma, &p.label);
    let desc = human_pos_gender_class(p.pos, p.gender, p.class.as_deref());
    write_stdout_line(&format!(
        "{} ({})",
        styler.wrap("1", &format!("{head}, {desc}")),
        p.entry_id
    ))?;
    if p.rows.is_empty() {
        if !quiet {
            write_stdout_line("(no stored forms)")?;
        }
        return Ok(());
    }
    write_stdout_line("")?;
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
        print_dynamic_rows(&rows, None)
    } else {
        let rows: Vec<[String; 2]> = p
            .rows
            .iter()
            .map(|r| {
                let forms: Vec<&str> = r.forms.iter().map(|f| f.form.as_str()).collect();
                [human_slot(&r.slot), forms.join(", ")]
            })
            .collect();
        print_aligned_rows(&rows)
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
                widths[i] = widths[i].max(cell.chars().count());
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
    let Some(cols) = rows.first().map(Vec::len) else {
        return Ok(());
    };
    let mut widths = vec![0usize; cols];
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(cell.chars().count());
        }
    }
    for row in rows {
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
        write_stdout_line(&line.join("   "))?;
    }
    Ok(())
}

fn pad_display(s: &str, width: usize) -> String {
    let len = s.chars().count();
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
    use super::{human_class, human_pos_gender_class, json_path_str};
    use wurda::Pos;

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
}
