use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use wurda_alphabet::Alphabet;
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, FactInput, FormInput, GlossInput, PackInput, PackMetaInput,
    PackWriter, ReviewInput, SenseInput, SourceInput,
};
use wurda_morphology::{GenerateRequest, Morphology, tags};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "wurda-cli-test-{prefix}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wiktionary_source(page: &str) -> SourceInput {
    SourceInput::Wiktionary {
        page: page.to_owned(),
        url: format!("https://en.wiktionary.org/wiki/{page}"),
        dump_date: "2026-10-01".to_owned(),
    }
}

fn reviewed() -> ReviewInput {
    ReviewInput {
        status: wurda_lexicon::ReviewStatus::Reviewed,
        by: Some("test-reviewer".to_owned()),
        date: Some("2026-12-17".to_owned()),
    }
}

fn build_cli_fixture_pack() -> Vec<u8> {
    let alphabet = Alphabet::builtin();
    let morphology = Morphology::builtin();

    let paradigm = morphology
        .generate(&GenerateRequest {
            language: "gem-pro",
            lemma: "swerdą",
            class: "noun.a.n",
            gender: Some(tags::Gender::Neut),
            stems: None,
            overrides: &[],
        })
        .expect("generate swerdą");
    let forms: Vec<FormInput> = paradigm
        .rows
        .into_iter()
        .flat_map(|row| {
            let slot = row.slot.to_string();
            row.forms.into_iter().map(move |f| FormInput {
                slot: slot.clone(),
                form: f.text,
                origin: wurda_lexicon::FormOrigin::Generated,
                rune_keys: vec![],
            })
        })
        .collect();
    let swerda_keys = alphabet
        .rune_keys("gem-pro.elder-futhark", "swerdą")
        .expect("rune_keys")
        .into_iter()
        .map(String::from)
        .collect();

    PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.17-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![wurda_lexicon::PackSource {
                id: "wiktionary".to_owned(),
                name: "English Wiktionary".to_owned(),
                licence: "CC BY-SA 4.0".to_owned(),
                url: "https://kaikki.org".to_owned(),
                attribution: "Wiktionary via kaikki.org, CC BY-SA 4.0".to_owned(),
            }],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Wiktionary via kaikki.org, CC BY-SA 4.0".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: Some(alphabet.rule_pack_version().to_owned()),
            morphology_table_pack: Some(morphology.table_pack_version().to_owned()),
            orthography_majors: BTreeMap::from([("gem-pro.elder-futhark".to_owned(), 1)]),
        },
        entries: vec![
            EntryInput {
                id: "gem-pro/stainaz-1".to_owned(),
                lang: "gem-pro".to_owned(),
                lemma: "stainaz".to_owned(),
                pos: wurda_lexicon::Pos::Noun,
                affix: None,
                gender: Some(FactInput {
                    value: wurda_lexicon::Gender::Masc,
                    source: wiktionary_source("stainaz"),
                    review: reviewed(),
                }),
                class: Some(FactInput {
                    value: "noun.a.m".to_owned(),
                    source: wiktionary_source("stainaz"),
                    review: reviewed(),
                }),
                stems: None,
                overrides: vec![],
                senses: vec![SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "stone".to_owned(),
                        source: wiktionary_source("stainaz"),
                        review: reviewed(),
                    }],
                    tags: vec![],
                }],
                name: None,
                wiktionary_forms: vec![],
                rune_keys: vec![],
                sources: vec![wiktionary_source("stainaz")],
                review: reviewed(),
                forms: vec![],
                etymology: EtymologyInput::default(),
            },
            EntryInput {
                id: "gem-pro/stainaz-2".to_owned(),
                lang: "gem-pro".to_owned(),
                lemma: "stainaz".to_owned(),
                pos: wurda_lexicon::Pos::Adj,
                affix: None,
                gender: None,
                class: None,
                stems: None,
                overrides: vec![],
                senses: vec![SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "stony".to_owned(),
                        source: wiktionary_source("stainaz"),
                        review: reviewed(),
                    }],
                    tags: vec![],
                }],
                name: None,
                wiktionary_forms: vec![],
                rune_keys: vec![],
                sources: vec![wiktionary_source("stainaz")],
                review: reviewed(),
                forms: vec![],
                etymology: EtymologyInput::default(),
            },
            EntryInput {
                id: "gem-pro/swerda-1".to_owned(),
                lang: "gem-pro".to_owned(),
                lemma: "swerdą".to_owned(),
                pos: wurda_lexicon::Pos::Noun,
                affix: None,
                gender: Some(FactInput {
                    value: wurda_lexicon::Gender::Neut,
                    source: wiktionary_source("swerdą"),
                    review: reviewed(),
                }),
                class: Some(FactInput {
                    value: "noun.a.n".to_owned(),
                    source: wiktionary_source("swerdą"),
                    review: reviewed(),
                }),
                stems: None,
                overrides: vec![],
                senses: vec![SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "sword".to_owned(),
                        source: wiktionary_source("swerdą"),
                        review: reviewed(),
                    }],
                    tags: vec![],
                }],
                name: None,
                wiktionary_forms: vec![],
                rune_keys: swerda_keys,
                sources: vec![wiktionary_source("swerdą")],
                review: reviewed(),
                forms,
                etymology: EtymologyInput::default(),
            },
        ],
        redirects: vec![],
    })
    .expect("pack build")
}

fn build_secondary_pack(lang: &str) -> Vec<u8> {
    PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.17-2".to_owned(),
            languages: vec![lang.to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Secondary fixture".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![EntryInput {
            id: format!("{lang}/sverd-1"),
            lang: lang.to_owned(),
            lemma: "sverð".to_owned(),
            pos: wurda_lexicon::Pos::Noun,
            affix: None,
            gender: Some(FactInput {
                value: wurda_lexicon::Gender::Neut,
                source: wiktionary_source("sverð"),
                review: reviewed(),
            }),
            class: None,
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "sword".to_owned(),
                    source: wiktionary_source("sverð"),
                    review: reviewed(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![wiktionary_source("sverð")],
            review: reviewed(),
            forms: vec![],
            etymology: EtymologyInput::default(),
        }],
        redirects: vec![],
    })
    .expect("secondary pack")
}

fn run_cli(args: &[&str], env_vars: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wurda"));
    cmd.args(args);
    cmd.env_remove("WURDA_DATA");
    for &(k, v) in env_vars {
        cmd.env(k, v);
    }
    cmd.output().expect("run wurda binary")
}

fn parse_json(out: &Output) -> Value {
    let stdout = String::from_utf8(out.stdout.clone()).expect("utf8 stdout");
    serde_json::from_str(&stdout).expect("valid JSON envelope")
}

#[test]
fn cli_dict_human_and_json_commands() {
    let tmp = TempDir::new("dict");
    let pack_path = tmp.path().join("gem-pro.wpk");
    fs::write(&pack_path, build_cli_fixture_pack()).expect("write pack");
    let pack_str = pack_path.to_str().expect("utf8 path");

    // --help hides MS2 commands.
    let help = run_cli(&["--help"], &[]);
    assert_eq!(help.status.code(), Some(0));
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("search"));
    assert!(help_text.contains("entry"));
    assert!(help_text.contains("forms"));
    assert!(help_text.contains("analyse"));
    assert!(!help_text.contains("attests"));
    assert!(!help_text.contains("inscription"));
    assert!(!help_text.contains("  name "));

    // search human + --json + empty results + -q.
    let out = run_cli(&["--pack", pack_str, "search", "sword"], &[]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("*swerdą"));
    assert!(stdout.contains("gem-pro/swerda-1"));
    assert!(stdout.contains("noun, neuter, a-stem"));
    assert!(stdout.contains("1 result. Data: Wiktionary via kaikki.org, CC BY-SA 4.0"));

    let out_q = run_cli(&["--pack", pack_str, "-q", "search", "sword"], &[]);
    assert_eq!(out_q.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&out_q.stdout).contains("Data:"));

    let out_json = run_cli(&["--pack", pack_str, "--json", "search", "sword"], &[]);
    assert_eq!(out_json.status.code(), Some(0));
    let v = parse_json(&out_json);
    assert_eq!(v["format"], 1);
    assert_eq!(v["wurda"], "0.1.0");
    assert_eq!(v["command"], "search");
    assert_eq!(v["ok"], true);
    assert!(v["error"].is_null());
    assert_eq!(v["result"]["hits"][0]["entry_id"], "gem-pro/swerda-1");

    let empty = run_cli(&["--pack", pack_str, "search", "nonexistentword"], &[]);
    assert_eq!(empty.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&empty.stdout).contains("0 results."));

    // entry (found with runes, --no-runes, ambiguous, --json).
    let entry_out = run_cli(&["--pack", pack_str, "entry", "swerdą"], &[]);
    assert_eq!(entry_out.status.code(), Some(0));
    let entry_txt = String::from_utf8_lossy(&entry_out.stdout);
    assert!(entry_txt.contains("*swerdą (gem-pro/swerda-1)"));
    assert!(entry_txt.contains("Runes:"));
    assert!(entry_txt.contains("1. sword"));

    let entry_no_runes = run_cli(
        &[
            "--pack",
            pack_str,
            "entry",
            "gem-pro/swerda-1",
            "--no-runes",
        ],
        &[],
    );
    assert_eq!(entry_no_runes.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&entry_no_runes.stdout).contains("Runes:"));

    let entry_ambig = run_cli(&["--pack", pack_str, "entry", "stainaz"], &[]);
    assert_eq!(entry_ambig.status.code(), Some(0));
    let ambig_txt = String::from_utf8_lossy(&entry_ambig.stdout);
    assert!(ambig_txt.contains("gem-pro/stainaz-1"));
    assert!(ambig_txt.contains("gem-pro/stainaz-2"));

    let entry_json = run_cli(&["--pack", pack_str, "--json", "entry", "swerdą"], &[]);
    assert_eq!(entry_json.status.code(), Some(0));
    let ev = parse_json(&entry_json);
    assert_eq!(ev["command"], "entry");
    assert_eq!(ev["ok"], true);
    assert_eq!(ev["result"]["found"]["id"], "gem-pro/swerda-1");

    // forms by lemma and by ID (human + --json).
    let forms_lemma = run_cli(&["--pack", pack_str, "forms", "swerdą"], &[]);
    assert_eq!(forms_lemma.status.code(), Some(0));
    let forms_txt = String::from_utf8_lossy(&forms_lemma.stdout);
    assert!(forms_txt.contains("*swerdą, noun, neuter, a-stem (gem-pro/swerda-1)"));
    assert!(forms_txt.contains("Singular"));
    assert!(forms_txt.contains("Plural"));
    assert!(forms_txt.contains("Dative"));
    assert!(forms_txt.contains("swerdamaz"));

    let forms_id = run_cli(
        &["--pack", pack_str, "--json", "forms", "gem-pro/swerda-1"],
        &[],
    );
    assert_eq!(forms_id.status.code(), Some(0));
    let fv = parse_json(&forms_id);
    assert_eq!(fv["command"], "forms");
    assert_eq!(fv["result"]["entry_id"], "gem-pro/swerda-1");

    // forms on ambiguous lemma exits 3 with clear error.
    let forms_ambig = run_cli(&["--pack", pack_str, "--json", "forms", "stainaz"], &[]);
    assert_eq!(forms_ambig.status.code(), Some(3));
    let fav = parse_json(&forms_ambig);
    assert_eq!(fav["ok"], false);
    assert_eq!(fav["error"]["code"], "invalid_input");

    // analyse human + --json + empty.
    let analyse_out = run_cli(&["--pack", pack_str, "analyse", "swerdamaz"], &[]);
    assert_eq!(analyse_out.status.code(), Some(0));
    let analyse_txt = String::from_utf8_lossy(&analyse_out.stdout);
    assert!(analyse_txt.contains("*swerdą"));
    assert!(analyse_txt.contains("gem-pro/swerda-1"));
    assert!(analyse_txt.contains("dative plural (Case=Dat|Number=Plur)"));
    assert!(analyse_txt.contains("from the pack"));

    let analyse_json = run_cli(&["--pack", pack_str, "--json", "analyse", "swerdamaz"], &[]);
    assert_eq!(analyse_json.status.code(), Some(0));
    let av = parse_json(&analyse_json);
    assert_eq!(av["command"], "analyse");
    assert_eq!(av["result"]["analyses"][0]["source"], "pack");
    assert_eq!(
        av["result"]["analyses"][0]["label"]["kind"],
        "reconstructed"
    );
}

#[test]
fn cli_data_dirs_repeatable_pack_and_exit_codes() {
    let tmp = TempDir::new("loader");
    let data_dir = tmp.path().join("data");
    fs::create_dir_all(&data_dir).expect("create data dir");
    let pgmc_path = data_dir.join("gem-pro.wpk");
    let non_path = data_dir.join("non.wpk");
    let pgmc_bytes = build_cli_fixture_pack();
    let non_bytes = build_secondary_pack("non");
    fs::write(&pgmc_path, &pgmc_bytes).expect("write pgmc");
    fs::write(&non_path, &non_bytes).expect("write non");

    let data_str = data_dir.to_str().expect("utf8 data dir");

    // WURDA_DATA discovery loads unsigned packs with warning on stderr, clean stdout with --json.
    let env_json = run_cli(&["--json", "search", "sword"], &[("WURDA_DATA", data_str)]);
    assert_eq!(env_json.status.code(), Some(0));
    assert!(env_json.stderr.is_empty());
    let v = parse_json(&env_json);
    assert_eq!(v["result"]["hits"][0]["entry_id"], "gem-pro/swerda-1");

    // --data and --lang non selects secondary pack.
    let non_res = run_cli(
        &["--data", data_str, "--lang", "non", "search", "sword"],
        &[],
    );
    assert_eq!(non_res.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&non_res.stdout).contains("non/sverd-1"));
    assert!(String::from_utf8_lossy(&non_res.stderr).contains("unsigned pack"));

    // -q suppresses unsigned warning.
    let non_q = run_cli(
        &["--data", data_str, "-q", "--lang", "non", "search", "sword"],
        &[],
    );
    assert_eq!(non_q.status.code(), Some(0));
    assert!(non_q.stderr.is_empty());

    // Repeatable --pack loads multiple packs and --color always emits ANSI codes.
    let multi = run_cli(
        &[
            "--pack",
            pgmc_path.to_str().unwrap(),
            "--pack",
            non_path.to_str().unwrap(),
            "--color",
            "always",
            "--lang",
            "non",
            "search",
            "sword",
        ],
        &[],
    );
    assert_eq!(multi.status.code(), Some(0));
    let multi_out = String::from_utf8_lossy(&multi.stdout);
    assert!(multi_out.contains("\x1b[1m"));
    assert!(multi_out.contains("non/sverd-1"));

    // Exit 2: usage error.
    let usage = run_cli(&["--unknown-flag"], &[]);
    assert_eq!(usage.status.code(), Some(2));

    // Exit 3: input error (not_found & invalid_input).
    let nf = run_cli(
        &[
            "--pack",
            pgmc_path.to_str().unwrap(),
            "--json",
            "entry",
            "gem-pro/missing-1",
        ],
        &[],
    );
    assert_eq!(nf.status.code(), Some(3));
    assert_eq!(parse_json(&nf)["error"]["code"], "not_found");

    // Exit 4: missing pack / missing data dir / bad magic.
    let missing_dir = tmp.path().join("does-not-exist");
    let d_err = run_cli(
        &["--data", missing_dir.to_str().unwrap(), "search", "a"],
        &[],
    );
    assert_eq!(d_err.status.code(), Some(4));

    let bad_magic_path = tmp.path().join("bad-magic.wpk");
    fs::write(&bad_magic_path, b"NOTWURDA000000000000000000000000").expect("write bad magic");
    let m_err = run_cli(
        &["--pack", bad_magic_path.to_str().unwrap(), "search", "a"],
        &[],
    );
    assert_eq!(m_err.status.code(), Some(4));

    // Exit 6: corrupted pack hash.
    let mut tampered = pgmc_bytes;
    let last = tampered.len() - 1;
    tampered[last] ^= 0xff;
    let bad_hash_path = tmp.path().join("bad-hash.wpk");
    fs::write(&bad_hash_path, tampered).expect("write tampered");
    let h_err = run_cli(
        &[
            "--pack",
            bad_hash_path.to_str().unwrap(),
            "--json",
            "search",
            "sword",
        ],
        &[],
    );
    assert_eq!(h_err.status.code(), Some(6));
    assert_eq!(
        parse_json(&h_err)["error"]["details"]["pack_code"],
        "pack_hash"
    );
}
