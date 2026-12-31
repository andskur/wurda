//! JSON envelope and human-readable CLI output formatting.

use std::collections::BTreeMap;
use std::env;
use std::io::IsTerminal;
use std::path::Path;

use serde::Serialize;
use wurda::{
    AlliterateResponse, AnalyseResponse, AnalysisSource, Attestation, AttestationContext,
    AttestationKind, AttestsDetailResponse, BasisKind, CandidateSourceKind, CarvedOnSummary,
    CompareCaseScope, CompareResponse, CompareResult, Core, CoreInfo, CrossLinkDirection,
    DescendantInfo, DescendantTerm, Direction, EntryDetailWithContext, EntryGloss,
    EntryResponseWithContext, EntrySense, ErrorSpan, EtymologyLinkInfo, EtymologyRelation, Gender,
    InscriptionDetailWithSpans, JsonEnvelope, Label, LabelKind, MergedDescendant, ParadigmResponse,
    Pos, ProfileSummary, ProfilesResponse, ProsodyHit, ReadCandidate, ReadResponse,
    RegionalEvidence, ReviewStatus, RhymeKindInfo, RhymeResponse, RuleToggleInfo, ScriptSummary,
    SearchResponse, Separator, SourceInfo, StaveInfo, TextEvidence, TextFit, TextOccurrence,
    TraceStage, TraceStepInfo, TranslitResponse, WriteResponse, WurdaError, count_merged_nodes,
    merge_descendants,
};

#[derive(Debug, Clone, Copy, Default)]
pub struct EntryPrintOptions {
    pub tree: bool,
    pub depth: Option<usize>,
}

use super::dict::lang_display_name;
use super::photos::{PhotoEntry, photo_lines};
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

/// Status of a hit, with its language when that is not the one that was asked for.
fn label_with_language(label: &Label, language: &str, asked: &str) -> String {
    if language == asked {
        label_word(label).to_owned()
    } else {
        format!("{} ({})", label_word(label), lang_display_name(language))
    }
}

pub fn print_search(
    res: &SearchResponse,
    lang: &str,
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
                label_with_language(&h.label, &h.language, lang),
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

pub fn print_entry(
    res: &EntryResponseWithContext,
    core: &Core,
    info: &CoreInfo,
    styler: &Styler,
    quiet: bool,
    opts: EntryPrintOptions,
) -> Result<(), CliError> {
    match res {
        EntryResponseWithContext::Found(d) => print_entry_detail(d, core, info, styler, opts),
        EntryResponseWithContext::Ambiguous(choices) => {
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
        _ => Ok(()),
    }
}

/// Meaning of a sense, with the language in front when it is not English.
fn gloss_text(gloss: &wurda::types::EntryGloss) -> String {
    match gloss.lang.as_str() {
        "en" => gloss.text.clone(),
        "de" => format!("German: {}", gloss.text),
        other => format!("{other}: {}", gloss.text),
    }
}

fn print_entry_detail(
    d: &EntryDetailWithContext,
    core: &Core,
    info: &CoreInfo,
    styler: &Styler,
    opts: EntryPrintOptions,
) -> Result<(), CliError> {
    let head = display_lemma(&d.lemma, &d.label);
    let desc = human_pos_gender_class(d.pos, d.gender, d.class.as_deref());
    write_stdout_line(&format!(
        "{} ({})  {desc}  {}",
        styler.wrap("1", &head),
        d.id,
        label_note(&d.label)
    ))?;
    if let Some(runes) = d.runes.as_ref().filter(|r| !r.variants.is_empty()) {
        for variant in &runes.variants {
            let note = if variant.pairing_id == runes.pairing.id {
                label_word(&runes.label)
            } else if is_convention(core, &variant.pairing_id) {
                "a convention of Wurda"
            } else {
                "reconstructed"
            };
            write_stdout_line(&format!(
                "{}: {} ({})  {note}",
                variant.script_name, variant.text, variant.transliteration
            ))?;
        }
    } else if let Some(runes) = &d.runes {
        write_stdout_line(&format!(
            "Runes: {} ({})  {}",
            runes.text,
            runes.transliteration,
            label_word(&runes.label)
        ))?;
    }
    if let Some(found) = &d.in_text {
        write_stdout_line(&format!(
            "In the {}: {} {}{}",
            found.text,
            d.lemma,
            format_verses(found),
            match found.fit {
                TextFit::SeveralWords => " (other words are spelled the same)",
                _ => "",
            }
        ))?;
    }
    if !d.runic_spellings.is_empty() {
        let items: Vec<String> = d
            .runic_spellings
            .iter()
            .map(|sp| format!("{} ({})", sp.runes, format_source(&sp.source)))
            .collect();
        write_stdout_line(&format!(
            "Runic spellings in Wiktionary: {}",
            items.join(", ")
        ))?;
    }
    for (idx, sense) in d.senses.iter().enumerate() {
        let glosses = format_sense_glosses(sense);
        if !glosses.is_empty() {
            let suffix = match sense.label.as_ref().map(|l| l.kind) {
                Some(LabelKind::Reconstructed) => " (reconstructed)",
                _ => "",
            };
            write_stdout_line(&format!("{}. {glosses}{suffix}", idx + 1))?;
        }
    }
    if let Some(reason) = &d.no_table_reason {
        write_stdout_line(&format!("Inflection: {reason}"))?;
    }
    if !d.other_spellings.is_empty() {
        write_stdout_line(&format!("Also spelled: {}", d.other_spellings.join(", ")))?;
    }
    if let Some(evidence) = &d.text_evidence {
        for line in format_text_evidence_lines(evidence) {
            write_stdout_line(&line)?;
        }
    }
    for place in &d.regional {
        for line in format_regional_lines(place) {
            write_stdout_line(&line)?;
        }
    }
    if let Some(text) = &d.etymology.text {
        let heading = if d.text_evidence.is_some() {
            "Why linked"
        } else {
            "Etymology"
        };
        write_stdout_line(&format!("{heading}: {text}"))?;
    }
    if !d.etymology.links.is_empty() {
        let links: Vec<String> = d
            .etymology
            .links
            .iter()
            .map(|l| {
                if let Some(tid) = &l.target_id {
                    format!("{} ({tid})", format_etym_link(l))
                } else {
                    format_etym_link(l)
                }
            })
            .collect();
        write_stdout_line(&format!("Links: {}", links.join(", ")))?;
    }
    let incoming_cross: Vec<_> = d
        .cross_links
        .iter()
        .filter(|cl| cl.direction == CrossLinkDirection::Incoming)
        .collect();
    if !incoming_cross.is_empty() {
        let items: Vec<String> = incoming_cross
            .iter()
            .map(|cl| {
                if cl.gloss_preview.is_empty() {
                    format!("{}: {} ({})", cl.language, cl.lemma, cl.entry_id)
                } else {
                    format!(
                        "{}: {} ({}, \"{}\")",
                        cl.language, cl.lemma, cl.entry_id, cl.gloss_preview
                    )
                }
            })
            .collect();
        write_stdout_line(&format!("Linked entries: {}", items.join(", ")))?;
    }
    if !d.etymology.descendants.is_empty() {
        if opts.tree {
            write_stdout_line(&styler.wrap("1", "Descendants"))?;
            for line in format_descendant_tree_lines(&d.etymology.descendants, opts.depth) {
                write_stdout_line(&line)?;
            }
        } else {
            let desc_list: Vec<String> = d
                .etymology
                .descendants
                .iter()
                .map(|x| {
                    let formatted = format_descendant_term_str(&x.term, x.roman.as_deref());
                    format!("{}: {formatted}", x.lang)
                })
                .collect();
            write_stdout_line(&format!("Descendants: {}", desc_list.join(", ")))?;
        }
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
    if let Some(carved) = &d.carved_on {
        for line in carved_on_lines(carved) {
            write_stdout_line(&line)?;
        }
        let mut seen_attr = std::collections::BTreeSet::new();
        for a in &d.attestations {
            if let Some(src) = &a.attestation.source
                && seen_attr.insert(src.attribution.as_str())
            {
                write_stdout_line(&src.attribution)?;
            }
        }
    } else if !d.attestations.is_empty() {
        if d.attestations.len() > 3 {
            write_stdout_line(&format!(
                "Attested in: {} inscriptions (run `wurda attests {}` to see all)",
                d.attestations.len(),
                d.lemma
            ))?;
        } else {
            write_stdout_line("Attested in:")?;
            let width = output_width();
            for a in &d.attestations {
                print_attestation_block(a, core, styler, width)?;
            }
        }
        let mut seen_attr = std::collections::BTreeSet::new();
        for a in &d.attestations {
            if let Some(src) = &a.attestation.source
                && seen_attr.insert(src.attribution.as_str())
            {
                write_stdout_line(&src.attribution)?;
            }
        }
        if seen_attr.is_empty()
            && let Some(ip) = &info.inscriptions_pack
        {
            write_stdout_line(&ip.source.attribution)?;
        }
    }
    Ok(())
}

/// Most places listed for one text in the short lines beside an entry.
const MAX_LISTED_PLACES: usize = 6;

/// Joins the glosses of a sense. Glosses in the language of the edition follow in brackets.
fn format_sense_glosses(sense: &EntrySense) -> String {
    let (main, original): (Vec<_>, Vec<_>) = sense.glosses.iter().partition(|g| g.lang == "en");
    let join = |list: &[&EntryGloss]| {
        list.iter()
            .map(|g| g.text.as_str())
            .collect::<Vec<_>>()
            .join("; ")
    };
    match (main.is_empty(), original.is_empty()) {
        (false, false) => format!("{} (in the edition: {})", join(&main), join(&original)),
        (false, true) => join(&main),
        // Prefix every non-English gloss with its language name when no English gloss is present.
        (true, _) => original
            .iter()
            .map(|g| gloss_text(g))
            .collect::<Vec<_>>()
            .join("; "),
    }
}

/// Sorts places such as `26:9` by page and line and removes repeats.
fn sorted_places<'a>(places: impl Iterator<Item = &'a String>) -> Vec<&'a str> {
    let mut list: Vec<&str> = places.map(String::as_str).collect();
    list.sort_by_key(|p| {
        let mut numbers = p
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse::<u32>().ok());
        (numbers.next(), numbers.next(), *p)
    });
    list.dedup();
    list
}

fn format_places_under(evidence: &TextEvidence) -> Option<String> {
    let words: Vec<String> = evidence
        .places_under
        .iter()
        .map(|w| format!("{} ({})", w.lemma, w.entry_id))
        .collect();
    (!words.is_empty()).then(|| format!("Its places are listed under {}.", words.join(", ")))
}

fn format_text_evidence_lines(evidence: &TextEvidence) -> Vec<String> {
    let mut lines = Vec::new();
    if !evidence.headword_attested && !evidence.forms.is_empty() {
        lines.push("The headword itself does not stand in the texts, only the forms below.".into());
    }
    if evidence.uncertain {
        lines.push("The edition marks this headword as uncertain.".into());
    }
    for text in &evidence.texts {
        lines.push(format!("{}:", text.name));
        for form in evidence.forms.iter().filter(|f| f.text == text.id) {
            let slot = form
                .slot
                .as_deref()
                .map(|s| format!(", {}", human_slot(s)))
                .unwrap_or_default();
            let places = if form.places.is_empty() {
                format!("{} places", form.count)
            } else {
                form.places.join(", ")
            };
            let note = form
                .note
                .as_deref()
                .map(|n| format!(" ({n})"))
                .unwrap_or_default();
            lines.push(format!("  {}{slot}: {places}{note}", form.form));
        }
    }
    if let Some(line) = format_places_under(evidence) {
        lines.push(line);
    } else if evidence.forms.is_empty() {
        lines.push("The edition gives no places for this word.".into());
    }
    if let Some(text) = evidence.texts.first() {
        lines.push(format!("Places are page and line of {}.", text.source));
    }
    lines
}

fn carved_on_lines(carved: &CarvedOnSummary) -> Vec<String> {
    let mut lines = Vec::new();
    let sample: Vec<&str> = carved.sample.iter().map(|s| s.signum.as_str()).collect();
    let sample_txt = if sample.is_empty() {
        String::new()
    } else {
        format!(" ({})", sample.join(", "))
    };
    let noun = if carved.count == 1 {
        "inscription"
    } else {
        "inscriptions"
    };
    let period_split = match (carved.viking_age_count, carved.medieval_count) {
        (Some(v), Some(m)) => format!(" (Viking Age: {v}, Middle Ages: {m})"),
        _ => String::new(),
    };
    lines.push(format!(
        "Carved on: {} {noun}{period_split}{sample_txt} [{}]",
        carved.count, carved.count_note
    ));
    if !carved.carved_spellings.is_empty() {
        let carved_list: Vec<String> = carved
            .carved_spellings
            .iter()
            .take(6)
            .map(|c| format!("{} ({})", c.spelling, c.count))
            .collect();
        let comp = carved
            .computed_spelling
            .as_ref()
            .map(|c| format!("; computed: {} {}", c.text, c.runes))
            .unwrap_or_default();
        lines.push(format!(
            "Carved spellings: {}{comp}",
            carved_list.join(", ")
        ));
    }
    lines
}

fn format_regional_lines(place: &RegionalEvidence) -> Vec<String> {
    let mut lines = vec![format!("{} ({}):", place.place_label, place.language_name)];
    for word in &place.words {
        let meanings: Vec<String> = word.senses.iter().map(format_sense_glosses).collect();
        lines.push(format!(
            "  {} ({})  {}  {}",
            word.entry.lemma,
            word.entry.id,
            meanings.join("; "),
            label_word(&word.entry.label)
        ));
        for text in &word.evidence.texts {
            let forms = || word.evidence.forms.iter().filter(|f| f.text == text.id);
            let mut spellings: Vec<&str> = Vec::new();
            for form in forms() {
                if !spellings.contains(&form.form.as_str()) {
                    spellings.push(&form.form);
                }
            }
            let places = sorted_places(forms().flat_map(|f| &f.places));
            let more = places.len().saturating_sub(MAX_LISTED_PLACES);
            let mut listed = places
                .iter()
                .take(MAX_LISTED_PLACES)
                .copied()
                .collect::<Vec<_>>()
                .join(", ");
            if more > 0 {
                listed.push_str(&format!(" and {more} more"));
            }
            lines.push(format!(
                "    {}: {}  {listed}",
                text.name,
                spellings.join(", ")
            ));
        }
        if let Some(line) = format_places_under(&word.evidence) {
            lines.push(format!("    {line}"));
        }
    }
    if let Some(carved) = &place.carved_on {
        lines.extend(carved_on_lines(carved).iter().map(|l| format!("  {l}")));
    }
    lines
}

pub fn print_attests(
    res: &AttestsDetailResponse,
    core: &Core,
    styler: &Styler,
    short: bool,
) -> Result<(), CliError> {
    let head = display_lemma(&res.lemma, &res.label);
    let pos_str = human_pos_gender_class(res.pos, None, None);
    let gloss = if res.gloss_preview.is_empty() {
        pos_str
    } else {
        format!("{pos_str}, \"{}\"", res.gloss_preview)
    };
    write_stdout_line(&format!(
        "{}  {gloss}  {}",
        styler.wrap("1", &head),
        label_word(&res.label)
    ))?;
    if let Some(total) = res.total_inscriptions {
        let showing = res.attestations.len();
        let note = res
            .count_note
            .as_deref()
            .map(|n| format!(" ({n})"))
            .unwrap_or_default();
        let more = match res.next_offset {
            Some(off) if res.has_more == Some(true) => format!("; next offset {off}"),
            _ => String::new(),
        };
        let period_split = match (res.viking_age_inscriptions, res.medieval_inscriptions) {
            (Some(v), Some(m)) => format!(" [Viking Age: {v}, Middle Ages: {m}]"),
            _ => String::new(),
        };
        write_stdout_line(&format!(
            "Showing {showing} of {total} inscriptions{period_split}{note}{more}"
        ))?;
    }
    if !res.carved_spellings.is_empty() {
        let carved_list: Vec<String> = res
            .carved_spellings
            .iter()
            .take(10)
            .map(|c| format!("{} ({})", c.spelling, c.count))
            .collect();
        write_stdout_line(&format!("Carved spellings: {}", carved_list.join(", ")))?;
    }
    if let Some(comp) = &res.computed_spelling {
        write_stdout_line(&format!(
            "Computed spelling ({}): {} {}",
            comp.pairing, comp.text, comp.runes
        ))?;
    }
    if res.attestations.is_empty() {
        write_stdout_line("  (no accepted attestations)")?;
    } else if short {
        let rows: Vec<[String; 4]> = res
            .attestations
            .iter()
            .map(|ctx| attestation_row(ctx, core))
            .collect();
        print_aligned_rows(&rows)?;
    } else {
        let width = output_width();
        for ctx in &res.attestations {
            print_attestation_block(ctx, core, styler, width)?;
        }
    }
    let mut seen_attr = std::collections::BTreeSet::new();
    for ctx in &res.attestations {
        if let Some(src) = &ctx.attestation.source {
            if seen_attr.insert(src.attribution.as_str()) {
                write_stdout_line(&src.attribution)?;
            }
        } else if seen_attr.insert(res.source.attribution.as_str()) {
            write_stdout_line(&res.source.attribution)?;
        }
    }
    if seen_attr.is_empty() {
        for src in &res.sources {
            if seen_attr.insert(src.attribution.as_str()) {
                write_stdout_line(&src.attribution)?;
            }
        }
        if seen_attr.is_empty() {
            write_stdout_line(&res.source.attribution)?;
        }
    }
    Ok(())
}

fn attestation_row(ctx: &AttestationContext, core: &Core) -> [String; 4] {
    let a = &ctx.attestation;
    let obj = a
        .object_type_en
        .as_deref()
        .or(a.object_type_sv.as_deref())
        .or(a.object_type.as_deref());
    let place = core
        .inscription(&a.inscription_id)
        .ok()
        .and_then(|ins| format_compact_find_place(&ins.signum, &ins.object.find_place))
        .or_else(|| a.find_place.clone());
    let obj_place = match (obj, place.as_deref()) {
        (Some(obj), Some(place)) => format!("{obj}, {place}"),
        (Some(obj), None) => obj.to_owned(),
        (None, Some(place)) => place.to_owned(),
        (None, None) => "-".to_owned(),
    };
    let token_col = if a.kind == AttestationKind::Compound {
        format!("in {}", a.matched_form)
    } else {
        a.token_raw.clone()
    };
    [
        format!("  {}", a.signum),
        obj_place,
        format_dating_en(&a.dating),
        token_col,
    ]
}

fn print_attestation_block(
    ctx: &AttestationContext,
    core: &Core,
    styler: &Styler,
    width: usize,
) -> Result<(), CliError> {
    let [sig, obj_place, dating, token_col] = attestation_row(ctx, core);
    write_stdout_line(&format!("{sig}   {obj_place}   {dating}   {token_col}"))?;
    if let Some(runes) = &ctx.runes {
        let runes_text = match ctx.token_runes_span {
            Some(span) => highlight_span(runes, span, styler),
            None => runes.clone(),
        };
        for line in wrap_with_hanging_indent("    Runes: ", &runes_text, width) {
            write_stdout_line(&line)?;
        }
    }
    let translit = highlight_span(&ctx.transliteration, ctx.token_span, styler);
    for line in wrap_with_hanging_indent("    Transliteration: ", &translit, width) {
        write_stdout_line(&line)?;
    }
    if let Some(tr) = &ctx.attestation.translation {
        for line in wrap_with_hanging_indent("    Translation: ", tr, width) {
            write_stdout_line(&line)?;
        }
    }
    Ok(())
}

fn highlight_span(text: &str, span: ErrorSpan, styler: &Styler) -> String {
    if span.start > span.end
        || span.end > text.len()
        || !text.is_char_boundary(span.start)
        || !text.is_char_boundary(span.end)
    {
        return text.to_owned();
    }
    let (start, end) = wurda::expand_span_to_bindrunes(text, span.start, span.end);
    let before = &text[..start];
    let mid = &text[start..end];
    let after = &text[end..];
    if styler.color {
        format!("{before}\x1b[1;7m{mid}\x1b[0m{after}")
    } else {
        format!("{before}[[{mid}]]{after}")
    }
}

fn output_width() -> usize {
    if std::io::stdout().is_terminal() {
        env::var("COLUMNS")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .filter(|&w| w >= 40)
            .unwrap_or(80)
    } else {
        80
    }
}

fn display_width_ansi(s: &str) -> usize {
    let mut width = 0usize;
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if let Some(next) = chars.next()
                && next == '['
            {
                for esc in chars.by_ref() {
                    if ('@'..='~').contains(&esc) {
                        break;
                    }
                }
            }
            continue;
        }
        if !is_zero_width(ch) {
            width += 1;
        }
    }
    width
}

fn wrap_with_hanging_indent(first_prefix: &str, text: &str, max_width: usize) -> Vec<String> {
    let prefix_width = display_width_ansi(first_prefix);
    let indent_width = prefix_width.min(max_width.saturating_sub(20));
    let cont_prefix = " ".repeat(indent_width);

    let mut lines = Vec::new();
    let mut current = first_prefix.to_owned();
    let mut current_width = prefix_width;
    let mut has_word = false;

    for (seg_idx, segment) in text.split('\n').enumerate() {
        if seg_idx > 0 {
            lines.push(current);
            current = cont_prefix.clone();
            current_width = indent_width;
            has_word = false;
        }
        for word in segment.split(' ').filter(|w| !w.is_empty()) {
            let word_width = display_width_ansi(word);
            if !has_word {
                current.push_str(word);
                current_width += word_width;
                has_word = true;
            } else if current_width + 1 + word_width <= max_width {
                current.push(' ');
                current.push_str(word);
                current_width += 1 + word_width;
            } else {
                lines.push(current);
                current = format!("{cont_prefix}{word}");
                current_width = indent_width + word_width;
            }
        }
    }
    lines.push(current);
    lines
}

pub fn print_inscription(
    d: &InscriptionDetailWithSpans,
    photos: &BTreeMap<&str, &PhotoEntry>,
    styler: &Styler,
) -> Result<(), CliError> {
    let total = 1 + d.additional_matches.len();
    print_single_inscription(d, photos, styler, (total > 1).then_some((1, total)))?;
    for (idx, extra) in d.additional_matches.iter().enumerate() {
        write_stdout_line("")?;
        print_single_inscription(extra, photos, styler, Some((idx + 2, total)))?;
    }
    Ok(())
}

fn print_single_inscription(
    d: &InscriptionDetailWithSpans,
    photos: &BTreeMap<&str, &PhotoEntry>,
    styler: &Styler,
    numbered: Option<(usize, usize)>,
) -> Result<(), CliError> {
    let mut header = if let Some((n, total)) = numbered {
        format!("[{n} of {total}] {}", styler.wrap("1", &d.signum))
    } else {
        styler.wrap("1", &d.signum)
    };
    if !d.rundata_signum.is_empty() {
        header.push_str(&format!(" ({})", d.rundata_signum));
    } else if let Some(sid) = &d.source_id {
        header.push_str(&format!(" (ID {sid})"));
    }
    if !d.other_signa.is_empty() {
        header.push_str(&format!("  [{}]", d.other_signa.join(", ")));
    }
    write_stdout_line(&header)?;
    if let Some(title) = &d.title_en {
        write_stdout_line(&format!("Title: {title}"))?;
    }
    if let Some(region) = &d.region_label {
        write_stdout_line(&format!("Region: {region}"))?;
    }

    let mut obj_parts = Vec::new();
    if let Some(t) = d
        .object
        .object_type_en
        .as_deref()
        .or(d.object.object_type_sv.as_deref())
        .or(d.object.object_type.as_deref())
    {
        obj_parts.push(t);
    }
    if let Some(m) = d
        .object
        .material_en
        .as_deref()
        .or(d.object.material_sv.as_deref())
        .or(d.object.material.as_deref())
    {
        obj_parts.push(m);
    }
    if d.object.lost {
        obj_parts.push("lost");
    }
    if !obj_parts.is_empty() {
        write_stdout_line(&format!("Object: {}", obj_parts.join(", ")))?;
    }

    if d.object.find_place.unknown_provenance == Some(true) {
        write_stdout_line("Find place: unknown provenance")?;
    } else {
        let place_parts = format_detail_find_place(&d.signum, &d.object.find_place);
        if !place_parts.is_empty() {
            write_stdout_line(&format!("Find place: {}", place_parts.join(", ")))?;
        }
        if let Some(coords) = d.object.find_place.coordinates {
            write_stdout_line(&format!(
                "Coordinates: {:.4}, {:.4}",
                coords.lat, coords.lon
            ))?;
        }
    }
    if let Some(loc) = &d.object.current_location {
        write_stdout_line(&format!("Location: {loc}"))?;
    }
    let dating_words = format_dating_en(&d.dating.text);
    let show_years = matches!(
        d.dating.period.as_str(),
        "viking" | "viking_uncertain" | "viking_and_medieval" | "medieval" | "medieval_uncertain"
    );
    let dating_line = if !show_years {
        dating_words
    } else {
        match (d.dating.year_from, d.dating.year_to) {
            (Some(yf), Some(yt)) if yf == yt => format!("{yf} ({dating_words})"),
            (Some(yf), Some(yt)) => format!("{yf}\u{2013}{yt} ({dating_words})"),
            (Some(yf), None) => format!("from {yf} ({dating_words})"),
            (None, Some(yt)) => format!("to {yt} ({dating_words})"),
            (None, None) => dating_words,
        }
    };
    write_stdout_line(&format!("Dating: {dating_line}"))?;
    if !d.rune_variant.is_empty() {
        write_stdout_line(&format!("Rune variant: {}", d.rune_variant.join(", ")))?;
    }
    if let Some(note) = &d.certainty_note {
        write_stdout_line(&format!("Note: {note}"))?;
    }
    write_stdout_line(&format!("Transliteration: {}", d.transliteration))?;
    let section_printed_runes = d
        .sections
        .iter()
        .flat_map(|s| s.lines.iter())
        .any(|ln| ln.runes.is_some() || ln.runes_reason.is_some());
    if !d.sections.is_empty() && section_printed_runes {
        for sec in &d.sections {
            for ln in &sec.lines {
                if let Some(r) = &ln.runes {
                    let basis = ln
                        .runes_basis
                        .as_deref()
                        .map(|b| {
                            if b == "rendering_of_reading" {
                                " (rendering of the reading)"
                            } else {
                                ""
                            }
                        })
                        .unwrap_or("");
                    write_stdout_line(&format!("Runes [{}]: {r}{basis}", sec.label))?;
                } else if let Some(reason) = &ln.runes_reason {
                    let msg = match reason.as_str() {
                        "rune_shapes_disputed" => "not rendered (rune shapes disputed)",
                        "contains_latin_letters" => "not rendered (contains Latin letters)",
                        "frisian_or_non_elder_futhark_runes" => {
                            "not rendered (Frisian or non-Elder Futhark runes)"
                        }
                        "no_certain_runes" => "not rendered (no certain runes in source)",
                        "letter_without_rune" => "not rendered (a letter has no known rune)",
                        other => other,
                    };
                    write_stdout_line(&format!("Runes [{}]: {msg}", sec.label))?;
                }
            }
        }
    } else if let Some(runes) = &d.runes {
        write_stdout_line(&format!("Runes: {runes}"))?;
    } else if let Some(reason) = &d.runes_reason {
        let msg = match reason.as_str() {
            "rune_shapes_disputed" => "not rendered (rune shapes disputed)",
            "contains_latin_letters" => "not rendered (contains Latin letters)",
            "frisian_or_non_elder_futhark_runes" => {
                "not rendered (Frisian or non-Elder Futhark runes)"
            }
            "no_certain_runes" => "not rendered (no certain runes in source)",
            "letter_without_rune" => "not rendered (a letter has no known rune)",
            other => other,
        };
        write_stdout_line(&format!("Runes: {msg}"))?;
    }
    if let Some(note) = &d.runes_note {
        write_stdout_line(&format!("Note: {note}"))?;
    }
    for r in &d.readings {
        let label = match r.kind.as_str() {
            "fornspr" => "Normalisation (National Old Nordic)",
            "fvn" => "Normalisation (Old West Norse)",
            "english" | "translation_en" => {
                if r.text.trim_start().starts_with("[Norska]") {
                    "Translation (Norwegian only; no English translation in source)"
                } else {
                    "Translation (English)"
                }
            }
            "translation_de" => "Translation (German)",
            "note_en" => "Note (English)",
            "note_de" => "Note (German)",
            other => other,
        };
        write_stdout_line(&format!("{label}: {}", r.text))?;
    }
    let linked: Vec<_> = d
        .tokens
        .iter()
        .filter(|t| !t.token.links.is_empty())
        .collect();
    if !linked.is_empty() {
        write_stdout_line(&styler.wrap("1", "Linked tokens"))?;
        for tok in linked {
            for link in &tok.token.links {
                let kind_label = if link.kind == AttestationKind::Compound {
                    format!("compound in {}", link.matched_form)
                } else {
                    "direct".to_owned()
                };
                write_stdout_line(&format!(
                    "  {} -> {} ({kind_label}, {})",
                    tok.token.raw, link.entry, link.basis
                ))?;
            }
        }
    }
    if let Some(url) = &d.source_url {
        write_stdout_line(&format!("Source page: {url}"))?;
    }
    if let Some(entry) = photos.get(d.id.as_str()) {
        for line in photo_lines(entry) {
            write_stdout_line(&line)?;
        }
    }
    write_stdout_line(&d.source.attribution)?;
    Ok(())
}

#[cfg(test)]
use wurda::rundata_fmt::{country_name, swedish_province_from_signum};
use wurda::rundata_fmt::{format_compact_find_place, format_dating_en, format_detail_find_place};

fn format_descendant_term_str(term: &str, roman: Option<&str>) -> String {
    match roman {
        Some(r) => format!("{term} ({r})"),
        None => term.to_owned(),
    }
}

fn format_descendant_term(term: &DescendantTerm) -> String {
    format_descendant_term_str(&term.term, term.roman.as_deref())
}

pub(crate) fn format_descendant_tree_lines(
    nodes: &[DescendantInfo],
    max_depth: Option<usize>,
) -> Vec<String> {
    let merged = merge_descendants(nodes);
    let mut out = Vec::new();
    emit_descendant_tree(&merged, "", 1, max_depth, &mut out);
    out
}

fn emit_descendant_tree(
    nodes: &[MergedDescendant],
    prefix: &str,
    depth: usize,
    max_depth: Option<usize>,
    out: &mut Vec<String>,
) {
    for (idx, node) in nodes.iter().enumerate() {
        let is_last = idx + 1 == nodes.len();
        let branch = if is_last { "└─ " } else { "├─ " };
        let child_prefix = if is_last {
            format!("{prefix}   ")
        } else {
            format!("{prefix}│  ")
        };
        let terms = node
            .terms
            .iter()
            .map(format_descendant_term)
            .collect::<Vec<_>>()
            .join(", ");
        let unc = if node.uncertain { " (uncertain)" } else { "" };
        let line = match node.lang_name.as_deref() {
            Some(name) => format!("{prefix}{branch}{}  {name}  {terms}{unc}", node.lang),
            None => format!("{prefix}{branch}{}  {terms}{unc}", node.lang),
        };
        out.push(line);
        if !node.children.is_empty() {
            if max_depth == Some(depth) {
                let hidden = count_merged_nodes(&node.children);
                out.push(format!("{child_prefix}└─ \u{2026} {hidden} more"));
            } else {
                emit_descendant_tree(&node.children, &child_prefix, depth + 1, max_depth, out);
            }
        }
    }
}

pub(crate) fn format_carved_line(attestations: &[Attestation]) -> Option<String> {
    if attestations.is_empty() {
        return None;
    }
    let mut groups: Vec<((bool, String), Vec<&str>)> = Vec::new();
    let mut index_by_key: BTreeMap<(bool, String), usize> = BTreeMap::new();
    for att in attestations {
        let is_compound = att.kind == AttestationKind::Compound;
        let display = if is_compound {
            format!("in {}", att.matched_form)
        } else {
            att.token_raw.clone()
        };
        let key = (is_compound, display);
        if let Some(&idx) = index_by_key.get(&key) {
            let sigs = &mut groups[idx].1;
            if !sigs.contains(&att.signum.as_str()) {
                sigs.push(att.signum.as_str());
            }
        } else {
            let idx = groups.len();
            index_by_key.insert(key.clone(), idx);
            groups.push((key, vec![att.signum.as_str()]));
        }
    }
    let parts: Vec<String> = groups
        .into_iter()
        .map(|((_, display), sigs)| {
            let sig_str = if sigs.len() > 3 {
                format!(
                    "{}, {}, {}, and {} more",
                    sigs[0],
                    sigs[1],
                    sigs[2],
                    sigs.len() - 3
                )
            } else {
                sigs.join(", ")
            };
            format!("{display} ({sig_str})")
        })
        .collect();
    Some(format!("Carved: {}", parts.join(", ")))
}

pub fn print_paradigm(
    p: &ParadigmResponse,
    attestations: &[Attestation],
    attribution: Option<&str>,
    styler: &Styler,
    quiet: bool,
) -> Result<(), CliError> {
    let lines = format_paradigm_lines(p, styler, quiet);
    let carved = format_carved_line(attestations);
    if let Some((first, rest)) = lines.split_first() {
        write_stdout_line(first)?;
        if let Some(ref line) = carved {
            write_stdout_line(line)?;
        }
        for line in rest {
            write_stdout_line(line)?;
        }
    }
    if !quiet {
        for line in format_other_forms(p) {
            write_stdout_line(&line)?;
        }
    }
    for line in format_text_lines(p, styler) {
        write_stdout_line(&line)?;
    }
    if carved.is_some()
        && let Some(attr) = attribution
    {
        write_stdout_line("")?;
        write_stdout_line(attr)?;
    }
    Ok(())
}

fn is_convention(core: &Core, pairing_id: &str) -> bool {
    core.pairings()
        .iter()
        .any(|p| p.id == pairing_id && p.basis.kind == BasisKind::Convention)
}

/// Formats the first verse and the number of further ones: `Luke 2:35 and 3 more`.
fn format_verses(found: &TextOccurrence) -> String {
    let first = found.verses.first().map_or("", String::as_str);
    match found.places.saturating_sub(1) {
        0 => first.to_owned(),
        more => format!("{first} and {more} more"),
    }
}

/// Lists the forms that the source has without a place in the table.
fn format_other_forms(p: &ParadigmResponse) -> Vec<String> {
    if p.other_forms.is_empty() {
        return Vec::new();
    }
    let forms: Vec<&str> = p.other_forms.iter().map(|f| f.form.as_str()).collect();
    vec![String::new(), format!("Other forms: {}", forms.join(", "))]
}

/// Lists every form that the attesting text has, with its first verse.
fn format_text_lines(p: &ParadigmResponse, styler: &Styler) -> Vec<String> {
    let Some(text) = &p.text else {
        return Vec::new();
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let table = p.rows.iter().flat_map(|row| &row.forms);
    for form in table.chain(&p.other_forms) {
        let Some(found) = &form.in_text else {
            continue;
        };
        if !seen.insert(form.form.as_str()) {
            continue;
        }
        let note = match found.fit {
            TextFit::SeveralCells => "attested; fits several places in the table",
            TextFit::SeveralWords => "not counted: other words are spelled the same",
            _ => "attested",
        };
        rows.push(vec![
            format!("  {}", form.form),
            format_verses(found),
            note.to_owned(),
        ]);
    }
    let mut lines = vec![
        String::new(),
        styler.wrap("1", &format!("In the {} ({})", text.name, text.edition)),
    ];
    lines.extend(format_dynamic_rows_with_gap(&rows, 3, None));
    lines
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
    if p.rows.is_empty() && p.text_evidence.is_none() {
        if !quiet {
            if let Some(reason) = &p.no_table_reason {
                lines.push(format!("No inflection table: {reason}"));
            } else {
                lines.push("(no stored forms)".to_owned());
            }
        }
        return (lines, 0);
    }
    if let Some(evidence) = &p.text_evidence {
        lines.extend(format_text_evidence_lines(evidence));
        return (lines, 0);
    }
    lines.push(String::new());
    if let Some(def_lines) = extract_nominal_definite_grid(p, styler) {
        lines.extend(def_lines);
        (lines, 0)
    } else if let Some((cases, has_dual)) = extract_nominal_grid(p) {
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

pub fn print_analyse(
    res: &AnalyseResponse,
    lang: &str,
    styler: &Styler,
    quiet: bool,
) -> Result<(), CliError> {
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
            let src = match a.entry_id.as_deref().and_then(|id| id.split_once('/')) {
                Some((language, _)) if language != lang => {
                    format!("{src} ({})", lang_display_name(language))
                }
                _ => src.to_owned(),
            };
            let slot = if a.slot == "_" {
                "no inflection given".to_owned()
            } else {
                format!("{} ({})", human_slot(&a.slot), a.slot)
            };
            [
                display_lemma(&a.lemma, &a.label),
                a.entry_id.as_deref().unwrap_or("-").to_owned(),
                slot,
                match &a.in_text {
                    Some(found) => format!("{src}; {} {}", found.text, format_verses(found)),
                    None => src,
                },
            ]
        })
        .collect();
    print_aligned_rows_styled(&rows, styler)
}

pub fn print_compare(res: &CompareResponse, styler: &Styler, quiet: bool) -> Result<(), CliError> {
    match res {
        CompareResponse::Ambiguous(amb) => {
            write_stdout_line(&format!(
                "Ambiguous lemma '{}'; specify an entry ID:",
                amb.word
            ))?;
            let rows: Vec<[String; 5]> = amb
                .candidates
                .iter()
                .map(|c| {
                    [
                        c.id.clone(),
                        display_lemma(&c.lemma, &c.label),
                        human_pos_gender_class(c.pos, c.gender, c.class.as_deref()),
                        c.gloss_preview.clone(),
                        label_word(&c.label).to_owned(),
                    ]
                })
                .collect();
            print_aligned_rows(&rows)?;
            Ok(())
        }
        CompareResponse::Compared(data) => print_compare_table(data, styler, quiet),
    }
}

fn compare_output_width() -> Option<usize> {
    if let Ok(raw) = env::var("COLUMNS")
        && let Ok(cols) = raw.trim().parse::<usize>()
        && cols >= 20
    {
        return Some(cols);
    }
    None
}

fn format_compare_class(pos: Pos, gender: Option<Gender>, class: Option<&str>) -> String {
    let gender_str = gender.map(|g| match g {
        Gender::Masc => "masculine",
        Gender::Fem => "feminine",
        Gender::Neut => "neuter",
    });
    let cls_str = class.and_then(human_class);
    match (pos, gender_str, cls_str) {
        (Pos::Noun | Pos::Propn, Some(g), Some(c)) => format!("{g}, {c}"),
        (Pos::Noun | Pos::Propn, Some(g), None) => g.to_owned(),
        (Pos::Noun | Pos::Propn, None, Some(c)) => c,
        _ => human_pos_gender_class(pos, gender, class),
    }
}

fn format_compare_attestations(word: &wurda::CompareWord) -> String {
    let mut seen = Vec::new();
    for att in &word.attestations {
        if !seen.contains(&att.signum.as_str()) {
            seen.push(att.signum.as_str());
        }
    }
    if seen.is_empty() {
        "-".to_owned()
    } else {
        seen.join(", ")
    }
}

fn format_compare_case(scope: Option<CompareCaseScope>, forms: &[String]) -> String {
    if scope.is_none() {
        return String::new();
    }
    if forms.is_empty() {
        "-".to_owned()
    } else {
        forms.join(", ")
    }
}

fn print_compare_table(data: &CompareResult, styler: &Styler, quiet: bool) -> Result<(), CliError> {
    let labels = [
        "",
        "label",
        "runes",
        "meaning",
        "class",
        "alliterates on",
        "rhymes on",
        "attested in",
        "nominative",
        "accusative",
        "genitive",
        "dative",
    ];
    let gap = 2usize;

    let mut cols: Vec<[String; 12]> = Vec::with_capacity(data.words.len());
    let mut lemma_by_id: BTreeMap<&str, String> = BTreeMap::new();
    let mut adj_lemmas: Vec<String> = Vec::new();

    for w in &data.words {
        let head = display_lemma(&w.lemma, &w.label);
        lemma_by_id.insert(w.entry_id.as_str(), w.lemma.clone());
        if w.cases.scope == Some(CompareCaseScope::StrongMasculineSingular) {
            adj_lemmas.push(w.lemma.clone());
        }
        let runes = match &w.runes {
            Some(r) => format!("{r} {}", w.rune_count),
            None => "-".to_owned(),
        };
        let meaning = if w.meaning.is_empty() {
            "-".to_owned()
        } else {
            w.meaning.clone()
        };
        let class = format_compare_class(w.pos, w.gender, w.class.as_deref());
        let stave = match &w.stave {
            Some(StaveInfo::Consonant(c) | StaveInfo::Vowel(c)) => c.clone(),
            None => "-".to_owned(),
        };
        let rime = match &w.rime {
            Some(r) => format!("-{}{}- ({})", r.nucleus, r.coda, r.total),
            None => "-".to_owned(),
        };
        let attested_in = format_compare_attestations(w);
        cols.push([
            head,
            label_word(&w.label).to_owned(),
            runes,
            meaning,
            class,
            stave,
            rime,
            attested_in,
            format_compare_case(w.cases.scope, &w.cases.nominative),
            format_compare_case(w.cases.scope, &w.cases.accusative),
            format_compare_case(w.cases.scope, &w.cases.genitive),
            format_compare_case(w.cases.scope, &w.cases.dative),
        ]);
    }

    let label_width = labels
        .iter()
        .map(|l| display_width_ansi(l))
        .max()
        .unwrap_or(0);
    let col_widths: Vec<usize> = cols
        .iter()
        .map(|col| {
            col.iter()
                .map(|cell| display_width_ansi(cell))
                .max()
                .unwrap_or(0)
        })
        .collect();

    let max_width = compare_output_width();
    let mut blocks: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut current_width = label_width;
    for (idx, &w) in col_widths.iter().enumerate() {
        let next_width = current_width + gap + w;
        if let Some(limit) = max_width
            && !current.is_empty()
            && next_width > limit
        {
            blocks.push(current);
            current = vec![idx];
            current_width = label_width + gap + w;
        } else {
            current.push(idx);
            current_width = next_width;
        }
    }
    if !current.is_empty() {
        blocks.push(current);
    }

    for (block_idx, block) in blocks.iter().enumerate() {
        if block_idx > 0 {
            write_stdout_line("")?;
        }
        for (row_idx, row_label) in labels.iter().enumerate() {
            let mut line = String::new();
            let pad = label_width.saturating_sub(display_width_ansi(row_label));
            line.push_str(row_label);
            for _ in 0..pad {
                line.push(' ');
            }
            for (pos, &col_idx) in block.iter().enumerate() {
                let cell = &cols[col_idx][row_idx];
                for _ in 0..gap {
                    line.push(' ');
                }
                if row_idx == 0 {
                    line.push_str(&styler.wrap("1", cell));
                } else {
                    line.push_str(cell);
                }
                if pos + 1 < block.len() {
                    let cell_pad = col_widths[col_idx].saturating_sub(display_width_ansi(cell));
                    for _ in 0..cell_pad {
                        line.push(' ');
                    }
                }
            }
            write_stdout_line(line.trim_end())?;
        }
    }

    let has_notes = !adj_lemmas.is_empty()
        || !data.alliteration_groups.is_empty()
        || !data.rhyme_groups.is_empty();
    if has_notes {
        write_stdout_line("")?;
    }
    if !adj_lemmas.is_empty() {
        write_stdout_line(&format!(
            "Case forms for {}: strong masculine singular.",
            adj_lemmas.join(", ")
        ))?;
    }
    for group in &data.alliteration_groups {
        let names: Vec<&str> = group
            .entry_ids
            .iter()
            .filter_map(|id| lemma_by_id.get(id.as_str()).map(String::as_str))
            .collect();
        let on_label = if group.is_vowel {
            "vowels"
        } else {
            group.stave.as_str()
        };
        write_stdout_line(&format!(
            "Alliterate together on {on_label}: {}",
            names.join(", ")
        ))?;
    }
    for group in &data.rhyme_groups {
        let names: Vec<&str> = group
            .entry_ids
            .iter()
            .filter_map(|id| lemma_by_id.get(id.as_str()).map(String::as_str))
            .collect();
        write_stdout_line(&format!(
            "Rhyme together on -{}{}-: {}",
            group.rime.nucleus,
            group.rime.coda,
            names.join(", ")
        ))?;
    }

    if !quiet {
        if !data.inscriptions_sources.is_empty() {
            write_stdout_line("")?;
            for src in &data.inscriptions_sources {
                write_stdout_line(&src.attribution)?;
            }
        } else if let Some(src) = &data.inscriptions_source {
            write_stdout_line("")?;
            write_stdout_line(&src.attribution)?;
        }
    }

    Ok(())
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
        let letters: Vec<String> = res
            .glyphs
            .iter()
            .filter_map(|g| g.char.map(|c| c.to_string()))
            .collect();
        let letter_map = build_letter_display_map(core);
        print_write_trace(&res.trace, &letters, Some(&letter_map), styler)?;
    }
    if !res.variants.is_empty() {
        write_stdout_line("")?;
        write_stdout_line(&styler.wrap("1", "Variants"))?;
        let var_rows: Vec<[String; 3]> = res
            .variants
            .iter()
            .map(|v| {
                [
                    format!("  {}", v.script_name),
                    v.text.clone(),
                    if is_convention(core, &v.pairing_id) {
                        format!("{}  a convention of Wurda", v.transliteration)
                    } else {
                        v.transliteration.clone()
                    },
                ]
            })
            .collect();
        print_aligned_rows(&var_rows)?;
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

pub fn print_bindrunes(res: &wurda::BindrunesResponse, styler: &Styler) -> Result<(), CliError> {
    write_stdout_line(&styler.wrap("1", &format!("Bindrunes ({})", res.script)))?;
    if res.combinations.is_empty() {
        write_stdout_line("No bindrune data for this script.")?;
    } else {
        let rows: Vec<[String; 4]> = res
            .combinations
            .iter()
            .map(|c| {
                let joined = c
                    .runes
                    .chars()
                    .map(|ch| ch.to_string())
                    .collect::<Vec<_>>()
                    .join("\u{200D}");
                [
                    format!("  {joined}"),
                    c.letters.clone(),
                    format!("{} finds", c.finds),
                    if c.drawn {
                        "drawn".to_owned()
                    } else {
                        "no shape yet".to_owned()
                    },
                ]
            })
            .collect();
        print_aligned_rows(&rows)?;
    }
    write_stdout_line(&format!(
        "Source: {}, {} ({}).",
        res.source.database, res.source.institution, res.source.licence
    ))?;
    Ok(())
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
    if !info.inscriptions_packs.is_empty() {
        write_stdout_line(&styler.wrap("1", "Inscriptions packs"))?;
        for ip in &info.inscriptions_packs {
            let label = ip.corpus_id.as_deref().unwrap_or("inscriptions");
            write_stdout_line(&format!(
                "  {label}  {}  {} inscriptions, {} tokens, {} direct, {} compound, {} attested entries  {}",
                ip.data_version,
                ip.counts.inscriptions,
                ip.counts.tokens,
                ip.counts.accepted_direct,
                ip.counts.accepted_compound,
                ip.counts.attested_entries,
                ip.source.licence
            ))?;
        }
    } else if let Some(ip) = &info.inscriptions_pack {
        write_stdout_line(&styler.wrap("1", "Inscriptions pack"))?;
        write_stdout_line(&format!(
            "  {}  {} inscriptions, {} tokens, {} direct, {} compound, {} attested entries  {}",
            ip.data_version,
            ip.counts.inscriptions,
            ip.counts.tokens,
            ip.counts.accepted_direct,
            ip.counts.accepted_compound,
            ip.counts.attested_entries,
            ip.source.licence
        ))?;
    }
    if !info.licences.is_empty() {
        write_stdout_line(&format!("Licences: {}", info.licences.join("; ")))?;
    }
    if !info.attribution.is_empty() {
        write_stdout_line(&format!("Attribution: {}", info.attribution.join("; ")))?;
    }
    Ok(())
}

fn build_letter_display_map(core: &Core) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for script in core.scripts() {
        for letter in script.letters {
            let display = letter.char.unwrap_or_else(|| {
                letter
                    .id
                    .split('.')
                    .next_back()
                    .unwrap_or(&letter.id)
                    .to_owned()
            });
            map.insert(letter.id, display);
        }
    }
    map
}

fn replace_letter_ids(text: &str, letter_map: &BTreeMap<String, String>) -> String {
    if !text.contains('.') {
        return text.to_owned();
    }
    let mut out = Vec::new();
    for tok in text.split_whitespace() {
        let clean = tok.trim_matches(|c: char| matches!(c, ',' | ';' | '(' | ')' | '.'));
        if let Some(display) = letter_map.get(clean) {
            out.push(tok.replace(clean, display));
        } else {
            out.push(tok.to_owned());
        }
    }
    out.join(" ")
}

pub(crate) fn print_write_trace(
    trace: &[TraceStepInfo],
    letters: &[String],
    letter_map: Option<&BTreeMap<String, String>>,
    styler: &Styler,
) -> Result<(), CliError> {
    if trace.is_empty() {
        return Ok(());
    }
    write_stdout_line("")?;
    write_stdout_line(&styler.wrap("1", "Trace"))?;
    let orig_text = trace
        .iter()
        .find(|t| t.stage == TraceStage::Segment)
        .map(|t| t.before.as_str());
    let mut trace_rows: Vec<[String; 2]> = Vec::new();
    for t in trace {
        if t.rule.ends_with(".letters") {
            continue;
        }
        if t.stage == TraceStage::Segment {
            trace_rows.push([format!("  {}", t.after), t.note.clone()]);
        } else {
            trace_rows.push([
                format!("  {}", t.rule),
                format_trace_note(t, orig_text, letter_map),
            ]);
        }
    }
    if !letters.is_empty() {
        trace_rows.push([format!("  {}", letters.join(" ")), "letters".to_owned()]);
    }
    print_aligned_rows(&trace_rows)
}

fn format_trace_note(
    t: &TraceStepInfo,
    orig_text: Option<&str>,
    letter_map: Option<&BTreeMap<String, String>>,
) -> String {
    let after_display = letter_map
        .map(|m| replace_letter_ids(&t.after, m))
        .unwrap_or_else(|| t.after.clone());
    let note_raw = t.note.trim_end_matches('.');
    let note = letter_map
        .map(|m| replace_letter_ids(note_raw, m))
        .unwrap_or_else(|| note_raw.to_owned());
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
        note
    } else {
        format!("{} -> {after_display} ({note})", t.before)
    }
}

fn format_toggle(t: &RuleToggleInfo) -> String {
    let custom = match (t.rule.as_str(), t.active) {
        ("eld.nasal-stop-written", true) => Some("with the nasal written"),
        ("yf.ei-i", true) => Some("with ei written as i"),
        ("yf.ey-u", true) => Some("with ey written as u"),
        ("yf.nasal-velar-stop-written", true) => Some("with n written before k or g"),
        ("yf.nasal-nonvelar-stop-omitted", true) => {
            Some("with m or n omitted before p, b, t, or d")
        }
        ("yf.o-ass", true) => Some("with oral o written as the fourth rune"),
        ("yf.o-ogonek-o", true) => Some("with ǫ written as the fourth rune"),
        ("yf.o-ogonek-u", true) => Some("with ǫ written as the u rune"),
        ("yf.ok-uk", true) => Some("with ok written uk"),
        ("yf.ok-ok", true) => Some("with ok written ok"),
        ("yf.r-yr", true) => Some("with the yr rune (R) for word-final r"),
        ("med.nasal-velar-stop-omitted", true) => Some("with n omitted before k or g"),
        ("med.nasal-nonvelar-stop-omitted", true) => {
            Some("with m or n omitted before p, b, t, or d")
        }
        ("med.s-long", true) => Some("with long-branch s (ᛋ)"),
        ("med.y-dotted", true) => Some("with dotted u (ᚤ) for y"),
        ("med.v-dotted", true) => Some("with dotted f (ᚡ) for v"),
        ("med.eth-dotted", true) => Some("with dotted þ (ᚧ) for ð"),
        ("med.e-ae", true) => Some("with the æ rune (ᛅ) for e"),
        ("med.g-k", true) => Some("with undotted k (ᚴ) for g"),
        ("med.d-t", true) => Some("with undotted t (ᛏ) for d"),
        ("med.p-b", true) => Some("with undotted b (ᛒ) for p"),
        _ => None,
    };
    if let Some(desc) = custom {
        if t.rule.starts_with("med.") {
            return desc.to_owned();
        }
        return format!("{desc} ({})", t.rule);
    }
    let base = t
        .rule
        .split('.')
        .next_back()
        .unwrap_or(&t.rule)
        .replace('-', " ");
    let prefix = if t.active { "with" } else { "without" };
    if t.rule.starts_with("med.") {
        return format!("{prefix} {base}");
    }
    format!("{prefix} {base} ({})", t.rule)
}

fn format_basis_summary(res: &WriteResponse, core: &Core) -> String {
    let (lang_code, script_code) = res
        .pairing
        .id
        .split_once('.')
        .unwrap_or((&res.pairing.id, ""));
    let lang_name = lang_display_name(lang_code);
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
    let first_sentence = first_basis_sentence(&res.basis.text);
    // A script known from manuscripts, such as the Gothic alphabet.
    if res.basis.text.contains("manuscripts") {
        return format!("{lang_name} in the {script_name}: {first_sentence}");
    }
    if let Some(after_from) = res.basis.text.find("from the ")
        && let Some(rel_end) = res.basis.text[after_from..].find("century")
    {
        let raw_period =
            &res.basis.text[after_from + "from the ".len()..after_from + rel_end + "century".len()];
        let period = raw_period.replace("to the ", "to ");
        let link = match res.basis.kind {
            BasisKind::Inscriptions => String::new(),
            _ => format!("{kind_phrase} "),
        };
        return format!(
            "{lang_name} in {script_name}, {link}based on inscriptions of the {period}"
        );
    }
    format!("{lang_name} in {script_name} ({kind_phrase}): {first_sentence}")
}

fn first_basis_sentence(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut paren_depth: usize = 0;
    for (idx, &b) in bytes.iter().enumerate() {
        match b {
            b'(' => paren_depth += 1,
            b')' => paren_depth = paren_depth.saturating_sub(1),
            b'.' if paren_depth == 0 && bytes.get(idx + 1) == Some(&b' ') => {
                let prefix = &text[..idx];
                let last_word = prefix
                    .rsplit(|c: char| c.is_whitespace() || c == '(')
                    .next()
                    .unwrap_or("");
                if matches!(last_word, "c" | "cf" | "p" | "pp" | "e.g" | "i.e") {
                    continue;
                }
                return prefix.trim().trim_end_matches('.');
            }
            _ => {}
        }
    }
    text.trim().trim_end_matches('.')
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

fn extract_nominal_definite_grid(p: &ParadigmResponse, styler: &Styler) -> Option<Vec<String>> {
    let mut has_def = false;
    let mut order = Vec::new();
    // Columns: [Sg Ind, Sg Def, Pl Ind, Pl Def]
    let mut grid: BTreeMap<String, [Vec<&str>; 4]> = BTreeMap::new();
    for row in &p.rows {
        let (mut case, mut num, mut def) = (None, None, None);
        for part in row.slot.split('|') {
            match part.split_once('=')? {
                ("Case", v) => case = Some(human_case(v)),
                ("Number", v) => num = Some(v),
                ("Definite", v) => def = Some(v),
                _ => return None,
            }
        }
        let (Some(c), Some(n), Some(d)) = (case, num, def) else {
            return None;
        };
        if d == "Def" {
            has_def = true;
        }
        let col = match (n, d) {
            ("Sing", "Ind") => 0,
            ("Sing", "Def") => 1,
            ("Plur", "Ind") => 2,
            ("Plur", "Def") => 3,
            _ => return None,
        };
        if !grid.contains_key(&c) {
            order.push(c.clone());
        }
        grid.entry(c).or_default()[col].extend(row.forms.iter().map(|f| f.form.as_str()));
    }
    if !has_def || order.is_empty() {
        return None;
    }

    let mut four_col: Vec<Vec<String>> = Vec::with_capacity(order.len() + 1);
    four_col.push(vec![
        "".into(),
        "Sg ind.".into(),
        "Sg def.".into(),
        "Pl ind.".into(),
        "Pl def.".into(),
    ]);
    for c in &order {
        let cols = &grid[c];
        four_col.push(vec![
            c.clone(),
            join_cell(&cols[0]),
            join_cell(&cols[1]),
            join_cell(&cols[2]),
            join_cell(&cols[3]),
        ]);
    }
    let wide = format_dynamic_rows_with_gap(&four_col, 2, None);
    if wide.iter().all(|l| display_width_ansi(l) <= 80) {
        return Some(wide);
    }

    let ind_rows: Vec<(&str, Vec<String>)> = order
        .iter()
        .map(|c| {
            let cols = &grid[c];
            (c.as_str(), vec![join_cell(&cols[0]), join_cell(&cols[2])])
        })
        .collect();
    let def_rows: Vec<(&str, Vec<String>)> = order
        .iter()
        .map(|c| {
            let cols = &grid[c];
            (c.as_str(), vec![join_cell(&cols[1]), join_cell(&cols[3])])
        })
        .collect();
    Some(join_sections(vec![
        format_paradigm_block("Indefinite", &["Singular", "Plural"], &ind_rows, styler),
        format_paradigm_block("Definite", &["Singular", "Plural"], &def_rows, styler),
    ]))
}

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
    // Old English has one form for all persons in these cells.
    ("singular", "", "Sing"),
    ("plural", "", "Plur"),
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

    let mut non_finite: [Vec<&str>; 5] = Default::default();
    // Block 0: Present active (Ind, Sub, Imp)
    // Block 1: Past active (Ind, Sub)
    // Block 2: Present passive / mediopassive (Ind, Sub, Imp)
    // Block 3: Past mediopassive (Ind, Sub)
    let mut pres_act: [[Vec<&str>; 3]; VERB_PERSON_ROWS.len()] = Default::default();
    let mut past_act: [[Vec<&str>; 2]; VERB_PERSON_ROWS.len()] = Default::default();
    let mut pres_pass: [[Vec<&str>; 2]; VERB_PERSON_ROWS.len()] = Default::default();
    let mut pres_mid: [[Vec<&str>; 3]; VERB_PERSON_ROWS.len()] = Default::default();
    let mut past_mid: [[Vec<&str>; 2]; VERB_PERSON_ROWS.len()] = Default::default();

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
        if pairs.len() == 2
            && ud_get(&pairs, "VerbForm") == Some("Inf")
            && ud_get(&pairs, "Case") == Some("Dat")
        {
            non_finite[4].extend(forms);
            used[idx] = true;
            matched_any = true;
            continue;
        }
        if pairs.len() == 2
            && ud_get(&pairs, "VerbForm") == Some("Inf")
            && ud_get(&pairs, "Voice") == Some("Mid")
        {
            non_finite[3].extend(forms);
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
        let person = ud_get(&pairs, "Person").unwrap_or_default();
        let expected = if person.is_empty() { 5 } else { 6 };
        if pairs.len() == expected && ud_get(&pairs, "VerbForm") == Some("Fin") {
            let (Some(tense), Some(voice), Some(mood), Some(num)) = (
                ud_get(&pairs, "Tense"),
                ud_get(&pairs, "Voice"),
                ud_get(&pairs, "Mood"),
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
                ("Pres", "Mid", "Ind") => pres_mid[row_idx][0].extend(forms),
                ("Pres", "Mid", "Sub") => pres_mid[row_idx][1].extend(forms),
                ("Pres", "Mid", "Imp") => pres_mid[row_idx][2].extend(forms),
                ("Past", "Mid", "Ind") => past_mid[row_idx][0].extend(forms),
                ("Past", "Mid", "Sub") => past_mid[row_idx][1].extend(forms),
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
    let nf_labels = [
        "Infinitive",
        "Present participle",
        "Past participle",
        "Infinitive (-sk)",
        "Inflected infinitive",
    ];
    let nf_parts: Vec<String> = nf_labels
        .iter()
        .zip(non_finite.iter())
        .filter(|(_, forms)| !forms.is_empty())
        .map(|(label, forms)| format!("{label} {}", forms.join(", ")))
        .collect();
    if !nf_parts.is_empty() {
        let joined = nf_parts.join("   ");
        if display_width(&joined) <= 80 {
            sections.push(vec![joined]);
        } else {
            let mut nf_lines = Vec::new();
            let mut current = String::new();
            for part in nf_parts {
                if current.is_empty() {
                    current = part;
                } else if display_width(&current) + 3 + display_width(&part) <= 80 {
                    current.push_str("   ");
                    current.push_str(&part);
                } else {
                    nf_lines.push(current);
                    current = part;
                }
            }
            if !current.is_empty() {
                nf_lines.push(current);
            }
            sections.push(nf_lines);
        }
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

    let pres_mid_rows: Vec<(&str, Vec<String>)> = VERB_PERSON_ROWS
        .iter()
        .zip(pres_mid.iter())
        .filter(|(_, cells)| cells.iter().any(|c| !c.is_empty()))
        .map(|(&(label, _, _), cells)| (label, cells.iter().map(|c| join_cell(c)).collect()))
        .collect();
    if !pres_mid_rows.is_empty() {
        sections.push(format_paradigm_block(
            "Present -sk (mediopassive)",
            &["Indicative", "Subjunctive", "Imperative"],
            &pres_mid_rows,
            styler,
        ));
    }

    let past_mid_rows: Vec<(&str, Vec<String>)> = VERB_PERSON_ROWS
        .iter()
        .zip(past_mid.iter())
        .filter(|(_, cells)| cells.iter().any(|c| !c.is_empty()))
        .map(|(&(label, _, _), cells)| (label, cells.iter().map(|c| join_cell(c)).collect()))
        .collect();
    if !past_mid_rows.is_empty() {
        sections.push(format_paradigm_block(
            "Past -sk (mediopassive)",
            &["Indicative", "Subjunctive"],
            &past_mid_rows,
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
        (LabelKind::Attested, _)
            if !label.dictionary_sources.is_empty() && label.inscriptions.is_empty() =>
        {
            format!("attested ({})", label.dictionary_sources.join(", "))
        }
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
        SourceInfo::Work { work, locator } => {
            if work == "richthofen-1840" {
                let name = wurda::labels::work_name(work);
                format!("{name}, {locator}")
            } else {
                format!("{work}, {locator}")
            }
        }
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

/// Names a stem type. The part after a hyphen tells how a table differs from the plain type.
fn human_stem(stem: &str) -> String {
    match stem {
        "irreg" => "irregular".to_owned(),
        "cons" => "consonant stem".to_owned(),
        "a-u" => "a-stem, -u in the plural".to_owned(),
        "o-u" => "o-stem in -u".to_owned(),
        "o-nes" => "o-stem in -nes".to_owned(),
        "i-long" | "u-long" => format!("{}-stem, long syllable", &stem[..1]),
        "ig" => "a-stem in -iġ".to_owned(),
        _ => format!("{stem}-stem"),
    }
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
        return Some(human_stem(stem));
    }
    if let Some(rest) = cls.strip_prefix("adj.") {
        return Some(human_stem(rest));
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
            in_text: None,
            form: form.to_owned(),
            runic_text: None,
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
            other_forms: Vec::new(),
            text: None,
            entry_id: entry_id.to_owned(),
            language: "gem-pro".to_owned(),
            lemma: lemma.to_owned(),
            pos,
            gender: None,
            class: class.map(str::to_owned),
            no_table_reason: None,
            rows,
            text_evidence: None,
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
        assert_eq!(display_width("ᛆ\u{200D}ᚱ"), 2);
        assert_eq!(super::display_width_ansi("\x1b[1mᛆ\u{200D}ᚱ\x1b[0m"), 2);
    }

    #[test]
    fn highlight_span_keeps_bindrune_whole() {
        let text = "ᚠ ᛆ\u{200D}ᚱ ᛌ";
        let start = text.find('ᛆ').unwrap();
        let plain = Styler { color: false };
        let res = super::highlight_span(
            text,
            super::ErrorSpan {
                start,
                end: start + 'ᛆ'.len_utf8(),
            },
            &plain,
        );
        assert_eq!(res, "ᚠ [[ᛆ\u{200D}ᚱ]] ᛌ");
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

    const PINNED_LANGUAGE_NAMES_COMMIT: &str = "815ac1e070317d38caedc63c7e89035301dfe2b3";
    const PINNED_LANGUAGE_NAMES_SHA256: &str =
        "c7513c559679794e6f4a33dd77a7e4f2036c554434d31e1f596d761268835383";

    // Minimal FIPS 180-4 SHA-256 for verifying the vendored TSV without adding a runtime dependency.
    fn sha256_hex(data: &[u8]) -> String {
        const K: [u32; 64] = [
            0x428a_2f98,
            0x7137_4491,
            0xb5c0_fbcf,
            0xe9b5_dba5,
            0x3956_c25b,
            0x59f1_11f1,
            0x923f_82a4,
            0xab1c_5ed5,
            0xd807_aa98,
            0x1283_5b01,
            0x2431_85be,
            0x550c_7dc3,
            0x72be_5d74,
            0x80de_b1fe,
            0x9bdc_06a7,
            0xc19b_f174,
            0xe49b_69c1,
            0xefbe_4786,
            0x0fc1_9dc6,
            0x240c_a1cc,
            0x2de9_2c6f,
            0x4a74_84aa,
            0x5cb0_a9dc,
            0x76f9_88da,
            0x983e_5152,
            0xa831_c66d,
            0xb003_27c8,
            0xbf59_7fc7,
            0xc6e0_0bf3,
            0xd5a7_9147,
            0x06ca_6351,
            0x1429_2967,
            0x27b7_0a85,
            0x2e1b_2138,
            0x4d2c_6dfc,
            0x5338_0d13,
            0x650a_7354,
            0x766a_0abb,
            0x81c2_c92e,
            0x9272_2c85,
            0xa2bf_e8a1,
            0xa81a_664b,
            0xc24b_8b70,
            0xc76c_51a3,
            0xd192_e819,
            0xd699_0624,
            0xf40e_3585,
            0x106a_a070,
            0x19a4_c116,
            0x1e37_6c08,
            0x2748_774c,
            0x34b0_bcb5,
            0x391c_0cb3,
            0x4ed8_aa4a,
            0x5b9c_ca4f,
            0x682e_6ff3,
            0x748f_82ee,
            0x78a5_636f,
            0x84c8_7814,
            0x8cc7_0208,
            0x90be_fffa,
            0xa450_6ceb,
            0xbef9_a3f7,
            0xc671_78f2,
        ];
        let mut h: [u32; 8] = [
            0x6a09_e667,
            0xbb67_ae85,
            0x3c6e_f372,
            0xa54f_f53a,
            0x510e_527f,
            0x9b05_688c,
            0x1f83_d9ab,
            0x5be0_cd19,
        ];
        let bit_len = (data.len() as u64) * 8;
        let mut msg = data.to_vec();
        msg.push(0x80);
        while (msg.len() % 64) != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());
        for chunk in msg.as_chunks::<64>().0 {
            let mut w = [0u32; 64];
            for (i, word) in w.iter_mut().take(16).enumerate() {
                *word = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let t1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            h[0] = h[0].wrapping_add(a);
            h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c);
            h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e);
            h[5] = h[5].wrapping_add(f);
            h[6] = h[6].wrapping_add(g);
            h[7] = h[7].wrapping_add(hh);
        }
        h.iter().map(|w| format!("{w:08x}")).collect()
    }

    fn make_desc(
        lang: &str,
        term: &str,
        uncertain: bool,
        children: Vec<wurda::DescendantInfo>,
    ) -> wurda::DescendantInfo {
        make_desc_roman(lang, term, None, uncertain, children)
    }

    fn make_desc_roman(
        lang: &str,
        term: &str,
        roman: Option<&str>,
        uncertain: bool,
        children: Vec<wurda::DescendantInfo>,
    ) -> wurda::DescendantInfo {
        wurda::DescendantInfo {
            lang: lang.to_owned(),
            term: term.to_owned(),
            roman: roman.map(str::to_owned),
            target_id: None,
            uncertain,
            source: wurda::SourceInfo::Wiktionary {
                page: "test".to_owned(),
                url: "https://example.org".to_owned(),
                dump_date: "2026-10-01".to_owned(),
            },
            review: wurda::ReviewInfo {
                status: wurda::ReviewStatus::Imported,
                by: None,
                date: None,
            },
            children,
        }
    }

    #[test]
    fn vendored_language_names_tsv_is_valid_and_matches_pinned_commit() {
        let tsv = include_str!("../language-names.tsv");
        let mut lines = tsv.lines();
        let comment = lines.next().expect("comment line");
        assert!(comment.contains("Wiktionary"), "missing source: {comment}");
        assert!(
            comment.contains("2026-10-01"),
            "missing dump date: {comment}"
        );
        assert!(
            comment.contains("CC BY-SA 4.0"),
            "missing licence: {comment}"
        );
        assert_eq!(lines.next(), Some("code\tname"));

        let mut prev_code = "";
        let mut count = 0usize;
        for line in lines {
            let (code, name) = line.split_once('\t').expect("tab-separated row");
            assert!(
                !code.is_empty() && !name.is_empty(),
                "empty field: {line:?}"
            );
            assert!(
                !name.contains('\t'),
                "unexpected extra tab in row: {line:?}"
            );
            assert!(
                code > prev_code,
                "codes must be strictly sorted: {prev_code:?} >= {code:?}"
            );
            prev_code = code;
            count += 1;
        }
        assert_eq!(count, 405);
        assert_eq!(wurda::language_name("ang"), Some("Old English"));
        assert_eq!(wurda::language_name("gmw-pro"), Some("Proto-West Germanic"));
        assert_eq!(wurda::language_name("gmq-pro"), Some("Proto-Norse"));
        assert_eq!(wurda::language_name("got"), Some("Gothic"));
        assert_eq!(wurda::language_name("non"), Some("Old Norse"));
        assert_eq!(wurda::language_name("ine-pro"), Some("Proto-Indo-European"));
        assert_eq!(wurda::language_name("la"), Some("Latin"));
        assert_eq!(wurda::language_name("unknown"), None);
        assert_eq!(wurda::language_name("und"), None);
        assert_eq!(
            sha256_hex(tsv.as_bytes()),
            PINNED_LANGUAGE_NAMES_SHA256,
            "vendored language-names.tsv differs from wurda-lexicon-data@{PINNED_LANGUAGE_NAMES_COMMIT}"
        );

        let sibling = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../wurda-lexicon-data/data/language-names.tsv");
        if sibling.is_file() {
            let sibling_bytes = std::fs::read(&sibling).expect("read sibling TSV");
            if sha256_hex(&sibling_bytes) == PINNED_LANGUAGE_NAMES_SHA256 {
                assert_eq!(tsv.as_bytes(), sibling_bytes.as_slice());
            }
        }
    }

    #[test]
    fn descendant_tree_merges_bottom_up_handles_uncertain_unknown_and_depth() {
        // Two `non` siblings with identical merged child subtree merge into one line;
        // a third with `uncertain = true` stays separate; an unknown code prints code alone;
        // Proto-Norse runes and Gothic script stay verbatim.
        let nodes = vec![
            make_desc(
                "gmq-pro",
                "*ᚹᚢᛚᚠᚨᛉ",
                false,
                vec![
                    make_desc(
                        "non",
                        "ulfr",
                        false,
                        vec![make_desc("is", "úlfur", false, vec![])],
                    ),
                    make_desc(
                        "non",
                        "úlfr",
                        false,
                        vec![make_desc("is", "úlfur", false, vec![])],
                    ),
                    make_desc(
                        "non",
                        "ulfr",
                        false,
                        vec![make_desc("is", "úlfur", false, vec![])],
                    ),
                    make_desc(
                        "non",
                        "olfr",
                        true,
                        vec![make_desc("is", "úlfur", false, vec![])],
                    ),
                    make_desc(
                        "non",
                        "alfr",
                        false,
                        vec![make_desc("fo", "úlvur", false, vec![])],
                    ),
                ],
            ),
            make_desc("got", "𐍅𐌿𐌻𐍆𐍃", false, vec![]),
            make_desc("zzz", "foo", false, vec![]),
        ];

        let full = super::format_descendant_tree_lines(&nodes, None);
        assert_eq!(
            full.join("\n"),
            concat!(
                "├─ gmq-pro  Proto-Norse  *ᚹᚢᛚᚠᚨᛉ\n",
                "│  ├─ non  Old Norse  ulfr, úlfr\n",
                "│  │  └─ is  Icelandic  úlfur\n",
                "│  ├─ non  Old Norse  olfr (uncertain)\n",
                "│  │  └─ is  Icelandic  úlfur\n",
                "│  └─ non  Old Norse  alfr\n",
                "│     └─ fo  Faroese  úlvur\n",
                "├─ got  Gothic  𐍅𐌿𐌻𐍆𐍃\n",
                "└─ zzz  foo",
            )
        );

        let depth1 = super::format_descendant_tree_lines(&nodes, Some(1));
        assert_eq!(
            depth1.join("\n"),
            concat!(
                "├─ gmq-pro  Proto-Norse  *ᚹᚢᛚᚠᚨᛉ\n",
                "│  └─ \u{2026} 6 more\n",
                "├─ got  Gothic  𐍅𐌿𐌻𐍆𐍃\n",
                "└─ zzz  foo",
            )
        );

        let depth2 = super::format_descendant_tree_lines(&nodes, Some(2));
        assert_eq!(
            depth2.join("\n"),
            concat!(
                "├─ gmq-pro  Proto-Norse  *ᚹᚢᛚᚠᚨᛉ\n",
                "│  ├─ non  Old Norse  ulfr, úlfr\n",
                "│  │  └─ \u{2026} 1 more\n",
                "│  ├─ non  Old Norse  olfr (uncertain)\n",
                "│  │  └─ \u{2026} 1 more\n",
                "│  └─ non  Old Norse  alfr\n",
                "│     └─ \u{2026} 1 more\n",
                "├─ got  Gothic  𐍅𐌿𐌻𐍆𐍃\n",
                "└─ zzz  foo",
            )
        );
    }

    #[test]
    fn descendant_tree_displays_optional_roman_spellings_verbatim() {
        let nodes = vec![
            make_desc_roman("gmq-pro", "ᚺᛟᚱᚾᚨ", Some("horna"), false, vec![]),
            make_desc_roman("got", "𐌷𐌰𐌿𐍂𐌽", Some("haurn"), false, vec![]),
            make_desc_roman("yi", "האָרן", Some("horn"), false, vec![]),
            make_desc_roman("gmq-pro", "*ᚺᛚᛖᚹᚨᛉ", Some("*hlewaʀ"), false, vec![]),
            make_desc_roman("gmw-pro", "*horn", None, false, vec![]),
        ];
        let lines = super::format_descendant_tree_lines(&nodes, None);
        assert_eq!(
            lines.join("\n"),
            concat!(
                "├─ gmq-pro  Proto-Norse  ᚺᛟᚱᚾᚨ (horna), *ᚺᛚᛖᚹᚨᛉ (*hlewaʀ)\n",
                "├─ got  Gothic  𐌷𐌰𐌿𐍂𐌽 (haurn)\n",
                "├─ yi  Yiddish  האָרן (horn)\n",
                "└─ gmw-pro  Proto-West Germanic  *horn",
            )
        );
    }

    #[test]
    #[ignore = "requires WURDA_FULL_PGMC_PACK pointing to the released Proto-Germanic pack"]
    fn full_pack_descendant_tree_counts_and_language_name_coverage() {
        use std::collections::BTreeSet;
        use std::sync::Arc;
        use wurda_lexicon::Pack;

        let pack_path = std::env::var("WURDA_FULL_PGMC_PACK")
            .expect("set WURDA_FULL_PGMC_PACK to the released .wpk path");
        let bytes: Arc<[u8]> = Arc::from(std::fs::read(&pack_path).expect("read full pack"));
        let pack = Pack::open(Arc::clone(&bytes)).expect("open full pack");
        let core = wurda::Core::open_builtin(vec![bytes], true).expect("open core");

        fn collect_codes(nodes: &[wurda::DescendantInfo], out: &mut BTreeSet<String>) {
            for n in nodes {
                out.insert(n.lang.clone());
                collect_codes(&n.children, out);
            }
        }

        let mut codes = BTreeSet::new();
        for idx in 0..pack.entry_count() {
            let entry = pack.entry_by_index(idx).expect("entry");
            let res = core
                .entry(&wurda::EntryRequest {
                    id_or_lemma: entry.id().to_owned(),
                    language: None,
                    with_runes: false,
                })
                .expect("entry lookup");
            if let wurda::EntryResponse::Found(detail) = res {
                collect_codes(&detail.etymology.descendants, &mut codes);
            }
        }

        let missing: Vec<&String> = codes
            .iter()
            .filter(|c| c.as_str() != "und" && wurda::language_name(c).is_none())
            .collect();
        assert!(
            missing.is_empty(),
            "descendant language codes missing names: {missing:?}"
        );
        assert!(
            wurda::language_name("und").is_none(),
            "sentinel code `und` must fall back to code alone"
        );
        eprintln!(
            "Checked {} unique descendant language codes across {} entries (all named except sentinel `und`).",
            codes.len(),
            pack.entry_count()
        );

        for (lemma, expected_lines) in [("wulfaz", 45usize), ("fadēr", 41), ("berganą", 30)] {
            let res = core
                .entry(&wurda::EntryRequest {
                    id_or_lemma: lemma.to_owned(),
                    language: Some("gem-pro".to_owned()),
                    with_runes: false,
                })
                .expect("entry");
            let wurda::EntryResponse::Found(detail) = res else {
                panic!("expected single entry for {lemma}");
            };
            let lines = super::format_descendant_tree_lines(&detail.etymology.descendants, None);
            assert_eq!(
                lines.len(),
                expected_lines,
                "unexpected merged line count for {lemma}"
            );
        }

        let sibling = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../wurda-lexicon-data/data/language-names.tsv");
        if sibling.is_file() {
            let tsv = include_str!("../language-names.tsv");
            let sibling_bytes = std::fs::read(&sibling).expect("read sibling TSV");
            assert_eq!(
                tsv.as_bytes(),
                sibling_bytes.as_slice(),
                "vendored TSV must match ../wurda-lexicon-data/data/language-names.tsv"
            );
        }
    }

    #[test]
    fn dating_country_and_province_formatters_cover_rundata_patterns() {
        assert_eq!(super::format_dating_en("U"), "Proto-Norse period");
        assert_eq!(
            super::format_dating_en("U ca 160 (Imer 2007)"),
            "Proto-Norse period, ca 160 (Imer 2007)"
        );
        assert_eq!(
            super::format_dating_en("U 160-375/400 (Imer 2007)"),
            "Proto-Norse period, 160\u{2013}375/400 (Imer 2007)"
        );
        assert_eq!(
            super::format_dating_en("U 520/530-560/570 (Imer 2007) ; U 550-700 (Fv 2011)"),
            "Proto-Norse period, 520/530\u{2013}560/570 (Imer 2007); Proto-Norse period, 550\u{2013}700 (Fv 2011)"
        );
        assert_eq!(
            super::format_dating_en("U 400-500-t"),
            "Proto-Norse period, 400s\u{2013}500s"
        );
        assert_eq!(
            super::format_dating_en("U 400-t, något yngre än G 204"),
            "Proto-Norse period, 400s, slightly younger than G 204"
        );
        assert_eq!(
            super::format_dating_en("U ca 650 - ca 700"),
            "Proto-Norse period, ca 650\u{2013}ca 700"
        );
        assert_eq!(
            super::format_dating_en("U ej äldre än m 500-t"),
            "Proto-Norse period, not older than mid-500s"
        );
        assert_eq!(
            super::format_dating_en("U eller sentida?"),
            "Proto-Norse period or post-medieval?"
        );
        assert_eq!(
            super::format_dating_en("U s 400-t - b 500-t"),
            "Proto-Norse period, late 400s\u{2013}early 500s"
        );
        assert_eq!(
            super::format_dating_en("U/V 560/570-775/800 (Imer 2007)"),
            "Proto-Norse or Viking Age, 560/570\u{2013}775/800 (Imer 2007)"
        );
        assert_eq!(
            super::format_dating_en("U? (oviss datering)"),
            "Proto-Norse period? (uncertain dating)"
        );
        assert_eq!(
            super::format_dating_en(
                "U? föremålet är från 600-t, inskriften kan vara urnordisk eller övergångsform"
            ),
            "Proto-Norse period?, object from 600s, inscription may be Proto-Norse or transitional"
        );
        assert_eq!(
            super::format_dating_en("U? osäker datering"),
            "Proto-Norse period?, uncertain dating"
        );
        assert_eq!(
            super::format_dating_en("§A=U 375/400-560/570 (Imer 2007), §B=V"),
            "§A: Proto-Norse period, 375/400\u{2013}560/570 (Imer 2007), §B: Viking Age"
        );
        assert_eq!(
            super::format_dating_en("M 1100-1200"),
            "Medieval period, 1100\u{2013}1200"
        );
        assert_eq!(super::format_dating_en("V 800-t"), "Viking Age, 800s");
        for (raw, english) in [
            (
                "M andra hälften av 1200-t",
                "Medieval period, second half of the 1200s",
            ),
            ("M trol. s 1200-t", "Medieval period, probably late 1200s"),
            ("M m 1100-t - 1200", "Medieval period, mid-1100s - 1200"),
            (
                "M 1200-t möjl. äldre (D) el. yngre (F)",
                "Medieval period, 1200s possibly older (D) or younger (F)",
            ),
            (
                "M? Ej äldre än 1500-t",
                "Medieval period?, not older than 1500s",
            ),
            (
                "M ca 1200 eller lite senare",
                "Medieval period, ca 1200 or slightly later",
            ),
            ("M 1100-talets mitt", "Medieval period, mid-1100s"),
            (
                "M 1200-talets mitt eller något tidigare (stratigr.) (Fv 1972:98)",
                "Medieval period, mid-1200s or somewhat earlier (stratigraphic) (Fv 1972:98)",
            ),
            ("M 16 juli 1345", "Medieval period, 16 July 1345"),
            ("M 21 juni 1197 (?)", "Medieval period, 21 June 1197 (?)"),
            ("M början av 1100-t", "Medieval period, early 1100s"),
            ("M slutet av 1300-t", "Medieval period, late 1300s"),
            ("M mitten av 1100-t", "Medieval period, mid-1100s"),
            (
                "M, funnet i ett 1300-talslager",
                "Medieval period, found in a 1300s layer",
            ),
            (
                "V/M 1000-1200-tal",
                "Viking Age or medieval period, 1000s\u{2013}1200s",
            ),
            (
                "V kristen efter-Jelling",
                "Viking Age, Christian after Jelling",
            ),
            ("V för-Jelling", "Viking Age, pre-Jelling"),
            (
                "M? Eller från nyare tid?",
                "Medieval period?, Or from modern times?",
            ),
            (
                "M går ej att tidfästa närmare",
                "Medieval period, cannot be dated more closely",
            ),
            (
                "M 1200-t eller ngt äldre",
                "Medieval period, 1200s or somewhat older",
            ),
            (
                "M 1383 eller strax efter",
                "Medieval period, 1383 or shortly after",
            ),
            (
                "M hög-senmedeltid",
                "Medieval period, High to Late Middle Ages",
            ),
            ("M högmedeltid", "Medieval period, High Middle Ages"),
            ("M romansk", "Medieval period, Romanesque"),
            ("M senromansk", "Medieval period, late Romanesque"),
            ("M övergångstid", "Medieval period, transitional period"),
            ("M ev. renässans", "Medieval period, possibly Renaissance"),
            ("M troligen", "Medieval period, probably"),
            ("M äldre än 1198", "Medieval period, older than 1198"),
            (
                "M ca 1300, samtidig med N 297",
                "Medieval period, ca 1300, contemporary with N 297",
            ),
            (
                "V 990-1003 (myntet) 1000-1050 (runinskriften) (Imer 2007)",
                "Viking Age, 990\u{2013}1003 (coin) 1000\u{2013}1050 (runic inscription) (Imer 2007)",
            ),
        ] {
            assert_eq!(super::format_dating_en(raw), english);
        }

        assert_eq!(super::country_name("DK"), "Denmark");
        assert_eq!(super::country_name("SE"), "Sweden");
        assert_eq!(super::country_name("NO"), "Norway");
        assert_eq!(super::country_name("DE"), "Germany");
        assert_eq!(
            super::swedish_province_from_signum("Bo KJ73"),
            Some("Bohuslän")
        );
        assert_eq!(super::swedish_province_from_signum("DR 207"), None);
        assert_eq!(super::swedish_province_from_signum("SE 1"), None);

        let dr207_fp = wurda::InscriptionFindPlace {
            place: Some("Vimose".to_owned()),
            parish: Some("Næsbyhoved Broby sn".to_owned()),
            district: Some("Odense hd, Fyn".to_owned()),
            municipality: Some("Odense".to_owned()),
            country: Some("DK".to_owned()),
            coordinates: None,
            unknown_provenance: None,
        };
        assert_eq!(
            super::format_compact_find_place("DR 207", &dr207_fp).as_deref(),
            Some("Vimose, Fyn, Denmark")
        );
        assert_eq!(
            super::format_detail_find_place("DR 207", &dr207_fp).join(", "),
            "Vimose, Næsbyhoved Broby sn, Odense hd, Fyn, Denmark"
        );

        let bo_fp = wurda::InscriptionFindPlace {
            place: Some("Rö".to_owned()),
            parish: Some("Tanums sn".to_owned()),
            district: Some("Tanums hd".to_owned()),
            municipality: Some("Tanum".to_owned()),
            country: Some("SE".to_owned()),
            coordinates: None,
            unknown_provenance: None,
        };
        assert_eq!(
            super::format_compact_find_place("Bo KJ73", &bo_fp).as_deref(),
            Some("Rö, Bohuslän, Sweden")
        );
        assert_eq!(
            super::format_detail_find_place("Bo KJ73", &bo_fp).join(", "),
            "Rö, Tanums sn, Tanums hd, Bohuslän, Sweden"
        );
    }

    #[test]
    fn format_carved_line_dedupes_orders_compounds_and_caps_signums() {
        use wurda::{Attestation, AttestationKind};

        let make_att =
            |signum: &str, raw: &str, matched: &str, kind: AttestationKind| Attestation {
                inscription_id: signum.to_lowercase().replace(' ', "-"),
                signum: signum.to_owned(),
                object_type: None,
                object_type_sv: None,
                object_type_en: None,
                find_place: None,
                dating: String::new(),
                token_raw: raw.to_owned(),
                token_normalised: Some(raw.to_lowercase()),
                kind,
                matched_form: matched.to_owned(),
                reading: None,
                translation: None,
                basis: "sources_agree".to_owned(),
                sources: Vec::new(),
                corpus: None,
                corpus_label: None,
                region_label: None,
                source_url: None,
                period: None,
                source: None,
            };

        assert_eq!(super::format_carved_line(&[]), None);

        let harjaz = vec![
            make_att("DR 207", "harja", "harja", AttestationKind::Direct),
            make_att(
                "Bo KJ73",
                "swabaharjaz",
                "swabaharjaz",
                AttestationKind::Compound,
            ),
        ];
        assert_eq!(
            super::format_carved_line(&harjaz).as_deref(),
            Some("Carved: harja (DR 207), in swabaharjaz (Bo KJ73)")
        );

        let multi = vec![
            make_att("DR 1", "alu", "alu", AttestationKind::Direct),
            make_att("DR 1", "alu", "alu", AttestationKind::Direct),
            make_att("DR 2", "alu", "alu", AttestationKind::Direct),
            make_att("DR 3", "alu", "alu", AttestationKind::Direct),
            make_att("DR 4", "alu", "alu", AttestationKind::Direct),
            make_att("DR 5", "alu", "alu", AttestationKind::Direct),
            make_att("N KJ1", "Alu", "Alu", AttestationKind::Direct),
            make_att("Vg 1", "xalu", "xalu", AttestationKind::Compound),
        ];
        assert_eq!(
            super::format_carved_line(&multi).as_deref(),
            Some("Carved: alu (DR 1, DR 2, DR 3, and 2 more), Alu (N KJ1), in xalu (Vg 1)")
        );
    }
}
