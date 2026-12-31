use std::collections::BTreeMap;
use std::sync::Arc;

use wurda::{
    AnalyseRequest, AnalysisSource, CandidateSourceKind, Core, CoreConfig, EntryRequest,
    EntryResponse, ErrorCode, FormOrigin, LabelKind, NameRequest, ReadRequest, SearchMode,
    SearchRequest, Separator, TranslitRequest, UpdatePlan, WriteRequest,
};
use wurda_alphabet::{Alphabet, WriteRequest as AlphaWriteRequest};
use wurda_lexicon::FORMAT_MAJOR;
use wurda_lexicon_builder::{
    DescendantInput, EntryInput, EtymologyInput, EtymologyLinkInput, FactInput, FormInput,
    PackInput, PackMetaInput, PackWriter, ReviewInput, SenseInput, SourceInput,
};
use wurda_morphology::{GenerateRequest, Morphology, tags};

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

fn lemma_keys(alphabet: &Alphabet, lemma: &str) -> Vec<String> {
    alphabet
        .rune_keys("gem-pro.elder-futhark", lemma)
        .expect("lemma rune_keys should succeed")
        .into_iter()
        .map(String::from)
        .collect()
}

fn generate_forms_and_keys(
    alphabet: &Alphabet,
    morphology: &Morphology,
    lemma: &str,
    class: &str,
    gender: Option<wurda_morphology::tags::Gender>,
) -> (Vec<FormInput>, Vec<String>) {
    let paradigm = morphology
        .generate(&GenerateRequest {
            language: "gem-pro",
            lemma,
            class,
            gender,
            stems: None,
            overrides: &[],
        })
        .expect("morphology generate should succeed");

    let mut forms = Vec::new();
    for row in paradigm.rows {
        let slot = row.slot.to_string();
        for f in row.forms {
            let keys = alphabet
                .rune_keys("gem-pro.elder-futhark", &f.text)
                .unwrap_or_default()
                .into_iter()
                .map(String::from)
                .collect();
            forms.push(FormInput {
                slot: slot.clone(),
                form: f.text,
                origin: wurda_lexicon::FormOrigin::Generated,
                rune_keys: keys,
            });
        }
    }
    (forms, lemma_keys(alphabet, lemma))
}

fn build_fixture_pack(ortho_major: u16, include_hildiz_runekeys: bool) -> Arc<[u8]> {
    let alphabet = Alphabet::builtin();
    let morphology = Morphology::builtin();

    let (swerda_forms, swerda_keys) = generate_forms_and_keys(
        alphabet,
        morphology,
        "swerdą",
        "noun.a.n",
        Some(tags::Gender::Neut),
    );
    let (hildiz_forms, hildiz_keys) = generate_forms_and_keys(
        alphabet,
        morphology,
        "hildiz",
        "noun.i.f",
        Some(tags::Gender::Fem),
    );
    let (hundaz_forms, hundaz_keys) = generate_forms_and_keys(
        alphabet,
        morphology,
        "hundaz",
        "noun.a.m",
        Some(tags::Gender::Masc),
    );

    let entry_aihtiz = EntryInput {
        id: "gem-pro/aihtiz-1".to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: "aihtiz".to_owned(),
        pos: wurda_lexicon::Pos::Noun,
        affix: None,
        gender: Some(FactInput {
            value: wurda_lexicon::Gender::Fem,
            source: wiktionary_source("Reconstruction:Proto-Germanic/aihtiz"),
            review: reviewed(),
        }),
        class: Some(FactInput {
            value: "noun.i.f".to_owned(),
            source: wiktionary_source("Reconstruction:Proto-Germanic/aihtiz"),
            review: reviewed(),
        }),
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![wurda_lexicon_builder::GlossInput {
                lang: "en".to_owned(),
                text: "possession".to_owned(),
                source: wiktionary_source("Reconstruction:Proto-Germanic/aihtiz"),
                review: reviewed(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: lemma_keys(alphabet, "aihtiz"),
        sources: vec![wiktionary_source("Reconstruction:Proto-Germanic/aihtiz")],
        review: reviewed(),
        forms: vec![],
        etymology: EtymologyInput::default(),
    };

    let entry_swerda = EntryInput {
        id: "gem-pro/swerda-1".to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: "swerdą".to_owned(),
        pos: wurda_lexicon::Pos::Noun,
        affix: None,
        gender: Some(FactInput {
            value: wurda_lexicon::Gender::Neut,
            source: wiktionary_source("Reconstruction:Proto-Germanic/swerdą"),
            review: reviewed(),
        }),
        class: Some(FactInput {
            value: "noun.a.n".to_owned(),
            source: wiktionary_source("Reconstruction:Proto-Germanic/swerdą"),
            review: reviewed(),
        }),
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![wurda_lexicon_builder::GlossInput {
                lang: "en".to_owned(),
                text: "sword".to_owned(),
                source: wiktionary_source("Reconstruction:Proto-Germanic/swerdą"),
                review: reviewed(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: swerda_keys,
        sources: vec![wiktionary_source("Reconstruction:Proto-Germanic/swerdą")],
        review: reviewed(),
        forms: swerda_forms,
        etymology: EtymologyInput::default(),
    };

    let entry_hildiz = EntryInput {
        id: "gem-pro/hildiz-1".to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: "hildiz".to_owned(),
        pos: wurda_lexicon::Pos::Noun,
        affix: None,
        gender: Some(FactInput {
            value: wurda_lexicon::Gender::Fem,
            source: wiktionary_source("Reconstruction:Proto-Germanic/hildiz"),
            review: reviewed(),
        }),
        class: Some(FactInput {
            value: "noun.i.f".to_owned(),
            source: wiktionary_source("Reconstruction:Proto-Germanic/hildiz"),
            review: reviewed(),
        }),
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![wurda_lexicon_builder::GlossInput {
                lang: "en".to_owned(),
                text: "battle, fight".to_owned(),
                source: wiktionary_source("Reconstruction:Proto-Germanic/hildiz"),
                review: reviewed(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: if include_hildiz_runekeys {
            hildiz_keys
        } else {
            vec![]
        },
        sources: vec![wiktionary_source("Reconstruction:Proto-Germanic/hildiz")],
        review: reviewed(),
        forms: if include_hildiz_runekeys {
            hildiz_forms
        } else {
            vec![]
        },
        etymology: EtymologyInput {
            text: Some("From Proto-Indo-European *kelh₂-.".to_owned()),
            links: vec![EtymologyLinkInput {
                relation: wurda_lexicon::EtymologyRelation::Cognate,
                lang: "lt".to_owned(),
                term: Some("kálti".to_owned()),
                gloss: Some("to forge".to_owned()),
                target_id: None,
                source: wiktionary_source("Reconstruction:Proto-Germanic/hildiz"),
                review: reviewed(),
            }],
            descendants: vec![DescendantInput {
                lang: "non".to_owned(),
                term: "hildr".to_owned(),
                roman: None,
                target_id: None,
                uncertain: false,
                source: wiktionary_source("Reconstruction:Proto-Germanic/hildiz"),
                review: reviewed(),
                children: vec![],
            }],
        },
    };

    let entry_hundaz = EntryInput {
        id: "gem-pro/hundaz-1".to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: "hundaz".to_owned(),
        pos: wurda_lexicon::Pos::Noun,
        affix: None,
        gender: Some(FactInput {
            value: wurda_lexicon::Gender::Masc,
            source: wiktionary_source("Reconstruction:Proto-Germanic/hundaz"),
            review: reviewed(),
        }),
        class: Some(FactInput {
            value: "noun.a.m".to_owned(),
            source: wiktionary_source("Reconstruction:Proto-Germanic/hundaz"),
            review: reviewed(),
        }),
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![wurda_lexicon_builder::GlossInput {
                lang: "en".to_owned(),
                text: "dog, hound".to_owned(),
                source: wiktionary_source("Reconstruction:Proto-Germanic/hundaz"),
                review: reviewed(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: hundaz_keys,
        sources: vec![wiktionary_source("Reconstruction:Proto-Germanic/hundaz")],
        review: reviewed(),
        forms: hundaz_forms,
        etymology: EtymologyInput::default(),
    };

    // Entry without packed forms so Morphology::analyse -> Analyser confirmation is tested.
    let entry_wurda = EntryInput {
        id: "gem-pro/wurda-1".to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: "wurdą".to_owned(),
        pos: wurda_lexicon::Pos::Noun,
        affix: None,
        gender: Some(FactInput {
            value: wurda_lexicon::Gender::Neut,
            source: wiktionary_source("Reconstruction:Proto-Germanic/wurdą"),
            review: reviewed(),
        }),
        class: Some(FactInput {
            value: "noun.a.n".to_owned(),
            source: wiktionary_source("Reconstruction:Proto-Germanic/wurdą"),
            review: reviewed(),
        }),
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![wurda_lexicon_builder::GlossInput {
                lang: "en".to_owned(),
                text: "word".to_owned(),
                source: wiktionary_source("Reconstruction:Proto-Germanic/wurdą"),
                review: reviewed(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: lemma_keys(alphabet, "wurdą"),
        sources: vec![wiktionary_source("Reconstruction:Proto-Germanic/wurdą")],
        review: reviewed(),
        forms: vec![],
        etymology: EtymologyInput::default(),
    };

    // Homographs sharing folded/exact lemma "stainaz" to test Ambiguous.
    let stainaz_keys = lemma_keys(alphabet, "stainaz");
    let entry_stainaz_1 = EntryInput {
        id: "gem-pro/stainaz-1".to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: "stainaz".to_owned(),
        pos: wurda_lexicon::Pos::Noun,
        affix: None,
        gender: Some(FactInput {
            value: wurda_lexicon::Gender::Masc,
            source: wiktionary_source("Reconstruction:Proto-Germanic/stainaz"),
            review: reviewed(),
        }),
        class: Some(FactInput {
            value: "noun.a.m".to_owned(),
            source: wiktionary_source("Reconstruction:Proto-Germanic/stainaz"),
            review: reviewed(),
        }),
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![wurda_lexicon_builder::GlossInput {
                lang: "en".to_owned(),
                text: "stone, rock".to_owned(),
                source: wiktionary_source("Reconstruction:Proto-Germanic/stainaz"),
                review: reviewed(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: stainaz_keys.clone(),
        sources: vec![wiktionary_source("Reconstruction:Proto-Germanic/stainaz")],
        review: reviewed(),
        forms: vec![],
        etymology: EtymologyInput::default(),
    };

    let entry_stainaz_2 = EntryInput {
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
            glosses: vec![wurda_lexicon_builder::GlossInput {
                lang: "en".to_owned(),
                text: "stony".to_owned(),
                source: wiktionary_source("Reconstruction:Proto-Germanic/stainaz"),
                review: reviewed(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: stainaz_keys,
        sources: vec![wiktionary_source("Reconstruction:Proto-Germanic/stainaz")],
        review: reviewed(),
        forms: vec![],
        etymology: EtymologyInput::default(),
    };

    let bytes = PackWriter::write(&PackInput {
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
            orthography_majors: BTreeMap::from([("gem-pro.elder-futhark".to_owned(), ortho_major)]),
        },
        entries: vec![
            entry_aihtiz,
            entry_hildiz,
            entry_hundaz,
            entry_stainaz_1,
            entry_stainaz_2,
            entry_swerda,
            entry_wurda,
        ],
        redirects: vec![
            wurda_lexicon::RedirectRecord {
                old_id: "gem-pro/old-swerda-1".to_owned(),
                target: wurda_lexicon::RedirectTarget::Redirect("gem-pro/swerda-1".to_owned()),
            },
            wurda_lexicon::RedirectRecord {
                old_id: "gem-pro/retired-1".to_owned(),
                target: wurda_lexicon::RedirectTarget::Retired,
            },
        ],
    })
    .expect("fixture pack build should succeed");

    Arc::from(bytes)
}

fn build_secondary_pack(lang: &str) -> Arc<[u8]> {
    let bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.17-2".to_owned(),
            languages: vec![lang.to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Secondary test fixture".to_owned(),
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
                glosses: vec![wurda_lexicon_builder::GlossInput {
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
    .expect("secondary pack build should succeed");
    Arc::from(bytes)
}

#[test]
fn core_open_errors_cloning_and_threads() {
    let pack = build_fixture_pack(1, true);
    let core = Core::open_builtin(vec![Arc::clone(&pack)], true).expect("open should succeed");
    let clone = core.clone();

    // Thread-safety verification across scoped threads.
    std::thread::scope(|s| {
        let h1 = s.spawn(|| {
            clone
                .search(&SearchRequest::new("sword"))
                .expect("search in thread")
        });
        let h2 = s.spawn(|| core.info());
        let res = h1.join().expect("thread 1");
        let info = h2.join().expect("thread 2");
        assert_eq!(res.hits[0].entry_id, "gem-pro/swerda-1");
        assert_eq!(info.packs.len(), 1);
        assert!(info.warnings.is_empty());
        assert_eq!(info.licences, vec!["CC BY-SA 4.0"]);
    });

    // Reject duplicate language across packs.
    let dup_err = Core::open_builtin(vec![Arc::clone(&pack), Arc::clone(&pack)], true)
        .expect_err("duplicate language must fail");
    assert_eq!(dup_err.code, ErrorCode::DuplicateLanguage);

    // Reject bad magic.
    let bad_magic: Arc<[u8]> = Arc::from(b"NOTWURDA000000000000000000000000".as_slice());
    let err = Core::open_builtin(vec![bad_magic], true).expect_err("bad magic");
    assert_eq!(err.code, ErrorCode::Pack);
    assert_eq!(err.details.pack_code.as_deref(), Some("pack_magic"));

    // Reject unsupported format major.
    let mut bad_major = pack.to_vec();
    bad_major[8..10].copy_from_slice(&(FORMAT_MAJOR + 1).to_le_bytes());
    let err = Core::open_builtin(vec![Arc::from(bad_major)], true).expect_err("bad major");
    assert_eq!(err.code, ErrorCode::Pack);
    assert_eq!(err.details.pack_code.as_deref(), Some("pack_major"));

    // Reject tampered hash when verify_packs is true.
    let mut bad_hash = pack.to_vec();
    let last = bad_hash.len() - 1;
    bad_hash[last] ^= 0xff;
    let err = Core::open_builtin(vec![Arc::from(bad_hash)], true).expect_err("bad hash");
    assert_eq!(err.code, ErrorCode::Pack);
    assert_eq!(err.details.pack_code.as_deref(), Some("pack_hash"));

    // Reject corrupt rule pack / table pack / prosody pack.
    let err = Core::open(CoreConfig {
        packs: vec![],
        alphabet_rules: Some(Arc::from(b"bad-rule-pack".as_slice())),
        morphology_tables: None,
        prosody_rules: None,
        inscriptions_pack: None,
        inscriptions_packs: vec![],
        rune_lore_pack: None,
        verify_packs: false,
    })
    .expect_err("bad rule pack");
    assert_eq!(err.code, ErrorCode::RulePack);

    let err = Core::open(CoreConfig {
        packs: vec![],
        alphabet_rules: None,
        morphology_tables: Some(Arc::from(b"bad-table-pack".as_slice())),
        prosody_rules: None,
        inscriptions_pack: None,
        inscriptions_packs: vec![],
        rune_lore_pack: None,
        verify_packs: false,
    })
    .expect_err("bad table pack");
    assert_eq!(err.code, ErrorCode::TablePack);

    let err = Core::open(CoreConfig {
        packs: vec![],
        alphabet_rules: None,
        morphology_tables: None,
        prosody_rules: Some(Arc::from(b"bad-prosody-pack".as_slice())),
        inscriptions_pack: None,
        inscriptions_packs: vec![],
        rune_lore_pack: None,
        verify_packs: false,
    })
    .expect_err("bad prosody pack");
    assert_eq!(err.code, ErrorCode::RulePack);
}

#[test]
fn core_multi_pack_search_entry_etymology_and_paradigm() {
    let pgmc = build_fixture_pack(1, true);
    let non = build_secondary_pack("non");
    let core = Core::open_builtin(vec![pgmc, non], true).expect("open multi-pack");

    // Search across both packs and filter by language.
    let all_sword = core
        .search(&SearchRequest::new("sword"))
        .expect("search sword");
    assert_eq!(all_sword.hits.len(), 2);
    for hit in &all_sword.hits {
        assert_eq!(hit.label.kind, LabelKind::Reconstructed);
        assert_eq!(hit.label.checked_against, None);
    }

    let pgmc_only = core
        .search(&SearchRequest {
            query: "*swerda".to_owned(),
            language: Some("gem-pro".to_owned()),
            mode: SearchMode::Headword,
            limit: 10,
            typos: true,
            attested_only: false,
        })
        .expect("headword search");
    assert_eq!(pgmc_only.hits[0].entry_id, "gem-pro/swerda-1");
    assert_eq!(pgmc_only.hits[0].class.as_deref(), Some("noun.a.n"));

    // Entry by ID, redirect, retired, not found, lemma, ambiguous lemma, with_runes.
    let found = core
        .entry(&EntryRequest {
            id_or_lemma: "gem-pro/old-swerda-1".to_owned(),
            language: None,
            with_runes: true,
        })
        .expect("redirected entry");
    match found {
        EntryResponse::Found(detail) => {
            assert_eq!(detail.id, "gem-pro/swerda-1");
            assert_eq!(detail.lemma, "swerdą");
            assert_eq!(detail.label.kind, LabelKind::Reconstructed);
            let runes = detail.runes.expect("with_runes should render");
            assert_eq!(runes.entry_id.as_deref(), Some("gem-pro/swerda-1"));
            assert!(!runes.text.is_empty());
        }
        EntryResponse::Ambiguous(_) => panic!("expected Found"),
    }

    let lemma_lookup = core
        .entry(&EntryRequest {
            id_or_lemma: "*hildiz".to_owned(),
            language: Some("gem-pro".to_owned()),
            with_runes: false,
        })
        .expect("lemma lookup");
    assert!(matches!(lemma_lookup, EntryResponse::Found(d) if d.id == "gem-pro/hildiz-1"));

    let ambiguous = core
        .entry(&EntryRequest {
            id_or_lemma: "stainaz".to_owned(),
            language: None,
            with_runes: false,
        })
        .expect("ambiguous lookup");
    match ambiguous {
        EntryResponse::Ambiguous(choices) => {
            assert_eq!(choices.len(), 2);
            assert_eq!(choices[0].id, "gem-pro/stainaz-1");
            assert_eq!(choices[1].id, "gem-pro/stainaz-2");
        }
        EntryResponse::Found(_) => panic!("expected Ambiguous"),
    }

    // Etymology walk.
    let etym = core
        .etymology("gem-pro/hildiz-1", 2)
        .expect("etymology walk");
    assert_eq!(etym.root.id, "gem-pro/hildiz-1");
    assert_eq!(etym.cognates.len(), 1);
    assert_eq!(etym.descendants.len(), 1);
    assert_eq!(etym.descendants[0].term, "hildr");
    assert_eq!(etym.label.kind, LabelKind::Reconstructed);

    // Paradigm in canonical slot order.
    let paradigm = core.paradigm("gem-pro/swerda-1").expect("paradigm");
    assert_eq!(paradigm.entry_id, "gem-pro/swerda-1");
    assert_eq!(paradigm.label.kind, LabelKind::Reconstructed);
    assert_eq!(paradigm.rows[0].slot, "Case=Nom|Number=Sing");
    assert_eq!(paradigm.rows[0].forms[0].form, "swerdą");
    assert_eq!(paradigm.rows[0].forms[0].origin, FormOrigin::Generated);
    assert_eq!(
        paradigm.rows[0].forms[0].label.kind,
        LabelKind::Reconstructed
    );
    assert!(
        paradigm
            .rows
            .iter()
            .any(|r| r.slot == "Case=Dat|Number=Plur"
                && r.forms.iter().any(|f| f.form == "swerdamaz"))
    );

    // Retired and not_found across entry, paradigm, etymology, and write.
    for (id, expected) in [
        ("gem-pro/retired-1", ErrorCode::Retired),
        ("gem-pro/missing-1", ErrorCode::NotFound),
    ] {
        let e = core
            .entry(&EntryRequest {
                id_or_lemma: id.to_owned(),
                language: None,
                with_runes: false,
            })
            .expect_err("entry retired/not_found");
        assert_eq!(e.code, expected);
        assert_eq!(e.details.id.as_deref(), Some(id));

        let p = core.paradigm(id).expect_err("paradigm retired/not_found");
        assert_eq!(p.code, expected);
        assert_eq!(p.details.id.as_deref(), Some(id));

        let et = core
            .etymology(id, 1)
            .expect_err("etymology retired/not_found");
        assert_eq!(et.code, expected);
        assert_eq!(et.details.id.as_deref(), Some(id));

        let w = core
            .write(&WriteRequest {
                text_or_id: id.to_owned(),
                slot: None,
                pairing: None,
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
                bindrunes: false,
            })
            .expect_err("write retired/not_found");
        assert_eq!(w.code, expected);
        assert_eq!(w.details.id.as_deref(), Some(id));
    }
}

#[test]
fn core_analyse_pack_analyser_class_match_and_guess() {
    let pack = build_fixture_pack(1, true);
    let core = Core::open_builtin(vec![pack], true).expect("open");

    // 1. Pack hit for swerdamaz.
    let res = core
        .analyse(&AnalyseRequest {
            form: "swerdamaz".to_owned(),
            language: None,
        })
        .expect("analyse pack form");
    assert_eq!(res.analyses[0].source, AnalysisSource::Pack);
    assert_eq!(
        res.analyses[0].entry_id.as_deref(),
        Some("gem-pro/swerda-1")
    );
    assert_eq!(res.analyses[0].slot, "Case=Dat|Number=Plur");
    assert_eq!(res.analyses[0].label.kind, LabelKind::Reconstructed);

    // 2. Unknown form in pack's FORMS whose lemma AND class match in pack (wurdą, noun.a.n).
    let res = core
        .analyse(&AnalyseRequest {
            form: "*wurdamaz".to_owned(),
            language: Some("gem-pro".to_owned()),
        })
        .expect("analyse wurdamaz");
    let confirmed = res
        .analyses
        .iter()
        .find(|a| a.entry_id.as_deref() == Some("gem-pro/wurda-1"))
        .expect("wurdą should be confirmed by lexicon");
    assert_eq!(confirmed.source, AnalysisSource::Analyser);
    assert_eq!(confirmed.class.as_deref(), Some("noun.a.n"));
    assert_eq!(confirmed.slot, "Case=Dat|Number=Plur");

    // 3. Lemma exists in pack (gem-pro/aihtiz-1, noun.i.f) under a DIFFERENT class than the
    //    analyser candidate (adj.i): must emit Guess with the analyser's class, never Analyser.
    let res = core
        .analyse(&AnalyseRequest {
            form: "aihtijōz".to_owned(),
            language: None,
        })
        .expect("analyse aihtijōz");
    assert!(!res.analyses.is_empty());
    let aihti_guess = res
        .analyses
        .iter()
        .find(|a| a.lemma == "aihtiz" && a.class.as_deref() == Some("adj.i"))
        .expect("aihtiz adj.i candidate must appear");
    assert_eq!(aihti_guess.source, AnalysisSource::Guess);
    assert_eq!(aihti_guess.entry_id, None);
    assert!(
        res.analyses
            .iter()
            .all(|a| a.entry_id.as_deref() != Some("gem-pro/aihtiz-1")),
        "must not falsely confirm gem-pro/aihtiz-1 for an adj.i slot"
    );

    // 4. Unknown lemma not in pack -> Guess.
    let res = core
        .analyse(&AnalyseRequest {
            form: "dagamaz".to_owned(),
            language: None,
        })
        .expect("analyse guess");
    assert!(!res.analyses.is_empty());
    assert!(
        res.analyses
            .iter()
            .all(|a| a.source == AnalysisSource::Guess)
    );
    assert!(res.analyses.iter().all(|a| a.entry_id.is_none()));
}

#[test]
fn core_write_read_translit_scripts_profiles_and_adapter_round_trip() {
    let pack = build_fixture_pack(1, true);
    let core = Core::open_builtin(vec![pack], true).expect("open");

    // Write by text (hundaz -> ᚺᚢᛞᚨᛉ).
    let w_text = core
        .write(&WriteRequest {
            text_or_id: "hundaz".to_owned(),
            slot: None,
            pairing: None,
            separator: Some(Separator::SingleDot),
            direction: None,
            max_alternatives: 4,
            trace: true,
            bindrunes: false,
        })
        .expect("write hundaz");
    assert_eq!(w_text.text, "ᚺᚢᛞᚨᛉ");
    assert_eq!(w_text.transliteration, "hudaz");
    assert_eq!(w_text.entry_id, None);
    assert!(!w_text.trace.is_empty());
    assert!(!w_text.alternatives.is_empty());
    assert_eq!(w_text.label.kind, LabelKind::Reconstructed);

    // Non-ID slash text ("and/or") goes to Alphabet::write as text, not entry not_found.
    let slash_err = core
        .write(&WriteRequest {
            text_or_id: "and/or".to_owned(),
            slot: None,
            pairing: None,
            separator: None,
            direction: None,
            max_alternatives: 0,
            trace: false,
            bindrunes: false,
        })
        .expect_err("and/or treated as text");
    assert_eq!(slash_err.code, ErrorCode::UnmappedInput);

    // Write -> read rune-key round-trip across EVERY lemma in the fixture pack.
    let fixture_entries = [
        ("gem-pro/aihtiz-1", "aihtiz"),
        ("gem-pro/hildiz-1", "hildiz"),
        ("gem-pro/hundaz-1", "hundaz"),
        ("gem-pro/stainaz-1", "stainaz"),
        ("gem-pro/stainaz-2", "stainaz"),
        ("gem-pro/swerda-1", "swerdą"),
        ("gem-pro/wurda-1", "wurdą"),
    ];
    for (entry_id, lemma) in fixture_entries {
        let written = core
            .write(&WriteRequest {
                text_or_id: entry_id.to_owned(),
                slot: None,
                pairing: None,
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
                bindrunes: false,
            })
            .expect("write by entry id");
        assert_eq!(written.entry_id.as_deref(), Some(entry_id));

        let read_back = core
            .read(&ReadRequest {
                runes: written.text.clone(),
                pairing: Some("gem-pro.elder-futhark".to_owned()),
                max_candidates: 20,
            })
            .expect("read rendered lemma runes");
        assert!(
            read_back.words[0].candidates.iter().any(|c| {
                c.source == CandidateSourceKind::RuneKeyLemma
                    && c.entry_id.as_deref() == Some(entry_id)
                    && c.text == lemma
            }),
            "expected RuneKeyLemma hit for {entry_id} ({lemma}) reading {}",
            written.text
        );
    }

    // Read with pairing: None runs transliteration-only mode (no ranked candidates).
    let r_tr_only = core
        .read(&ReadRequest {
            runes: "ᚺᛁᛚᛞᛁᛉ".to_owned(),
            pairing: None,
            max_candidates: 10,
        })
        .expect("transliteration-only read");
    assert_eq!(r_tr_only.transliteration, "hildiz");
    assert!(r_tr_only.words.is_empty());
    assert!(r_tr_only.pairing.is_none());

    // Read ᚺᛁᛚᛞᛁᛉ with pairing: hildiz lemma hit + hildīz merging all syncretic slots.
    let r_rk = core
        .read(&ReadRequest {
            runes: "ᚺᛁᛚᛞᛁᛉ".to_owned(),
            pairing: Some("gem-pro.elder-futhark".to_owned()),
            max_candidates: 10,
        })
        .expect("read hildiz");
    assert_eq!(r_rk.transliteration, "hildiz");
    assert_eq!(
        r_rk.words[0].candidates[0].source,
        CandidateSourceKind::RuneKeyLemma
    );
    assert_eq!(
        r_rk.words[0].candidates[0].entry_id.as_deref(),
        Some("gem-pro/hildiz-1")
    );
    assert_eq!(
        r_rk.words[0].candidates[0].label.kind,
        LabelKind::Reconstructed
    );
    let hildiz_long = r_rk.words[0]
        .candidates
        .iter()
        .find(|c| c.text == "hildīz" && c.entry_id.as_deref() == Some("gem-pro/hildiz-1"))
        .expect("hildīz syncretic form hit must appear");
    assert_eq!(hildiz_long.source, CandidateSourceKind::RuneKeyForm);
    assert_eq!(
        hildiz_long.detail.as_deref(),
        Some("Case=Nom|Number=Plur, Case=Voc|Number=Plur, Case=Gen|Number=Sing")
    );

    // Verify Known ranking strictly beats Unknown when orthography major mismatches.
    let mismatched_pack = build_fixture_pack(2, true);
    let mismatched_core =
        Core::open_builtin(vec![mismatched_pack], true).expect("open mismatched pack");
    assert!(
        !mismatched_core.info().warnings.is_empty(),
        "info() should warn on orthography major mismatch"
    );
    let r_known = mismatched_core
        .read(&ReadRequest {
            runes: "ᚺᛁᛚᛞᛁᛉ".to_owned(),
            pairing: Some("gem-pro.elder-futhark".to_owned()),
            max_candidates: 20,
        })
        .expect("read fallback to expansion + known");
    let cands = &r_known.words[0].candidates;
    assert!(
        cands.iter().all(|c| !matches!(
            c.source,
            CandidateSourceKind::RuneKeyLemma | CandidateSourceKind::RuneKeyForm
        )),
        "mismatched orthography major must disable rune_key lookup"
    );
    let known_cand = cands
        .iter()
        .find(|c| c.source == CandidateSourceKind::Known && c.text == "hildiz")
        .expect("Known candidate for hildiz should exist");
    assert_eq!(known_cand.entry_id.as_deref(), Some("gem-pro/hildiz-1"));
    if let Some(unknown_cand) = cands
        .iter()
        .find(|c| c.source == CandidateSourceKind::Unknown)
    {
        assert!(
            known_cand.score > unknown_cand.score,
            "Known ({}) must outrank Unknown ({})",
            known_cand.score,
            unknown_cand.score
        );
    }

    // Verify Known beats Unknown directly when no rune keys are present in the pack.
    let no_rk_pack = build_fixture_pack(1, false);
    let no_rk_core = Core::open_builtin(vec![no_rk_pack], true).expect("open no-rk pack");
    let r_no_rk = no_rk_core
        .read(&ReadRequest {
            runes: "ᚺᛁᛚᛞᛁᛉ".to_owned(),
            pairing: Some("gem-pro.elder-futhark".to_owned()),
            max_candidates: 20,
        })
        .expect("read with known");
    assert_eq!(
        r_no_rk.words[0].candidates[0].source,
        CandidateSourceKind::Known
    );
    assert_eq!(r_no_rk.words[0].candidates[0].text, "hildiz");

    // Transliterate both ways.
    let tr_fwd = core
        .transliterate(&TranslitRequest {
            text: "ᚺᛁᛚᛞᛁᛉ".to_owned(),
            script: None,
            reverse: false,
        })
        .expect("translit fwd");
    assert_eq!(tr_fwd.output, "hildiz");
    let tr_rev = core
        .transliterate(&TranslitRequest {
            text: "hildiz".to_owned(),
            script: Some("elder-futhark".to_owned()),
            reverse: true,
        })
        .expect("translit rev");
    assert_eq!(tr_rev.output, "ᚺᛁᛚᛞᛁᛉ");

    // Scripts, pairings, profiles.
    let scripts = core.scripts();
    assert!(scripts.iter().any(|s| s.id == "elder-futhark"));
    let pairings = core.pairings();
    assert!(pairings.iter().any(|p| p.id == "gem-pro.elder-futhark"));
    let profiles = core.profiles();
    assert!(!profiles.phonology.is_empty());
    assert!(!profiles.orthography.is_empty());
    assert!(!profiles.transliteration.is_empty());

    // Reference Alphabet write matches SDK write.
    let direct = Alphabet::builtin()
        .write(&AlphaWriteRequest::new("hundaz", "gem-pro.elder-futhark"))
        .expect("direct write");
    assert_eq!(direct.text, w_text.text);
}

#[test]
fn core_limits_error_codes_ms2_ms3_stubs_and_canonical_json() {
    let pack = build_fixture_pack(1, true);
    let core = Core::open_builtin(vec![pack], true).expect("open");

    // Whitespace-padded input within trimmed limit succeeds.
    let padded_64 = format!("  {}  ", "a".repeat(64));
    assert!(core.search(&SearchRequest::new(padded_64)).is_ok());

    // Input limits checked before engine work.
    assert_eq!(
        core.search(&SearchRequest::new("a".repeat(65)))
            .expect_err("query > 64")
            .code,
        ErrorCode::InputTooLong
    );
    assert_eq!(
        core.search(&SearchRequest {
            query: "sword".to_owned(),
            language: None,
            mode: SearchMode::Auto,
            limit: 101,
            typos: true,
            attested_only: false,
        })
        .expect_err("limit > 100")
        .code,
        ErrorCode::InputTooLong
    );
    assert_eq!(
        core.search(&SearchRequest::new("   "))
            .expect_err("empty query")
            .code,
        ErrorCode::InvalidInput
    );
    assert_eq!(
        core.analyse(&AnalyseRequest {
            form: "a".repeat(49),
            language: None,
        })
        .expect_err("form > 48")
        .code,
        ErrorCode::InputTooLong
    );
    assert_eq!(
        core.write(&WriteRequest {
            text_or_id: "a".repeat(257),
            slot: None,
            pairing: None,
            separator: None,
            direction: None,
            max_alternatives: 0,
            trace: false,
            bindrunes: false,
        })
        .expect_err("write > 256 chars")
        .code,
        ErrorCode::InputTooLong
    );
    assert_eq!(
        core.write(&WriteRequest {
            text_or_id: vec!["a"; 33].join(" "),
            slot: None,
            pairing: None,
            separator: None,
            direction: None,
            max_alternatives: 0,
            trace: false,
            bindrunes: false,
        })
        .expect_err("write > 32 words")
        .code,
        ErrorCode::InputTooLong
    );
    assert_eq!(
        core.write(&WriteRequest {
            text_or_id: "hundaz".to_owned(),
            slot: None,
            pairing: None,
            separator: None,
            direction: None,
            max_alternatives: 17,
            trace: false,
            bindrunes: false,
        })
        .expect_err("write > 16 alternatives")
        .code,
        ErrorCode::InputTooLong
    );
    assert_eq!(
        core.read(&ReadRequest {
            runes: "ᚠ".repeat(65),
            pairing: None,
            max_candidates: 20,
        })
        .expect_err("read > 64 runes/word")
        .code,
        ErrorCode::InputTooLong
    );
    assert_eq!(
        core.read(&ReadRequest {
            runes: vec!["ᚠ"; 17].join(" "),
            pairing: None,
            max_candidates: 20,
        })
        .expect_err("read > 16 words")
        .code,
        ErrorCode::InputTooLong
    );
    assert_eq!(
        core.read(&ReadRequest {
            runes: "ᚠ".to_owned(),
            pairing: None,
            max_candidates: 51,
        })
        .expect_err("read > 50 candidates")
        .code,
        ErrorCode::InputTooLong
    );

    // Engine error mappings.
    // Note: Morphology `lemma_class_mismatch` and `missing_stems` are unreachable via `Core`
    // in v0.1 because `Core::paradigm` reads stored pack forms rather than calling `Morphology::generate`.
    // MS3 error codes (`signature`, `manifest`, `incompatible`) arrive with `check_manifest`/`install_pack`.
    assert_eq!(
        core.search(&SearchRequest {
            query: "sword".to_owned(),
            language: Some("got".to_owned()),
            mode: SearchMode::Auto,
            limit: 10,
            typos: true,
            attested_only: false,
        })
        .expect_err("unknown language")
        .code,
        ErrorCode::UnknownLanguage
    );
    assert_eq!(
        core.write(&WriteRequest {
            text_or_id: "hundaz".to_owned(),
            slot: None,
            pairing: Some("no.such.pairing".to_owned()),
            separator: None,
            direction: None,
            max_alternatives: 0,
            trace: false,
            bindrunes: false,
        })
        .expect_err("unknown pairing")
        .code,
        ErrorCode::UnknownPairing
    );
    assert_eq!(
        core.transliterate(&TranslitRequest {
            text: "ᚠ".to_owned(),
            script: Some("no-such-script".to_owned()),
            reverse: false,
        })
        .expect_err("unknown script")
        .code,
        ErrorCode::UnknownScript
    );
    let unmapped = core
        .write(&WriteRequest {
            text_or_id: "q".to_owned(),
            slot: None,
            pairing: None,
            separator: None,
            direction: None,
            max_alternatives: 0,
            trace: false,
            bindrunes: false,
        })
        .expect_err("unmapped input");
    assert_eq!(unmapped.code, ErrorCode::UnmappedInput);
    assert!(unmapped.details.span.is_some());

    let unknown_ch = core
        .read(&ReadRequest {
            runes: "abc".to_owned(),
            pairing: None,
            max_candidates: 10,
        })
        .expect_err("unknown char");
    assert_eq!(unknown_ch.code, ErrorCode::UnknownCharacter);
    assert!(unknown_ch.details.span.is_some());

    // MS2 / MS3 stubs.
    assert_eq!(
        core.attestations("gem-pro/swerda-1").expect_err("MS2").code,
        ErrorCode::NotAvailable
    );
    assert_eq!(
        core.build_name(&NameRequest::new("a", "b"))
            .expect_err("format 2.0 pack lacks NAME_ELEMENTS")
            .code,
        ErrorCode::NotAvailable
    );
    assert_eq!(
        core.name_elements(None)
            .expect_err("format 2.0 pack lacks NAME_ELEMENTS")
            .code,
        ErrorCode::NotAvailable
    );
    assert_eq!(
        core.check_manifest(b"{}", b"sig").expect_err("MS3").code,
        ErrorCode::NotAvailable
    );
    assert_eq!(
        core.install_pack(
            &UpdatePlan {
                data_version: "1".into()
            },
            b""
        )
        .expect_err("MS3")
        .code,
        ErrorCode::NotAvailable
    );

    // Canonical deterministic JSON output with explicit nulls.
    let res1 = core
        .analyse(&AnalyseRequest {
            form: "swerdamaz".to_owned(),
            language: None,
        })
        .expect("analyse");
    let res2 = core
        .clone()
        .analyse(&AnalyseRequest {
            form: "swerdamaz".to_owned(),
            language: None,
        })
        .expect("analyse clone");
    let json1 = serde_json::to_string(&res1).expect("serialize");
    let json2 = serde_json::to_string(&res2).expect("serialize");
    assert_eq!(json1, json2);
    assert!(json1.contains("\"checked_against\":null"));
    assert!(json1.contains("\"kind\":\"reconstructed\""));
    assert!(json1.contains("\"source\":\"pack\""));

    let err_json = serde_json::to_string(&unmapped).expect("serialize error");
    assert!(err_json.contains("\"code\":\"unmapped_input\""));
    assert!(err_json.contains("\"pack_code\":null"));
}
