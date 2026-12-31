//! Gothic (`got`) in the SDK and the CLI, on the small fixture pack of `tests/fixture/got`.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde_json::Value;
use wurda::{
    AnalyseRequest, Core, CrossLinkDirection, EntryDetail, EntryRequest, EntryResponse, LabelKind,
    ParadigmForm, ReadRequest, SearchMode, SearchRequest, TextFit, WriteRequest,
};
use wurda_lexicon::Pos;
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, GlossInput, PackInput, PackMetaInput, PackWriter, SenseInput,
};

use self::common::{TempDir, parse_json, reviewed, run_cli, wiktionary_source};

/// A Proto-Germanic pack with one word.
fn build_wulfaz() -> Vec<u8> {
    let source = wiktionary_source("Reconstruction:Proto-Germanic/wulfaz");
    PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Proto-Germanic fixture".to_owned(),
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
            gender: None,
            class: None,
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "wolf".to_owned(),
                    source: source.clone(),
                    review: reviewed(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![source],
            review: reviewed(),
            forms: vec![],
            etymology: EtymologyInput::default(),
        }],
        redirects: vec![],
    })
    .expect("write pack")
}

/// Builds the Gothic fixture pack and links it to `pgmc`.
fn build_gothic(dir: &Path, pgmc: &Path) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture/got");
    let [config, extract, text] = ["config/build.toml", "got-subset.jsonl.gz", "verses.xml"]
        .map(|name| source.join(name).to_str().unwrap().to_owned());
    let mut args = vec!["--json", "--lang", "got", "build", "lexicon", "--preview"];
    args.extend(["--config", &config, "--extract", &extract, "--text", &text]);
    args.extend(["--cross-pack", pgmc.to_str().unwrap()]);
    args.extend(["--out", dir.to_str().unwrap()]);
    args.extend([
        "--data-version",
        "2026.12.25-1",
        "--build-date",
        "2026-12-25",
    ]);
    let built = run_cli(&args, &[]);
    assert!(built.status.success(), "{built:?}");
    PathBuf::from(parse_json(&built)["result"]["pack_path"].as_str().unwrap())
}

struct Packs {
    _dir: TempDir,
    got: PathBuf,
    core: Core,
}

fn packs() -> &'static Packs {
    static PACKS: OnceLock<Packs> = OnceLock::new();
    PACKS.get_or_init(|| {
        let dir = TempDir::new("gothic");
        let pgmc = dir.path().join("gem-pro.wpk");
        fs::write(&pgmc, build_wulfaz()).unwrap();
        let got = build_gothic(&dir.path().join("got"), &pgmc);
        let core = Core::open_builtin(
            vec![
                Arc::from(fs::read(&pgmc).unwrap()),
                Arc::from(fs::read(&got).unwrap()),
            ],
            true,
        )
        .expect("load packs");
        Packs {
            _dir: dir,
            got,
            core,
        }
    })
}

fn search(query: &str) -> Vec<String> {
    packs()
        .core
        .search(&SearchRequest {
            query: query.to_owned(),
            language: Some("got".to_owned()),
            mode: SearchMode::Auto,
            limit: 10,
            typos: false,
            attested_only: false,
        })
        .expect("search")
        .hits
        .into_iter()
        .map(|hit| hit.lemma)
        .collect()
}

fn entry(id: &str) -> EntryDetail {
    let found = packs().core.entry(&EntryRequest {
        id_or_lemma: id.to_owned(),
        language: None,
        with_runes: true,
    });
    match found.expect(id) {
        EntryResponse::Found(detail) => *detail,
        other => panic!("{id}: {other:?}"),
    }
}

fn form(id: &str, slot: &str, text: &str) -> ParadigmForm {
    let table = packs().core.paradigm(id).expect(id);
    table
        .rows
        .iter()
        .find(|row| row.slot == slot)
        .and_then(|row| row.forms.iter().find(|f| f.form == text))
        .unwrap_or_else(|| panic!("{id} {slot} {text}: {:?}", table.rows))
        .clone()
}

fn cli(args: &[&str]) -> String {
    let mut all = vec!["--pack", packs().got.to_str().unwrap()];
    all.extend(args);
    let out = run_cli(&all, &[]);
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn search_takes_gothic_letters_and_every_latin_spelling() {
    for query in ["wulfs", "Wulfs", "𐍅𐌿𐌻𐍆𐍃", "wolf"] {
        assert_eq!(search(query), ["wulfs"], "{query}");
    }
    for query in ["ƕas", "hwas", "𐍈𐌰𐍃"] {
        assert_eq!(search(query)[0], "ƕas", "{query}");
    }
    for query in ["mēkeis", "mekeis", "𐌼𐌴𐌺𐌴𐌹𐍃"] {
        assert_eq!(search(query)[0], "mēkeis", "{query}");
    }
    assert_eq!(search("qithan")[0], "qiþan");
    let mut swords = search("sword");
    swords.sort();
    assert_eq!(swords, ["hairus", "mēkeis"]);
    // A form without a place in the table, and a pronoun that has no headword page.
    assert_eq!(search("qiþandans")[0], "qiþan");
    assert_eq!(search("sik")[0], "sik");
}

#[test]
fn a_form_in_the_bible_is_attested_with_its_verse() {
    let accusative = form("got/hairus-1", "Case=Acc|Number=Sing", "hairu");
    let found = accusative.in_text.expect("verse");
    assert_eq!(accusative.label.kind, LabelKind::Attested);
    assert_eq!(found.text, "Gothic Bible");
    assert_eq!(found.verses, ["Matthew 10:34"]);
    assert_eq!(found.fit, TextFit::Exact);

    // One spelling for two cells.
    for slot in ["Case=Dat|Number=Sing", "Case=Voc|Number=Sing"] {
        let shared = form("got/hairus-1", slot, "hairau");
        assert_eq!(shared.label.kind, LabelKind::Attested);
        let found = shared.in_text.expect("verse");
        assert_eq!(found.verses, ["Romans 13:4"]);
        assert_eq!(found.fit, TextFit::SeveralCells);
    }

    // giba is "I give" and "gift", so the verse attests neither.
    let give = form(
        "got/giban-1",
        "Mood=Ind|Number=Sing|Person=1|Tense=Pres|VerbForm=Fin|Voice=Act",
        "giba",
    );
    assert_eq!(give.label.kind, LabelKind::Reconstructed);
    assert_eq!(give.in_text.expect("verse").fit, TextFit::SeveralWords);

    let missing = form("got/hairus-1", "Case=Gen|Number=Plur", "hairiwē");
    assert_eq!(missing.label.kind, LabelKind::Reconstructed);
    assert_eq!(missing.in_text, None);

    let table = packs().core.paradigm("got/hairus-1").unwrap();
    let text = table.text.expect("text");
    assert!(text.edition.contains("Streitberg"), "{text:?}");
}

#[test]
fn entries_show_both_scripts_and_link_both_ways() {
    let sword = entry("got/hairus-1");
    let written = sword.runes.expect("letters");
    assert_eq!(written.text, "𐌷𐌰𐌹𐍂𐌿𐍃");
    assert_eq!(written.label.kind, LabelKind::Attested);
    let variants: Vec<_> = written
        .variants
        .iter()
        .map(|v| (v.pairing_id.as_str(), v.text.as_str()))
        .collect();
    assert_eq!(
        variants,
        [("got.gothic", "𐌷𐌰𐌹𐍂𐌿𐍃"), ("got.elder-futhark", "ᚺᚨᛁᚱᚢᛊ")]
    );
    assert_eq!(sword.in_text.expect("verse").verses, ["Luke 2:35"]);
    let links = |id: &str, target: &str, direction| {
        entry(id)
            .cross_links
            .iter()
            .any(|link| link.entry_id == target && link.direction == direction)
    };
    assert!(links(
        "got/wulfs-1",
        "gem-pro/wulfaz-1",
        CrossLinkDirection::Outgoing
    ));
    assert!(links(
        "gem-pro/wulfaz-1",
        "got/wulfs-1",
        CrossLinkDirection::Incoming
    ));
    // Wiktionary marks this headword as reconstructed.
    assert_eq!(entry("got/marhs-1").label.kind, LabelKind::Reconstructed);
}

#[test]
fn typed_letter_pairs_follow_the_dictionary() {
    let write = |text: &str| {
        packs()
            .core
            .write(&WriteRequest {
                slot: None,
                text_or_id: text.to_owned(),
                pairing: Some("got.gothic".to_owned()),
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
                bindrunes: false,
            })
            .expect(text)
            .text
    };
    assert_eq!(write("hwas"), "𐍈𐌰𐍃");
    assert_eq!(write("thata"), "𐌸𐌰𐍄𐌰");
    assert_eq!(write("athaban"), "𐌰𐍄𐌷𐌰𐌱𐌰𐌽");
}

#[test]
fn reading_and_analysing_take_both_scripts() {
    let core = &packs().core;
    for runes in ["𐌷𐌰𐌹𐍂𐌿", "ᚺᚨᛁᚱᚢ"] {
        let pairing = core.pairing_for_text("got", runes);
        let read = core
            .read(&ReadRequest {
                runes: runes.to_owned(),
                pairing,
                max_candidates: 0,
            })
            .expect(runes);
        let best = &read.words[0].candidates[0];
        assert_eq!(best.entry_id.as_deref(), Some("got/hairus-1"));
        assert_eq!(best.label.kind, LabelKind::Attested);
    }
    let analysed = core
        .analyse(&AnalyseRequest {
            form: "𐌷𐌰𐌹𐍂𐌰𐌿".to_owned(),
            language: Some("got".to_owned()),
        })
        .unwrap();
    assert_eq!(analysed.form, "hairau");
    assert_eq!(analysed.analyses.len(), 2);
    assert!(analysed.analyses.iter().all(|a| a.in_text.is_some()));
}

#[test]
fn old_norse_text_keeps_the_default_script() {
    // Short-twig runes share letters with medieval runes, so the letters do not name the script.
    let core = &packs().core;
    for runes in ["ᚿᛆᛌ", "ᛋᛏᛅᛁᚾ", "ᛋᛐᛂᛁᚿ"] {
        assert_eq!(
            core.pairing_for_text("non", runes).as_deref(),
            Some("non.younger-futhark.long-branch"),
            "{runes}"
        );
    }
}

#[test]
fn cli_shows_verses_and_matches_the_schema() {
    let written = cli(&["--lang", "got", "write", "got/hairus-1"]);
    assert!(
        written.contains("ᚺᚨᛁᚱᚢᛊ   hairus  a convention of Wurda\n"),
        "{written}"
    );
    let entry = cli(&["--lang", "got", "entry", "hairus"]);
    assert!(
        entry.contains("Gothic alphabet: 𐌷𐌰𐌹𐍂𐌿𐍃 (hairus)  attested\n"),
        "{entry}"
    );
    assert!(
        entry.contains("Elder Futhark: ᚺᚨᛁᚱᚢᛊ (hairus)  a convention of Wurda\n"),
        "{entry}"
    );
    assert!(
        entry.contains("In the Gothic Bible: hairus Luke 2:35\n"),
        "{entry}"
    );
    let forms = cli(&["--lang", "got", "forms", "hairus"]);
    assert!(
        forms.contains("\nIn the Gothic Bible (W. Streitberg"),
        "{forms}"
    );
    assert!(
        forms.contains("  hairu    Matthew 10:34   attested\n"),
        "{forms}"
    );
    assert!(
        forms.contains("  hairau   Romans 13:4     attested; fits several places in the table\n"),
        "{forms}"
    );
    let verb = cli(&["--lang", "got", "forms", "giban"]);
    assert!(verb.contains("Present passive\n"), "{verb}");
    assert!(verb.contains("Other forms: "), "{verb}");
    assert!(cli(&["--lang", "got", "analyse", "hairu"]).contains("Gothic Bible Matthew 10:34\n"));
    let compared = cli(&["--lang", "got", "compare", "wulfs", "dags"]);
    assert!(compared.contains("wulfs"), "{compared}");

    let schema: Value = serde_json::from_str(
        &fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    for args in [
        &["search", "sword"][..],
        &["entry", "hairus"],
        &["forms", "giban"],
        &["analyse", "hairau"],
        &["write", "hwas"],
        &["write", "got/wulfs-1"],
        &["read", "𐍅𐌿𐌻𐍆𐍃"],
        &["read", "ᚹᚢᛚᚠᛊ"],
        &["translit", "𐍅𐌿𐌻𐍆𐍃"],
        &["compare", "wulfs", "dags"],
        &["scripts"],
    ] {
        let mut all = vec!["--json", "--lang", "got"];
        all.extend(args);
        let json: Value = serde_json::from_str(&cli(&all)).unwrap();
        let errors: Vec<String> = validator
            .iter_errors(&json)
            .map(|e| format!("{e} at {}", e.instance_path()))
            .collect();
        assert!(errors.is_empty(), "{args:?}: {errors:?}");
    }
}

#[test]
fn verse_and_name_commands_say_that_gothic_is_not_supported() {
    for args in [
        &["alliterate", "dags"][..],
        &["rhyme", "dags"],
        &["metre", "dags dags"],
        &["name", "dags", "wulfs"],
    ] {
        let mut all = vec!["--pack", packs().got.to_str().unwrap(), "--lang", "got"];
        all.extend(args);
        let out = run_cli(&all, &[]);
        assert!(!out.status.success());
        let message = String::from_utf8(out.stderr).unwrap();
        assert!(
            message.contains("available") && message.contains("got"),
            "{args:?}: {message}"
        );
    }
}
