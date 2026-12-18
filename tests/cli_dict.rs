use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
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

    // --help hides MS2 commands and describes --pairing.
    let help = run_cli(&["--help"], &[]);
    assert_eq!(help.status.code(), Some(0));
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("search"));
    assert!(help_text.contains("entry"));
    assert!(help_text.contains("forms"));
    assert!(help_text.contains("analyse"));
    assert!(help_text.contains("SF-387"));
    assert!(!help_text.contains("attests"));
    assert!(!help_text.contains("inscription"));
    assert!(!help_text.contains("  name "));

    // Full-stdout assert_eq for search (and -q keeps attribution).
    let out = run_cli(&["--pack", pack_str, "search", "sword"], &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "*swerdą   gem-pro/swerda-1   noun, neuter, a-stem   sword   reconstructed\n\
         1 result. Data: Wiktionary via kaikki.org, CC BY-SA 4.0\n"
    );

    let out_q = run_cli(&["--pack", pack_str, "-q", "search", "sword"], &[]);
    assert_eq!(out_q.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out_q.stdout),
        "*swerdą   gem-pro/swerda-1   noun, neuter, a-stem   sword   reconstructed\n\
         Data: Wiktionary via kaikki.org, CC BY-SA 4.0\n"
    );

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
    assert_eq!(
        String::from_utf8_lossy(&empty.stdout),
        "0 results. Data: Wiktionary via kaikki.org, CC BY-SA 4.0\n"
    );

    // Full-stdout assert_eq for entry (with sources, without redundant Status line), --no-runes, ambiguous.
    let entry_out = run_cli(&["--pack", pack_str, "entry", "swerdą"], &[]);
    assert_eq!(entry_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&entry_out.stdout),
        "*swerdą (gem-pro/swerda-1)  noun, neuter, a-stem  reconstructed, no inscriptions checked yet\n\
         Runes: ᛊᚹᛖᚱᛞᚨ (swerda)\n\
         1. sword\n\
         Sources: Wiktionary: swerdą (https://en.wiktionary.org/wiki/swerdą, dump 2026-10-01) (reviewed)\n"
    );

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
    assert_eq!(
        String::from_utf8_lossy(&entry_ambig.stdout),
        "Multiple entries match (2):\n\
         *stainaz   gem-pro/stainaz-1   noun, masculine, a-stem   stone   reconstructed\n\
         *stainaz   gem-pro/stainaz-2   adjective                 stony   reconstructed\n"
    );

    let entry_json = run_cli(&["--pack", pack_str, "--json", "entry", "swerdą"], &[]);
    assert_eq!(entry_json.status.code(), Some(0));
    let ev = parse_json(&entry_json);
    assert_eq!(ev["command"], "entry");
    assert_eq!(ev["ok"], true);
    assert_eq!(ev["result"]["found"]["id"], "gem-pro/swerda-1");

    // Full-stdout assert_eq for forms by lemma (matches spec table without trailing Label).
    let forms_lemma = run_cli(&["--pack", pack_str, "forms", "swerdą"], &[]);
    assert_eq!(forms_lemma.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&forms_lemma.stdout),
        concat!(
            "*swerdą, noun, neuter, a-stem (gem-pro/swerda-1)\n\n",
            "               Singular           Plural\n",
            "Nominative     swerdą             swerdō\n",
            "Vocative       swerdą             swerdō\n",
            "Accusative     swerdą             swerdō\n",
            "Genitive       swerdas, swirdis   swerdǫ̂\n",
            "Dative         swerdai            swerdamaz\n",
            "Instrumental   swerdō             swerdamiz\n",
        )
    );

    let forms_id = run_cli(
        &["--pack", pack_str, "--json", "forms", "gem-pro/swerda-1"],
        &[],
    );
    assert_eq!(forms_id.status.code(), Some(0));
    let fv = parse_json(&forms_id);
    assert_eq!(fv["command"], "forms");
    assert_eq!(fv["result"]["entry_id"], "gem-pro/swerda-1");

    // forms on ambiguous lemma exits 3 with structured candidates in ErrorDetails.
    let forms_ambig = run_cli(&["--pack", pack_str, "--json", "forms", "stainaz"], &[]);
    assert_eq!(forms_ambig.status.code(), Some(3));
    let fav = parse_json(&forms_ambig);
    assert_eq!(fav["ok"], false);
    assert_eq!(fav["error"]["code"], "invalid_input");
    assert_eq!(
        fav["error"]["details"]["candidates"],
        serde_json::json!(["gem-pro/stainaz-1", "gem-pro/stainaz-2"])
    );

    // Full-stdout assert_eq for analyse human + --json.
    let analyse_out = run_cli(&["--pack", pack_str, "analyse", "swerdamaz"], &[]);
    assert_eq!(analyse_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&analyse_out.stdout),
        "*swerdą   gem-pro/swerda-1   dative plural (Case=Dat|Number=Plur)   from the pack\n"
    );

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
fn cli_data_dirs_signatures_errors_and_broken_pipe() {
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

    // WURDA_DATA + --json keeps stdout pure JSON while emitting unsigned warning on stderr.
    let env_json = run_cli(&["--json", "search", "sword"], &[("WURDA_DATA", data_str)]);
    assert_eq!(env_json.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&env_json.stderr).contains("unsigned pack"));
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

    // -q suppresses stderr warnings (both with and without --json).
    let non_q = run_cli(
        &["--data", data_str, "-q", "--lang", "non", "search", "sword"],
        &[],
    );
    assert_eq!(non_q.status.code(), Some(0));
    assert!(non_q.stderr.is_empty());

    // Repeatable --pack + --color always emits ANSI codes.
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

    // Exit 2: usage error (human + --json envelope).
    let usage = run_cli(&["--unknown-flag"], &[]);
    assert_eq!(usage.status.code(), Some(2));

    let usage_json = run_cli(&["--json", "search"], &[]);
    assert_eq!(usage_json.status.code(), Some(2));
    let ujv = parse_json(&usage_json);
    assert_eq!(ujv["format"], 1);
    assert_eq!(ujv["wurda"], "0.1.0");
    assert_eq!(ujv["command"], "search");
    assert_eq!(ujv["ok"], false);
    assert!(ujv["result"].is_null());
    assert_eq!(ujv["error"]["code"], "invalid_input");

    // Exit 3: invalid --pairing, input_too_long, and full-stdout --json not_found error envelope.
    let bad_pairing = run_cli(
        &[
            "--pack",
            pgmc_path.to_str().unwrap(),
            "--json",
            "--pairing",
            "bogus.pairing",
            "search",
            "sword",
        ],
        &[],
    );
    assert_eq!(bad_pairing.status.code(), Some(3));
    assert_eq!(parse_json(&bad_pairing)["error"]["code"], "unknown_pairing");

    let too_long = run_cli(
        &[
            "--pack",
            pgmc_path.to_str().unwrap(),
            "--json",
            "search",
            &"a".repeat(65),
        ],
        &[],
    );
    assert_eq!(too_long.status.code(), Some(3));
    assert_eq!(parse_json(&too_long)["error"]["code"], "input_too_long");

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
    assert_eq!(
        String::from_utf8_lossy(&nf.stdout),
        "{\n  \
           \"format\": 1,\n  \
           \"wurda\": \"0.1.0\",\n  \
           \"command\": \"entry\",\n  \
           \"ok\": false,\n  \
           \"result\": null,\n  \
           \"error\": {\n    \
             \"code\": \"not_found\",\n    \
             \"message\": \"entry 'gem-pro/missing-1' not found\",\n    \
             \"details\": {\n      \
               \"pack_code\": null,\n      \
               \"field\": null,\n      \
               \"limit\": null,\n      \
               \"id\": \"gem-pro/missing-1\",\n      \
               \"character\": null,\n      \
               \"sound\": null,\n      \
               \"profile\": null,\n      \
               \"span\": null,\n      \
               \"candidates\": null,\n      \
               \"detail\": null\n    \
             }\n  \
           }\n\
         }\n"
    );

    // Exit 4: missing data dir, empty data dir, and bad magic.
    let missing_dir = tmp.path().join("does-not-exist");
    let d_err = run_cli(
        &["--data", missing_dir.to_str().unwrap(), "search", "a"],
        &[],
    );
    assert_eq!(d_err.status.code(), Some(4));

    let empty_dir = tmp.path().join("empty-data");
    fs::create_dir_all(&empty_dir).expect("create empty dir");
    let empty_err = run_cli(&["--data", empty_dir.to_str().unwrap(), "search", "a"], &[]);
    assert_eq!(empty_err.status.code(), Some(4));

    let bad_magic_path = tmp.path().join("bad-magic.wpk");
    fs::write(&bad_magic_path, b"NOTWURDA000000000000000000000000").expect("write bad magic");
    let m_err = run_cli(
        &["--pack", bad_magic_path.to_str().unwrap(), "search", "a"],
        &[],
    );
    assert_eq!(m_err.status.code(), Some(4));

    // Exit 6: .minisig present in data dir without verifiable key + tampered pack hash.
    let sig_dir = tmp.path().join("sig-data");
    fs::create_dir_all(&sig_dir).expect("create sig dir");
    let sig_pack = sig_dir.join("gem-pro.wpk");
    let sig_file = sig_dir.join("gem-pro.wpk.minisig");
    fs::write(&sig_pack, &pgmc_bytes).expect("write sig pack");
    fs::write(&sig_file, "untrusted comment: garbage\ngarbage-sig\n").expect("write sig");
    let sig_err = run_cli(
        &["--data", sig_dir.to_str().unwrap(), "search", "sword"],
        &[],
    );
    assert_eq!(sig_err.status.code(), Some(6));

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

    // Broken pipe exits cleanly (0) rather than panicking with 101.
    let mut child = Command::new(env!("CARGO_BIN_EXE_wurda"))
        .args([
            "--pack",
            pgmc_path.to_str().unwrap(),
            "--json",
            "forms",
            "swerdą",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wurda");
    if let Some(mut stdout) = child.stdout.take() {
        let mut buf = [0u8; 8];
        let _ = stdout.read(&mut buf);
        drop(stdout);
    }
    let status = child.wait().expect("wait child");
    assert_eq!(status.code(), Some(0));
}
