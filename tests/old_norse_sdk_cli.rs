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
            assert_eq!(variants.len(), 3);
            for v in variants {
                let text = v["text"].as_str().unwrap();
                assert!(
                    text.ends_with('ᛦ') || text.ends_with('ᛧ'),
                    "expected yr rune ending, got {text}"
                );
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
