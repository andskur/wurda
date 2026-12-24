mod common;

use std::fs;
use std::io::Read;
use std::process::{Command, Stdio};

use self::common::{TempDir, build_cli_fixture_pack, build_secondary_pack, parse_json, run_cli};

#[test]
fn cli_dict_human_and_json_commands() {
    let tmp = TempDir::new("dict");
    let pack_path = tmp.path().join("gem-pro.wpk");
    fs::write(&pack_path, build_cli_fixture_pack()).expect("write pack");
    let pack_str = pack_path.to_str().expect("utf8 path");

    // --help lists inscriptions commands, describes --pairing, and hides `name`.
    let help = run_cli(&["--help"], &[]);
    assert_eq!(help.status.code(), Some(0));
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("search"));
    assert!(help_text.contains("entry"));
    assert!(help_text.contains("forms"));
    assert!(help_text.contains("analyse"));
    assert!(help_text.contains("attests"));
    assert!(help_text.contains("inscription"));
    assert!(help_text.contains("write"));
    assert!(help_text.contains("read"));
    assert!(help_text.contains("translit"));
    assert!(help_text.contains("scripts"));
    assert!(help_text.contains("profiles"));
    assert!(help_text.contains("info"));
    assert!(help_text.contains("for write, read, and translit"));
    assert!(help_text.contains("  name "));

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
    assert_eq!(v["wurda"], wurda::version());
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
         Runes: ᛊᚹᛖᚱᛞᚨ (swerda)  reconstructed\n\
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
    assert_eq!(ujv["wurda"], wurda::version());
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
        format!(
            "{{\n  \
               \"format\": 1,\n  \
               \"wurda\": \"{}\",\n  \
               \"command\": \"entry\",\n  \
               \"ok\": false,\n  \
               \"result\": null,\n  \
               \"error\": {{\n    \
                 \"code\": \"not_found\",\n    \
                 \"message\": \"entry 'gem-pro/missing-1' not found\",\n    \
                 \"details\": {{\n      \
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
                 }}\n  \
               }}\n\
             }}\n",
            wurda::version()
        )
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

#[test]
fn cli_strong_j_present_class_labels() {
    use std::collections::BTreeMap;
    use wurda_lexicon::{Pos as LexPos, ReviewStatus};
    use wurda_lexicon_builder::{
        EntryInput, EtymologyInput, FactInput, GlossInput, PackInput, PackMetaInput, PackWriter,
        ReviewInput, SenseInput, SourceInput,
    };

    let make_verb = |id: &str, lemma: &str, class: &str, gloss: &str| {
        let src = SourceInput::Wiktionary {
            page: format!("Reconstruction:Proto-Germanic/{lemma}"),
            url: format!("https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/{lemma}"),
            dump_date: "2026-10-01".to_owned(),
        };
        let rev = ReviewInput {
            status: ReviewStatus::Imported,
            by: None,
            date: None,
        };
        EntryInput {
            id: id.to_owned(),
            lang: "gem-pro".to_owned(),
            lemma: lemma.to_owned(),
            pos: LexPos::Verb,
            affix: None,
            gender: None,
            class: Some(FactInput {
                value: class.to_owned(),
                source: src.clone(),
                review: rev.clone(),
            }),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: gloss.to_owned(),
                    source: src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![src],
            review: rev,
            forms: vec![],
            etymology: EtymologyInput::default(),
        }
    };

    let bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Class label test pack".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![
            make_verb(
                "gem-pro/bidjana-1",
                "bidjaną",
                "verb.st-j.5",
                "to make a request (of/for);",
            ),
            make_verb(
                "gem-pro/swarjana-1",
                "swarjaną",
                "verb.st-j.6",
                "to swear (an oath)",
            ),
            make_verb(
                "gem-pro/arjana-1",
                "arjaną",
                "verb.st-j.7",
                "to plough/plow",
            ),
        ],
        redirects: vec![],
    })
    .expect("write class label pack");

    let tmp = TempDir::new("st-j-labels");
    let pack_path = tmp.path().join("st-j.wpk");
    fs::write(&pack_path, bytes).expect("write pack");
    let wpk = pack_path.to_str().expect("utf8");

    for (lemma, expected) in [
        ("bidjaną", "verb, strong class 5, j-present"),
        ("swarjaną", "verb, strong class 6, j-present"),
        ("arjaną", "verb, strong class 7, j-present"),
    ] {
        let entry_out = run_cli(&["--pack", wpk, "entry", lemma], &[]);
        assert_eq!(entry_out.status.code(), Some(0));
        assert!(
            String::from_utf8_lossy(&entry_out.stdout).contains(expected),
            "entry {lemma}: {}",
            String::from_utf8_lossy(&entry_out.stdout)
        );
        let search_out = run_cli(&["--pack", wpk, "search", lemma], &[]);
        assert_eq!(search_out.status.code(), Some(0));
        assert!(
            String::from_utf8_lossy(&search_out.stdout).contains(expected),
            "search {lemma}: {}",
            String::from_utf8_lossy(&search_out.stdout)
        );
    }

    let rhyme_out = run_cli(&["--pack", wpk, "rhyme", "harjaz"], &[]);
    assert_eq!(rhyme_out.status.code(), Some(0));
    let rhyme_txt = String::from_utf8_lossy(&rhyme_out.stdout);
    assert!(rhyme_txt.contains("verb, strong class 6, j-present"));
    assert!(rhyme_txt.contains("verb, strong class 7, j-present"));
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

fn display_width(s: &str) -> usize {
    s.chars().filter(|&ch| !is_zero_width(ch)).count()
}

#[test]
fn cli_forms_verb_and_adjective_tables() {
    use std::collections::BTreeMap;
    use wurda_lexicon::Pos as LexPos;
    use wurda_lexicon_builder::{
        EntryInput, EtymologyInput, FactInput, FormInput, PackInput, PackMetaInput, PackWriter,
        ReviewInput, SourceInput,
    };
    use wurda_morphology::{GenerateRequest, Morphology, PrincipalParts};

    let morphology = Morphology::builtin();
    let rev = ReviewInput {
        status: wurda_lexicon::ReviewStatus::Reviewed,
        by: Some("test-reviewer".to_owned()),
        date: Some("2026-12-19".to_owned()),
    };
    let make_entry = |id: &str,
                      lemma: &str,
                      pos: LexPos,
                      class: &str,
                      stems: Option<&PrincipalParts>,
                      extra_forms: Vec<(&str, &str)>| {
        let src = SourceInput::Wiktionary {
            page: format!("Reconstruction:Proto-Germanic/{lemma}"),
            url: format!("https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/{lemma}"),
            dump_date: "2026-10-01".to_owned(),
        };
        let paradigm = morphology
            .generate(&GenerateRequest {
                language: "gem-pro",
                lemma,
                class,
                gender: None,
                stems,
                overrides: &[],
            })
            .expect("generate paradigm");
        let mut forms: Vec<FormInput> = paradigm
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
        for (slot, form) in extra_forms {
            forms.retain(|f| f.slot != slot);
            forms.push(FormInput {
                slot: slot.to_owned(),
                form: form.to_owned(),
                origin: wurda_lexicon::FormOrigin::Curated,
                rune_keys: vec![],
            });
        }
        EntryInput {
            id: id.to_owned(),
            lang: "gem-pro".to_owned(),
            lemma: lemma.to_owned(),
            pos,
            affix: None,
            gender: None,
            class: Some(FactInput {
                value: class.to_owned(),
                source: src.clone(),
                review: rev.clone(),
            }),
            stems: None,
            overrides: vec![],
            senses: vec![],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![src],
            review: rev.clone(),
            forms,
            etymology: EtymologyInput::default(),
        }
    };

    let bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Paradigm table test pack".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![
            make_entry(
                "gem-pro/farnona-1",
                "farnōną",
                LexPos::Verb,
                "verb.wk.2",
                None,
                vec![],
            ),
            make_entry(
                "gem-pro/bergana-1",
                "berganą",
                LexPos::Verb,
                "verb.st.3",
                Some(&PrincipalParts {
                    present: "berg".to_owned(),
                    past_sing: "barg".to_owned(),
                    past_plur: "burg".to_owned(),
                    past_participle: "burg".to_owned(),
                }),
                vec![],
            ),
            make_entry(
                "gem-pro/godaz-1",
                "gōdaz",
                LexPos::Adj,
                "adj.a",
                None,
                vec![("Degree=Cmp", "batizô"), ("Degree=Sup", "batistaz")],
            ),
        ],
        redirects: vec![],
    })
    .expect("write paradigm pack");

    let tmp = TempDir::new("paradigm-tables");
    let pack_path = tmp.path().join("paradigm.wpk");
    fs::write(&pack_path, bytes).expect("write pack");
    let wpk = pack_path.to_str().expect("utf8");

    let farnona = run_cli(&["--pack", wpk, "forms", "farnōną"], &[]);
    assert_eq!(farnona.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&farnona.stdout),
        concat!(
            "*farnōną, verb, weak class 2 (gem-pro/farnona-1)\n",
            "\n",
            "Infinitive farnōną   Present participle farnōndz   Past participle farnōdaz\n",
            "\n",
            "Present active\n",
            "        Indicative  Subjunctive  Imperative\n",
            "1st sg  farnō       farnǭ        \u{2013}\n",
            "2nd sg  farnōsi     farnōs       farnō\n",
            "3rd sg  farnōþi     farnō        farnōþau\n",
            "1st du  farnōs      farnōw       \u{2013}\n",
            "2nd du  farnōþiz    farnōþiz     farnōþiz\n",
            "1st pl  farnōmaz    farnōm       \u{2013}\n",
            "2nd pl  farnōþ      farnōþ       farnōþ\n",
            "3rd pl  farnōnþi    farnōn       farnōnþau\n",
            "\n",
            "Past active\n",
            "        Indicative    Subjunctive\n",
            "1st sg  farnōdǭ       farnōdēdį̄\n",
            "2nd sg  farnōdēz      farnōdēdīz\n",
            "3rd sg  farnōdē       farnōdēdī\n",
            "1st du  farnōdēdū     farnōdēdīw\n",
            "2nd du  farnōdēdudiz  farnōdēdīdiz\n",
            "1st pl  farnōdēdum    farnōdēdīm\n",
            "2nd pl  farnōdēdud    farnōdēdīd\n",
            "3rd pl  farnōdēdun    farnōdēdīn\n",
            "\n",
            "Present passive\n",
            "        Indicative  Subjunctive\n",
            "1st sg  farnōi      \u{2013}\n",
            "2nd sg  farnōsai    farnōsau\n",
            "3rd sg  farnōþai    farnōþau\n",
            "1st pl  farnōnþai   farnōnþau\n",
            "2nd pl  farnōnþai   farnōnþau\n",
            "3rd pl  farnōnþai   farnōnþau\n",
        )
    );

    let bergana = run_cli(&["--pack", wpk, "forms", "berganą"], &[]);
    assert_eq!(bergana.status.code(), Some(0));
    let bergana_txt = String::from_utf8_lossy(&bergana.stdout);
    assert!(bergana_txt.contains("Present active\n"));
    assert!(bergana_txt.contains("Past active\n"));
    assert!(bergana_txt.contains("Present passive\n"));
    for line in bergana_txt.lines() {
        assert!(display_width(line) <= 80, "berganą line > 80: {line}");
    }

    let godaz = run_cli(&["--pack", wpk, "forms", "gōdaz"], &[]);
    assert_eq!(godaz.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&godaz.stdout),
        concat!(
            "*gōdaz, adjective, a-stem (gem-pro/godaz-1)\n",
            "\n",
            "Comparative batizô   Superlative batistaz\n",
            "\n",
            "Strong\n",
            "                 Masculine     Feminine  Neuter\n",
            "Nominative sg    gōdaz         gōdō      gōdą, gōdat, gōdatō\n",
            "Accusative sg    gōdanǭ        gōdǭ      gōdą, gōdat, gōdatō\n",
            "Genitive sg      gōdas, gōdis  gōdaizōz  gōdas, gōdis\n",
            "Dative sg        gōdammai      gōdaizōi  gōdammai\n",
            "Instrumental sg  gōdanō        gōdaizō   gōdanō\n",
            "Nominative pl    gōdai         gōdôz     gōdō\n",
            "Accusative pl    gōdanz        gōdōz     gōdō\n",
            "Genitive pl      gōdaizǫ̂       gōdaizǫ̂   gōdaizǫ̂\n",
            "Dative pl        gōdaimaz      gōdaimaz  gōdaimaz\n",
            "Instrumental pl  gōdaimiz      gōdaimiz  gōdaimiz\n",
            "\n",
            "Weak\n",
            "                 Masculine  Feminine  Neuter\n",
            "Nominative sg    gōdô       gōdǭ      gōdô\n",
            "Accusative sg    gōdanų     gōdōnų    gōdô\n",
            "Genitive sg      gōdiniz    gōdōniz   gōdiniz\n",
            "Dative sg        gōdini     gōdōni    gōdini\n",
            "Instrumental sg  gōdinē     gōdōnē    gōdinē\n",
            "Nominative pl    gōdaniz    gōdōniz   gōdōnō\n",
            "Accusative pl    gōdanunz   gōdōnunz  gōdōnō\n",
            "Genitive pl      gōdanǫ̂     gōdōnǫ̂    gōdanǫ̂\n",
            "Dative pl        gōdammaz   gōdōmaz   gōdammaz\n",
            "Instrumental pl  gōdammiz   gōdōmiz   gōdammiz\n",
        )
    );

    // JSON output stays strictly structured and unchanged.
    for lemma in ["farnōną", "berganą", "gōdaz"] {
        let j = run_cli(&["--pack", wpk, "--json", "forms", lemma], &[]);
        assert_eq!(j.status.code(), Some(0));
        let v = parse_json(&j);
        assert_eq!(v["format"], 1);
        assert_eq!(v["command"], "forms");
        assert!(v["result"]["rows"].is_array());
    }
}

#[test]
#[ignore = "requires WURDA_FULL_PGMC_PACK pointing to the released Proto-Germanic pack"]
fn cli_forms_full_pack_tables_and_invariants() {
    let pack_path = std::env::var("WURDA_FULL_PGMC_PACK")
        .expect("set WURDA_FULL_PGMC_PACK to the released .wpk path");

    let farnona = run_cli(&["--pack", &pack_path, "forms", "farnōną"], &[]);
    assert_eq!(farnona.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&farnona.stdout),
        concat!(
            "*farnōną, verb, weak class 2 (gem-pro/farnona-1)\n",
            "\n",
            "Infinitive farnōną   Present participle farnōndz   Past participle farnōdaz\n",
            "\n",
            "Present active\n",
            "        Indicative  Subjunctive  Imperative\n",
            "1st sg  farnō       farnǭ        \u{2013}\n",
            "2nd sg  farnōsi     farnōs       farnō\n",
            "3rd sg  farnōþi     farnō        farnōþau\n",
            "1st du  farnōs      farnōw       \u{2013}\n",
            "2nd du  farnōþiz    farnōþiz     farnōþiz\n",
            "1st pl  farnōmaz    farnōm       \u{2013}\n",
            "2nd pl  farnōþ      farnōþ       farnōþ\n",
            "3rd pl  farnōnþi    farnōn       farnōnþau\n",
            "\n",
            "Past active\n",
            "        Indicative    Subjunctive\n",
            "1st sg  farnōdǭ       farnōdēdį̄\n",
            "2nd sg  farnōdēz      farnōdēdīz\n",
            "3rd sg  farnōdē       farnōdēdī\n",
            "1st du  farnōdēdū     farnōdēdīw\n",
            "2nd du  farnōdēdudiz  farnōdēdīdiz\n",
            "1st pl  farnōdēdum    farnōdēdīm\n",
            "2nd pl  farnōdēdud    farnōdēdīd\n",
            "3rd pl  farnōdēdun    farnōdēdīn\n",
            "\n",
            "Present passive\n",
            "        Indicative  Subjunctive\n",
            "1st sg  farnōi      \u{2013}\n",
            "2nd sg  farnōsai    farnōsau\n",
            "3rd sg  farnōþai    farnōþau\n",
            "1st pl  farnōnþai   farnōnþau\n",
            "2nd pl  farnōnþai   farnōnþau\n",
            "3rd pl  farnōnþai   farnōnþau\n",
        )
    );

    let bergana = run_cli(&["--pack", &pack_path, "forms", "berganą"], &[]);
    assert_eq!(bergana.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&bergana.stdout),
        concat!(
            "*berganą, verb, strong class 3 (gem-pro/bergana-1)\n",
            "\n",
            "Infinitive berganą   Present participle bergandz   Past participle burganaz\n",
            "\n",
            "Present active\n",
            "        Indicative  Subjunctive  Imperative\n",
            "1st sg  bergō       bergaų       \u{2013}\n",
            "2nd sg  birgizi     bergaiz      berg\n",
            "3rd sg  birgidi     bergai       bergadau\n",
            "1st du  bergōz      bergaiw      \u{2013}\n",
            "2nd du  bergadiz    bergaidiz    bergadiz\n",
            "1st pl  bergamaz    bergaim      \u{2013}\n",
            "2nd pl  birgid      bergaid      birgid\n",
            "3rd pl  bergandi    bergain      bergandau\n",
            "\n",
            "Past active\n",
            "        Indicative  Subjunctive\n",
            "1st sg  barg        burgį̄\n",
            "2nd sg  barht       burgīz\n",
            "3rd sg  barg        burgī\n",
            "1st du  burgū       burgīw\n",
            "2nd du  burgudiz    burgīdiz\n",
            "1st pl  burgum      burgīm\n",
            "2nd pl  burgud      burgīd\n",
            "3rd pl  burgun      burgīn\n",
            "\n",
            "Present passive\n",
            "        Indicative  Subjunctive\n",
            "1st sg  bergai      \u{2013}\n",
            "2nd sg  bergazai    bergaizau\n",
            "3rd sg  bergadai    bergaidau\n",
            "1st pl  bergandai   bergaindau\n",
            "2nd pl  bergandai   bergaindau\n",
            "3rd pl  bergandai   bergaindau\n",
        )
    );

    let godaz = run_cli(&["--pack", &pack_path, "forms", "gōdaz"], &[]);
    assert_eq!(godaz.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&godaz.stdout),
        concat!(
            "*gōdaz, adjective, a-stem (gem-pro/godaz-1)\n",
            "\n",
            "Comparative batizô   Superlative batistaz\n",
            "\n",
            "Strong\n",
            "                 Masculine     Feminine  Neuter\n",
            "Nominative sg    gōdaz         gōdō      gōdą, gōdat, gōdatō\n",
            "Accusative sg    gōdanǭ        gōdǭ      gōdą, gōdat, gōdatō\n",
            "Genitive sg      gōdas, gōdis  gōdaizōz  gōdas, gōdis\n",
            "Dative sg        gōdammai      gōdaizōi  gōdammai\n",
            "Instrumental sg  gōdanō        gōdaizō   gōdanō\n",
            "Nominative pl    gōdai         gōdôz     gōdō\n",
            "Accusative pl    gōdanz        gōdōz     gōdō\n",
            "Genitive pl      gōdaizǫ̂       gōdaizǫ̂   gōdaizǫ̂\n",
            "Dative pl        gōdaimaz      gōdaimaz  gōdaimaz\n",
            "Instrumental pl  gōdaimiz      gōdaimiz  gōdaimiz\n",
            "\n",
            "Weak\n",
            "                 Masculine  Feminine  Neuter\n",
            "Nominative sg    gōdô       gōdǭ      gōdô\n",
            "Accusative sg    gōdanų     gōdōnų    gōdô\n",
            "Genitive sg      gōdiniz    gōdōniz   gōdiniz\n",
            "Dative sg        gōdini     gōdōni    gōdini\n",
            "Instrumental sg  gōdinē     gōdōnē    gōdinē\n",
            "Nominative pl    gōdaniz    gōdōniz   gōdōnō\n",
            "Accusative pl    gōdanunz   gōdōnunz  gōdōnō\n",
            "Genitive pl      gōdanǫ̂     gōdōnǫ̂    gōdanǫ̂\n",
            "Dative pl        gōdammaz   gōdōmaz   gōdammaz\n",
            "Instrumental pl  gōdammiz   gōdōmiz   gōdammiz\n",
        )
    );

    // Noun and pronoun tables remain unchanged.
    let swerda = run_cli(&["--pack", &pack_path, "forms", "swerdą"], &[]);
    assert_eq!(swerda.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&swerda.stdout),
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

    let ek = run_cli(&["--pack", &pack_path, "forms", "ek"], &[]);
    assert_eq!(ek.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&ek.stdout),
        concat!(
            "*ek, pronoun, full (gem-pro/ek-1)\n\n",
            "               Singular   Dual    Plural\n",
            "Nominative     ek         wet     wīz\n",
            "Accusative     mek        unk     uns\n",
            "Dative         miz        unkiz   unsiz\n",
            "Instrumental   miz        unkiz   unsiz\n",
        )
    );

    let sa = run_cli(&["--pack", &pack_path, "forms", "sa"], &[]);
    assert_eq!(sa.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&sa.stdout),
        concat!(
            "*sa, determiner, full (gem-pro/sa-1)\n",
            "\n",
            "                 Masculine  Feminine  Neuter\n",
            "Nominative sg    sa         sō        þat\n",
            "Accusative sg    þanǭ       þǭ        þat\n",
            "Genitive sg      þas        þaizōz    þas\n",
            "Dative sg        þammai     þaizōi    þammai\n",
            "Instrumental sg  þanō       þaizō     þanō\n",
            "Nominative pl    þai        þôz       þō\n",
            "Accusative pl    þanz       þōz       þō\n",
            "Genitive pl      þaizǫ̂      þaizǫ̂     þaizǫ̂\n",
            "Dative pl        þaimaz     þaimaz    þaimaz\n",
            "Instrumental pl  þaimiz     þaimiz    þaimiz\n",
        )
    );

    let se = run_cli(&["--pack", &pack_path, "forms", "se-"], &[]);
    assert_eq!(se.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&se.stdout),
        concat!(
            "*se-, pronoun, full (gem-pro/se-1)\n",
            "\n",
            "              Form\n",
            "Accusative    sek\n",
            "Dative        siz\n",
            "Instrumental  siz\n",
        )
    );
}

#[test]
fn cli_entry_descendant_tree_flags_and_json() {
    use std::collections::BTreeMap;
    use wurda_lexicon::Pos as LexPos;
    use wurda_lexicon_builder::{
        DescendantInput, EntryInput, EtymologyInput, FactInput, PackInput, PackMetaInput,
        PackWriter, ReviewInput, SourceInput,
    };

    let src = SourceInput::Wiktionary {
        page: "Reconstruction:Proto-Germanic/heruz".to_owned(),
        url: "https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/heruz".to_owned(),
        dump_date: "2026-10-01".to_owned(),
    };
    let rev = ReviewInput {
        status: wurda_lexicon::ReviewStatus::Imported,
        by: None,
        date: None,
    };
    let d =
        |lang: &str, term: &str, uncertain: bool, children: Vec<DescendantInput>| DescendantInput {
            lang: lang.to_owned(),
            term: term.to_owned(),
            roman: None,
            target_id: None,
            uncertain,
            source: src.clone(),
            review: rev.clone(),
            children,
        };

    let bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Tree test pack".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![EntryInput {
            id: "gem-pro/heruz-1".to_owned(),
            lang: "gem-pro".to_owned(),
            lemma: "heruz".to_owned(),
            pos: LexPos::Noun,
            affix: None,
            gender: Some(FactInput {
                value: wurda_lexicon::Gender::Masc,
                source: src.clone(),
                review: rev.clone(),
            }),
            class: Some(FactInput {
                value: "noun.u.m".to_owned(),
                source: src.clone(),
                review: rev.clone(),
            }),
            stems: None,
            overrides: vec![],
            senses: vec![],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![src.clone()],
            review: rev.clone(),
            forms: vec![],
            etymology: EtymologyInput {
                text: None,
                links: vec![],
                descendants: vec![
                    d(
                        "gmw-pro",
                        "*heru",
                        false,
                        vec![
                            d("ang", "heoru", false, vec![]),
                            d(
                                "osx",
                                "*heru",
                                false,
                                vec![d("osx", "heruband", false, vec![])],
                            ),
                        ],
                    ),
                    d(
                        "gmq-pro",
                        "*ᚺᛖᚱᚢᛉ",
                        false,
                        vec![d(
                            "non",
                            "hjǫrr",
                            false,
                            vec![d("is", "hjör", false, vec![])],
                        )],
                    ),
                    d("got", "𐌷𐌰𐌹𐍂𐌿𐍃", false, vec![]),
                ],
            },
        }],
        redirects: vec![],
    })
    .expect("write tree pack");

    let tmp = TempDir::new("entry-tree");
    let pack_path = tmp.path().join("tree.wpk");
    fs::write(&pack_path, bytes).expect("write pack");
    let wpk = pack_path.to_str().expect("utf8");

    // Without --tree, entry keeps the flat Descendants: line byte-for-byte.
    let flat = run_cli(&["--pack", wpk, "entry", "heruz", "--no-runes"], &[]);
    assert_eq!(flat.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&flat.stdout),
        concat!(
            "*heruz (gem-pro/heruz-1)  noun, masculine, u-stem  reconstructed, no inscriptions checked yet\n",
            "Descendants: gmw-pro: *heru, gmq-pro: *ᚺᛖᚱᚢᛉ, got: 𐌷𐌰𐌹𐍂𐌿𐍃\n",
            "Sources: Wiktionary: Reconstruction:Proto-Germanic/heruz (https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/heruz, dump 2026-10-01) (imported)\n",
        )
    );

    // With --tree, full tree is printed under a Descendants heading.
    let full = run_cli(
        &["--pack", wpk, "entry", "heruz", "--no-runes", "--tree"],
        &[],
    );
    assert_eq!(full.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&full.stdout),
        concat!(
            "*heruz (gem-pro/heruz-1)  noun, masculine, u-stem  reconstructed, no inscriptions checked yet\n",
            "Descendants\n",
            "├─ gmw-pro  Proto-West Germanic  *heru\n",
            "│  ├─ ang  Old English  heoru\n",
            "│  └─ osx  Old Saxon  *heru\n",
            "│     └─ osx  Old Saxon  heruband\n",
            "├─ gmq-pro  Proto-Norse  *ᚺᛖᚱᚢᛉ\n",
            "│  └─ non  Old Norse  hjǫrr\n",
            "│     └─ is  Icelandic  hjör\n",
            "└─ got  Gothic  𐌷𐌰𐌹𐍂𐌿𐍃\n",
            "Sources: Wiktionary: Reconstruction:Proto-Germanic/heruz (https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/heruz, dump 2026-10-01) (imported)\n",
        )
    );

    // With --tree --depth 2, cut branches show `└─ … N more`.
    let d2 = run_cli(
        &[
            "--pack",
            wpk,
            "entry",
            "heruz",
            "--no-runes",
            "--tree",
            "--depth",
            "2",
        ],
        &[],
    );
    assert_eq!(d2.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&d2.stdout),
        concat!(
            "*heruz (gem-pro/heruz-1)  noun, masculine, u-stem  reconstructed, no inscriptions checked yet\n",
            "Descendants\n",
            "├─ gmw-pro  Proto-West Germanic  *heru\n",
            "│  ├─ ang  Old English  heoru\n",
            "│  └─ osx  Old Saxon  *heru\n",
            "│     └─ \u{2026} 1 more\n",
            "├─ gmq-pro  Proto-Norse  *ᚺᛖᚱᚢᛉ\n",
            "│  └─ non  Old Norse  hjǫrr\n",
            "│     └─ \u{2026} 1 more\n",
            "└─ got  Gothic  𐌷𐌰𐌹𐍂𐌿𐍃\n",
            "Sources: Wiktionary: Reconstruction:Proto-Germanic/heruz (https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/heruz, dump 2026-10-01) (imported)\n",
        )
    );

    // --json output is byte-for-byte identical with or without --tree and --depth.
    let j_plain = run_cli(&["--pack", wpk, "--json", "entry", "heruz"], &[]);
    let j_tree = run_cli(&["--pack", wpk, "--json", "entry", "heruz", "--tree"], &[]);
    let j_depth = run_cli(
        &[
            "--pack", wpk, "--json", "entry", "heruz", "--tree", "--depth", "2",
        ],
        &[],
    );
    assert_eq!(j_plain.status.code(), Some(0));
    assert_eq!(j_tree.stdout, j_plain.stdout);
    assert_eq!(j_depth.stdout, j_plain.stdout);

    // --depth without --tree is a clap usage error (exit 2).
    let no_tree = run_cli(&["--pack", wpk, "entry", "heruz", "--depth", "2"], &[]);
    assert_eq!(no_tree.status.code(), Some(2));
    let no_tree_json = run_cli(
        &["--pack", wpk, "--json", "entry", "heruz", "--depth", "2"],
        &[],
    );
    assert_eq!(no_tree_json.status.code(), Some(2));
    let ntj = parse_json(&no_tree_json);
    assert_eq!(ntj["ok"], false);
    assert_eq!(ntj["error"]["code"], "invalid_input");

    // --depth 0 --tree is a clap usage error (exit 2).
    let zero_depth = run_cli(
        &["--pack", wpk, "entry", "heruz", "--tree", "--depth", "0"],
        &[],
    );
    assert_eq!(zero_depth.status.code(), Some(2));
}

#[test]
#[ignore = "requires WURDA_FULL_PGMC_PACK pointing to the released Proto-Germanic pack"]
fn cli_entry_tree_full_pack_goldens() {
    let pack_path = std::env::var("WURDA_FULL_PGMC_PACK")
        .expect("set WURDA_FULL_PGMC_PACK to the released .wpk path");

    let count_desc_lines = |stdout: &str| -> usize {
        let mut inside = false;
        let mut count = 0usize;
        for line in stdout.lines() {
            if line == "Descendants" {
                inside = true;
                continue;
            }
            if inside {
                if line.starts_with('├')
                    || line.starts_with('└')
                    || line.starts_with('│')
                    || line.starts_with(' ')
                {
                    count += 1;
                } else {
                    break;
                }
            }
        }
        count
    };

    let wulfaz = run_cli(&["--pack", &pack_path, "entry", "wulfaz", "--tree"], &[]);
    assert_eq!(wulfaz.status.code(), Some(0));
    let wulfaz_txt = String::from_utf8(wulfaz.stdout).expect("utf8");
    assert_eq!(count_desc_lines(&wulfaz_txt), 45);
    assert!(wulfaz_txt.contains("├─ gmw-pro  Proto-West Germanic  *wulf\n"));
    assert!(wulfaz_txt.contains("│  ├─ ang  Old English  wulf\n"));
    assert!(wulfaz_txt.contains("├─ gmq-pro  Proto-Norse  *ᚹᚢᛚᚠᚨᛉ\n"));
    assert!(wulfaz_txt.contains("│  └─ non  Old Norse  ulfr, úlfr\n"));
    assert!(wulfaz_txt.contains("└─ got  Gothic  𐍅𐌿𐌻𐍆𐍃\n"));

    let fader = run_cli(&["--pack", &pack_path, "entry", "fadēr", "--tree"], &[]);
    assert_eq!(fader.status.code(), Some(0));
    assert_eq!(
        count_desc_lines(&String::from_utf8(fader.stdout).expect("utf8")),
        41
    );

    let fader_d2 = run_cli(
        &[
            "--pack", &pack_path, "entry", "fadēr", "--tree", "--depth", "2",
        ],
        &[],
    );
    assert_eq!(fader_d2.status.code(), Some(0));
    let fader_d2_txt = String::from_utf8(fader_d2.stdout).expect("utf8");
    assert!(fader_d2_txt.contains("   ├─ ang  Old English  fæder\n   │  └─ \u{2026} 7 more\n"));
    assert!(fader_d2_txt.contains("   └─ odt  Old Dutch  fadar\n      └─ \u{2026} 23 more\n"));

    let bergana = run_cli(&["--pack", &pack_path, "entry", "berganą", "--tree"], &[]);
    assert_eq!(bergana.status.code(), Some(0));
    let bergana_txt = String::from_utf8(bergana.stdout).expect("utf8");
    assert_eq!(count_desc_lines(&bergana_txt), 30);
    assert!(bergana_txt.contains("│  │        └─ fi  Finnish  pärjätä (uncertain)\n"));
    assert!(bergana_txt.contains("└─ got  Gothic  𐌱𐌰𐌹𐍂𐌲𐌰𐌽\n"));
}
