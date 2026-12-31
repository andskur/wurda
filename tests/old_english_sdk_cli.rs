//! Integration tests for Old English (`ang`) in the SDK and the CLI, on a small pack.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::sync::Arc;

use wurda::{
    AlliterateRequest, AnalyseRequest, Core, CoreConfig, EntryRequest, EntryResponse, MetreRequest,
    MetreVerdict, ReadRequest, SearchRequest, WriteRequest,
};
use wurda_lexicon::{
    COMPOUND_LAST_PART_MARKER, EntryExtrasSection, EntrySpellings, FormOrigin, Gender, Pos,
    ReviewStatus,
};
use wurda_lexicon_builder::pack_writer::OptionalSections;
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, FactInput, FormInput, GlossInput, PackInput, PackMetaInput,
    PackWriter, ReviewInput, SenseInput, SourceInput,
};

use self::common::{TempDir, run_cli};

struct Word<'a> {
    id: &'a str,
    lemma: &'a str,
    pos: Pos,
    gender: Option<Gender>,
    class: Option<&'a str>,
    gloss: &'a str,
    locator: &'a str,
    forms: &'a [(&'a str, &'a str)],
}

fn entry(word: &Word<'_>) -> EntryInput {
    let review = ReviewInput {
        status: ReviewStatus::Imported,
        by: None,
        date: None,
    };
    let source = SourceInput::Work {
        work: "clark-hall-1916".to_owned(),
        locator: word.locator.to_owned(),
    };
    EntryInput {
        id: word.id.to_owned(),
        lang: "ang".to_owned(),
        lemma: word.lemma.to_owned(),
        pos: word.pos,
        affix: None,
        gender: word.gender.map(|value| FactInput {
            value,
            source: source.clone(),
            review: review.clone(),
        }),
        class: word.class.map(|c| FactInput {
            value: c.to_owned(),
            source: source.clone(),
            review: review.clone(),
        }),
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![GlossInput {
                lang: "en".to_owned(),
                text: word.gloss.to_owned(),
                source: source.clone(),
                review: review.clone(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: vec![],
        sources: vec![source],
        review: review.clone(),
        forms: word
            .forms
            .iter()
            .map(|(slot, form)| FormInput {
                slot: (*slot).to_owned(),
                form: (*form).to_owned(),
                origin: FormOrigin::Wiktionary,
                rune_keys: vec![],
            })
            .collect(),
        etymology: EtymologyInput::default(),
    }
}

fn pack() -> Vec<u8> {
    let compound = format!("1916 ({COMPOUND_LAST_PART_MARKER}ang/bacan-1)");
    let words = [
        Word {
            id: "ang/abacan-1",
            lemma: "ābacan",
            pos: Pos::Verb,
            gender: None,
            class: Some("verb.st.6"),
            gloss: "to bake",
            locator: &compound,
            forms: &[],
        },
        Word {
            id: "ang/bacan-1",
            lemma: "bacan",
            pos: Pos::Verb,
            gender: None,
            class: Some("verb.st.6"),
            gloss: "to bake",
            locator: "1916",
            forms: &[
                ("VerbForm=Inf", "bacan"),
                ("Case=Dat|VerbForm=Inf", "bacenne"),
                (
                    "Mood=Ind|Number=Sing|Person=3|Tense=Pres|VerbForm=Fin|Voice=Act",
                    "bæcþ",
                ),
                (
                    "Mood=Ind|Number=Plur|Tense=Pres|VerbForm=Fin|Voice=Act",
                    "bacaþ",
                ),
                (
                    "Mood=Sub|Number=Sing|Tense=Pres|VerbForm=Fin|Voice=Act",
                    "bace",
                ),
                ("Tense=Past|VerbForm=Part", "bacen"),
                ("Tense=Past|VerbForm=Part", "ġebacen"),
            ],
        },
        Word {
            id: "ang/burhwita-1",
            lemma: "burhwita",
            pos: Pos::Noun,
            gender: Some(Gender::Masc),
            class: Some("noun.n.m"),
            gloss: "town councillor",
            locator: "1916",
            forms: &[],
        },
        Word {
            id: "ang/thegn-1",
            lemma: "þeġn",
            pos: Pos::Noun,
            gender: Some(Gender::Masc),
            class: Some("noun.a.m"),
            gloss: "servant",
            locator: "1916",
            forms: &[
                ("Case=Nom|Number=Sing", "þeġn"),
                ("Case=Nom|Number=Plur", "þeġnas"),
            ],
        },
        Word {
            id: "ang/wylf-1",
            lemma: "wylf",
            pos: Pos::Noun,
            gender: Some(Gender::Fem),
            class: None,
            gloss: "she-wolf",
            locator: "1916",
            forms: &[],
        },
    ];
    let input = PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.25-1".to_owned(),
            languages: vec!["ang".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Old English fixture".to_owned(),
            builder_version: "0.3.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: words.iter().map(entry).collect(),
        redirects: vec![],
    };
    let extras = EntryExtrasSection {
        spellings: vec![EntrySpellings {
            entry_idx: 4,
            spellings: vec!["ᚹᚣᛚᛁᚠ".to_owned()],
            forms: vec![],
        }],
        text: None,
    };
    PackWriter::write_with_sections(
        &input,
        OptionalSections {
            entry_extras: Some(&extras),
            ..OptionalSections::default()
        },
    )
    .expect("write pack")
}

fn core() -> Core {
    Core::open(CoreConfig {
        packs: vec![Arc::from(pack())],
        ..CoreConfig::default()
    })
    .expect("open")
}

fn found_ids(core: &Core, query: &str) -> Vec<String> {
    let request = SearchRequest {
        language: Some("ang".to_owned()),
        ..SearchRequest::new(query)
    };
    let hits = core.search(&request).expect("search").hits;
    hits.into_iter().map(|h| h.entry_id).collect()
}

fn analysed(core: &Core, form: &str) -> Vec<(Option<String>, String)> {
    let request = AnalyseRequest {
        form: form.to_owned(),
        language: Some("ang".to_owned()),
    };
    let hits = core.analyse(&request).expect("analyse").analyses;
    hits.into_iter().map(|h| (h.entry_id, h.slot)).collect()
}

#[test]
fn eth_and_wynn_find_words_written_with_thorn_and_w() {
    let core = core();
    assert_eq!(found_ids(&core, "þegn")[0], "ang/thegn-1");
    assert_eq!(found_ids(&core, "ðegn")[0], "ang/thegn-1");
    assert_eq!(found_ids(&core, "ðeġnas")[0], "ang/thegn-1");
    assert_eq!(found_ids(&core, "ƿylf")[0], "ang/wylf-1");
    assert_eq!(
        analysed(&core, "ðegnas"),
        [(
            Some("ang/thegn-1".to_owned()),
            "Case=Nom|Number=Plur".to_owned()
        )]
    );
    let request = EntryRequest {
        id_or_lemma: "ðegn".to_owned(),
        language: Some("ang".to_owned()),
        with_runes: true,
    };
    let EntryResponse::Found(detail) = core.entry(&request).expect("entry") else {
        panic!("one entry");
    };
    assert_eq!(detail.id, "ang/thegn-1");
    assert_eq!(detail.runes.expect("runes").text, "ᚦᛖᚷᚾ");
}

#[test]
fn a_word_is_found_by_its_rune_spelling() {
    let core = core();
    assert_eq!(found_ids(&core, "ᚹᚣᛚᛁᚠ"), ["ang/wylf-1"]);
    let request = EntryRequest {
        id_or_lemma: "wylf".to_owned(),
        language: Some("ang".to_owned()),
        with_runes: false,
    };
    let EntryResponse::Found(detail) = core.entry(&request).expect("entry") else {
        panic!("one entry");
    };
    assert_eq!(detail.other_spellings, ["ᚹᚣᛚᛁᚠ"]);
}

#[test]
fn forms_without_a_stored_table_are_found() {
    let core = core();
    // The table of the last part, without a second prefix.
    assert_eq!(
        analysed(&core, "ābacen"),
        [(
            Some("ang/abacan-1".to_owned()),
            "Tense=Past|VerbForm=Part".to_owned()
        )]
    );
    assert!(found_ids(&core, "ābæcþ").contains(&"ang/abacan-1".to_owned()));
    // The table of the class, with every slot that has the form.
    let slots = analysed(&core, "burhwitan");
    assert!(slots.len() > 3, "{slots:?}");
    assert!(
        slots
            .iter()
            .all(|(id, _)| id.as_deref() == Some("ang/burhwita-1"))
    );
}

#[test]
fn writes_and_reads_the_futhorc() {
    let core = core();
    let write = |text: &str| {
        let request = WriteRequest {
            text_or_id: text.to_owned(),
            pairing: Some("ang.futhorc".to_owned()),
            separator: None,
            direction: None,
            max_alternatives: 0,
            trace: false,
            slot: None,
            bindrunes: false,
        };
        core.write(&request).expect("write").text
    };
    assert_eq!(write("cyning"), "ᚳᚣᚾᛁᛝ");
    assert_eq!(write("þing"), "ᚦᛁᛝ");
    assert_eq!(write("ðing"), "ᚦᛁᛝ");
    let read = core
        .read(&ReadRequest {
            runes: "ᛒᚢᚱᚻᚹᛁᛏᚪᚾ".to_owned(),
            pairing: Some("ang.futhorc".to_owned()),
            max_candidates: 0,
        })
        .expect("read");
    assert_eq!(read.transliteration, "burhwitan");
    let first = &read.words[0].candidates[0];
    assert_eq!(first.entry_id.as_deref(), Some("ang/burhwita-1"));
}

#[test]
fn verb_tables_show_cells_without_a_person_in_their_own_rows() {
    let dir = TempDir::new("old-english-cli");
    let path = dir.path().join("ang.wpk");
    fs::write(&path, pack()).expect("write pack");
    let path = path.to_str().expect("path");
    let out = run_cli(&["--pack", path, "forms", "ang/bacan-1"], &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        concat!(
            "*bacan, verb, strong class 6 (ang/bacan-1)\n",
            "\n",
            "Infinitive bacan   Past participle bacen, ġebacen   Inflected infinitive bacenne\n",
            "\n",
            "Present active\n",
            "          Indicative  Subjunctive  Imperative\n",
            "3rd sg    bæcþ        \u{2013}            \u{2013}\n",
            "singular  \u{2013}           bace         \u{2013}\n",
            "plural    bacaþ       \u{2013}            \u{2013}\n",
        )
    );
}

#[test]
fn the_stave_falls_after_an_unstressed_prefix() {
    let core = core();
    let request = AlliterateRequest {
        language: Some("ang".to_owned()),
        ..AlliterateRequest::new("bēam")
    };
    let hits = core.alliterate(&request).expect("alliterate").hits;
    let ids: Vec<&str> = hits.iter().map(|h| h.entry_id.as_str()).collect();
    assert!(ids.contains(&"ang/abacan-1"), "{ids:?}");
    assert!(!ids.contains(&"ang/thegn-1"));

    let metre = |text: &str| {
        let request = MetreRequest {
            language: Some("ang".to_owned()),
            metre: Some("germanic_long_line".to_owned()),
            text: Some(text.to_owned()),
            ..MetreRequest::default()
        };
        core.metre(&request).expect("metre")
    };
    // The dictionary knows ābacan as ā- and bacan, so b carries the stave.
    let res = metre("hlāf ābacan / beorn ond þeġn");
    assert_eq!(res.metres[0].verdict, MetreVerdict::Fits, "{res:?}");
    let res = metre("hlāf ābacan / eorl ond þeġn");
    assert_eq!(res.metres[0].verdict, MetreVerdict::DoesNotFit);
    assert!(
        res.suggestions
            .iter()
            .all(|s| s.command.ends_with(" --lang ang")),
        "{:?}",
        res.suggestions
    );
}
