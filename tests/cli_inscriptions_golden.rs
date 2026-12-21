mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use wurda::{
    AttestationKind, CandidateSourceKind, Core, CoreConfig, EntryRequest, EntryResponse, ErrorCode,
    LabelKind, ReadRequest,
};
use wurda_lexicon::FORMAT_MAJOR;
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, GlossInput, PackInput, PackMetaInput, PackWriter, ReviewInput,
    SenseInput, SourceInput,
};

use self::common::{TempDir, parse_json, run_cli};

const RUNDATA_ATTR: &str = "Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas";

fn make_entry(id: &str, lemma: &str, pos: wurda_lexicon::Pos, gloss: &str) -> EntryInput {
    let page = format!("Reconstruction:Proto-Germanic/{lemma}");
    let src = SourceInput::Wiktionary {
        page: page.clone(),
        url: format!("https://en.wiktionary.org/wiki/{page}"),
        dump_date: "2026-10-01".to_owned(),
    };
    let rev = ReviewInput {
        status: wurda_lexicon::ReviewStatus::Imported,
        by: None,
        date: None,
    };
    EntryInput {
        id: id.to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: lemma.to_owned(),
        pos,
        affix: None,
        gender: None,
        class: None,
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
}

fn build_golden_lexicon_pack() -> Arc<[u8]> {
    let entries = vec![
        make_entry(
            "gem-pro/alu-1",
            "alu",
            wurda_lexicon::Pos::Noun,
            "beer, ale",
        ),
        make_entry("gem-pro/ek-1", "ek", wurda_lexicon::Pos::Pron, "I"),
        make_entry(
            "gem-pro/erlaz-1",
            "erlaz",
            wurda_lexicon::Pos::Noun,
            "man, nobleman",
        ),
        make_entry(
            "gem-pro/faihijana-1",
            "faihijaną",
            wurda_lexicon::Pos::Verb,
            "to color, paint",
        ),
        EntryInput {
            id: "gem-pro/harjaz-1".to_owned(),
            lang: "gem-pro".to_owned(),
            lemma: "harjaz".to_owned(),
            pos: wurda_lexicon::Pos::Noun,
            affix: None,
            gender: None,
            class: None,
            stems: None,
            overrides: vec![],
            senses: vec![
                SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "army".to_owned(),
                        source: SourceInput::Wiktionary {
                            page: "Reconstruction:Proto-Germanic/harjaz".to_owned(),
                            url: "https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/harjaz".to_owned(),
                            dump_date: "2026-10-01".to_owned(),
                        },
                        review: ReviewInput {
                            status: wurda_lexicon::ReviewStatus::Imported,
                            by: None,
                            date: None,
                        },
                    }],
                    tags: vec![],
                },
                SenseInput {
                    id: "s2".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "army leader; commander; warrior".to_owned(),
                        source: SourceInput::Wiktionary {
                            page: "Reconstruction:Proto-Germanic/harjaz".to_owned(),
                            url: "https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/harjaz".to_owned(),
                            dump_date: "2026-10-01".to_owned(),
                        },
                        review: ReviewInput {
                            status: wurda_lexicon::ReviewStatus::Imported,
                            by: None,
                            date: None,
                        },
                    }],
                    tags: vec![],
                },
            ],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![SourceInput::Wiktionary {
                page: "Reconstruction:Proto-Germanic/harjaz".to_owned(),
                url: "https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/harjaz".to_owned(),
                dump_date: "2026-10-01".to_owned(),
            }],
            review: ReviewInput {
                status: wurda_lexicon::ReviewStatus::Imported,
                by: None,
                date: None,
            },
            forms: vec![],
            etymology: EtymologyInput::default(),
        },
        make_entry(
            "gem-pro/hrozaz-1",
            "hrōzaz",
            wurda_lexicon::Pos::Adj,
            "active, stirring, moving; agile",
        ),
        make_entry("gem-pro/sa-1", "sa", wurda_lexicon::Pos::Pron, "that, the"),
        make_entry(
            "gem-pro/satjana-1",
            "satjaną",
            wurda_lexicon::Pos::Verb,
            "to set, to place down",
        ),
        make_entry(
            "gem-pro/stainawarjaz-1",
            "Stainawarjaz",
            wurda_lexicon::Pos::Propn,
            "a male given name",
        ),
        make_entry(
            "gem-pro/swebaharjaz-1",
            "Swēbaharjaz",
            wurda_lexicon::Pos::Propn,
            "a male given name",
        ),
        make_entry(
            "gem-pro/swebaz-1",
            "swēbaz",
            wurda_lexicon::Pos::Noun,
            "someone of the Suebi",
        ),
        make_entry(
            "gem-pro/swerda-1",
            "swerdą",
            wurda_lexicon::Pos::Noun,
            "sword",
        ),
        make_entry(
            "gem-pro/that-1",
            "þat",
            wurda_lexicon::Pos::Det,
            "neuter of *sa",
        ),
        make_entry("gem-pro/ut-1", "ūt", wurda_lexicon::Pos::Adv, "out"),
        make_entry(
            "gem-pro/warjaz-1",
            "warjaz",
            wurda_lexicon::Pos::Noun,
            "defender",
        ),
        make_entry(
            "gem-pro/wurkijana-1",
            "wurkijaną",
            wurda_lexicon::Pos::Verb,
            "to work, to do work",
        ),
    ];
    let meta = PackMetaInput {
        data_version: "2026.10.01-1".to_owned(),
        languages: vec!["gem-pro".to_owned()],
        licence: "CC BY-SA 4.0".to_owned(),
        attribution: "English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0".to_owned(),
        builder_version: "0.2.0".to_owned(),
        alphabet_rule_pack: None,
        morphology_table_pack: None,
        orthography_majors: BTreeMap::new(),
        sources: vec![],
    };
    let bytes = PackWriter::write(&PackInput {
        meta,
        entries,
        redirects: vec![],
    })
    .expect("build golden lexicon");
    assert_eq!(&bytes[..8], b"WURDAPK\0");
    assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), FORMAT_MAJOR);
    Arc::from(bytes)
}

fn golden_corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture/inscriptions-golden")
}

fn load_envelope_validator() -> jsonschema::Validator {
    let schema_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json");
    let schema: Value =
        serde_json::from_slice(&fs::read(schema_path).expect("read envelope schema"))
            .expect("parse envelope schema");
    jsonschema::draft202012::new(&schema).expect("compile envelope schema")
}

#[test]
fn golden_real_rundata_cli_and_sdk() {
    let tmp = TempDir::new("ins-golden");
    let lex_bytes = build_golden_lexicon_pack();
    let lex_wpk = tmp.path().join("lexicon.wpk");
    fs::write(&lex_wpk, &*lex_bytes).expect("write lexicon.wpk");

    let ins_out = tmp.path().join("ins-dist");
    let build = run_cli(
        &[
            "--json",
            "build",
            "inscriptions",
            "--corpus",
            golden_corpus_dir().to_str().expect("utf8"),
            "--lexicon",
            lex_wpk.to_str().expect("utf8"),
            "--out",
            ins_out.to_str().expect("utf8"),
            "--data-version",
            "2026.12.19-golden",
        ],
        &[],
    );
    assert_eq!(
        build.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let ins_wpk = ins_out.join("wurda-inscriptions-2026.12.19-golden.wpk");
    let ins_bytes: Arc<[u8]> = Arc::from(fs::read(&ins_wpk).expect("read ins.wpk"));
    let lex_str = lex_wpk.to_str().expect("utf8");
    let ins_str = ins_wpk.to_str().expect("utf8");
    let validator = load_envelope_validator();

    // 1. attests harjaz: direct DR 207 before compound Bo KJ73, with full inscriptions.
    let h_txt = run_cli(
        &["--pack", lex_str, "--pack", ins_str, "attests", "harjaz"],
        &[],
    );
    assert_eq!(h_txt.status.code(), Some(0));
    let h_out = String::from_utf8_lossy(&h_txt.stdout);
    assert!(
        h_out.contains("harjaz  noun, \"army; army leader; commander; warrior\"  attested"),
        "expected all glosses joined in attests header:\n{h_out}"
    );
    let dr207_pos = h_out.find("DR 207").expect("DR 207 present");
    let kj73_pos = h_out.find("Bo KJ73").expect("Bo KJ73 present");
    assert!(
        dr207_pos < kj73_pos,
        "direct hit must precede compound hit:\n{h_out}"
    );
    assert!(
        h_out.contains("comb, Vimose, Fyn, Denmark"),
        "expected English object, region, and full country for DR 207:\n{h_out}"
    );
    assert!(
        h_out.contains("Proto-Norse period, ca 160 (Imer 2007)"),
        "expected English dating for DR 207:\n{h_out}"
    );
    assert!(
        h_out.contains("runestone, Rö, Bohuslän, Sweden"),
        "expected English object, province, and full country for Bo KJ73:\n{h_out}"
    );
    assert!(
        h_out.contains("Proto-Norse period, 160\u{2013}375/400 (Imer 2007)"),
        "expected English dating for Bo KJ73:\n{h_out}"
    );
    assert!(h_out.contains("[[harja]]"), "{h_out}");
    assert!(h_out.contains("[[ᚺᚨᚱᛃᚨ]]"), "{h_out}");
    assert!(h_out.contains("Translation: Harja."), "{h_out}");
    assert!(h_out.contains("[[swabaharjaz]]"), "{h_out}");
    assert!(h_out.contains("[[ᛊᚹᚨᛒᚨᚺᚨᚱᛃᚨᛉ]]"), "{h_out}");
    assert!(
        h_out.contains("ek hra(z)az/hra(þ)az satido -tain ¶ ana----(r) ¶"),
        "expected verbatim Bo KJ73 transliteration with line markers:\n{h_out}"
    );
    assert!(
        h_out.contains("stainawarijaz fahido"),
        "expected full Bo KJ73 transliteration without truncation:\n{h_out}"
    );
    assert!(
        h_out.contains("I, Hrazaz/Hraþaz raised the stone"),
        "expected verbatim Bo KJ73 translation:\n{h_out}"
    );
    for line in h_out.lines() {
        if line.starts_with("    Transliteration:")
            || line.starts_with("    Translation:")
            || line.starts_with("    Runes:")
            || line.starts_with("                 ")
        {
            assert!(
                line.chars().count() <= 80,
                "wrapped line exceeded 80 cols ({}): {line}",
                line.chars().count()
            );
        }
    }
    assert!(h_out.trim_end().ends_with(RUNDATA_ATTR), "{h_out}");

    // 1b. --short restores the compact one-line-per-inscription layout.
    let h_short = run_cli(
        &[
            "--pack", lex_str, "--pack", ins_str, "attests", "harjaz", "--short",
        ],
        &[],
    );
    assert_eq!(h_short.status.code(), Some(0));
    let hs_out = String::from_utf8_lossy(&h_short.stdout);
    assert!(!hs_out.contains("Transliteration:"), "{hs_out}");
    assert!(!hs_out.contains("[[harja]]"), "{hs_out}");
    assert!(hs_out.contains("harja"), "{hs_out}");
    assert!(hs_out.contains("in swabaharjaz"), "{hs_out}");
    assert!(hs_out.trim_end().ends_with(RUNDATA_ATTR), "{hs_out}");

    // 1c. --color always uses ANSI bold+reverse video highlighting instead of [[ ]].
    let h_color = run_cli(
        &[
            "--color", "always", "--pack", lex_str, "--pack", ins_str, "attests", "harjaz",
        ],
        &[],
    );
    assert_eq!(h_color.status.code(), Some(0));
    let hc_out = String::from_utf8_lossy(&h_color.stdout);
    assert!(hc_out.contains("\x1b[1;7mharja\x1b[0m"), "{hc_out}");
    assert!(hc_out.contains("\x1b[1;7mᚺᚨᚱᛃᚨ\x1b[0m"), "{hc_out}");
    assert!(!hc_out.contains("[[harja]]"), "{hc_out}");

    let h_json = run_cli(
        &[
            "--json", "--pack", lex_str, "--pack", ins_str, "attests", "harjaz",
        ],
        &[],
    );
    assert_eq!(h_json.status.code(), Some(0));
    let h_env = parse_json(&h_json);
    assert!(
        validator.is_valid(&h_env),
        "invalid attests schema: {h_env}"
    );
    assert_eq!(h_env["result"]["label"]["kind"], "attested");
    assert_eq!(
        h_env["result"]["label"]["checked_against"],
        "2026.12.19-golden"
    );
    assert_eq!(
        h_env["result"]["gloss_preview"],
        "army; army leader; commander; warrior"
    );
    let att0 = &h_env["result"]["attestations"][0];
    assert_eq!(att0["signum"], "DR 207");
    assert_eq!(att0["kind"], "direct");
    assert_eq!(att0["object_type"], "kam");
    assert_eq!(att0["object_type_sv"], "kam");
    assert_eq!(att0["object_type_en"], "comb");
    assert_eq!(att0["dating"], "U ca 160 (Imer 2007)");
    assert_eq!(att0["transliteration"], "harja");
    assert_eq!(att0["runes"], "ᚺᚨᚱᛃᚨ");
    assert_eq!(att0["translation"], "Harja.");
    assert_eq!(att0["token_span"]["start"], 0);
    assert_eq!(att0["token_span"]["end"], 5);
    assert_eq!(att0["token_runes_span"]["start"], 0);
    assert_eq!(att0["token_runes_span"]["end"], "ᚺᚨᚱᛃᚨ".len());

    let att1 = &h_env["result"]["attestations"][1];
    assert_eq!(att1["signum"], "Bo KJ73");
    assert_eq!(att1["kind"], "compound");
    assert_eq!(att1["object_type_sv"], "runsten");
    assert_eq!(att1["object_type_en"], "runestone");
    let tr1 = att1["transliteration"].as_str().expect("tr1");
    let s1 = att1["token_span"]["start"].as_u64().expect("s1") as usize;
    let e1 = att1["token_span"]["end"].as_u64().expect("e1") as usize;
    assert_eq!(&tr1[s1..e1], "swabaharjaz");
    let rn1 = att1["runes"].as_str().expect("rn1");
    let rs1 = att1["token_runes_span"]["start"].as_u64().expect("rs1") as usize;
    let re1 = att1["token_runes_span"]["end"].as_u64().expect("re1") as usize;
    assert_eq!(&rn1[rs1..re1], "ᛊᚹᚨᛒᚨᚺᚨᚱᛃᚨᛉ");

    // 2. attests swēbaharjaz.
    let sw_out = run_cli(
        &[
            "--pack",
            lex_str,
            "--pack",
            ins_str,
            "attests",
            "Swēbaharjaz",
        ],
        &[],
    );
    assert_eq!(sw_out.status.code(), Some(0));
    let sw_txt = String::from_utf8_lossy(&sw_out.stdout);
    assert!(sw_txt.contains("Bo KJ73"), "{sw_txt}");
    assert!(sw_txt.contains("swabaharjaz"), "{sw_txt}");
    assert!(sw_txt.trim_end().ends_with(RUNDATA_ATTR), "{sw_txt}");

    // 3. attests erlaz.
    let er_out = run_cli(
        &["--pack", lex_str, "--pack", ins_str, "attests", "erlaz"],
        &[],
    );
    assert_eq!(er_out.status.code(), Some(0));
    let er_txt = String::from_utf8_lossy(&er_out.stdout);
    for sig in ["DR 261", "N KJ56", "N KJ69", "N KJ71"] {
        assert!(er_txt.contains(sig), "missing {sig}:\n{er_txt}");
    }
    assert!(er_txt.contains("erilaz"), "{er_txt}");
    assert!(er_txt.contains("irilaz"), "{er_txt}");
    assert!(er_txt.trim_end().ends_with(RUNDATA_ATTR), "{er_txt}");

    // 4. inscription "DR 207".
    let ins_txt = run_cli(
        &[
            "--pack",
            lex_str,
            "--pack",
            ins_str,
            "inscription",
            "DR 207",
        ],
        &[],
    );
    assert_eq!(ins_txt.status.code(), Some(0));
    let i_out = String::from_utf8_lossy(&ins_txt.stdout);
    assert!(i_out.contains("DR 207 (DR 207 U)"), "{i_out}");
    assert!(i_out.contains("Object: comb, bone"), "{i_out}");
    assert!(
        i_out.contains("Find place: Vimose, Næsbyhoved Broby sn, Odense hd, Fyn, Denmark"),
        "{i_out}"
    );
    assert!(
        i_out.contains("Dating: Proto-Norse period, ca 160 (Imer 2007)"),
        "{i_out}"
    );
    assert!(i_out.contains("ᚺᚨᚱᛃᚨ"), "{i_out}");
    assert!(
        i_out.contains("Normalisation (National Old Nordic): \"Harja."),
        "{i_out}"
    );
    assert!(
        i_out.contains("Normalisation (Old West Norse): \"Harja."),
        "{i_out}"
    );
    assert!(i_out.contains("Translation (English): Harja."), "{i_out}");
    assert!(i_out.contains("gem-pro/harjaz-1"), "{i_out}");
    assert!(i_out.trim_end().ends_with(RUNDATA_ATTR), "{i_out}");

    let ins_json = run_cli(
        &[
            "--json",
            "--pack",
            lex_str,
            "--pack",
            ins_str,
            "inscription",
            "DR 207",
        ],
        &[],
    );
    assert_eq!(ins_json.status.code(), Some(0));
    let i_env = parse_json(&ins_json);
    assert!(
        validator.is_valid(&i_env),
        "invalid inscription schema: {i_env}"
    );
    assert_eq!(i_env["result"]["object"]["object_type_sv"], "kam");
    assert_eq!(i_env["result"]["object"]["object_type_en"], "comb");
    assert_eq!(i_env["result"]["object"]["material_sv"], "ben");
    assert_eq!(i_env["result"]["object"]["material_en"], "bone");
    assert_eq!(i_env["result"]["object"]["find_place"]["country"], "DK");
    assert_eq!(i_env["result"]["dating"]["text"], "U ca 160 (Imer 2007)");
    assert_eq!(i_env["result"]["tokens"][0]["span"]["start"], 0);
    assert_eq!(i_env["result"]["tokens"][0]["span"]["end"], 5);
    assert_eq!(i_env["result"]["tokens"][0]["runes_span"]["start"], 0);
    assert_eq!(
        i_env["result"]["tokens"][0]["runes_span"]["end"],
        "ᚺᚨᚱᛃᚨ".len()
    );

    // 5. Unattested entry swerdą.
    let un_out = run_cli(
        &["--pack", lex_str, "--pack", ins_str, "attests", "swerdą"],
        &[],
    );
    assert_eq!(un_out.status.code(), Some(0));
    let un_txt = String::from_utf8_lossy(&un_out.stdout);
    assert!(un_txt.contains("reconstructed"), "{un_txt}");
    assert!(un_txt.contains("(no accepted attestations)"), "{un_txt}");
    assert!(un_txt.trim_end().ends_with(RUNDATA_ATTR), "{un_txt}");

    // 6. entry harjaz shows full Attested in blocks + source line; entry erlaz (>3) shows summary; entry swerdą stays reconstructed.
    let eh = run_cli(
        &["--pack", lex_str, "--pack", ins_str, "entry", "harjaz"],
        &[],
    );
    assert_eq!(eh.status.code(), Some(0));
    let eh_txt = String::from_utf8_lossy(&eh.stdout);
    assert!(eh_txt.contains("Attested in:\n"), "{eh_txt}");
    assert!(eh_txt.contains("DR 207"), "{eh_txt}");
    assert!(eh_txt.contains("[[harja]]"), "{eh_txt}");
    assert!(eh_txt.contains("[[ᚺᚨᚱᛃᚨ]]"), "{eh_txt}");
    assert!(eh_txt.contains("Bo KJ73"), "{eh_txt}");
    assert!(eh_txt.contains("[[swabaharjaz]]"), "{eh_txt}");
    assert!(eh_txt.trim_end().ends_with(RUNDATA_ATTR), "{eh_txt}");

    let ee = run_cli(
        &["--pack", lex_str, "--pack", ins_str, "entry", "erlaz"],
        &[],
    );
    assert_eq!(ee.status.code(), Some(0));
    let ee_txt = String::from_utf8_lossy(&ee.stdout);
    assert!(
        ee_txt.contains("Attested in: 5 inscriptions (run `wurda attests erlaz` to see all)"),
        "{ee_txt}"
    );
    assert!(ee_txt.trim_end().ends_with(RUNDATA_ATTR), "{ee_txt}");

    let es = run_cli(
        &["--pack", lex_str, "--pack", ins_str, "entry", "swerdą"],
        &[],
    );
    assert_eq!(es.status.code(), Some(0));
    let es_txt = String::from_utf8_lossy(&es.stdout);
    assert!(
        es_txt.contains("reconstructed (checked 2026.12.19-golden)"),
        "{es_txt}"
    );
    assert!(!es_txt.contains("Attested in:"), "{es_txt}");

    // 7. info --json validates against envelope schema.
    let info_j = run_cli(
        &["--json", "--pack", lex_str, "--pack", ins_str, "info"],
        &[],
    );
    assert_eq!(info_j.status.code(), Some(0));
    let info_env = parse_json(&info_j);
    assert!(
        validator.is_valid(&info_env),
        "invalid info schema: {info_env}"
    );
    assert_eq!(
        info_env["result"]["inscriptions_pack"]["data_version"],
        "2026.12.19-golden"
    );

    // 8. SDK checks: with pack -> Attested + RuneKeyInscription; without pack -> backward compat.
    let core_with =
        Core::open(CoreConfig::new(vec![Arc::clone(&lex_bytes)]).with_inscriptions_pack(ins_bytes))
            .expect("open with inscriptions");
    let atts = core_with
        .attestations("gem-pro/harjaz-1")
        .expect("attestations");
    assert_eq!(atts.len(), 2);
    assert_eq!(atts[0].kind, AttestationKind::Direct);
    assert_eq!(atts[1].kind, AttestationKind::Compound);

    let read_res = core_with
        .read(&ReadRequest {
            runes: "ᚺᚨᚱᛃᚨ".to_owned(),
            pairing: Some("gem-pro.elder-futhark".to_owned()),
            max_candidates: 10,
        })
        .expect("read harja");
    let top_cand = &read_res.words[0].candidates[0];
    assert_eq!(top_cand.source, CandidateSourceKind::RuneKeyInscription);
    assert_eq!(top_cand.label.kind, LabelKind::Attested);

    let list_res = core_with.inscriptions().expect("core.inscriptions");
    assert_eq!(list_res.inscriptions.len(), 6);
    let dr_row = list_res
        .inscriptions
        .iter()
        .find(|r| r.id == "dr-207")
        .expect("dr-207 in list");
    assert_eq!(dr_row.signum, "DR 207");
    assert_eq!(dr_row.runes.as_deref(), Some("ᚺᚨᚱᛃᚨ"));
    assert_eq!(dr_row.attests_count, 1);

    let core_without = Core::open(CoreConfig::new(vec![lex_bytes])).expect("open without");
    assert_eq!(
        core_without.inscriptions().expect_err("no pack").code,
        ErrorCode::NotAvailable
    );
    assert_eq!(
        core_without
            .attestations("gem-pro/harjaz-1")
            .expect_err("no pack")
            .code,
        ErrorCode::NotAvailable
    );
    assert_eq!(
        core_without
            .inscription("DR 207")
            .expect_err("no pack")
            .code,
        ErrorCode::NotAvailable
    );
    let EntryResponse::Found(det) = core_without
        .entry(&EntryRequest {
            id_or_lemma: "harjaz".to_owned(),
            language: Some("gem-pro".to_owned()),
            with_runes: false,
        })
        .expect("entry without pack")
    else {
        panic!("expected found");
    };
    assert_eq!(det.label.kind, LabelKind::Reconstructed);
    assert_eq!(det.label.checked_against, None);
    assert!(det.attestations.is_empty());

    // 9. attested_only search filter (with and without inscriptions pack).
    let att_empty = core_with
        .search(&wurda::SearchRequest {
            query: String::new(),
            language: Some("gem-pro".to_owned()),
            mode: wurda::SearchMode::Auto,
            limit: 100,
            typos: true,
            attested_only: true,
        })
        .expect("empty attested_only search");
    assert!(!att_empty.truncated);
    assert!(
        att_empty
            .hits
            .iter()
            .any(|h| h.entry_id == "gem-pro/harjaz-1")
    );
    assert!(
        !att_empty
            .hits
            .iter()
            .any(|h| h.entry_id == "gem-pro/swerda-1")
    );
    assert!(
        att_empty
            .hits
            .iter()
            .all(|h| h.label.kind == LabelKind::Attested)
    );

    let att_query = core_with
        .search(&wurda::SearchRequest {
            query: "harjaz".to_owned(),
            language: Some("gem-pro".to_owned()),
            mode: wurda::SearchMode::Auto,
            limit: 20,
            typos: true,
            attested_only: true,
        })
        .expect("harjaz attested_only search");
    assert!(
        att_query
            .hits
            .iter()
            .any(|h| h.entry_id == "gem-pro/harjaz-1")
    );
    assert!(
        att_query
            .hits
            .iter()
            .all(|h| h.label.kind == LabelKind::Attested)
    );

    let att_miss = core_with
        .search(&wurda::SearchRequest {
            query: "swerdą".to_owned(),
            language: Some("gem-pro".to_owned()),
            mode: wurda::SearchMode::Auto,
            limit: 20,
            typos: true,
            attested_only: true,
        })
        .expect("swerda attested_only search");
    assert!(att_miss.hits.is_empty());

    let att_no_pack = core_without
        .search(&wurda::SearchRequest {
            query: String::new(),
            language: Some("gem-pro".to_owned()),
            mode: wurda::SearchMode::Auto,
            limit: 20,
            typos: true,
            attested_only: true,
        })
        .expect("attested_only without pack");
    assert!(att_no_pack.hits.is_empty());
    assert!(!att_no_pack.truncated);

    // Core::attests matches CLI JSON envelope result.
    let attests_sdk = core_with.attests("harjaz", None).expect("core.attests");
    assert_eq!(attests_sdk.entry_id, "gem-pro/harjaz-1");
    assert_eq!(
        attests_sdk.gloss_preview,
        "army; army leader; commander; warrior"
    );
    assert_eq!(attests_sdk.attestations.len(), 2);

    // CLI search --attested-only (with no query).
    let cli_att = run_cli(
        &[
            "--json",
            "--pack",
            lex_str,
            "--pack",
            ins_str,
            "search",
            "--attested-only",
            "--limit",
            "100",
        ],
        &[],
    );
    assert_eq!(cli_att.status.code(), Some(0));
    let cli_att_env = parse_json(&cli_att);
    assert!(
        validator.is_valid(&cli_att_env),
        "invalid search --attested-only schema: {cli_att_env}"
    );
    assert_eq!(
        cli_att_env["result"]["hits"].as_array().unwrap().len(),
        att_empty.hits.len()
    );
}

#[test]
fn golden_real_signed_packs_full_inscriptions() {
    let Some(real_dir) = std::env::var_os("WURDA_REAL_PACKS_DIR").map(PathBuf::from) else {
        return;
    };
    let lex_path = real_dir.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
    let ins_path = real_dir.join("wurda-inscriptions-2026.12.20-1.wpk");
    if !lex_path.is_file() || !ins_path.is_file() {
        return;
    }
    let lex = lex_path.to_str().expect("utf8");
    let ins = ins_path.to_str().expect("utf8");

    // attests harjaz: DR 207 short, Bo KJ73 long and wrapped.
    let harjaz = run_cli(&["--pack", lex, "--pack", ins, "attests", "harjaz"], &[]);
    assert_eq!(harjaz.status.code(), Some(0));
    let h_txt = String::from_utf8_lossy(&harjaz.stdout);
    assert!(h_txt.contains("[[harja]]"), "{h_txt}");
    assert!(h_txt.contains("[[ᚺᚨᚱᛃᚨ]]"), "{h_txt}");
    assert!(h_txt.contains("[[swabaharjaz]]"), "{h_txt}");
    assert!(h_txt.contains("[[ᛊᚹᚨᛒᚨᚺᚨᚱᛃᚨᛉ]]"), "{h_txt}");
    assert!(h_txt.trim_end().ends_with(RUNDATA_ATTR), "{h_txt}");

    // attests erlaz.
    let erlaz = run_cli(&["--pack", lex, "--pack", ins, "attests", "erlaz"], &[]);
    assert_eq!(erlaz.status.code(), Some(0));
    let e_txt = String::from_utf8_lossy(&erlaz.stdout);
    for sig in ["DR 261", "N KJ56", "N KJ69", "N KJ71"] {
        assert!(e_txt.contains(sig), "missing {sig}:\n{e_txt}");
    }
    assert!(e_txt.contains("Transliteration:"), "{e_txt}");
    assert!(e_txt.trim_end().ends_with(RUNDATA_ATTR), "{e_txt}");

    // entry harjaz shows full inscriptions.
    let eh = run_cli(&["--pack", lex, "--pack", ins, "entry", "harjaz"], &[]);
    assert_eq!(eh.status.code(), Some(0));
    let eh_txt = String::from_utf8_lossy(&eh.stdout);
    assert!(eh_txt.contains("[[harja]]"), "{eh_txt}");
    assert!(eh_txt.contains("[[swabaharjaz]]"), "{eh_txt}");
    assert!(eh_txt.trim_end().ends_with(RUNDATA_ATTR), "{eh_txt}");

    // entry alu (>3 inscriptions) shows count summary line.
    let ea = run_cli(&["--pack", lex, "--pack", ins, "entry", "alu"], &[]);
    assert_eq!(ea.status.code(), Some(0));
    let ea_txt = String::from_utf8_lossy(&ea.stdout);
    assert!(
        ea_txt.contains("Attested in: 22 inscriptions (run `wurda attests alu` to see all)"),
        "{ea_txt}"
    );

    // attests gem-pro/alu-1 --short gives compact one-line layout.
    let alu_short = run_cli(
        &[
            "--pack",
            lex,
            "--pack",
            ins,
            "attests",
            "gem-pro/alu-1",
            "--short",
        ],
        &[],
    );
    assert_eq!(alu_short.status.code(), Some(0));
    let as_txt = String::from_utf8_lossy(&alu_short.stdout);
    assert!(!as_txt.contains("Transliteration:"), "{as_txt}");
    assert!(as_txt.contains("DR 261"), "{as_txt}");
    assert!(as_txt.trim_end().ends_with(RUNDATA_ATTR), "{as_txt}");

    // Core::inscriptions() lists all 278 inscriptions.
    let core = Core::open(
        CoreConfig::new(vec![Arc::from(fs::read(&lex_path).expect("read lex"))])
            .with_inscriptions_pack(Arc::from(fs::read(&ins_path).expect("read ins"))),
    )
    .expect("open real packs");
    let list = core.inscriptions().expect("list real inscriptions");
    assert_eq!(list.inscriptions.len(), 278);
}
