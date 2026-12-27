//! CLI subcommands for `rune`, `poem`, and `kennings`.

use clap::Args;
use serde_json::Value;
use wurda::{Core, KenningsRequest, PoemRequest, RuneRequest};

use super::{Cli, CliError, write_stdout_line};

#[derive(Debug, Args)]
pub struct RuneArgs {
    /// Rune sign (`ᚠ`), name (`fé`, `feoh`, `*fehu`), or `letter_id`.
    pub query: String,
    /// Optional script identifier filter.
    #[arg(long, value_name = "SCRIPT")]
    pub script: Option<String>,
}

#[derive(Debug, Args)]
pub struct PoemArgs {
    /// Poem id (`old-english`, `norwegian`, `icelandic`, `swedish`, `abecedarium`). Omit to list.
    pub id: Option<String>,
}

#[derive(Debug, Args)]
pub struct KenningsArgs {
    /// Rune sign, name, or `letter_id`.
    pub query: String,
    /// Optional script identifier filter.
    #[arg(long, value_name = "SCRIPT")]
    pub script: Option<String>,
    /// Include entries of kind `description` as well as `kenning`.
    #[arg(long)]
    pub all: bool,
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn print_raw_envelope(command: &str, result_json: &str) -> Result<(), CliError> {
    write_stdout_line(&format!(
        "{{\"format\":1,\"wurda\":\"{}\",\"command\":\"{command}\",\"ok\":true,\"result\":{result_json},\"error\":null}}",
        wurda::version()
    ))
}

fn parse_res(raw: &str) -> Result<Value, CliError> {
    serde_json::from_str(raw)
        .map_err(|e| CliError::data(format!("internal rune-lore JSON parse error: {e}")))
}

pub fn run_rune(core: &Core, cli: &Cli, args: &RuneArgs) -> Result<(), CliError> {
    let raw = core
        .rune_json(&RuneRequest {
            query: args.query.clone(),
            script: args.script.clone(),
        })
        .map_err(CliError::from_sdk)?;
    if cli.json {
        return print_raw_envelope("rune", &raw);
    }
    let res = parse_res(&raw)?;
    if let Some(notice) = s(&res, "pack_missing_notice") {
        write_stdout_line(notice)?;
    }
    if let Some(blocks) = res.get("blocks").and_then(Value::as_array) {
        for (i, blk) in blocks.iter().enumerate() {
            if i > 0 {
                write_stdout_line("")?;
            }
            let ch = s(blk, "char").unwrap_or("-");
            write_stdout_line(&format!(
                "=== {} ({}): {} [{}] ===",
                s(blk, "script_name").unwrap_or(""),
                s(blk, "script_id").unwrap_or(""),
                ch,
                s(blk, "letter_id").unwrap_or("")
            ))?;
            write_stdout_line(&format!("translit: {}", s(blk, "translit").unwrap_or("")))?;
            if let Some(sounds) = blk.get("sounds").and_then(Value::as_array)
                && !sounds.is_empty()
            {
                let ss: Vec<&str> = sounds.iter().filter_map(Value::as_str).collect();
                write_stdout_line(&format!("sounds: {}", ss.join(", ")))?;
            }
            if let Some(forms) = blk.get("forms").and_then(Value::as_array)
                && !forms.is_empty()
            {
                let fs: Vec<String> = forms
                    .iter()
                    .map(|f| {
                        let id = s(f, "id").unwrap_or("");
                        s(f, "char").map_or_else(|| id.to_owned(), |c| format!("{c} ({id})"))
                    })
                    .collect();
                write_stdout_line(&format!("forms: {}", fs.join(", ")))?;
            }
            write_stdout_line("names:")?;
            if let Some(names) = blk.get("names").and_then(Value::as_array) {
                for n in names {
                    let name = s(n, "name").unwrap_or("");
                    let mut tags = Vec::new();
                    if b(n, "description") {
                        tags.push("description");
                    } else if name.starts_with('*') {
                        tags.push("reconstructed");
                    } else {
                        tags.push("attested");
                    }
                    if b(n, "uncertain") {
                        tags.push("uncertain");
                    }
                    write_stdout_line(&format!(
                        "  {name} ({}; source: {}) [{}]",
                        s(n, "language").unwrap_or(""),
                        s(n, "source").unwrap_or(""),
                        tags.join(", ")
                    ))?;
                }
            }
            if let Some(m) = blk.get("meaning").filter(|v| v.is_object()) {
                let bsid = s(blk, "script_id").unwrap_or("");
                let via = s(blk, "meaning_script_id")
                    .filter(|ms| *ms != bsid)
                    .map(|ms| format!(" (from {ms})"))
                    .unwrap_or_default();
                let gloss = m
                    .get("meanings")
                    .and_then(|mm| mm.get("en"))
                    .and_then(|en| s(en, "gloss"))
                    .unwrap_or("(no gloss)");
                write_stdout_line(&format!(
                    "meaning{via} [{}]: {gloss}",
                    s(m, "status").unwrap_or("")
                ))?;
                if let Some(reason) = s(m, "unknown_reason") {
                    write_stdout_line(&format!("  reason: {reason}"))?;
                }
                if let Some(exps) = m.get("competing_explanations").and_then(Value::as_array) {
                    for ex in exps {
                        write_stdout_line(&format!(
                            "  - {} ({})",
                            s(ex, "proposal").unwrap_or(""),
                            s(ex, "proposed_by").unwrap_or("")
                        ))?;
                    }
                }
            }
            if let Some(stanzas) = blk.get("stanzas").and_then(Value::as_array)
                && !stanzas.is_empty()
            {
                write_stdout_line("rune poems:")?;
                for sm in stanzas {
                    let st = sm.get("stanza").unwrap_or(&Value::Null);
                    write_stdout_line(&format!(
                        "  [{} / {}] {}",
                        s(sm, "poem_name").unwrap_or(""),
                        s(sm, "script_id").unwrap_or(""),
                        s(st, "edition_text").unwrap_or("")
                    ))?;
                    if let Some(trs) = st.get("translations").and_then(Value::as_object) {
                        for (lang, tr) in trs {
                            let credit = s(tr, "credit")
                                .map(|c| format!(" ({c})"))
                                .unwrap_or_default();
                            let rights = s(tr, "rights")
                                .map(|r| format!(" [{r}]"))
                                .unwrap_or_default();
                            let status = s(tr, "status").unwrap_or("");
                            let prefix = if lang == "en" {
                                String::new()
                            } else {
                                format!("{lang}: ")
                            };
                            if let Some(txt) = s(tr, "text") {
                                write_stdout_line(&format!(
                                    "    {prefix}\"{txt}\" [{status}]{credit}{rights}"
                                ))?;
                            } else if let Some(note) = s(tr, "note") {
                                write_stdout_line(&format!("    {prefix}[{status}]: {note}"))?;
                            }
                        }
                    }
                }
            }
            if let Some(kennings) = blk.get("kennings").and_then(Value::as_array)
                && !kennings.is_empty()
            {
                write_stdout_line("kennings:")?;
                for k in kennings {
                    let en = k.get("translations").and_then(|t| t.get("en"));
                    let lit = en.and_then(|e| s(e, "literal")).unwrap_or("");
                    let status = en.and_then(|e| s(e, "status")).unwrap_or("");
                    let src = s(k, "stanza_id")
                        .or_else(|| s(k, "inscription_signum"))
                        .or_else(|| s(k, "source_kind"))
                        .unwrap_or("");
                    let mut meta = vec![src];
                    if !status.is_empty() {
                        meta.push(status);
                    }
                    if b(k, "kind_doubtful") {
                        meta.push("doubtful");
                    }
                    if b(k, "reading_uncertain") {
                        meta.push("uncertain");
                    }
                    write_stdout_line(&format!(
                        "  {}: \"{lit}\" ({})",
                        s(k, "normalised").unwrap_or(""),
                        meta.join("; ")
                    ))?;
                }
            }
            if let Some(inss) = blk.get("inscriptions").and_then(Value::as_array)
                && !inss.is_empty()
            {
                write_stdout_line("inscriptions:")?;
                for ins in inss {
                    let sig = s(ins, "inscription_signum")
                        .or_else(|| s(ins, "inscription_id"))
                        .unwrap_or("");
                    write_stdout_line(&format!(
                        "  {sig} [{}]: {}",
                        s(ins, "inscription_id").unwrap_or(""),
                        s(ins, "expression").unwrap_or("")
                    ))?;
                }
            }
            if let Some(rels) = blk.get("related_runes").and_then(Value::as_array)
                && !rels.is_empty()
            {
                write_stdout_line("other alphabets:")?;
                for r in rels {
                    let ch = s(r, "char").unwrap_or("-");
                    let lid = s(r, "letter_id").unwrap_or("");
                    let nm = s(r, "name").unwrap_or(lid);
                    let srcs: Vec<&str> = r
                        .get("sources")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(Value::as_str).collect())
                        .unwrap_or_default();
                    write_stdout_line(&format!(
                        "  {ch} {nm} ({}, {lid}; {}, source: {})",
                        s(r, "script_id").unwrap_or(""),
                        s(r, "kind").unwrap_or(""),
                        srcs.join(", ")
                    ))?;
                }
            }
        }
    }
    print_sources(&res)?;
    if let Some(lic) = s(&res, "licence") {
        write_stdout_line("")?;
        write_stdout_line(&format!("licence: {lic}"))?;
    }
    Ok(())
}

pub fn run_poem(core: &Core, cli: &Cli, args: &PoemArgs) -> Result<(), CliError> {
    let raw = core
        .poem_json(&PoemRequest {
            id: args.id.clone(),
        })
        .map_err(CliError::from_sdk)?;
    if cli.json {
        return print_raw_envelope("poem", &raw);
    }
    let res = parse_res(&raw)?;
    let Some(poem) = res.get("poem").filter(|v| v.is_object()) else {
        if let Some(poems) = res.get("poems").and_then(Value::as_array) {
            for p in poems {
                write_stdout_line(&format!(
                    "{}: {} ({}, {}, {} stanzas, script {})",
                    s(p, "id").unwrap_or(""),
                    s(p, "name").unwrap_or(""),
                    s(p, "language").unwrap_or(""),
                    s(p, "date").unwrap_or(""),
                    p.get("stanza_count").and_then(Value::as_u64).unwrap_or(0),
                    s(p, "script_id").unwrap_or("")
                ))?;
            }
        }
        write_stdout_line(&format!("licence: {}", s(&res, "licence").unwrap_or("")))?;
        return Ok(());
    };
    write_stdout_line(&format!(
        "{} ({})",
        s(poem, "name").unwrap_or(""),
        s(poem, "script_id").unwrap_or("")
    ))?;
    write_stdout_line(&format!(
        "{} · {} · {}",
        s(poem, "language").unwrap_or(""),
        s(poem, "date").unwrap_or(""),
        s(poem, "place").unwrap_or("")
    ))?;
    write_stdout_line("")?;
    if let Some(stanzas) = poem.get("stanzas").and_then(Value::as_array) {
        for st in stanzas {
            let runes: Vec<&str> = st
                .get("runes")
                .and_then(Value::as_array)
                .map(|rs| rs.iter().filter_map(|r| s(r, "rune_in_source")).collect())
                .unwrap_or_default();
            write_stdout_line(&format!(
                "{}. {} [{}]",
                st.get("order").and_then(Value::as_u64).unwrap_or(0),
                runes.join(" "),
                s(st, "id").unwrap_or("")
            ))?;
            write_stdout_line(&format!(
                "  printed ({}): {}",
                s(st, "edition_label").unwrap_or(""),
                s(st, "edition_text").unwrap_or("")
            ))?;
            if let Some(norm) = s(st, "normalised_text") {
                write_stdout_line(&format!("  normalised: {norm}"))?;
            }
            if let Some(trs) = st.get("translations").and_then(Value::as_object) {
                for (lang, tr) in trs {
                    let credit = s(tr, "credit")
                        .map(|c| format!(" ({c})"))
                        .unwrap_or_default();
                    let rights = s(tr, "rights")
                        .map(|r| format!(" [{r}]"))
                        .unwrap_or_default();
                    let url = s(tr, "source_url")
                        .map(|u| format!(" <{u}>"))
                        .unwrap_or_default();
                    let status = s(tr, "status").unwrap_or("");
                    if let Some(txt) = s(tr, "text") {
                        write_stdout_line(&format!(
                            "  {lang} [{status}]{credit}{rights}{url}: {txt}"
                        ))?;
                    } else if let Some(note) = s(tr, "note") {
                        write_stdout_line(&format!("  {lang} [{status}]: {note}"))?;
                    }
                    if let Some(nt) = s(tr, "note_translation") {
                        write_stdout_line(&format!("  note {lang}: {nt}"))?;
                    }
                }
            }
            if let Some(notes) = st.get("stanza_notes").and_then(Value::as_array) {
                for n in notes {
                    write_stdout_line(&format!(
                        "  note ({}): {}",
                        s(n, "kind").unwrap_or(""),
                        s(n, "text").unwrap_or("")
                    ))?;
                }
            }
            if let Some(variants) = st.get("variants").and_then(Value::as_array) {
                for v in variants {
                    write_stdout_line(&format!(
                        "  variant ({}): {}",
                        s(v, "manuscript").unwrap_or(""),
                        s(v, "reading").unwrap_or("")
                    ))?;
                }
            }
        }
    }
    write_stdout_line("")?;
    if let Some(mss) = poem.get("manuscripts").and_then(Value::as_array) {
        for ms in mss {
            write_stdout_line(&format!(
                "manuscript: {} ({})",
                s(ms, "name").unwrap_or(""),
                s(ms, "status").unwrap_or("")
            ))?;
        }
    }
    if let Some(ed) = poem.get("edition") {
        write_stdout_line(&format!(
            "edition: {} {} ({})",
            s(ed, "work_id").unwrap_or(""),
            s(ed, "locator").unwrap_or(""),
            s(ed, "licence").unwrap_or("")
        ))?;
    }
    print_sources(&res)?;
    write_stdout_line(&format!("licence: {}", s(&res, "licence").unwrap_or("")))?;
    Ok(())
}

pub fn run_kennings(core: &Core, cli: &Cli, args: &KenningsArgs) -> Result<(), CliError> {
    let raw = core
        .kennings_json(&KenningsRequest {
            query: args.query.clone(),
            script: args.script.clone(),
            all: args.all,
        })
        .map_err(CliError::from_sdk)?;
    if cli.json {
        return print_raw_envelope("kennings", &raw);
    }
    let res = parse_res(&raw)?;
    if let Some(items) = res.get("items").and_then(Value::as_array) {
        for k in items {
            let en = k.get("translations").and_then(|t| t.get("en"));
            let lit = en.and_then(|e| s(e, "literal")).unwrap_or("");
            let status = en.and_then(|e| s(e, "status")).unwrap_or("");
            let kind = s(k, "kind").unwrap_or("");
            let kind_str = if b(k, "kind_doubtful") {
                format!("{kind}?")
            } else {
                kind.to_owned()
            };
            let src = s(k, "stanza_id")
                .or_else(|| s(k, "inscription_signum"))
                .or_else(|| s(k, "source_kind"))
                .unwrap_or("");
            let links: Vec<&str> = k
                .get("words")
                .and_then(Value::as_array)
                .map(|ws| {
                    ws.iter()
                        .filter_map(|w| w.get("accepted_entry_ids").and_then(Value::as_array))
                        .flat_map(|ids| ids.iter().filter_map(Value::as_str))
                        .collect()
                })
                .unwrap_or_default();
            let link_str = if links.is_empty() {
                String::new()
            } else {
                format!(" [links: {}]", links.join(", "))
            };
            write_stdout_line(&format!(
                "{}: \"{lit}\" ({kind_str}; {src}; {status}){link_str}",
                s(k, "normalised").unwrap_or("")
            ))?;
        }
    }
    print_sources(&res)?;
    write_stdout_line(&format!("licence: {}", s(&res, "licence").unwrap_or("")))?;
    Ok(())
}

fn print_sources(res: &Value) -> Result<(), CliError> {
    if let Some(srcs) = res.get("sources").and_then(Value::as_array)
        && !srcs.is_empty()
    {
        write_stdout_line("")?;
        write_stdout_line("sources:")?;
        for w in srcs {
            write_stdout_line(&format!(
                "  {}: {} ({}), {}",
                s(w, "id").unwrap_or(""),
                s(w, "author").unwrap_or(""),
                s(w, "year").unwrap_or(""),
                s(w, "title").unwrap_or("")
            ))?;
        }
    }
    Ok(())
}
