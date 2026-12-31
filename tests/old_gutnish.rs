//! Words of a companion pack (Old Gutnish) beside Old Norse, in the SDK and the CLI.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;
use wurda::inscriptions::{
    InscriptionsCounts, InscriptionsPack, InscriptionsPackMeta, InscriptionsPackPayload,
    InscriptionsSourceMeta, PackedDating, PackedFindPlace, PackedInscription, PackedLine,
    PackedLinkSource, PackedObject, PackedSection, PackedToken, PackedTokenLink,
};
use wurda::{
    AnalyseRequest, Core, CoreConfig, EntryDetail, EntryRequest, EntryResponse, ErrorCode,
    LabelKind, SearchMode, SearchRequest, WriteRequest,
};
use wurda_lexicon::{
    EntryMetaRecord, EntryMetaSection, FormOrigin, Gender, Pos, ReviewStatus, sha256_hex,
};
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, FactInput, FormInput, GlossInput, PackInput, PackMetaInput,
    PackWriter, ReviewInput, SenseInput, SourceInput, WordListRequest, build_word_list_pack,
};

use self::common::{TempDir, run_cli};

const WORDS: &str = r#"{"id":"gmq-ogt/oyra-1","lemma":"oyra","pos":"NOUN","gender":"n","page":61,"senses":[{"en":"ear","sv":"öra"}],"forms":[{"form":"oyra","text":"A","slot":{"Case":"Nom","Number":"Sing"},"at":["26:11","26:9"]},{"form":"oyra","text":"A","slot":{"Case":"Dat","Number":"Sing"},"at":["26:7"]}],"related":{"term":"eyra","gloss":"ear","targets":["non/eyra-1"],"why":"ey as oy"}}
{"id":"gmq-ogt/lamb-1","lemma":"lamb","pos":"NOUN","gender":"n","page":47,"senses":[{"en":"sheep","sv":"får"}],"forms":[{"form":"lamb","text":"A","slot":{"Case":"Acc","Number":"Plur"},"at":["54:1"]},{"form":"lambum","text":"S","slot":{"Case":"Dat","Number":"Plur"},"at":["61:3"],"note":"a remark"}],"related":{"term":"lamb","gloss":"lamb","targets":["non/lamb-1"],"why":"the same sounds"}}
{"id":"gmq-ogt/kexi-1","lemma":"kexi","pos":"NOUN","gender":"n","page":43,"senses":[{"en":"boathook","sv":"båtshake"}],"forms":[{"form":"kexi","text":"A","slot":{"Case":"Acc","Number":"Sing"},"at":["56:2"]}]}
{"id":"gmq-ogt/bo-lamb-1","lemma":"bo lamb","pos":"NOUN","gender":"n","page":12,"senses":[{"en":"tame sheep"}],"places_under":["gmq-ogt/lamb-1"]}
"#;

const WORKS: &str = "works:
  pipping-1905:
    author: Hugo Pipping
    title: Guta lag och Guta saga
    year: 1905
    publisher: Copenhagen
    kind: dictionary
    url: https://archive.org/details/gutalagochgutas00pippgoog
";

fn old_norse_entry(id: &str, lemma: &str, gloss: &str) -> EntryInput {
    let source = SourceInput::Wiktionary {
        page: lemma.to_owned(),
        url: format!("https://en.wiktionary.org/wiki/{lemma}"),
        dump_date: "2026-10-01".to_owned(),
    };
    let review = ReviewInput {
        status: ReviewStatus::Imported,
        by: None,
        date: None,
    };
    EntryInput {
        id: id.to_owned(),
        lang: "non".to_owned(),
        lemma: lemma.to_owned(),
        pos: Pos::Noun,
        affix: None,
        gender: Some(FactInput {
            value: Gender::Neut,
            source: source.clone(),
            review: review.clone(),
        }),
        class: None,
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![GlossInput {
                lang: "en".to_owned(),
                text: gloss.to_owned(),
                source: source.clone(),
                review: review.clone(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: vec![],
        sources: vec![source],
        review,
        forms: vec![FormInput {
            slot: "Case=Nom|Definite=Ind|Number=Sing".to_owned(),
            form: lemma.to_owned(),
            origin: FormOrigin::Wiktionary,
            rune_keys: vec![],
        }],
        etymology: EtymologyInput::default(),
    }
}

fn old_norse_pack() -> Vec<u8> {
    let entries = vec![
        old_norse_entry("non/bok-1", "bók", "book"),
        old_norse_entry("non/eyra-1", "eyra", "ear"),
        old_norse_entry("non/lamb-1", "lamb", "lamb"),
    ];
    let meta = EntryMetaSection {
        records: (0..entries.len() as u32)
            .map(|entry_idx| EntryMetaRecord {
                entry_idx,
                dictionary_attested: true,
                no_table_reason: None,
                reconstructed_senses: vec![],
            })
            .collect(),
    };
    PackWriter::write_extended(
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
            entries,
            redirects: vec![],
        },
        None,
        Some(&meta),
        None,
    )
    .expect("write Old Norse fixture")
}

/// Writes both packs into `dir` and returns their bytes, Old Norse first.
fn write_packs(dir: &Path) -> (Vec<u8>, Vec<u8>) {
    let non = old_norse_pack();
    fs::write(dir.join("non.wpk"), &non).expect("write non");
    fs::write(dir.join("words.jsonl"), WORDS).expect("write words");
    fs::write(dir.join("works.yaml"), WORKS).expect("write works");
    let config = format!(
        r#"
language = "gmq-ogt"
related_language = "non"
language_name = "Old Gutnish"
place_label = "On Gotland"
inscription_prefixes = ["G "]
words = "words.jsonl"
words_sha256 = "{}"
work = "pipping-1905"
licence = "CC BY-SA 4.0"
attribution = "Old Gutnish fixture"
min_sdk = "0.1.0"

[[texts]]
code = "A"
id = "guta-lag"
name = "Guta lag"
description = "The law"

[[texts]]
code = "S"
id = "guta-saga"
name = "Guta saga"
description = "The saga"

[[sources]]
id = "pipping-1905"
name = "Pipping's edition"
licence = "Public Domain (text)"
url = "https://archive.org/details/gutalagochgutas00pippgoog"
attribution = "Hugo Pipping"

[runes]
pairing = "non.younger-futhark.long-branch"
without_rule = ["oy"]
spelling = []
"#,
        sha256_hex(WORDS.as_bytes())
    );
    fs::write(dir.join("word-list.toml"), config).expect("write configuration");
    let out = build_word_list_pack(&WordListRequest {
        config_path: &dir.join("word-list.toml"),
        works_path: &dir.join("works.yaml"),
        related_pack: &dir.join("non.wpk"),
        data_version: "2026.12.25-1",
        output_dir: &dir.join("out"),
        download_base_url: None,
        max_pack_bytes: 5_000_000,
    })
    .expect("build Old Gutnish fixture");
    let ogt = fs::read(&out.pack_path).expect("read Old Gutnish fixture");
    fs::write(dir.join("ogt.wpk"), &ogt).expect("write ogt");
    (non, ogt)
}

fn open_both(name: &str) -> (Core, Core, TempDir) {
    let tmp = TempDir::new(name);
    let (non, ogt) = write_packs(tmp.path());
    let both = Core::open_builtin(vec![Arc::from(non.clone()), Arc::from(ogt)], true)
        .expect("open both packs");
    let alone = Core::open_builtin(vec![Arc::from(non)], true).expect("open Old Norse alone");
    (both, alone, tmp)
}

/// An inscription of one word, linked to `non/eyra-1`.
fn inscription(signum: &str, period: &str, word: &str) -> PackedInscription {
    let end = u32::try_from(word.len()).expect("short word");
    PackedInscription {
        id: signum.to_lowercase().replace(' ', "-"),
        corpus: "viking-age".to_owned(),
        corpus_label: "Fixture".to_owned(),
        region_label: None,
        signum: signum.to_owned(),
        rundata_signum: signum.to_owned(),
        source_id: Some(signum.to_owned()),
        source_url: None,
        title_en: None,
        title_de: None,
        certainty_note: None,
        rune_variant: vec![],
        rune_types_raw: None,
        other_signa: vec![],
        object: PackedObject {
            object_type: Some("runsten".to_owned()),
            object_type_en: Some("runestone".to_owned()),
            material_type: None,
            material_type_en: None,
            material: None,
            material_en: None,
            find_place: PackedFindPlace {
                place: None,
                parish: None,
                district: None,
                municipality: None,
                country: Some("SE".to_owned()),
                coordinates: None,
                unknown_provenance: false,
            },
            current_location: None,
            lost: false,
        },
        dating: PackedDating {
            text: period.to_owned(),
            period: period.to_owned(),
            year_from: None,
            year_to: None,
        },
        transliteration: word.to_owned(),
        sections: vec![PackedSection {
            label: String::new(),
            variant_group: None,
            period: period.to_owned(),
            lines: vec![PackedLine {
                index: 0,
                text: word.to_owned(),
                cleaned: None,
                runes: None,
                runes_basis: None,
                runes_reason: None,
                damage: vec![],
            }],
        }],
        readings: vec![],
        tokens: vec![PackedToken {
            index: 0,
            section: String::new(),
            raw: word.to_owned(),
            span_start: 0,
            span_end: end,
            normalised: Some(word.to_owned()),
            rune_key: None,
            fvn: Some("eyra".to_owned()),
            is_name: false,
            links: vec![PackedTokenLink {
                entry: "non/eyra-1".to_owned(),
                kind: "direct".to_owned(),
                basis: "translated_word_list".to_owned(),
                matched_form: "eyra".to_owned(),
                by: None,
                date: None,
                sources: vec![PackedLinkSource::Rundata {
                    database: "Rundata 3.1".to_owned(),
                    file: "FVN".to_owned(),
                    signum: signum.to_owned(),
                }],
            }],
        }],
    }
}

/// Two stones from Gotland, one of them medieval, and one from the mainland.
fn inscriptions_pack() -> Vec<u8> {
    encode_inscriptions(vec![
        inscription("G 1", "medieval", "oyra"),
        inscription("G 2", "viking", "aura"),
        inscription("U 3", "viking", "aura"),
    ])
}

fn encode_inscriptions(inscriptions: Vec<PackedInscription>) -> Vec<u8> {
    encode_corpus("viking-age", inscriptions)
}

fn encode_corpus(corpus: &str, mut inscriptions: Vec<PackedInscription>) -> Vec<u8> {
    for inscription in &mut inscriptions {
        inscription.corpus = corpus.to_owned();
    }
    let count = u32::try_from(inscriptions.len()).expect("few inscriptions");
    InscriptionsPack::encode_zstd(&InscriptionsPackPayload {
        meta: InscriptionsPackMeta {
            corpus_id: corpus.to_owned(),
            corpus_label: "Fixture".to_owned(),
            data_version: "2026.12.25-1".to_owned(),
            builder_version: "0.7.0".to_owned(),
            alphabet_rule_pack: "1.0.0".to_owned(),
            lexicon_version: "2026.12.25-1".to_owned(),
            source: InscriptionsSourceMeta {
                database: "Fixture".to_owned(),
                version: "Rundata 3.1".to_owned(),
                archive: "srd2014.zip".to_owned(),
                sha256: "0".repeat(64),
                downloaded: "2026-12-25".to_owned(),
                url: "https://example.org".to_owned(),
                licence: "ODbL-1.0 AND DbCL-1.0".to_owned(),
                attribution: "Fixture credit line".to_owned(),
            },
            counts: InscriptionsCounts {
                inscriptions: count,
                tokens: count,
                accepted_direct: count,
                accepted_compound: 0,
                attested_entries: 1,
            },
        },
        inscriptions,
    })
    .expect("encode inscriptions")
}

fn found(core: &Core, id_or_lemma: &str) -> EntryDetail {
    match core
        .entry(&EntryRequest {
            id_or_lemma: id_or_lemma.to_owned(),
            language: Some("non".to_owned()),
            with_runes: true,
        })
        .unwrap_or_else(|e| panic!("{id_or_lemma}: {e}"))
    {
        EntryResponse::Found(detail) => *detail,
        EntryResponse::Ambiguous(list) => panic!("{id_or_lemma} is ambiguous: {list:?}"),
    }
}

fn search(core: &Core, query: &str) -> Vec<(String, String)> {
    core.search(&SearchRequest {
        query: query.to_owned(),
        language: Some("non".to_owned()),
        mode: SearchMode::Auto,
        limit: 10,
        typos: false,
        attested_only: false,
    })
    .expect("search")
    .hits
    .into_iter()
    .map(|h| (h.entry_id, h.language))
    .collect()
}

#[test]
fn an_old_norse_entry_lists_its_gutnish_word() {
    let (both, alone, _tmp) = open_both("ogt-entry");
    let eyra = found(&both, "eyra");
    assert_eq!(eyra.id, "non/eyra-1");
    let [place] = eyra.regional.as_slice() else {
        panic!("one place expected: {:?}", eyra.regional);
    };
    assert_eq!(place.place_label, "On Gotland");
    assert_eq!(place.language_name, "Old Gutnish");
    let word = &place.words[0];
    assert_eq!(word.entry.id, "gmq-ogt/oyra-1");
    assert_eq!(word.reason.as_deref(), Some("ey as oy"));
    assert_eq!(word.evidence.forms[0].places, ["26:11", "26:9"]);
    assert!(word.runes.is_none(), "oy has no sourced rune rule");
    assert!(eyra.cross_links.is_empty(), "listed once, as regional");

    // The meaning is that of the Gutnish word, never that of its Old Norse relative.
    let lamb = found(&both, "lamb");
    assert_eq!(lamb.id, "non/lamb-1", "the Old Norse headword comes first");
    let word = &lamb.regional[0].words[0];
    assert_eq!(word.senses[0].glosses[0].text, "sheep");
    let runes = word.runes.as_ref().expect("lamb can be written");
    assert_eq!(runes.text, "ᛚᛅᛘᛒ");
    assert_eq!(runes.label.kind, LabelKind::Reconstructed);

    // No Gutnish source, no line; and nothing changes when the pack is not loaded.
    assert!(found(&both, "bók").regional.is_empty());
    let mut without = found(&both, "lamb");
    without.regional.clear();
    assert_eq!(without, found(&alone, "lamb"));
}

#[test]
fn a_gutnish_word_has_its_own_entry() {
    let (both, alone, _tmp) = open_both("ogt-own-entry");
    let kexi = found(&both, "kexi");
    assert_eq!(kexi.language, "gmq-ogt");
    assert_eq!(kexi.label.kind, LabelKind::Attested);
    assert_eq!(kexi.label.dictionary_sources, ["Pipping (1905-1907)"]);
    let evidence = kexi.text_evidence.expect("text evidence");
    assert_eq!(evidence.texts[0].name, "Guta lag");
    assert_eq!(evidence.texts.len(), 1, "only texts with a form are listed");
    assert_eq!(evidence.forms[0].places, ["56:2"]);

    let compound = found(&both, "bo lamb").text_evidence.expect("evidence");
    assert!(compound.forms.is_empty());
    assert_eq!(compound.places_under[0].entry_id, "gmq-ogt/lamb-1");

    let paradigm = both.paradigm("gmq-ogt/lamb-1").expect("forms");
    assert_eq!(paradigm.rows.len(), 2);
    assert!(
        paradigm
            .rows
            .iter()
            .flat_map(|r| &r.forms)
            .all(|f| f.label.kind == LabelKind::Attested)
    );
    assert!(paradigm.text_evidence.is_some());

    let err = alone
        .entry(&EntryRequest {
            id_or_lemma: "kexi".to_owned(),
            language: Some("non".to_owned()),
            with_runes: false,
        })
        .expect_err("not an Old Norse word");
    assert_eq!(err.code, ErrorCode::NotFound);
}

#[test]
fn search_and_analyse_cover_gutnish_after_old_norse() {
    let (both, alone, _tmp) = open_both("ogt-search");
    let pair = |id: &str, lang: &str| (id.to_owned(), lang.to_owned());
    assert_eq!(
        search(&both, "lamb")[..2],
        [pair("non/lamb-1", "non"), pair("gmq-ogt/lamb-1", "gmq-ogt")]
    );
    assert_eq!(search(&both, "oyra")[0], pair("gmq-ogt/oyra-1", "gmq-ogt"));
    assert_eq!(
        search(&both, "lambum")[0],
        pair("gmq-ogt/lamb-1", "gmq-ogt")
    );
    assert_eq!(
        search(&both, "boathook"),
        [pair("gmq-ogt/kexi-1", "gmq-ogt")]
    );
    assert!(search(&alone, "boathook").is_empty());

    // A Swedish word of the edition finds the entry, which is shown with its English meaning.
    let hits = both
        .search(&SearchRequest {
            query: "båtshake".to_owned(),
            language: Some("non".to_owned()),
            mode: SearchMode::Auto,
            limit: 10,
            typos: false,
            attested_only: false,
        })
        .expect("search")
        .hits;
    assert_eq!(hits[0].entry_id, "gmq-ogt/kexi-1");
    assert_eq!(hits[0].gloss_preview, "boathook");

    let analyses = both
        .analyse(&AnalyseRequest {
            form: "lamb".to_owned(),
            language: Some("non".to_owned()),
        })
        .expect("analyse")
        .analyses;
    let ids: Vec<_> = analyses
        .iter()
        .filter_map(|a| a.entry_id.as_deref())
        .collect();
    assert_eq!(ids, ["non/lamb-1", "gmq-ogt/lamb-1"]);

    // A form that stands in the texts gets no guessed Old Norse words beside it.
    let analyses = both
        .analyse(&AnalyseRequest {
            form: "oyra".to_owned(),
            language: Some("non".to_owned()),
        })
        .expect("analyse")
        .analyses;
    assert!(
        analyses
            .iter()
            .all(|a| a.entry_id.as_deref() == Some("gmq-ogt/oyra-1"))
    );
}

#[test]
fn runes_follow_the_old_norse_rules_or_are_refused() {
    let (both, _alone, _tmp) = open_both("ogt-write");
    let request = |id: &str, slot: Option<&str>| WriteRequest {
        text_or_id: id.to_owned(),
        slot: slot.map(str::to_owned),
        pairing: None,
        separator: None,
        direction: None,
        max_alternatives: 0,
        trace: false,
        bindrunes: false,
    };
    let lamb = both
        .write(&request("gmq-ogt/lamb-1", None))
        .expect("write lamb");
    assert_eq!(lamb.pairing.id, "non.younger-futhark.long-branch");
    assert_eq!(lamb.variants.len(), 4);
    for bad in [
        request("gmq-ogt/oyra-1", None),
        request("gmq-ogt/lamb-1", Some("Case=Acc|Number=Plur")),
    ] {
        assert_eq!(
            both.write(&bad).expect_err("no rune rule").code,
            ErrorCode::InvalidInput
        );
    }
}

#[test]
fn the_cli_shows_the_gotland_line_and_valid_json() {
    let tmp = TempDir::new("ogt-cli");
    write_packs(tmp.path());
    let non = tmp.path().join("non.wpk");
    let ogt = tmp.path().join("ogt.wpk");
    let packs = [
        "--pack",
        non.to_str().expect("utf8"),
        "--pack",
        ogt.to_str().expect("utf8"),
        "--lang",
        "non",
    ];
    let run = |extra: &[&str]| {
        let args: Vec<&str> = packs.iter().chain(extra).copied().collect();
        let out = run_cli(&args, &[]);
        assert!(out.status.success(), "{extra:?} failed");
        String::from_utf8(out.stdout).expect("utf8 output")
    };

    let eyra = run(&["entry", "eyra"]);
    assert!(eyra.contains("On Gotland (Old Gutnish):"), "{eyra}");
    assert!(
        eyra.contains("    Guta lag: oyra  26:7, 26:9, 26:11"),
        "places are in order: {eyra}"
    );
    assert!(!run(&["entry", "bók"]).contains("Gotland"));
    assert!(run(&["forms", "lamb"]).starts_with("lamb, noun"));
    let forms = run(&["forms", "gmq-ogt/lamb-1"]);
    assert!(
        forms.contains("  lambum, dative plural: 61:3 (a remark)"),
        "{forms}"
    );
    assert!(run(&["search", "boathook"]).contains("attested (Old Gutnish)"));
    assert!(run(&["analyse", "oyra"]).contains("from the pack (Old Gutnish)"));

    let schema: Value = serde_json::from_str(
        &fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json"),
        )
        .expect("read schema"),
    )
    .expect("parse schema");
    let validator = jsonschema::draft202012::new(&schema).expect("compile schema");
    for extra in [
        ["--json", "entry", "eyra"],
        ["--json", "entry", "kexi"],
        ["--json", "entry", "bo lamb"],
        ["--json", "forms", "gmq-ogt/lamb-1"],
        ["--json", "search", "oyra"],
        ["--json", "analyse", "lambum"],
    ] {
        let value: Value = serde_json::from_str(&run(&extra)).expect("JSON");
        let errors: Vec<String> = validator
            .iter_errors(&value)
            .map(|e| format!("{e} at {}", e.instance_path()))
            .collect();
        assert!(errors.is_empty(), "{extra:?}: {}", errors.join("; "));
    }
}

#[test]
fn carved_words_from_gotland_stand_with_the_gutnish_word() {
    let tmp = TempDir::new("ogt-carved");
    let (non, ogt) = write_packs(tmp.path());
    let core = Core::open(
        CoreConfig::new(vec![Arc::from(non), Arc::from(ogt)])
            .with_inscriptions_packs(vec![Arc::from(inscriptions_pack())]),
    )
    .expect("open with inscriptions");
    let signa = |carved: &wurda::CarvedOnSummary| {
        assert_eq!(carved.count, 2, "only Gotland counts");
        assert_eq!(carved.computed_spelling, None);
        carved
            .carved_spellings
            .iter()
            .map(|s| (s.spelling.clone(), s.count))
            .collect::<Vec<_>>()
    };
    let expected = vec![("aura".to_owned(), 1), ("oyra".to_owned(), 1)];

    let eyra = found(&core, "eyra");
    assert_eq!(
        eyra.carved_on.as_ref().expect("carved").count,
        3,
        "the Old Norse word keeps every inscription"
    );
    let gotland = eyra.regional[0]
        .carved_on
        .as_ref()
        .expect("Gotland carvings");
    assert_eq!(signa(gotland), expected);

    let oyra = found(&core, "gmq-ogt/oyra-1");
    assert_eq!(signa(oyra.carved_on.as_ref().expect("carved")), expected);
    assert!(found(&core, "kexi").carved_on.is_none());

    // Asking for the inscriptions of the Gutnish word gives the same ones.
    let id = oyra.id.as_str();
    let detail = core.attests_full(id, None).expect("inscriptions of oyra");
    assert_eq!(detail.total_inscriptions, Some(2));
    let spellings: Vec<_> = detail
        .carved_spellings
        .iter()
        .map(|s| (s.spelling.clone(), s.count))
        .collect();
    assert_eq!(spellings, expected);
    let plain = core.attestations(id).expect("attestations of oyra");
    assert_eq!(plain.len(), 2);
}

/// Opens the Old Norse and Gutnish packs with one inscription of `corpus`.
fn open_with_carving(tag: &str, corpus: &str, carving: PackedInscription) -> Core {
    let tmp = TempDir::new(tag);
    let (non, ogt) = write_packs(tmp.path());
    Core::open(
        CoreConfig::new(vec![Arc::from(non), Arc::from(ogt)])
            .with_inscriptions_packs(vec![Arc::from(encode_corpus(corpus, vec![carving]))]),
    )
    .expect("open with inscriptions")
}

#[test]
fn medieval_inscriptions_are_drawn_in_the_runes_of_the_region() {
    let core = open_with_carving(
        "ogt-medieval",
        "gotland-medieval",
        inscription("G 1", "medieval", "systir"),
    );
    let drawn = core.inscription("G 1").expect("G 1");
    assert_eq!(drawn.runes.as_deref(), Some("ᛋᚤᛋᛏᛁᚱ"));
    let note = drawn.runes_note.expect("a note");
    assert!(note.contains("in medieval runes"), "{note}");

    let core = open_with_carving(
        "ogt-unread",
        "gotland-medieval",
        inscription("G 1", "medieval", "---"),
    );
    let unread = core.inscription("G 1").expect("G 1");
    assert_eq!((unread.runes, unread.runes_note), (None, None));
}

#[test]
fn medieval_runes_do_not_attest_a_viking_age_spelling() {
    let runes_label = |corpus: &str, word: &str| {
        let mut carving = inscription("G 1", "viking", word);
        carving.tokens[0].normalised = Some(word.to_owned());
        let core = open_with_carving("ogt-attest", corpus, carving);
        found(&core, "eyra").runes.expect("runes").label.kind
    };
    assert_eq!(runes_label("viking-age", "aura"), LabelKind::Attested);
    for corpus in ["gotland-medieval", "medieval"] {
        assert_eq!(runes_label(corpus, "aura"), LabelKind::Reconstructed);
    }
    assert_eq!(
        runes_label("viking-age", "auRa"),
        LabelKind::Reconstructed,
        "R is another rune than r"
    );
}

#[test]
fn a_gutnish_word_has_the_medieval_runes_of_gotland_and_its_stones_attest_it() {
    let write = |corpus: &str, signum: &str, pairing: &str| {
        let mut carving = inscription(signum, "viking", "lamb");
        carving.tokens[0].normalised = Some("lamb".to_owned());
        carving.tokens[0].links[0].entry = "non/lamb-1".to_owned();
        open_with_carving("ogt-local", corpus, carving)
            .write(&WriteRequest {
                text_or_id: "gmq-ogt/lamb-1".to_owned(),
                slot: None,
                pairing: Some(pairing.to_owned()),
                separator: None,
                direction: None,
                max_alternatives: 4,
                trace: true,
                bindrunes: false,
            })
            .expect("write lamb")
    };
    let (older, medieval) = ("non.younger-futhark.long-branch", "non.medieval-runes");
    let kind = |corpus, signum, pairing| write(corpus, signum, pairing).label.kind;
    assert_eq!(
        kind("viking-age", "G 2", older),
        LabelKind::Attested,
        "a stone from Gotland"
    );
    assert_eq!(
        kind("viking-age", "U 3", older),
        LabelKind::Reconstructed,
        "a stone from elsewhere"
    );
    assert_eq!(
        kind("viking-age", "G 2", medieval),
        LabelKind::Reconstructed
    );
    assert_eq!(
        kind("gotland-medieval", "G 1", medieval),
        LabelKind::Attested
    );

    let written = write("gotland-medieval", "G 1", medieval);
    assert_eq!(written.text, "ᛚᛆᛘᛒ");
    assert!(written.basis.text.contains("Old Gutnish"));
}
