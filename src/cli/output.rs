//! JSON envelope and human-readable CLI output formatting.

use std::collections::BTreeMap;
use std::env;
use std::io::IsTerminal;

use serde::Serialize;
use wurda::{
    AnalyseResponse, AnalysisSource, CoreInfo, EntryDetail, EntryResponse, Gender, Label,
    LabelKind, ParadigmResponse, Pos, SearchResponse, WurdaError,
};

use super::ColorMode;

#[derive(Serialize)]
struct JsonEnvelope<'a, T: Serialize> {
    format: u8,
    wurda: &'static str,
    command: &'a str,
    ok: bool,
    result: Option<T>,
    error: Option<&'a WurdaError>,
}

pub fn print_json_ok<T: Serialize>(command: &str, result: &T) {
    let env = JsonEnvelope {
        format: 1,
        wurda: wurda::version(),
        command,
        ok: true,
        result: Some(result),
        error: None,
    };
    if let Ok(json) = serde_json::to_string_pretty(&env) {
        println!("{json}");
    }
}

pub fn print_json_error(command: &str, err: &WurdaError) {
    let env: JsonEnvelope<'_, ()> = JsonEnvelope {
        format: 1,
        wurda: wurda::version(),
        command,
        ok: false,
        result: None,
        error: Some(err),
    };
    if let Ok(json) = serde_json::to_string_pretty(&env) {
        println!("{json}");
    }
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

pub fn print_search(res: &SearchResponse, info: &CoreInfo, styler: &Styler, quiet: bool) {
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
    print_aligned_rows_styled(&rows, styler);
    if !quiet {
        let noun = if res.hits.len() == 1 {
            "result"
        } else {
            "results"
        };
        let trunc = if res.truncated { " (truncated)" } else { "" };
        if info.attribution.is_empty() {
            println!("{} {noun}{trunc}.", res.hits.len());
        } else {
            println!(
                "{} {noun}{trunc}. Data: {}",
                res.hits.len(),
                info.attribution.join("; ")
            );
        }
    }
}

pub fn print_entry(res: &EntryResponse, styler: &Styler, quiet: bool) {
    match res {
        EntryResponse::Found(d) => print_entry_detail(d, styler, quiet),
        EntryResponse::Ambiguous(choices) => {
            if !quiet {
                println!(
                    "{}",
                    styler.wrap("1", &format!("Multiple entries match ({}):", choices.len()))
                );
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
            print_aligned_rows(&rows);
        }
    }
}

fn print_entry_detail(d: &EntryDetail, styler: &Styler, quiet: bool) {
    let head = display_lemma(&d.lemma, &d.label);
    let desc = human_pos_gender_class(d.pos, d.gender, d.class.as_deref());
    println!(
        "{} ({})  {desc}  {}",
        styler.wrap("1", &head),
        d.id,
        label_note(&d.label)
    );
    if let Some(runes) = &d.runes {
        println!("Runes: {} ({})", runes.text, runes.transliteration);
    }
    for (idx, sense) in d.senses.iter().enumerate() {
        let glosses: Vec<&str> = sense.glosses.iter().map(|g| g.text.as_str()).collect();
        if !glosses.is_empty() {
            println!("{}. {}", idx + 1, glosses.join("; "));
        }
    }
    if let Some(text) = &d.etymology.text {
        println!("Etymology: {text}");
    }
    if !d.etymology.links.is_empty() {
        let links: Vec<String> = d
            .etymology
            .links
            .iter()
            .map(|l| format!("{}: {}", l.lang, l.term.as_deref().unwrap_or("?")))
            .collect();
        println!("Links: {}", links.join(", "));
    }
    if !d.etymology.descendants.is_empty() {
        let desc_list: Vec<String> = d
            .etymology
            .descendants
            .iter()
            .map(|x| format!("{}: {}", x.lang, x.term))
            .collect();
        println!("Descendants: {}", desc_list.join(", "));
    }
    if !quiet {
        println!(
            "{}",
            styler.wrap("2", &format!("Status: {}", label_note(&d.label)))
        );
    }
}

pub fn print_paradigm(p: &ParadigmResponse, styler: &Styler, quiet: bool) {
    let head = display_lemma(&p.lemma, &p.label);
    let desc = human_pos_gender_class(p.pos, p.gender, p.class.as_deref());
    println!(
        "{} ({})",
        styler.wrap("1", &format!("{head}, {desc}")),
        p.entry_id
    );
    if p.rows.is_empty() {
        if !quiet {
            println!("(no stored forms)");
        }
        return;
    }
    println!();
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
        print_dynamic_rows(&rows, None);
    } else {
        let rows: Vec<[String; 2]> = p
            .rows
            .iter()
            .map(|r| {
                let forms: Vec<&str> = r.forms.iter().map(|f| f.form.as_str()).collect();
                [human_slot(&r.slot), forms.join(", ")]
            })
            .collect();
        print_aligned_rows(&rows);
    }
    if !quiet {
        println!(
            "\n{}",
            styler.wrap("2", &format!("Label: {}", label_note(&p.label)))
        );
    }
}

pub fn print_analyse(res: &AnalyseResponse, styler: &Styler, quiet: bool) {
    if res.analyses.is_empty() {
        if !quiet {
            println!("No analyses found for '{}'.", res.form);
        }
        return;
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
    print_aligned_rows_styled(&rows, styler);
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

fn print_aligned_rows<const N: usize>(rows: &[[String; N]]) {
    let dyn_rows: Vec<Vec<String>> = rows.iter().map(|r| r.to_vec()).collect();
    print_dynamic_rows(&dyn_rows, None);
}

fn print_aligned_rows_styled<const N: usize>(rows: &[[String; N]], styler: &Styler) {
    let dyn_rows: Vec<Vec<String>> = rows.iter().map(|r| r.to_vec()).collect();
    print_dynamic_rows(&dyn_rows, Some(styler));
}

fn print_dynamic_rows(rows: &[Vec<String>], bold_col0: Option<&Styler>) {
    let Some(cols) = rows.first().map(Vec::len) else {
        return;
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
        println!("{}", line.join("   "));
    }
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
    if let Some(cls) = class {
        if let Some(rest) = cls.strip_prefix("noun.") {
            let stem = rest
                .strip_suffix(".m")
                .or_else(|| rest.strip_suffix(".f"))
                .or_else(|| rest.strip_suffix(".n"))
                .unwrap_or(rest);
            parts.push(format!("{stem}-stem"));
        } else {
            parts.push(cls.to_owned());
        }
    }
    parts.join(", ")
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
