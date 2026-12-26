//! Old Frisian (`ofs`) in the SDK and CLI: German meanings, further spellings, readable source
//! names, and the convention label on runes. The fixture pack holds two words.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Output;
use std::sync::Arc;

use serde_json::Value;
use wurda::{Core, EntryRequest, EntryResponse};
use wurda_lexicon::{EntryExtrasSection, EntrySpellings, Pos, ReviewStatus};
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, GlossInput, OptionalSections, PackInput, PackMetaInput, PackWriter,
    ReviewInput, SenseInput, SourceInput,
};

use self::common::{TempDir, parse_json, run_cli};

fn review() -> ReviewInput {
    ReviewInput {
        status: ReviewStatus::Imported,
        by: None,
        date: None,
    }
}

fn richthofen(page: &str) -> SourceInput {
    SourceInput::Work {
        work: "richthofen-1840".to_owned(),
        locator: format!("p. {page}"),
    }
}

fn entry(id: &str, lemma: &str, page: &str, meanings: &[(&str, &str)]) -> EntryInput {
    EntryInput {
        id: id.to_owned(),
        lang: "ofs".to_owned(),
        lemma: lemma.to_owned(),
        pos: Pos::Noun,
        affix: None,
        gender: None,
        class: None,
        stems: None,
        overrides: vec![],
        senses: meanings
            .iter()
            .enumerate()
            .map(|(i, (lang, text))| SenseInput {
                id: format!("s{}", i + 1),
                glosses: vec![GlossInput {
                    lang: (*lang).to_owned(),
                    text: (*text).to_owned(),
                    source: richthofen(page),
                    review: review(),
                }],
                tags: vec![],
            })
            .collect(),
        name: None,
        wiktionary_forms: vec![],
        rune_keys: vec![],
        sources: vec![richthofen(page)],
        review: review(),
        forms: vec![],
        etymology: EtymologyInput::default(),
    }
}

fn pack() -> Vec<u8> {
    let input = PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.26-1".to_owned(),
            languages: vec!["ofs".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Old Frisian fixture".to_owned(),
            builder_version: "0.5.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![
            entry(
                "ofs/kening-1",
                "kening",
                "870",
                &[("de", "könig"), ("en", "king")],
            ),
            entry("ofs/swerd-1", "swerd", "1059", &[("de", "schwert")]),
        ],
        redirects: vec![],
    };
    let extras = EntryExtrasSection {
        spellings: vec![EntrySpellings {
            entry_idx: 1,
            spellings: vec!["swird".to_owned()],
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

fn cli_output(args: &[&str]) -> Output {
    let dir = TempDir::new("old-frisian");
    let path = dir.path().join("ofs.wpk");
    fs::write(&path, pack()).expect("write fixture");
    let mut all = vec![
        "--pack",
        path.to_str().expect("utf-8 path"),
        "--lang",
        "ofs",
    ];
    all.extend(args);
    let out = run_cli(&all, &[]);
    assert!(out.status.success(), "{args:?}: {out:?}");
    out
}

fn cli(args: &[&str]) -> String {
    String::from_utf8(cli_output(args).stdout).expect("utf-8 output")
}

#[test]
fn entry_shows_german_meanings_spellings_and_the_dictionary_name() {
    let text = cli(&["entry", "swerd"]);
    for part in [
        "German: schwert",
        "Also spelled: swird",
        "Richthofen (1840), p. 1059",
        "ᛋᚹᛖᚱᛞ",
    ] {
        assert!(text.contains(part), "missing {part:?} in:\n{text}");
    }
    assert!(!text.contains("richthofen-1840"), "{text}");
}

#[test]
fn search_prefers_english_and_labels_german() {
    // A search for the headword previews the English meaning, although German is listed first.
    let kening = cli(&["search", "kening"]);
    assert!(kening.contains("king"), "{kening}");
    assert!(!kening.contains("German:"), "{kening}");
    // A search by a German meaning previews the meaning that matched.
    let konig = cli(&["search", "könig"]);
    assert!(konig.contains("German: könig"), "{konig}");
    // A further spelling finds the word, whose only meaning is German.
    let swerd = cli(&["search", "swird"]);
    assert!(swerd.contains("ofs/swerd-1"), "{swerd}");
    assert!(swerd.contains("German: schwert"), "{swerd}");
}

#[test]
fn json_entry_lists_spellings_and_follows_the_schema() {
    let value = parse_json(&cli_output(&["--json", "entry", "swerd"]));
    let raw = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json"),
    )
    .expect("read schema");
    let schema: Value = serde_json::from_str(&raw).expect("parse schema");
    let validator = jsonschema::draft202012::new(&schema).expect("compile schema");
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(value.to_string().contains(r#""other_spellings":["swird"]"#));
}

#[test]
fn sdk_entry_carries_spellings_only_where_there_are_any() {
    let core = Core::open_builtin(vec![Arc::from(pack())], true).expect("open pack");
    let get = |id: &str| match core.entry(&EntryRequest {
        id_or_lemma: id.to_owned(),
        language: Some("ofs".to_owned()),
        with_runes: false,
    }) {
        Ok(EntryResponse::Found(entry)) => entry.other_spellings.clone(),
        other => panic!("unexpected answer: {other:?}"),
    };
    assert_eq!(get("ofs/swerd-1"), ["swird"]);
    assert!(get("ofs/kening-1").is_empty());
}

#[test]
fn runes_are_marked_as_a_convention() {
    let text = cli(&["write", "kening"]);
    assert!(text.contains("ᚳᛖᚾᛁᛝ"), "{text}");
    assert!(text.contains("a convention"), "{text}");
}

#[test]
fn compare_works_without_verse_rules() {
    // There are no verse rules for Old Frisian, so the comparison has no stave and no rime.
    let text = cli(&["compare", "kening", "swerd"]);
    assert!(text.contains("German: schwert"), "{text}");
    assert!(text.contains("ᛋᚹᛖᚱᛞ"), "{text}");
}
