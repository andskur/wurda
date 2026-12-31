//! Integration tests for Old Norse (`non`) SDK and CLI behavior using Format 2.3 fixtures,
//! plus an optional env-gated test against real packs (`WURDA_NON_PACK`, `WURDA_GEM_PRO_PACK`).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use jsonschema::Validator;
use serde_json::Value;
use unic_dummy::line_width;
use wurda::{Core, CrossLinkDirection, EntryRequest, EntryResponse, LabelKind};
use wurda_lexicon::{
    CrossLinkBucket, CrossLinksSection, EntryMetaRecord, EntryMetaSection, EtymologyRelation,
    FormOrigin, Gender, Pos, ReviewStatus,
};
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, EtymologyLinkInput, FactInput, FormInput, GlossInput, PackInput,
    PackMetaInput, PackWriter, ReviewInput, SenseInput, SourceInput,
};

use self::common::{TempDir, parse_json, run_cli};

mod unic_dummy {
    pub fn line_width(s: &str) -> usize {
        s.chars()
            .filter(|&c| {
                !matches!(
                    c,
                    '\u{0300}'..='\u{036F}'
                        | '\u{1AB0}'..='\u{1AFF}'
                        | '\u{1DC0}'..='\u{1DFF}'
                        | '\u{20D0}'..='\u{20FF}'
                        | '\u{FE20}'..='\u{FE2F}'
                )
            })
            .count()
    }
}

fn schema_validator() -> Validator {
    let schema_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json");
    let raw = fs::read_to_string(&schema_path).expect("read envelope.schema.json");
    let schema: Value = serde_json::from_str(&raw).expect("parse envelope.schema.json");
    jsonschema::draft202012::new(&schema).expect("compile envelope.schema.json")
}

fn assert_schema_valid(validator: &Validator, value: &Value, label: &str) {
    let errs: Vec<String> = validator
        .iter_errors(value)
        .map(|e| format!("{e} at {}", e.instance_path()))
        .collect();
    assert!(
        errs.is_empty(),
        "schema validation failed for {label}: {}",
        errs.join("; ")
    );
}

fn mk_wikt_source(page: &str) -> SourceInput {
    SourceInput::Wiktionary {
        page: page.to_owned(),
        url: format!("https://en.wiktionary.org/wiki/{page}"),
        dump_date: "2026-10-01".to_owned(),
    }
}

fn mk_review() -> ReviewInput {
    ReviewInput {
        status: ReviewStatus::Imported,
        by: None,
        date: None,
    }
}

fn fact<T>(value: T, source: &SourceInput, review: &ReviewInput) -> Option<FactInput<T>> {
    Some(FactInput {
        value,
        source: source.clone(),
        review: review.clone(),
    })
}

fn build_fixture_pair() -> (Vec<u8>, Vec<u8>) {
    let rev = mk_review();
    let pgmc_src = mk_wikt_source("Reconstruction:Proto-Germanic/wulfaz");
    let pgmc_bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-3".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "PGmc fixture".to_owned(),
            builder_version: "0.3.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![EntryInput {
            id: "gem-pro/wulfaz-1".to_owned(),
            lang: "gem-pro".to_owned(),
            lemma: "wulfaz".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Masc, &pgmc_src, &rev),
            class: fact("noun.a.m".to_owned(), &pgmc_src, &rev),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "wolf".to_owned(),
                    source: pgmc_src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![pgmc_src],
            review: rev.clone(),
            forms: vec![],
            etymology: EtymologyInput::default(),
        }],
        redirects: vec![],
    })
    .expect("write pgmc fixture");

    let ulfr_src = mk_wikt_source("ulfr");
    let kon_src = mk_wikt_source("konungr");
    let bera_src = mk_wikt_source("bera");
    let sverd_src = mk_wikt_source("sverð");
    let zoega_src = SourceInput::Work {
        work: "zoega-1910".to_owned(),
        locator: "1910".to_owned(),
    };

    // Sorted by ID:
    // 0: non/bera-2
    // 1: non/konungr-1
    // 2: non/lurkr-1
    // 3: non/stubbr-1
    // 4: non/sverd-1
    // 5: non/ulfr-1
    let non_entries = vec![
        EntryInput {
            id: "non/bera-2".to_owned(),
            lang: "non".to_owned(),
            lemma: "bera".to_owned(),
            pos: Pos::Verb,
            affix: None,
            gender: None,
            class: fact("verb.st".to_owned(), &bera_src, &rev),
            stems: fact(
                vec![
                    "ber".to_owned(),
                    "bar".to_owned(),
                    "bǫ́r".to_owned(),
                    "bor".to_owned(),
                ],
                &bera_src,
                &rev,
            ),
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "to carry, bear".to_owned(),
                    source: bera_src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![bera_src],
            review: rev.clone(),
            forms: vec![],
            etymology: EtymologyInput::default(),
        },
        EntryInput {
            id: "non/konungr-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "konungr".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Masc, &kon_src, &rev),
            class: fact("noun.a.m".to_owned(), &kon_src, &rev),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "king".to_owned(),
                    source: kon_src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec!["younger-futhark@1:kunukR".to_owned()],
            sources: vec![kon_src],
            review: rev.clone(),
            forms: vec![FormInput {
                slot: "Case=Nom|Definite=Ind|Number=Sing".to_owned(),
                form: "konungr".to_owned(),
                origin: FormOrigin::Generated,
                rune_keys: vec!["younger-futhark@1:kunukR".to_owned()],
            }],
            etymology: EtymologyInput::default(),
        },
        EntryInput {
            id: "non/lurkr-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "lurkr".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Masc, &zoega_src, &rev),
            class: fact("noun.a.m".to_owned(), &zoega_src, &rev),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "cudgel".to_owned(),
                    source: zoega_src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![zoega_src.clone()],
            review: rev.clone(),
            forms: vec![],
            etymology: EtymologyInput::default(),
        },
        EntryInput {
            id: "non/stubbr-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "stubbr".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Masc, &zoega_src, &rev),
            class: None,
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "stump".to_owned(),
                    source: zoega_src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![zoega_src],
            review: rev.clone(),
            forms: vec![],
            etymology: EtymologyInput::default(),
        },
        EntryInput {
            id: "non/sverd-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "sverð".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Neut, &sverd_src, &rev),
            class: fact("noun.a.n".to_owned(), &sverd_src, &rev),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "sword".to_owned(),
                    source: sverd_src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![sverd_src],
            review: rev.clone(),
            forms: vec![],
            etymology: EtymologyInput::default(),
        },
        EntryInput {
            id: "non/ulfr-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "ulfr".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Masc, &ulfr_src, &rev),
            class: fact("noun.a.m".to_owned(), &ulfr_src, &rev),
            stems: None,
            overrides: vec![],
            senses: vec![
                SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "wolf".to_owned(),
                        source: ulfr_src.clone(),
                        review: rev.clone(),
                    }],
                    tags: vec![],
                },
                SenseInput {
                    id: "s2".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "reconstructed sense".to_owned(),
                        source: ulfr_src.clone(),
                        review: rev.clone(),
                    }],
                    tags: vec!["reconstruction".to_owned()],
                },
            ],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec!["younger-futhark@1:ulfR".to_owned()],
            sources: vec![ulfr_src.clone()],
            review: rev.clone(),
            forms: vec![],
            etymology: EtymologyInput {
                text: None,
                links: vec![EtymologyLinkInput {
                    relation: EtymologyRelation::Inherited,
                    lang: "gem-pro".to_owned(),
                    term: Some("*wulfaz".to_owned()),
                    gloss: None,
                    target_id: Some("gem-pro/wulfaz-1".to_owned()),
                    source: ulfr_src,
                    review: rev,
                }],
                descendants: vec![],
            },
        },
    ];

    let entry_meta = EntryMetaSection {
        records: vec![
            EntryMetaRecord {
                entry_idx: 0,
                dictionary_attested: true,
                no_table_reason: None,
                reconstructed_senses: vec![],
            },
            EntryMetaRecord {
                entry_idx: 1,
                dictionary_attested: true,
                no_table_reason: None,
                reconstructed_senses: vec![],
            },
            EntryMetaRecord {
                entry_idx: 2,
                dictionary_attested: true,
                no_table_reason: None,
                reconstructed_senses: vec![],
            },
            EntryMetaRecord {
                entry_idx: 3,
                dictionary_attested: true,
                no_table_reason: Some("no safe inflection class identified".to_owned()),
                reconstructed_senses: vec![],
            },
            EntryMetaRecord {
                entry_idx: 4,
                dictionary_attested: true,
                no_table_reason: None,
                reconstructed_senses: vec![],
            },
            EntryMetaRecord {
                entry_idx: 5,
                dictionary_attested: true,
                no_table_reason: None,
                reconstructed_senses: vec![1],
            },
        ],
    };
    let cross_links = CrossLinksSection {
        buckets: vec![CrossLinkBucket {
            target_id: "gem-pro/wulfaz-1".to_owned(),
            entry_indices: vec![5],
        }],
    };
    let non_bytes = PackWriter::write_extended(
        &PackInput {
            meta: PackMetaInput {
                data_version: "2026.12.24-1".to_owned(),
                languages: vec!["non".to_owned()],
                sources: vec![],
                licence: "CC BY-SA 4.0".to_owned(),
                attribution: "Old Norse fixture".to_owned(),
                builder_version: "0.3.0".to_owned(),
                alphabet_rule_pack: None,
                morphology_table_pack: None,
                orthography_majors: BTreeMap::new(),
            },
            entries: non_entries,
            redirects: vec![],
        },
        None,
        Some(&entry_meta),
        Some(&cross_links),
    )
    .expect("write non fixture");

    (pgmc_bytes, non_bytes)
}

#[test]
fn old_norse_sdk_and_cli_contract_on_fixture_packs() {
    let validator = schema_validator();
    let (pgmc_bytes, non_bytes) = build_fixture_pair();
    let tmp = TempDir::new("non-sdk-cli");
    let pgmc_path = tmp.path().join("gem-pro.wpk");
    let non_path = tmp.path().join("non.wpk");
    fs::write(&pgmc_path, &pgmc_bytes).expect("write pgmc");
    fs::write(&non_path, &non_bytes).expect("write non");
    let p_pgmc = pgmc_path.to_str().expect("utf8");
    let p_non = non_path.to_str().expect("utf8");

    // 1. Bidirectional cross-links when both packs are open; omitted when only one pack is open.
    let core_both = Core::open_builtin(
        vec![Arc::from(pgmc_bytes.clone()), Arc::from(non_bytes.clone())],
        true,
    )
    .expect("open both packs");
    let EntryResponse::Found(ulfr) = core_both
        .entry(&EntryRequest {
            id_or_lemma: "non/ulfr-1".to_owned(),
            language: None,
            with_runes: true,
        })
        .expect("entry ulfr")
    else {
        panic!("expected Found ulfr");
    };
    assert_eq!(ulfr.label.kind, LabelKind::Attested);
    assert_eq!(ulfr.label.dictionary_sources, vec!["English Wiktionary"]);
    assert!(ulfr.senses[0].label.is_none());
    assert_eq!(
        ulfr.senses[1].label.as_ref().map(|l| l.kind),
        Some(LabelKind::Reconstructed)
    );
    assert!(ulfr.cross_links.iter().any(|cl| {
        cl.direction == CrossLinkDirection::Outgoing && cl.entry_id == "gem-pro/wulfaz-1"
    }));

    let EntryResponse::Found(wulfaz) = core_both
        .entry(&EntryRequest {
            id_or_lemma: "gem-pro/wulfaz-1".to_owned(),
            language: None,
            with_runes: true,
        })
        .expect("entry wulfaz")
    else {
        panic!("expected Found wulfaz");
    };
    assert_eq!(wulfaz.label.kind, LabelKind::Reconstructed);
    assert!(wulfaz.label.dictionary_sources.is_empty());
    assert!(
        wulfaz.cross_links.iter().any(|cl| {
            cl.direction == CrossLinkDirection::Incoming && cl.entry_id == "non/ulfr-1"
        })
    );

    let core_single = Core::open_builtin(vec![Arc::from(non_bytes)], true).expect("open non only");
    let EntryResponse::Found(ulfr_single) = core_single
        .entry(&EntryRequest {
            id_or_lemma: "non/ulfr-1".to_owned(),
            language: None,
            with_runes: false,
        })
        .expect("entry ulfr single")
    else {
        panic!("expected Found ulfr single");
    };
    assert!(ulfr_single.cross_links.is_empty());

    // 2. CLI JSON schema validation for entry, forms, write, read, search, analyse.
    for (label, args) in [
        (
            "entry ulfr",
            vec![
                "--json",
                "--pack",
                p_pgmc,
                "--pack",
                p_non,
                "entry",
                "non/ulfr-1",
            ],
        ),
        (
            "entry stubbr",
            vec![
                "--json",
                "--pack",
                p_pgmc,
                "--pack",
                p_non,
                "entry",
                "non/stubbr-1",
            ],
        ),
        (
            "forms sverd",
            vec![
                "--json",
                "--pack",
                p_pgmc,
                "--pack",
                p_non,
                "forms",
                "non/sverd-1",
            ],
        ),
        (
            "forms stubbr",
            vec![
                "--json",
                "--pack",
                p_pgmc,
                "--pack",
                p_non,
                "forms",
                "non/stubbr-1",
            ],
        ),
        (
            "write konungr",
            vec![
                "--json",
                "--pack",
                p_pgmc,
                "--pack",
                p_non,
                "write",
                "non/konungr-1",
            ],
        ),
        (
            "search lurkar",
            vec![
                "--json", "--pack", p_pgmc, "--pack", p_non, "--lang", "non", "search", "lurkar",
            ],
        ),
        (
            "analyse lurkar",
            vec![
                "--json", "--pack", p_pgmc, "--pack", p_non, "--lang", "non", "analyse", "lurkar",
            ],
        ),
    ] {
        let out = run_cli(&args, &[]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{label} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let j = parse_json(&out);
        assert_schema_valid(&validator, &j, label);

        if label == "entry stubbr" {
            assert_eq!(
                j["result"]["found"]["no_table_reason"],
                "no safe inflection class identified"
            );
        }
        if label == "forms stubbr" {
            assert_eq!(
                j["result"]["no_table_reason"],
                "no safe inflection class identified"
            );
            assert!(j["result"]["rows"].as_array().unwrap().is_empty());
        }
        if label == "write konungr" {
            let variants = j["result"]["variants"].as_array().expect("variants");
            assert_eq!(variants.len(), 4);
            for v in variants {
                let pairing = v["pairing_id"].as_str().unwrap();
                let text = v["text"].as_str().unwrap();
                if pairing == "non.medieval-runes" {
                    assert!(
                        text.ends_with('ᚱ'),
                        "expected medieval r ending, got {text}"
                    );
                } else {
                    assert!(
                        text.ends_with('ᛦ') || text.ends_with('ᛧ'),
                        "expected yr rune ending for {pairing}, got {text}"
                    );
                }
            }
        }
        if label == "search lurkar" {
            let hits = j["result"]["hits"].as_array().expect("hits");
            assert!(
                hits.iter().any(|h| h["entry_id"] == "non/lurkr-1"),
                "expected on-demand search hit for lurkr, got {hits:?}"
            );
        }
        if label == "analyse lurkar" {
            let analyses = j["result"]["analyses"].as_array().expect("analyses");
            assert!(
                analyses.iter().any(|a| a["entry_id"] == "non/lurkr-1"),
                "expected on-demand analyse hit for lurkr, got {analyses:?}"
            );
        }
    }

    // 3. Human output: 80-col tables, no raw letter IDs in trace, hints, name error.
    for id in ["non/sverd-1", "non/lurkr-1", "non/bera-2", "non/stubbr-1"] {
        let out = run_cli(&["--pack", p_pgmc, "--pack", p_non, "forms", id], &[]);
        assert_eq!(out.status.code(), Some(0));
        let txt = String::from_utf8_lossy(&out.stdout);
        for line in txt.lines() {
            assert!(
                line_width(line) <= 80,
                "line exceeds 80 cols for {id}: {} ({})",
                line_width(line),
                line
            );
        }
        if id == "non/bera-2" {
            assert!(txt.contains("berask"), "expected -sk infinitive in:\n{txt}");
            assert!(txt.contains("Present -sk"), "expected -sk block in:\n{txt}");
        }
        if id == "non/sverd-1" {
            assert!(
                txt.contains("sverðit"),
                "expected attached article in:\n{txt}"
            );
        }
        if id == "non/stubbr-1" {
            assert!(
                txt.contains("no safe inflection class identified"),
                "expected no-table reason in:\n{txt}"
            );
        }
    }

    let write_out = run_cli(
        &[
            "--pack",
            p_pgmc,
            "--pack",
            p_non,
            "--pairing",
            "non.younger-futhark.staveless",
            "write",
            "sverð",
        ],
        &[],
    );
    assert_eq!(write_out.status.code(), Some(0));
    let wtxt = String::from_utf8_lossy(&write_out.stdout);
    assert!(
        !wtxt.contains("yf-sl.") && !wtxt.contains("yf-lb.") && !wtxt.contains("yf-st."),
        "raw letter ID leaked into trace:\n{wtxt}"
    );

    let read_out = run_cli(
        &[
            "--pack",
            p_pgmc,
            "--pack",
            p_non,
            "--lang",
            "non",
            "read",
            "ᚴᚢᚾᚢᚴᛦ",
        ],
        &[],
    );
    assert_eq!(read_out.status.code(), Some(0));
    let rtxt = String::from_utf8_lossy(&read_out.stdout);
    assert!(rtxt.contains("non/konungr-1"), "{rtxt}");
    assert!(
        !rtxt.contains("*konungr"),
        "should be attested without *: {rtxt}"
    );

    let hint_search = run_cli(
        &["--pack", p_pgmc, "--pack", p_non, "search", "konungr"],
        &[],
    );
    assert_eq!(hint_search.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&hint_search.stdout)
            .contains("Not found in Proto-Germanic; found in Old Norse (try --lang non).")
    );

    let hint_entry = run_cli(&["--pack", p_pgmc, "--pack", p_non, "entry", "lurkr"], &[]);
    assert_eq!(hint_entry.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&hint_entry.stderr)
            .contains("Not found in Proto-Germanic; found in Old Norse (try --lang non).")
    );

    let name_out = run_cli(
        &[
            "--pack", p_pgmc, "--pack", p_non, "--lang", "non", "name", "wulfaz", "garaz",
        ],
        &[],
    );
    assert_eq!(name_out.status.code(), Some(4));
    let nerr = String::from_utf8_lossy(&name_out.stderr);
    assert!(
        nerr.contains("only available for Proto-Germanic"),
        "unexpected name --lang non error: {nerr}"
    );
}

#[test]
fn compound_ondemand_forms_preserve_order_origin_and_yr() {
    use std::time::Instant;

    let tmp = std::env::temp_dir().join(format!(
        "wurda_compound_ondemand_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&tmp).expect("mkdir");
    let src = SourceInput::Wiktionary {
        page: "dagr".to_owned(),
        url: "https://en.wiktionary.org/wiki/dagr".to_owned(),
        dump_date: "2026-10-01".to_owned(),
    };
    let zoega_src = SourceInput::Work {
        work: "zoega-1910".to_owned(),
        locator: "1910 (compound last part: non/dagr-1)".to_owned(),
    };
    let rev = ReviewInput {
        status: ReviewStatus::Imported,
        by: None,
        date: None,
    };
    let entries = vec![
        EntryInput {
            id: "non/dagr-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "dagr".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Masc, &src, &rev),
            class: fact("noun.a.m".to_owned(), &src, &rev),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "day".to_owned(),
                    source: src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![src],
            review: rev.clone(),
            forms: vec![
                FormInput {
                    slot: "Case=Nom|Definite=Ind|Number=Sing".to_owned(),
                    form: "dagr".to_owned(),
                    origin: FormOrigin::Wiktionary,
                    rune_keys: vec!["younger-futhark@1:takR".to_owned()],
                },
                FormInput {
                    slot: "Case=Dat|Definite=Ind|Number=Sing".to_owned(),
                    form: "degi".to_owned(),
                    origin: FormOrigin::Wiktionary,
                    rune_keys: vec!["younger-futhark@1:tiki".to_owned()],
                },
            ],
            etymology: EtymologyInput::default(),
        },
        EntryInput {
            id: "non/hatidisdagr-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "hátíðisdagr".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Masc, &zoega_src, &rev),
            class: fact("noun.a.m".to_owned(), &zoega_src, &rev),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "feast day".to_owned(),
                    source: zoega_src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![zoega_src],
            review: rev,
            forms: vec![],
            etymology: EtymologyInput::default(),
        },
    ];
    let bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.24-1".to_owned(),
            languages: vec!["non".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "fixture".to_owned(),
            builder_version: "0.3.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries,
        redirects: vec![],
    })
    .expect("write compound fixture");
    let pack_path = tmp.join("compound-non.wpk");
    std::fs::write(&pack_path, &bytes).expect("write pack");

    // Measure in-process SDK compound resolution latency (< 10 ms in release builds).
    let core = Core::open_builtin(vec![Arc::from(bytes)], true).expect("open core");
    let _ = core.paradigm("non/dagr-1").expect("warm up");
    let t0 = Instant::now();
    let sdk_resp = core.paradigm("non/hatidisdagr-1").expect("sdk paradigm");
    let elapsed = t0.elapsed();
    let limit_ms = if cfg!(debug_assertions) { 250 } else { 10 };
    assert!(
        elapsed.as_millis() < limit_ms,
        "compound resolution exceeded {limit_ms} ms: {elapsed:?}"
    );
    assert!(
        sdk_resp
            .rows
            .iter()
            .any(|r| r.forms.iter().any(|f| f.form == "hátíðisdegi"))
    );

    let out = run_cli(
        &[
            "--pack",
            pack_path.to_str().expect("utf8"),
            "--json",
            "forms",
            "non/hatidisdagr-1",
        ],
        &[],
    );
    let _ = std::fs::remove_dir_all(&tmp);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    let rows = v["result"]["rows"].as_array().expect("rows");
    let mut forms_flat = Vec::new();
    for r in rows {
        for f in r["forms"].as_array().expect("forms") {
            forms_flat.push((
                r["slot"].as_str().unwrap_or_default().to_owned(),
                f["form"].as_str().unwrap_or_default().to_owned(),
                f["origin"].as_str().unwrap_or_default().to_owned(),
                f["rune_keys"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|k| k.as_str().map(str::to_owned))
                    .collect::<Vec<_>>(),
            ));
        }
    }
    let nom = forms_flat
        .iter()
        .find(|(s, _, _, _)| s == "Case=Nom|Definite=Ind|Number=Sing")
        .expect("nom sg");
    assert_eq!(nom.1, "hátíðisdagr");
    assert_eq!(nom.2, "generated");
    assert!(
        nom.3.iter().any(|k| k.ends_with('R')),
        "expected yr rune key (R) on compound nom sg: {:?}",
        nom.3
    );
    let dat = forms_flat
        .iter()
        .find(|(s, _, _, _)| s == "Case=Dat|Definite=Ind|Number=Sing")
        .expect("dat sg");
    assert_eq!(dat.1, "hátíðisdegi");
    assert_eq!(dat.2, "generated");
}

#[test]
#[ignore = "requires WURDA_NON_PACK and WURDA_GEM_PRO_PACK env vars"]
fn real_old_norse_and_pgmc_packs_checklist() {
    let p_non = std::env::var("WURDA_NON_PACK").expect("set WURDA_NON_PACK");
    let p_pgmc = std::env::var("WURDA_GEM_PRO_PACK").expect("set WURDA_GEM_PRO_PACK");

    for q in ["sword", "wolf", "house", "lǫnd", "lönd", "sverd"] {
        let out = run_cli(
            &[
                "--pack", &p_non, "--pack", &p_pgmc, "--lang", "non", "search", q, "--limit", "5",
            ],
            &[],
        );
        assert_eq!(out.status.code(), Some(0), "search {q} failed");
    }

    // `entry úlfr` and `entry ulfr` give one word with both glosses.
    for q in ["úlfr", "ulfr"] {
        let out = run_cli(
            &[
                "--pack", &p_non, "--pack", &p_pgmc, "--lang", "non", "--json", "entry", q,
            ],
            &[],
        );
        assert_eq!(out.status.code(), Some(0), "entry {q} failed");
        let env: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
        let v = &env["result"]["found"];
        assert_eq!(v["id"], "non/ulfr-1", "{q}: {v}");
        assert!(
            v["senses"].as_array().is_some_and(|s| s.len() >= 2),
            "{q} should carry both Wiktionary and Zoega senses: {v}"
        );
    }

    // `eldr`, `mál`, `á` with proper POS and no doubles.
    for (id, expected_pos) in [
        ("non/eldr-1", "noun"),
        ("non/mal-1", "noun"),
        ("non/a-11", "adp"),
    ] {
        let out = run_cli(
            &["--pack", &p_non, "--pack", &p_pgmc, "--json", "entry", id],
            &[],
        );
        assert_eq!(out.status.code(), Some(0), "entry {id} failed");
        let env: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
        let v = &env["result"]["found"];
        assert_eq!(v["pos"], expected_pos, "{id}: {v}");
    }

    // All 11 Part A words exact from Wiktionary.
    for (id, slot, expected_forms) in [
        (
            "non/dagr-1",
            "Case=Dat|Definite=Ind|Number=Sing",
            vec!["degi"],
        ),
        (
            "non/kona-1",
            "Case=Gen|Definite=Ind|Number=Plur",
            vec!["kvenna"],
        ),
        (
            "non/vollr-1",
            "Case=Nom|Definite=Ind|Number=Plur",
            vec!["vellir"],
        ),
        (
            "non/hond-1",
            "Case=Nom|Definite=Ind|Number=Plur",
            vec!["hendr"],
        ),
        (
            "non/bok-1",
            "Case=Nom|Definite=Ind|Number=Plur",
            vec!["bǿkr"],
        ),
        (
            "non/sonr-1",
            "Case=Nom|Definite=Ind|Number=Plur",
            vec!["synir"],
        ),
        (
            "non/fjordr-1",
            "Case=Gen|Definite=Ind|Number=Sing",
            vec!["fjarðar"],
        ),
        (
            "non/drengr-1",
            "Case=Gen|Definite=Ind|Number=Plur",
            vec!["drengja"],
        ),
        (
            "non/beygja-1",
            "Mood=Ind|Number=Plur|Person=3|Tense=Pres|VerbForm=Fin|Voice=Act",
            vec!["beygja"],
        ),
        (
            "non/kaldr-1",
            "Case=Nom|Gender=Neut|Number=Sing|Strength=Strong",
            vec!["kalt"],
        ),
        (
            "non/godr-1",
            "Case=Nom|Gender=Neut|Number=Sing|Strength=Strong",
            vec!["gott", "gótt"],
        ),
    ] {
        let out = run_cli(
            &["--pack", &p_non, "--pack", &p_pgmc, "--json", "forms", id],
            &[],
        );
        assert_eq!(out.status.code(), Some(0), "forms {id} failed");
        let env: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
        let row = env["result"]["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|r| r["slot"] == slot)
            .unwrap_or_else(|| panic!("{id} missing slot {slot}"));
        let got: Vec<&str> = row["forms"]
            .as_array()
            .expect("forms")
            .iter()
            .filter_map(|f| f["form"].as_str())
            .collect();
        assert_eq!(got, expected_forms, "{id} {slot}");
    }

    // Part C compounds resolved on demand from last part.
    for (id, want_form) in [
        ("non/hornkona-1", "hornkvenna"),
        ("non/hatidisdagr-1", "hátíðisdegi"),
        ("non/vinaskipti-1", "vinaskipti"),
        ("non/nidrfallssott-1", "niðrfallssótt"),
        ("non/skipleggja-1", "skipleggja"),
    ] {
        let out = run_cli(
            &["--pack", &p_non, "--pack", &p_pgmc, "--json", "forms", id],
            &[],
        );
        assert_eq!(out.status.code(), Some(0), "forms {id} failed");
        let txt = String::from_utf8_lossy(&out.stdout);
        assert!(txt.contains(want_form), "{id} missing {want_form}:\n{txt}");
    }

    // `stubbr` still has no table; `lurkr` unchanged.
    let stubbr = run_cli(
        &[
            "--pack",
            &p_non,
            "--pack",
            &p_pgmc,
            "--json",
            "forms",
            "non/stubbr-1",
        ],
        &[],
    );
    assert_eq!(stubbr.status.code(), Some(0));
    let env: serde_json::Value = serde_json::from_slice(&stubbr.stdout).expect("json");
    let sv = &env["result"];
    assert!(sv["no_table_reason"].is_string(), "stubbr: {sv}");
    assert!(sv["rows"].as_array().is_some_and(Vec::is_empty));

    let lurkr = run_cli(
        &[
            "--pack",
            &p_non,
            "--pack",
            &p_pgmc,
            "--json",
            "forms",
            "non/lurkr-1",
        ],
        &[],
    );
    assert_eq!(lurkr.status.code(), Some(0));
    let env: serde_json::Value = serde_json::from_slice(&lurkr.stdout).expect("json");
    let lv = &env["result"];
    assert_eq!(lv["class"], "noun.a.m");

    let ulfr = run_cli(
        &["--pack", &p_non, "--pack", &p_pgmc, "entry", "non/ulfr-1"],
        &[],
    );
    assert_eq!(ulfr.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&ulfr.stdout).contains("gem-pro/wulfaz-1"));

    let wulfaz = run_cli(
        &[
            "--pack",
            &p_non,
            "--pack",
            &p_pgmc,
            "entry",
            "gem-pro/wulfaz-1",
        ],
        &[],
    );
    assert_eq!(wulfaz.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&wulfaz.stdout).contains("non/ulfr-1"));

    for id in [
        "non/ulfr-1",
        "non/sverd-1",
        "non/armr-1",
        "non/saga-1",
        "non/konungr-1",
        "non/madr-1",
        "non/land-1",
        "non/godr-1",
        "non/kalla-1",
        "non/bera-2",
        "non/lurkr-1",
        "non/stubbr-1",
    ] {
        let out = run_cli(&["--pack", &p_non, "--pack", &p_pgmc, "forms", id], &[]);
        assert_eq!(out.status.code(), Some(0), "forms {id} failed");
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            assert!(
                line_width(line) <= 80,
                "forms {id} exceeded 80 cols: {} ({line})",
                line_width(line)
            );
        }
    }

    let write_kon = run_cli(
        &[
            "--pack",
            &p_non,
            "--pack",
            &p_pgmc,
            "write",
            "non/konungr-1",
        ],
        &[],
    );
    assert_eq!(write_kon.status.code(), Some(0));
    let wtxt = String::from_utf8_lossy(&write_kon.stdout);
    assert!(wtxt.contains("ᚴᚢᚾᚢᚴᛦ") && wtxt.contains("ᚴᚢᚿᚢᚴᛧ"), "{wtxt}");

    let read_kon = run_cli(
        &[
            "--pack",
            &p_non,
            "--pack",
            &p_pgmc,
            "--lang",
            "non",
            "read",
            "ᚴᚢᚾᚢᚴᛦ",
        ],
        &[],
    );
    assert_eq!(read_kon.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&read_kon.stdout).contains("non/konungr-1"));
}

#[test]
fn part0_fixture_runic_text_and_write_slot() {
    let (_pgmc, non_bytes) = build_fixture_pair();
    let core = Core::open_builtin(vec![Arc::from(non_bytes)], false).expect("open core");
    let variants = [
        "non.younger-futhark.long-branch",
        "non.younger-futhark.short-twig",
        "non.younger-futhark.staveless",
    ];
    let entry = core
        .entry(&EntryRequest {
            id_or_lemma: "non/ulfr-1".to_owned(),
            language: Some("non".to_owned()),
            with_runes: true,
        })
        .expect("entry ulfr");
    let EntryResponse::Found(found) = entry else {
        panic!("expected found entry for non/ulfr-1");
    };
    let headword_runes = found.runes.expect("headword runes").text;

    let paradigm = core.paradigm("non/ulfr-1").expect("paradigm ulfr");
    let nom_row = paradigm
        .rows
        .iter()
        .find(|r| r.slot == "Case=Nom|Definite=Ind|Number=Sing")
        .expect("nom sg row");
    let nom_form = nom_row.forms.first().expect("nom sg form");
    assert_eq!(nom_form.form, "ulfr");
    assert_eq!(nom_form.runic_text.as_deref(), Some("ulfʀ"));

    for pairing in variants {
        let w_id = core
            .write(&wurda::WriteRequest {
                text_or_id: "non/ulfr-1".to_owned(),
                slot: None,
                pairing: Some(pairing.to_owned()),
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
                bindrunes: false,
            })
            .expect("write id");
        let w_slot = core
            .write(&wurda::WriteRequest {
                text_or_id: "non/ulfr-1".to_owned(),
                slot: Some("Case=Nom|Definite=Ind|Number=Sing".to_owned()),
                pairing: Some(pairing.to_owned()),
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
                bindrunes: false,
            })
            .expect("write slot");
        let w_rt = core
            .write(&wurda::WriteRequest {
                text_or_id: nom_form.runic_text.clone().unwrap(),
                slot: None,
                pairing: Some(pairing.to_owned()),
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
                bindrunes: false,
            })
            .expect("write runic_text");
        assert_eq!(w_id.text, w_slot.text, "{pairing}: id vs slot");
        assert_eq!(w_id.text, w_rt.text, "{pairing}: id vs runic_text");
        if pairing == "non.younger-futhark.long-branch" {
            assert_eq!(w_id.text, headword_runes, "long-branch vs entry runes");
        }
    }

    let err = core.write(&wurda::WriteRequest {
        text_or_id: "ulfr".to_owned(),
        slot: Some("Case=Nom|Definite=Ind|Number=Sing".to_owned()),
        pairing: None,
        separator: None,
        direction: None,
        max_alternatives: 0,
        trace: false,
        bindrunes: false,
    });
    assert!(err.is_err(), "slot on free text must error");
}

#[test]
#[ignore = "requires WURDA_NON_PREVIEW_PACK env var"]
fn real_old_norse_all_entries_rune_parity() {
    let p_non = std::env::var("WURDA_NON_PREVIEW_PACK").expect("set WURDA_NON_PREVIEW_PACK");
    let bytes: Arc<[u8]> = Arc::from(fs::read(&p_non).expect("read non preview pack"));
    let pack = wurda_lexicon::Pack::open(bytes.clone()).expect("open non pack");
    let core = Core::open_builtin(vec![bytes], false).expect("open core");
    let variants = [
        "non.younger-futhark.long-branch",
        "non.younger-futhark.short-twig",
        "non.younger-futhark.staveless",
    ];

    let mut checked_entries = 0usize;
    let mut matched_forms = 0usize;
    let mut unmapped_entries = Vec::new();
    let mut mismatches = Vec::new();

    let total = pack.entry_count();
    for idx in 0..total {
        let Some(view) = pack.entry_by_index(idx) else {
            continue;
        };
        if view.lang() != Some("non") {
            continue;
        }
        let id = view.id().to_owned();
        let lemma = view.lemma().to_owned();
        let Ok(par) = core.paradigm(&id) else {
            continue;
        };
        if par.rows.is_empty() {
            continue;
        }
        let lemma_rows: Vec<(&str, Option<&str>)> = par
            .rows
            .iter()
            .filter_map(|r| {
                r.forms
                    .iter()
                    .find(|f| f.form == lemma)
                    .map(|f| (r.slot.as_str(), f.runic_text.as_deref()))
            })
            .collect();
        if lemma_rows.is_empty() {
            continue;
        }
        checked_entries += 1;

        for pairing in variants {
            let head = match core.write(&wurda::WriteRequest {
                text_or_id: id.clone(),
                slot: None,
                pairing: Some(pairing.to_owned()),
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
                bindrunes: false,
            }) {
                Ok(w) => w,
                Err(e) if e.code == wurda::ErrorCode::UnmappedInput => {
                    if pairing == variants[0] {
                        unmapped_entries.push(format!("{id} ({lemma}): {}", e.message));
                    }
                    continue;
                }
                Err(e) => panic!("write headword {id}: {e:?}"),
            };
            for &(slot, rt) in &lemma_rows {
                let text = rt.unwrap_or(&lemma);
                let form_w = match core.write(&wurda::WriteRequest {
                    text_or_id: text.to_owned(),
                    slot: None,
                    pairing: Some(pairing.to_owned()),
                    separator: None,
                    direction: None,
                    max_alternatives: 0,
                    trace: false,
                    bindrunes: false,
                }) {
                    Ok(w) => w,
                    Err(e) => panic!("write form {id} {slot} {text}: {e:?}"),
                };
                if head.text != form_w.text {
                    mismatches.push(format!(
                        "{id} ({lemma}) [{pairing}] {slot}: head={} (tr={}) vs form={text}->{} (tr={})",
                        head.text, head.transliteration, form_w.text, form_w.transliteration
                    ));
                }
                matched_forms += 1;
            }
        }
    }

    eprintln!(
        "checked_entries={checked_entries} matched_form_variant_checks={matched_forms} unmapped_entries={} mismatches={}",
        unmapped_entries.len(),
        mismatches.len()
    );
    if !unmapped_entries.is_empty() {
        eprintln!(
            "unmapped_entries sample:\n{}",
            unmapped_entries
                .iter()
                .take(20)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    assert!(
        mismatches.is_empty(),
        "rune parity mismatches ({}):\n{}",
        mismatches.len(),
        mismatches
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        checked_entries > 5000,
        "expected >5000 checked entries, got {checked_entries}"
    );
}

fn mk_viking_source_meta() -> wurda::inscriptions::InscriptionsSourceMeta {
    wurda::inscriptions::InscriptionsSourceMeta {
        database: "Scandinavian Runic-text Database, Uppsala University".to_owned(),
        version: "Rundata 3.1".to_owned(),
        archive: "srd2014.zip".to_owned(),
        sha256: "7ca23e9ef9355581bacb7dcffe00bf19bbfd67c1f4d4225291b1f0c1f5c3ed2b".to_owned(),
        downloaded: "2026-12-25".to_owned(),
        url: "https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas".to_owned(),
        licence: "ODbL-1.0 AND DbCL-1.0".to_owned(),
        attribution: "Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas".to_owned(),
    }
}

fn mk_viking_link(
    entry: &str,
    kind: &str,
    form: &str,
    signum: &str,
) -> wurda::inscriptions::PackedTokenLink {
    wurda::inscriptions::PackedTokenLink {
        entry: entry.to_owned(),
        kind: kind.to_owned(),
        basis: "reviewed".to_owned(),
        matched_form: form.to_owned(),
        by: None,
        date: None,
        sources: vec![wurda::inscriptions::PackedLinkSource::Rundata {
            database: "Rundata 3.1".to_owned(),
            file: "fvn.xml".to_owned(),
            signum: signum.to_owned(),
        }],
    }
}

struct VikingInscSpec<'a> {
    id: &'a str,
    signum: &'a str,
    country: &'a str,
    district: &'a str,
    rune_variant: Vec<&'a str>,
    rune_types_raw: Option<&'a str>,
    text: &'a str,
    sections: Vec<wurda::inscriptions::PackedSection>,
    tokens: Vec<wurda::inscriptions::PackedToken>,
}

fn mk_viking_inscription(spec: VikingInscSpec<'_>) -> wurda::inscriptions::PackedInscription {
    let VikingInscSpec {
        id,
        signum,
        country,
        district,
        rune_variant,
        rune_types_raw,
        text,
        sections,
        tokens,
    } = spec;
    wurda::inscriptions::PackedInscription {
        id: id.to_owned(),
        corpus: "viking-age".to_owned(),
        corpus_label: "Viking Age Scandinavia".to_owned(),
        region_label: Some(district.to_owned()),
        signum: signum.to_owned(),
        rundata_signum: format!("{signum} V"),
        source_id: Some(format!("{signum} V")),
        source_url: None,
        title_en: None,
        title_de: None,
        certainty_note: None,
        rune_variant: rune_variant.into_iter().map(str::to_owned).collect(),
        rune_types_raw: rune_types_raw.map(str::to_owned),
        other_signa: vec![],
        object: wurda::inscriptions::PackedObject {
            object_type: Some("runsten".to_owned()),
            object_type_en: Some("runestone".to_owned()),
            material_type: Some("sten".to_owned()),
            material_type_en: Some("stone".to_owned()),
            material: None,
            material_en: None,
            find_place: wurda::inscriptions::PackedFindPlace {
                place: Some(district.to_owned()),
                parish: None,
                district: Some(district.to_owned()),
                municipality: None,
                country: Some(country.to_owned()),
                coordinates: None,
                unknown_provenance: false,
            },
            current_location: None,
            lost: false,
        },
        dating: wurda::inscriptions::PackedDating {
            text: "V".to_owned(),
            period: "viking".to_owned(),
            year_from: Some(800),
            year_to: Some(1100),
        },
        transliteration: text.to_owned(),
        sections,
        readings: vec![wurda::inscriptions::PackedReading {
            kind: "english".to_owned(),
            language_label: "en".to_owned(),
            text: "Fixture Viking Age reading.".to_owned(),
            source_file: "viking".to_owned(),
            source_signum: signum.to_owned(),
        }],
        tokens,
    }
}

#[test]
fn part_d_viking_age_entry_attests_and_inscription_api() {
    use wurda::inscriptions::{
        InscriptionsCounts, InscriptionsPack, InscriptionsPackMeta, InscriptionsPackPayload,
        PackedLine, PackedSection, PackedToken,
    };
    use wurda::{AttestsQuery, CoreConfig};

    let (pgmc, non) = build_fixture_pair();

    // Sorted by id: dk-200, no-300, se-100
    let dk_text = "ulfs";
    let no_text = "ulfR";
    let se_text = "ulfr ulfR";

    let dk_200 = mk_viking_inscription(VikingInscSpec {
        id: "dk-200",
        signum: "DR 200",
        country: "DK",
        district: "Jutland",
        rune_variant: vec![],
        rune_types_raw: None,
        text: dk_text,
        sections: vec![PackedSection {
            label: "§A".to_owned(),
            variant_group: None,
            period: "viking".to_owned(),
            lines: vec![PackedLine {
                index: 0,
                text: dk_text.to_owned(),
                cleaned: None,
                runes: None,
                runes_basis: None,
                runes_reason: None,
                damage: vec![],
            }],
        }],
        tokens: vec![PackedToken {
            index: 0,
            section: "§A".to_owned(),
            raw: "ulfs".to_owned(),
            span_start: 0,
            span_end: dk_text.len() as u32,
            normalised: Some("ulfs".to_owned()),
            rune_key: None,
            fvn: Some("ulfs".to_owned()),
            is_name: false,
            links: vec![mk_viking_link("non/ulfr-1", "direct", "ulfs", "DR 200")],
        }],
    });

    let no_300 = mk_viking_inscription(VikingInscSpec {
        id: "no-300",
        signum: "N 300",
        country: "NO",
        district: "Telemark",
        rune_variant: vec!["short-twig"],
        rune_types_raw: Some("kortkvistrunor"),
        text: no_text,
        sections: vec![PackedSection {
            label: "§A".to_owned(),
            variant_group: None,
            period: "viking".to_owned(),
            lines: vec![PackedLine {
                index: 0,
                text: no_text.to_owned(),
                cleaned: None,
                runes: None,
                runes_basis: None,
                runes_reason: None,
                damage: vec![],
            }],
        }],
        tokens: vec![PackedToken {
            index: 0,
            section: "§A".to_owned(),
            raw: "ulfR".to_owned(),
            span_start: 0,
            span_end: no_text.len() as u32,
            normalised: Some("ulfR".to_owned()),
            rune_key: None,
            fvn: Some("ulfr".to_owned()),
            is_name: false,
            links: vec![mk_viking_link("non/ulfr-1", "compound", "ulfr", "N 300")],
        }],
    });

    // §P and §Q both link non/ulfr-1; dedupe must count se-100 only once.
    let se_100 = mk_viking_inscription(VikingInscSpec {
        id: "se-100",
        signum: "U 100",
        country: "SE",
        district: "Uppland",
        rune_variant: vec!["staveless"],
        rune_types_raw: Some("stavlösa"),
        text: se_text,
        sections: vec![
            PackedSection {
                label: "§P".to_owned(),
                variant_group: Some("P".to_owned()),
                period: "viking".to_owned(),
                lines: vec![PackedLine {
                    index: 0,
                    text: "ulfr".to_owned(),
                    cleaned: None,
                    runes: None,
                    runes_basis: None,
                    runes_reason: None,
                    damage: vec![],
                }],
            },
            PackedSection {
                label: "§Q".to_owned(),
                variant_group: Some("Q".to_owned()),
                period: "viking".to_owned(),
                lines: vec![PackedLine {
                    index: 0,
                    text: "ulfR".to_owned(),
                    cleaned: None,
                    runes: None,
                    runes_basis: None,
                    runes_reason: None,
                    damage: vec![],
                }],
            },
        ],
        tokens: vec![
            PackedToken {
                index: 0,
                section: "§P".to_owned(),
                raw: "ulfr".to_owned(),
                span_start: 0,
                span_end: 4,
                normalised: Some("ulfr".to_owned()),
                rune_key: None,
                fvn: Some("ulfr".to_owned()),
                is_name: false,
                links: vec![mk_viking_link("non/ulfr-1", "direct", "ulfr", "U 100")],
            },
            PackedToken {
                index: 1,
                section: "§Q".to_owned(),
                raw: "ulfR".to_owned(),
                span_start: 5,
                span_end: 9,
                normalised: Some("ulfR".to_owned()),
                rune_key: None,
                fvn: Some("ulfr".to_owned()),
                is_name: false,
                links: vec![mk_viking_link("non/ulfr-1", "direct", "ulfr", "U 100")],
            },
        ],
    });

    let viking_bytes = InscriptionsPack::encode_zstd(&InscriptionsPackPayload {
        meta: InscriptionsPackMeta {
            corpus_id: "viking-age".to_owned(),
            corpus_label: "Viking Age Scandinavia".to_owned(),
            data_version: "2026.12.25-1".to_owned(),
            builder_version: "0.7.0".to_owned(),
            alphabet_rule_pack: "1.0.0".to_owned(),
            lexicon_version: "2026.12.24-1".to_owned(),
            source: mk_viking_source_meta(),
            counts: InscriptionsCounts {
                inscriptions: 3,
                tokens: 4,
                accepted_direct: 3,
                accepted_compound: 1,
                attested_entries: 1,
            },
        },
        inscriptions: vec![dk_200, no_300, se_100],
    })
    .expect("encode viking zstd pack");

    let core = Core::open(
        CoreConfig::new(vec![Arc::from(pgmc.as_slice()), Arc::from(non.as_slice())])
            .with_inscriptions_packs(vec![Arc::from(viking_bytes.as_slice())]),
    )
    .expect("open core with viking pack");

    // Entry keeps dictionary-attested label and exposes carved_on separately.
    let entry_res = core
        .entry_full(&EntryRequest {
            id_or_lemma: "non/ulfr-1".to_owned(),
            language: Some("non".to_owned()),
            with_runes: true,
        })
        .expect("entry_full non/ulfr-1");
    let detail = match entry_res {
        wurda::EntryResponseWithContext::Found(d) => d,
        other => panic!("expected Found, got {other:?}"),
    };
    assert_eq!(detail.label.kind, LabelKind::Attested);
    assert!(
        detail
            .label
            .dictionary_sources
            .iter()
            .any(|s| s.to_lowercase().contains("wiktionary")),
        "expected wiktionary in dictionary_sources, got {:?}",
        detail.label.dictionary_sources
    );
    let carved = detail.carved_on.as_ref().expect("carved_on summary");
    assert_eq!(carved.count, 3);
    assert!(
        carved.count_note.to_lowercase().contains("link"),
        "count_note should mention links: {}",
        carved.count_note
    );
    let sample_ids: Vec<&str> = carved
        .sample
        .iter()
        .map(|s| s.inscription_id.as_str())
        .collect();
    assert_eq!(sample_ids, vec!["dk-200", "se-100", "no-300"]);
    assert!(carved.carved_spellings.iter().all(|c| c.origin == "carved"));
    assert_eq!(
        carved.computed_spelling.as_ref().map(|c| c.origin.as_str()),
        Some("computed")
    );

    // PGmc entry without Viking Age links keeps carved_on absent.
    let pgmc_entry = core
        .entry_full(&EntryRequest {
            id_or_lemma: "gem-pro/wulfaz-1".to_owned(),
            language: Some("gem-pro".to_owned()),
            with_runes: true,
        })
        .expect("entry_full pgmc");
    if let wurda::EntryResponseWithContext::Found(d) = pgmc_entry {
        assert!(d.carved_on.is_none());
    } else {
        panic!("expected Found for pgmc entry");
    }

    // Attests deduplication, deterministic ordering, filters, pagination, and spellings.
    let all_att = core
        .attests_full_query("non/ulfr-1", Some("non"), &AttestsQuery::default())
        .expect("attests all");
    assert_eq!(all_att.total_inscriptions, Some(3));
    assert_eq!(all_att.has_more, Some(false));
    assert_eq!(all_att.next_offset, None);
    let att_ids: Vec<&str> = all_att
        .attestations
        .iter()
        .map(|a| a.attestation.inscription_id.as_str())
        .collect();
    assert_eq!(att_ids, vec!["dk-200", "se-100", "no-300"]);

    let page1 = core
        .attests_full_query(
            "non/ulfr-1",
            Some("non"),
            &AttestsQuery {
                limit: Some(1),
                offset: Some(0),
                ..AttestsQuery::default()
            },
        )
        .expect("attests page1");
    assert_eq!(page1.total_inscriptions, Some(3));
    assert_eq!(page1.has_more, Some(true));
    assert_eq!(page1.next_offset, Some(1));
    assert_eq!(page1.attestations.len(), 1);
    assert_eq!(page1.attestations[0].attestation.inscription_id, "dk-200");

    let se_only = core
        .attests_full_query(
            "non/ulfr-1",
            Some("non"),
            &AttestsQuery {
                country: Some("SE".to_owned()),
                region: Some("uppland".to_owned()),
                ..AttestsQuery::default()
            },
        )
        .expect("attests SE uppland");
    assert_eq!(se_only.total_inscriptions, Some(1));
    assert_eq!(se_only.attestations[0].attestation.inscription_id, "se-100");

    // Inscription named variant vs unnamed long-branch note, and §P/§Q preserved separately.
    let se_ins = core.inscription_full("se-100").expect("inscription se-100");
    assert_eq!(se_ins.rune_variant, vec!["staveless".to_owned()]);
    assert_eq!(se_ins.rune_types_raw.as_deref(), Some("stavlösa"));
    let se_note = se_ins.runes_note.as_deref().expect("se-100 runes_note");
    assert!(
        se_note.contains("staveless Younger Futhark")
            && se_note.contains("Only the first reading is shown"),
        "unexpected se-100 runes_note: {se_note}"
    );
    let section_labels: Vec<&str> = se_ins.sections.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(section_labels, vec!["§P", "§Q"]);

    let dk_ins = core.inscription_full("dk-200").expect("inscription dk-200");
    assert!(dk_ins.rune_variant.is_empty());
    let note = dk_ins.runes_note.as_deref().expect("unnamed runes_note");
    assert!(
        note.contains("transliteration") && note.contains("long-branch"),
        "unexpected runes_note: {note}"
    );

    // CLI + JSON schema validation against envelope.schema.json.
    let tmp = TempDir::new("part-d-cli");
    let pgmc_path = tmp.path().join("gem-pro.wpk");
    let non_path = tmp.path().join("non.wpk");
    let vik_path = tmp.path().join("viking.wpk");
    fs::write(&pgmc_path, &pgmc).expect("write pgmc");
    fs::write(&non_path, &non).expect("write non");
    fs::write(&vik_path, &viking_bytes).expect("write viking");

    let validator = schema_validator();
    let entry_cli = run_cli(
        &[
            "--json",
            "--pack",
            pgmc_path.to_str().expect("utf8"),
            "--pack",
            non_path.to_str().expect("utf8"),
            "--pack",
            vik_path.to_str().expect("utf8"),
            "entry",
            "non/ulfr-1",
            "--lang",
            "non",
        ],
        &[],
    );
    assert_eq!(entry_cli.status.code(), Some(0));
    let entry_json = parse_json(&entry_cli);
    assert_schema_valid(&validator, &entry_json, "entry non/ulfr-1 with carved_on");
    assert_eq!(entry_json["result"]["found"]["carved_on"]["count"], 3);

    let att_cli = run_cli(
        &[
            "--json",
            "--pack",
            pgmc_path.to_str().expect("utf8"),
            "--pack",
            non_path.to_str().expect("utf8"),
            "--pack",
            vik_path.to_str().expect("utf8"),
            "attests",
            "non/ulfr-1",
            "--lang",
            "non",
            "--country",
            "SE",
            "--region",
            "uppland",
            "--limit",
            "1",
            "--offset",
            "0",
        ],
        &[],
    );
    assert_eq!(att_cli.status.code(), Some(0));
    let att_json = parse_json(&att_cli);
    assert_schema_valid(&validator, &att_json, "attests filtered");
    assert_eq!(att_json["result"]["total_inscriptions"], 1);
    assert_eq!(
        att_json["result"]["attestations"][0]["inscription_id"],
        "se-100"
    );

    let ins_cli = run_cli(
        &[
            "--json",
            "--pack",
            pgmc_path.to_str().expect("utf8"),
            "--pack",
            non_path.to_str().expect("utf8"),
            "--pack",
            vik_path.to_str().expect("utf8"),
            "inscription",
            "dk-200",
        ],
        &[],
    );
    assert_eq!(ins_cli.status.code(), Some(0));
    let ins_json = parse_json(&ins_cli);
    assert_schema_valid(&validator, &ins_json, "inscription dk-200");
    assert!(ins_json["result"]["runes_note"].is_string());

    // Text CLI output for entry includes separate "Carved on:" line.
    let entry_txt = run_cli(
        &[
            "--pack",
            pgmc_path.to_str().expect("utf8"),
            "--pack",
            non_path.to_str().expect("utf8"),
            "--pack",
            vik_path.to_str().expect("utf8"),
            "entry",
            "non/ulfr-1",
            "--lang",
            "non",
        ],
        &[],
    );
    assert_eq!(entry_txt.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&entry_txt.stdout);
    assert!(
        stdout.contains("Carved on: 3 inscriptions"),
        "expected Carved on line in CLI output:\n{stdout}"
    );
}

#[test]
fn stage5_leftovers_region_carved_spellings_and_uncertain_runes() {
    use wurda::inscriptions::{
        InscriptionsCounts, InscriptionsPack, InscriptionsPackMeta, InscriptionsPackPayload,
        PackedLine, PackedSection, PackedToken,
    };
    use wurda::{AttestsQuery, CoreConfig};

    let (pgmc, non) = build_fixture_pair();

    let dr_42 = mk_viking_inscription(VikingInscSpec {
        id: "dr-42",
        signum: "DR 42",
        country: "DK",
        district: "Jylland",
        rune_variant: vec!["long-branch"],
        rune_types_raw: Some("långkvist"),
        text: "st(a)in [þ]ana",
        sections: vec![PackedSection {
            label: "§A".to_owned(),
            variant_group: None,
            period: "viking".to_owned(),
            lines: vec![PackedLine {
                index: 0,
                text: "st(a)in [þ]ana".to_owned(),
                cleaned: None,
                runes: None,
                runes_basis: None,
                runes_reason: None,
                damage: vec![],
            }],
        }],
        tokens: vec![
            PackedToken {
                index: 0,
                section: "§A".to_owned(),
                raw: "st(a)in".to_owned(),
                span_start: 0,
                span_end: 7,
                normalised: Some("stain".to_owned()),
                rune_key: None,
                fvn: Some("ulfr".to_owned()),
                is_name: false,
                links: vec![mk_viking_link("non/ulfr-1", "direct", "ulfr", "DR 42")],
            },
            PackedToken {
                index: 1,
                section: "§A".to_owned(),
                raw: "[þ]ana".to_owned(),
                span_start: 8,
                span_end: 14,
                normalised: Some("þana".to_owned()),
                rune_key: None,
                fvn: None,
                is_name: false,
                links: vec![],
            },
            PackedToken {
                index: 2,
                section: "§A".to_owned(),
                raw: "[-u-]a".to_owned(),
                span_start: 15,
                span_end: 21,
                normalised: Some("ua".to_owned()),
                rune_key: None,
                fvn: None,
                is_name: false,
                links: vec![],
            },
        ],
    });

    let gs_11 = mk_viking_inscription(VikingInscSpec {
        id: "gs-11",
        signum: "Gs 11",
        country: "SE",
        district: "",
        rune_variant: vec![],
        rune_types_raw: None,
        text: "ulfr",
        sections: vec![PackedSection {
            label: "§A".to_owned(),
            variant_group: None,
            period: "viking".to_owned(),
            lines: vec![PackedLine {
                index: 0,
                text: "ulfr".to_owned(),
                cleaned: None,
                runes: None,
                runes_basis: None,
                runes_reason: None,
                damage: vec![],
            }],
        }],
        tokens: vec![PackedToken {
            index: 0,
            section: "§A".to_owned(),
            raw: "ulfR".to_owned(),
            span_start: 0,
            span_end: 4,
            normalised: Some("ulfR".to_owned()),
            rune_key: None,
            fvn: Some("ulfr".to_owned()),
            is_name: false,
            links: vec![mk_viking_link("non/ulfr-1", "direct", "ulfr", "Gs 11")],
        }],
    });

    let vik_bytes = InscriptionsPack::encode_zstd(&InscriptionsPackPayload {
        meta: InscriptionsPackMeta {
            corpus_id: "viking-age".to_owned(),
            corpus_label: "Scandinavia (Viking Age)".to_owned(),
            data_version: "2026.12.25-2".to_owned(),
            builder_version: "0.7.0".to_owned(),
            alphabet_rule_pack: "2026.12.8".to_owned(),
            lexicon_version: "2026.12.25-2".to_owned(),
            source: mk_viking_source_meta(),
            counts: InscriptionsCounts {
                inscriptions: 2,
                tokens: 3,
                accepted_direct: 2,
                accepted_compound: 0,
                attested_entries: 1,
            },
        },
        inscriptions: vec![dr_42, gs_11],
    })
    .expect("encode viking pack");
    let core = Core::open(
        CoreConfig::new(vec![Arc::from(pgmc.as_slice()), Arc::from(non.as_slice())])
            .with_inscriptions_packs(vec![Arc::from(vik_bytes.as_slice())]),
    )
    .expect("open core");

    // Jutland alias matches Jylland district.
    let dk = core
        .attests_full_query(
            "non/ulfr-1",
            Some("non"),
            &AttestsQuery {
                region: Some("Jutland".to_owned()),
                ..Default::default()
            },
        )
        .expect("jutland query");
    assert_eq!(dk.total_inscriptions, Some(1));
    assert_eq!(dk.carved_spellings.len(), 1);
    assert_eq!(dk.carved_spellings[0].spelling, "stain");
    assert_eq!(dk.carved_spellings[0].count, 1);
    assert!(
        dk.count_note
            .as_deref()
            .is_some_and(|n| n.contains("filtered")),
        "expected filtered count_note: {:?}",
        dk.count_note
    );

    // Gästrikland province resolved from signum prefix Gs (both accented and ASCII).
    let gs = core
        .attests_full_query(
            "non/ulfr-1",
            Some("non"),
            &AttestsQuery {
                region: Some("Gastrikland".to_owned()),
                ..Default::default()
            },
        )
        .expect("gastrikland query");
    assert_eq!(gs.total_inscriptions, Some(1));
    assert_eq!(gs.carved_spellings.len(), 1);
    assert_eq!(gs.carved_spellings[0].spelling, "ulfr");

    // Uncertain () and restored [] markers preserved in runes and explained in runes_note.
    let detail = core.inscription("dr-42").expect("inscription query");
    let runes = detail.runes.expect("rendered runes");
    assert!(
        runes.contains('(') && runes.contains(')') && runes.contains('[') && runes.contains(']'),
        "expected () and [] markers in rendered runes: {runes}"
    );
    assert!(
        !runes.contains("[]") && !runes.contains("()"),
        "expected no empty bracket/paren pairs in rendered runes: {runes}"
    );
    assert!(
        detail
            .runes_note
            .as_deref()
            .is_some_and(|n| n.contains("Parentheses ()") && n.contains("brackets []")),
        "expected uncertainty note even when rune_variant is set: {:?}",
        detail.runes_note
    );
}

#[test]
fn stage6_medieval_runes_regional_rendering_braces_and_period_filter() {
    use wurda::inscriptions::{
        InscriptionsCounts, InscriptionsPack, InscriptionsPackMeta, InscriptionsPackPayload,
        PackedLine, PackedSection, PackedToken,
    };
    use wurda::{AttestsQuery, CoreConfig, WriteRequest};

    let (pgmc, non) = build_fixture_pair();
    let mk_sec = |text: &str, period: &str| {
        vec![PackedSection {
            label: "§A".to_owned(),
            variant_group: None,
            period: period.to_owned(),
            lines: vec![PackedLine {
                index: 0,
                text: text.to_owned(),
                cleaned: None,
                runes: None,
                runes_basis: None,
                runes_reason: None,
                damage: vec![],
            }],
        }]
    };
    let mk_tok = |index: u32, raw: &str, links| PackedToken {
        index,
        section: "§A".to_owned(),
        raw: raw.to_owned(),
        span_start: 0,
        span_end: raw.len() as u32,
        normalised: Some(raw.to_lowercase()),
        rune_key: None,
        fvn: None,
        is_name: false,
        links,
    };

    let u_100 = mk_viking_inscription(VikingInscSpec {
        id: "u-100",
        signum: "U 100",
        country: "SE",
        district: "Uppland",
        rune_variant: vec![],
        rune_types_raw: None,
        text: "stain",
        sections: mk_sec("stain", "viking"),
        tokens: vec![mk_tok(
            0,
            "stain",
            vec![mk_viking_link("non/ulfr-1", "direct", "ulfr", "U 100")],
        )],
    });

    let mut n_149 = mk_viking_inscription(VikingInscSpec {
        id: "n-149",
        signum: "N 149",
        country: "NO",
        district: "",
        rune_variant: vec![],
        rune_types_raw: None,
        text: "scyY (h)[us] {Haraldus me fecit magister.}",
        sections: mk_sec("scyY (h)[us] {Haraldus me fecit magister.}", "medieval"),
        tokens: vec![
            mk_tok(
                0,
                "scyY",
                vec![mk_viking_link("non/ulfr-1", "direct", "scyy", "N 149")],
            ),
            mk_tok(1, "(h)[us]", vec![]),
            mk_tok(2, "{Haraldus", vec![]),
            mk_tok(3, "me", vec![]),
            mk_tok(4, "fecit", vec![]),
            mk_tok(5, "magister.}", vec![]),
        ],
    });
    n_149.corpus = "medieval".to_owned();
    n_149.corpus_label = "Scandinavia and North Atlantic (Middle Ages)".to_owned();

    let mut dr_147 = mk_viking_inscription(VikingInscSpec {
        id: "dr-147",
        signum: "DR 147",
        country: "DK",
        district: "",
        rune_variant: vec![],
        rune_types_raw: None,
        text: "scyR",
        sections: mk_sec("scyR", "medieval"),
        tokens: vec![mk_tok(0, "scyR", vec![])],
    });
    dr_147.corpus = "medieval".to_owned();
    dr_147.corpus_label = "Scandinavia and North Atlantic (Middle Ages)".to_owned();

    let mut or_20 = mk_viking_inscription(VikingInscSpec {
        id: "or-barnes20",
        signum: "Or Barnes20",
        country: "GB",
        district: "Orkney",
        rune_variant: vec![],
        rune_types_raw: None,
        text: "oø",
        sections: mk_sec("oø", "medieval"),
        tokens: vec![mk_tok(0, "oø", vec![])],
    });
    or_20.corpus = "medieval".to_owned();
    or_20.corpus_label = "Scandinavia and North Atlantic (Middle Ages)".to_owned();

    let vik_bytes = InscriptionsPack::encode_zstd(&InscriptionsPackPayload {
        meta: InscriptionsPackMeta {
            corpus_id: "viking-age".to_owned(),
            corpus_label: "Scandinavia (Viking Age)".to_owned(),
            data_version: "2026.12.25-2".to_owned(),
            builder_version: "0.7.0".to_owned(),
            alphabet_rule_pack: "2026.12.9".to_owned(),
            lexicon_version: "2026.12.25-2".to_owned(),
            source: mk_viking_source_meta(),
            counts: InscriptionsCounts {
                inscriptions: 1,
                tokens: 1,
                accepted_direct: 1,
                accepted_compound: 0,
                attested_entries: 1,
            },
        },
        inscriptions: vec![u_100],
    })
    .expect("encode viking pack");

    let med_bytes = InscriptionsPack::encode_zstd(&InscriptionsPackPayload {
        meta: InscriptionsPackMeta {
            corpus_id: "medieval".to_owned(),
            corpus_label: "Scandinavia and North Atlantic (Middle Ages)".to_owned(),
            data_version: "2026.12.25-1".to_owned(),
            builder_version: "0.7.0".to_owned(),
            alphabet_rule_pack: "2026.12.9".to_owned(),
            lexicon_version: "2026.12.25-2".to_owned(),
            source: mk_viking_source_meta(),
            counts: InscriptionsCounts {
                inscriptions: 3,
                tokens: 8,
                accepted_direct: 1,
                accepted_compound: 0,
                attested_entries: 1,
            },
        },
        inscriptions: vec![n_149, dr_147, or_20],
    })
    .expect("encode medieval pack");

    let core = Core::open(
        CoreConfig::new(vec![Arc::from(pgmc.as_slice()), Arc::from(non.as_slice())])
            .with_inscriptions_packs(vec![
                Arc::from(vik_bytes.as_slice()),
                Arc::from(med_bytes.as_slice()),
            ]),
    )
    .expect("open core with viking-age and medieval packs");

    // 1. Default pairing for Old Norse stays long-branch Younger Futhark.
    let def_w = core
        .write(&WriteRequest {
            text_or_id: "non/ulfr-1".to_owned(),
            slot: None,
            pairing: None,
            separator: None,
            direction: None,
            max_alternatives: 0,
            trace: false,
            bindrunes: false,
        })
        .expect("default non write");
    assert_eq!(def_w.pairing.id, "non.younger-futhark.long-branch");
    assert_eq!(def_w.variants.len(), 4);
    assert_eq!(def_w.variants[3].pairing_id, "non.medieval-runes");

    // 2. Medieval write + read round-trip for representative words.
    for word in ["ulfr", "konungr", "dagr", "drepa", "yfir", "œx", "systir"] {
        let w = core
            .write(&WriteRequest {
                text_or_id: word.to_owned(),
                slot: None,
                pairing: Some("non.medieval-runes".to_owned()),
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
                bindrunes: false,
            })
            .expect("medieval write");
        assert!(!w.text.is_empty());
        let r = core
            .read(&wurda::ReadRequest {
                runes: w.text.clone(),
                pairing: Some("non.medieval-runes".to_owned()),
                max_candidates: 5,
            })
            .expect("medieval read");
        assert!(!r.transliteration.is_empty(), "empty readback for {word}");
    }

    // 3. Regional rendering: Norwegian, Danish, Maeshowe, and Latin capitals kept verbatim for { ... }.
    let n149 = core.inscription("n-149").expect("n-149");
    let n_runes = n149.runes.expect("n-149 runes");
    assert_eq!(
        n_runes, "ᛌᛋᛦᚤ (ᚼ)[ᚢᛌ] Haraldus me fecit magister.",
        "unexpected N 149 runes: {n_runes}"
    );
    assert!(
        n149.runes_note
            .as_deref()
            .is_some_and(|n| n.contains("Norwegian medieval convention")
                && n.contains("()")
                && n.contains("Latin text")),
        "unexpected N 149 note: {:?}",
        n149.runes_note
    );

    let dr147 = core.inscription("dr-147").expect("dr-147");
    assert_eq!(dr147.runes.as_deref(), Some("ᛋᛌᚤᛦ"));

    let or20 = core.inscription("or-barnes20").expect("or-barnes20");
    assert_eq!(or20.runes.as_deref(), Some("ᚮᚯ"));
    assert!(
        or20.runes_note
            .as_deref()
            .is_some_and(|n| n.contains("three strokes")),
        "expected Maeshowe three-stroke note on or-barnes20: {:?}",
        or20.runes_note
    );

    // 4. Dual period counts + --period filter + carved_spellings following period filter.
    let entry = core
        .entry_full(&EntryRequest {
            id_or_lemma: "non/ulfr-1".to_owned(),
            language: Some("non".to_owned()),
            with_runes: false,
        })
        .expect("entry_full");
    let co = match entry {
        wurda::EntryResponseWithContext::Found(d) => d.carved_on.expect("carved_on"),
        _ => panic!("expected found"),
    };
    assert_eq!(co.count, 2);
    assert_eq!(co.viking_age_count, Some(1));
    assert_eq!(co.medieval_count, Some(1));

    let all_att = core
        .attests_full_query("non/ulfr-1", Some("non"), &AttestsQuery::default())
        .expect("all attests");
    assert_eq!(all_att.total_inscriptions, Some(2));
    assert_eq!(all_att.viking_age_inscriptions, Some(1));
    assert_eq!(all_att.medieval_inscriptions, Some(1));

    let med_only = core
        .attests_full_query(
            "non/ulfr-1",
            Some("non"),
            &AttestsQuery {
                period: Some("medieval".to_owned()),
                ..Default::default()
            },
        )
        .expect("medieval only");
    assert_eq!(med_only.total_inscriptions, Some(1));
    assert_eq!(med_only.viking_age_inscriptions, Some(1));
    assert_eq!(med_only.medieval_inscriptions, Some(1));
    assert_eq!(med_only.attestations[0].attestation.inscription_id, "n-149");
    assert_eq!(med_only.carved_spellings.len(), 1);
    assert_eq!(med_only.carved_spellings[0].spelling, "scyy");
}

#[test]
fn old_norse_variant_schema_and_entry_forms_analyse_fallbacks() {
    let validator = schema_validator();
    let rev = mk_review();
    let src = mk_wikt_source("dǿmi");
    let entries = vec![
        EntryInput {
            id: "non/doemi-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "dǿmi".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Neut, &src, &rev),
            class: None,
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "example".to_owned(),
                    source: src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![src.clone()],
            review: rev.clone(),
            forms: vec![FormInput {
                slot: "Case=Gen|Definite=Ind|Number=Sing".to_owned(),
                form: "dǿmis".to_owned(),
                origin: FormOrigin::Wiktionary,
                rune_keys: vec![],
            }],
            etymology: EtymologyInput::default(),
        },
        EntryInput {
            id: "non/lopt-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "lopt".to_owned(),
            pos: Pos::Noun,
            affix: None,
            gender: fact(Gender::Neut, &src, &rev),
            class: None,
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "air".to_owned(),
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
        },
    ];
    let non_bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.25-4".to_owned(),
            languages: vec!["non".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "fixture".to_owned(),
            builder_version: "0.5.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries,
        redirects: vec![],
    })
    .expect("write non fixture");
    let tmp = TempDir::new("non-variant-schema");
    let non_path = tmp.path().join("non.wpk");
    fs::write(&non_path, &non_bytes).expect("write wpk");
    let p_non = non_path.to_str().expect("utf8");

    let search_out = parse_json(&run_cli(
        &[
            "--json",
            "--pack",
            p_non,
            "--lang",
            "non",
            "search",
            "dœmi",
            "--mode",
            "headword",
            "--no-typos",
        ],
        &[],
    ));
    assert_schema_valid(&validator, &search_out, "search headword_variant");
    assert_eq!(search_out["result"]["hits"][0]["entry_id"], "non/doemi-1");
    assert_eq!(
        search_out["result"]["hits"][0]["matched"]["kind"],
        "headword_variant"
    );

    let entry_out = parse_json(&run_cli(
        &["--json", "--pack", p_non, "--lang", "non", "entry", "loft"],
        &[],
    ));
    assert_schema_valid(&validator, &entry_out, "entry variant fallback");
    assert_eq!(entry_out["result"]["found"]["id"], "non/lopt-1");

    let forms_out = parse_json(&run_cli(
        &["--json", "--pack", p_non, "--lang", "non", "forms", "doemi"],
        &[],
    ));
    assert_schema_valid(&validator, &forms_out, "forms variant fallback");
    assert_eq!(forms_out["result"]["entry_id"], "non/doemi-1");

    let analyse_out = parse_json(&run_cli(
        &[
            "--json", "--pack", p_non, "--lang", "non", "analyse", "dœmis",
        ],
        &[],
    ));
    assert_schema_valid(&validator, &analyse_out, "analyse variant fallback");
    assert_eq!(
        analyse_out["result"]["analyses"][0]["entry_id"],
        "non/doemi-1"
    );
    assert_eq!(analyse_out["result"]["analyses"][0]["source"], "pack");
}

#[test]
#[ignore = "set WURDA_NON_PACK (and optionally WURDA_OGT_PACK) to run real Old Norse search tests"]
fn real_old_norse_search_ranking_and_variants() {
    let non_path = std::env::var("WURDA_NON_PACK").expect("WURDA_NON_PACK");
    let non_bytes = fs::read(&non_path).expect("read non pack");
    let mut packs = vec![Arc::from(non_bytes)];
    let has_ogt = if let Ok(ogt_path) = std::env::var("WURDA_OGT_PACK") {
        packs.push(Arc::from(fs::read(ogt_path).expect("read ogt pack")));
        true
    } else {
        false
    };
    let core = Core::open_builtin(packs, false).expect("open packs");

    let gloss_lemmas = |q: &str, limit: u16| -> Vec<String> {
        core.search(&wurda::SearchRequest {
            query: q.to_owned(),
            language: Some("non".to_owned()),
            mode: wurda::SearchMode::Gloss,
            limit,
            typos: false,
            attested_only: false,
        })
        .expect("gloss search")
        .hits
        .into_iter()
        .map(|h| h.lemma)
        .collect()
    };

    // Fault 1: king (1 or 2 packs), sword, kill, die
    let king = gloss_lemmas("king", 5);
    assert_eq!(king[0], "konungr", "king hits (ogt={has_ogt}): {king:?}");
    let sword = gloss_lemmas("sword", 5);
    assert_eq!(sword[0], "sverð", "sword hits: {sword:?}");
    let kill = gloss_lemmas("kill", 6);
    assert!(
        kill.iter().any(|l| l == "drepa"),
        "drepa missing from top 6 for kill: {kill:?}"
    );
    let die = gloss_lemmas("die", 5);
    assert_eq!(die[0], "deyja", "die hits: {die:?}");

    // Fault 2: spelling variants and exact-match priority
    let hw_search = |q: &str, typos: bool| {
        core.search(&wurda::SearchRequest {
            query: q.to_owned(),
            language: Some("non".to_owned()),
            mode: if typos {
                wurda::SearchMode::Auto
            } else {
                wurda::SearchMode::Headword
            },
            limit: 5,
            typos,
            attested_only: false,
        })
        .expect("variant search")
        .hits
    };
    for (q, expected) in [
        ("ólíkr", "úlíkr"),
        ("loft", "lopt"),
        ("gift", "gipt"),
        ("kraft", "kraptr"),
        ("skrift", "skript"),
        ("dœmi", "dǿmi"),
        ("doemi", "dǿmi"),
    ] {
        let hits = hw_search(q, false);
        assert_eq!(hits[0].lemma, expected, "query={q}, hits={hits:?}");
        assert_eq!(
            hits[0].matched,
            wurda::SearchMatchKind::HeadwordVariant,
            "query={q}"
        );
    }
    let obyggd = hw_search("óbyggð", true);
    assert_eq!(obyggd[0].lemma, "úbygð", "obyggd hits={obyggd:?}");
    assert_eq!(hw_search("oft", false)[0].lemma, "oft");
    assert_eq!(
        hw_search("oft", false)[0].matched,
        wurda::SearchMatchKind::Headword
    );
    assert_eq!(hw_search("óvinr", false)[0].lemma, "óvinr");
    assert_eq!(
        hw_search("óvinr", false)[0].matched,
        wurda::SearchMatchKind::Headword
    );

    // Lasting list of 40 original English -> Old Norse pairs from the released dictionary.
    for (eng, expected) in [
        ("king", "konungr"),
        ("queen", "dróttning"),
        ("wolf", "ulfr"),
        ("sword", "sverð"),
        ("house", "hús"),
        ("ship", "skip"),
        ("kill", "drepa"),
        ("die", "deyja"),
        ("go", "ganga"),
        ("good", "góðr"),
        ("big", "stórr"),
        ("son", "sonr"),
        ("stone", "steinn"),
        ("rune", "rún"),
        ("battle", "orrosta"),
        ("god", "guð"),
        ("sea", "sær"),
        ("red", "rauðr"),
        ("to give", "gefa"),
        ("father", "faðir"),
        ("mother", "móðir"),
        ("brother", "bróðir"),
        ("sister", "systir"),
        ("horse", "hestr"),
        ("water", "vatn"),
        ("fire", "eldr"),
        ("day", "dagr"),
        ("night", "nótt"),
        ("sun", "sól"),
        ("moon", "tungl"),
        ("wind", "vindr"),
        ("land", "land"),
        ("blood", "blóð"),
        ("heart", "hjarta"),
        ("hand", "hǫnd"),
        ("gold", "gull"),
        ("iron", "járn"),
        ("tree", "tré"),
        ("bread", "brauð"),
        ("friend", "vinr"),
    ] {
        let top5 = gloss_lemmas(eng, 5);
        assert!(
            top5.iter().any(|l| l == expected),
            "expected {expected} in top 5 for '{eng}', got {top5:?}"
        );
    }
}
