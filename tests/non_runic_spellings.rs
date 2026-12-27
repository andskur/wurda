use std::collections::BTreeMap;
use std::process::Command;
use std::sync::Arc;

use wurda::{
    Core, EntryRequest, EntryResponse, EntryResponseWithContext, SearchMode, SearchRequest,
    SourceInfo,
};
use wurda_lexicon::{PackSource, Pos, RedirectRecord, RedirectTarget, ReviewStatus};
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, GlossInput, PackInput, PackMetaInput, PackWriter, ReviewInput,
    RunicSpellingInput, SenseInput, SourceInput,
};

fn wik_src(page: &str) -> SourceInput {
    SourceInput::Wiktionary {
        page: page.to_owned(),
        url: format!("https://en.wiktionary.org/wiki/{page}"),
        dump_date: "2026-10-01".to_owned(),
    }
}

fn entry_input(id: &str, lang: &str, lemma: &str, gloss: &str) -> EntryInput {
    let src = wik_src(lemma);
    let rev = ReviewInput {
        status: ReviewStatus::Imported,
        by: None,
        date: None,
    };
    EntryInput {
        id: id.to_owned(),
        lang: lang.to_owned(),
        lemma: lemma.to_owned(),
        pos: Pos::Noun,
        affix: None,
        gender: None,
        class: None,
        stems: None,
        overrides: Vec::new(),
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![GlossInput {
                lang: "en".to_owned(),
                text: gloss.to_owned(),
                source: src.clone(),
                review: rev.clone(),
            }],
            tags: Vec::new(),
        }],
        name: None,
        wiktionary_forms: Vec::new(),
        rune_keys: Vec::new(),
        sources: vec![src],
        review: rev,
        forms: Vec::new(),
        etymology: EtymologyInput::default(),
    }
}

fn pack_meta(lang: &str) -> PackMetaInput {
    PackMetaInput {
        data_version: "2026.12.25-test".to_owned(),
        languages: vec![lang.to_owned()],
        sources: vec![PackSource {
            id: "wikt".to_owned(),
            name: "English Wiktionary".to_owned(),
            licence: "CC BY-SA 4.0".to_owned(),
            url: "https://en.wiktionary.org/".to_owned(),
            attribution: "Wiktionary".to_owned(),
        }],
        licence: "CC BY-SA 4.0".to_owned(),
        attribution: "Wiktionary".to_owned(),
        builder_version: "0.3.0".to_owned(),
        alphabet_rule_pack: None,
        morphology_table_pack: None,
        orthography_majors: BTreeMap::new(),
    }
}

#[test]
fn non_runic_spellings_surface_in_sdk_search_redirects_and_cli() {
    let non_bytes = PackWriter::write_extended_with_runic(
        &PackInput {
            meta: pack_meta("non"),
            entries: vec![entry_input("non/steinn-1", "non", "steinn", "a stone")],
            redirects: vec![RedirectRecord {
                old_id: "non/entry-27".to_owned(),
                target: RedirectTarget::Redirect("non/steinn-1".to_owned()),
            }],
        },
        None,
        None,
        None,
        &[RunicSpellingInput {
            entry_id: "non/steinn-1".to_owned(),
            runes: "ᛋᛏᛅᛁᚾ".to_owned(),
            source: wik_src("ᛋᛏᛅᛁᚾ"),
        }],
    )
    .expect("write non pack");

    let pgmc_bytes = PackWriter::write(&PackInput {
        meta: pack_meta("gem-pro"),
        entries: vec![entry_input(
            "gem-pro/stainaz-1",
            "gem-pro",
            "*stainaz",
            "stone",
        )],
        redirects: Vec::new(),
    })
    .expect("write pgmc pack");

    let core = Core::open_builtin(
        vec![
            Arc::from(pgmc_bytes.as_slice()),
            Arc::from(non_bytes.as_slice()),
        ],
        false,
    )
    .expect("open core");

    // 1. Direct lookup populates runic_spellings with Wiktionary source.
    let EntryResponse::Found(steinn) = core
        .entry(&EntryRequest {
            id_or_lemma: "non/steinn-1".to_owned(),
            language: None,
            with_runes: false,
        })
        .expect("entry steinn")
    else {
        panic!("expected Found(non/steinn-1)");
    };
    assert_eq!(steinn.runic_spellings.len(), 1);
    assert_eq!(steinn.runic_spellings[0].runes, "ᛋᛏᛅᛁᚾ");
    match &steinn.runic_spellings[0].source {
        SourceInfo::Wiktionary { page, url, .. } => {
            assert_eq!(page, "ᛋᛏᛅᛁᚾ");
            assert!(url.starts_with("https://en.wiktionary.org/"));
        }
        other => panic!("expected Wiktionary source, got {other:?}"),
    }

    // 2. entry_full forwards runic_spellings.
    let EntryResponseWithContext::Found(steinn_full) = core
        .entry_full(&EntryRequest {
            id_or_lemma: "non/steinn-1".to_owned(),
            language: None,
            with_runes: false,
        })
        .expect("entry_full steinn")
    else {
        panic!("expected Found(non/steinn-1) in entry_full");
    };
    assert_eq!(steinn_full.runic_spellings, steinn.runic_spellings);

    // 3. Old folded ID transparently redirects to non/steinn-1.
    let EntryResponse::Found(redirected) = core
        .entry(&EntryRequest {
            id_or_lemma: "non/entry-27".to_owned(),
            language: None,
            with_runes: false,
        })
        .expect("entry non/entry-27")
    else {
        panic!("expected Found via redirect for non/entry-27");
    };
    assert_eq!(redirected.id, "non/steinn-1");
    assert_eq!(redirected.runic_spellings.len(), 1);

    // 4. Searching for runes finds non/steinn-1.
    let hits = core
        .search(&SearchRequest {
            query: "ᛋᛏᛅᛁᚾ".to_owned(),
            language: Some("non".to_owned()),
            mode: SearchMode::Auto,
            limit: 10,
            typos: false,
            attested_only: false,
        })
        .expect("search runes");
    assert!(hits.hits.iter().any(|h| h.entry_id == "non/steinn-1"));

    // 5. Proto-Germanic entries omit runic_spellings in JSON (additive).
    let EntryResponse::Found(stainaz) = core
        .entry(&EntryRequest {
            id_or_lemma: "gem-pro/stainaz-1".to_owned(),
            language: None,
            with_runes: false,
        })
        .expect("entry stainaz")
    else {
        panic!("expected Found(gem-pro/stainaz-1)");
    };
    assert!(stainaz.runic_spellings.is_empty());
    let json = serde_json::to_value(&*stainaz).expect("serialize stainaz");
    assert!(json.get("runic_spellings").is_none());

    // 6. CLI human output shows "Runic spellings in Wiktionary" with source, and JSON validates.
    let tmp = std::env::temp_dir().join(format!("wurda-runic-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    let non_path = tmp.join("non.wpk");
    let pgmc_path = tmp.join("pgmc.wpk");
    std::fs::write(&non_path, &non_bytes).expect("write non file");
    std::fs::write(&pgmc_path, &pgmc_bytes).expect("write pgmc file");

    let bin = env!("CARGO_BIN_EXE_wurda");
    let human = Command::new(bin)
        .args([
            "--pack",
            pgmc_path.to_str().unwrap(),
            "--pack",
            non_path.to_str().unwrap(),
            "entry",
            "non/steinn-1",
        ])
        .output()
        .expect("run cli human");
    assert!(
        human.status.success(),
        "cli stderr: {}",
        String::from_utf8_lossy(&human.stderr)
    );
    let stdout = String::from_utf8_lossy(&human.stdout);
    assert!(
        stdout.contains("Runic spellings in Wiktionary: ᛋᛏᛅᛁᚾ"),
        "unexpected cli output:\n{stdout}"
    );
    assert!(
        stdout.contains("Wiktionary"),
        "missing source in cli output:\n{stdout}"
    );

    let json_out = Command::new(bin)
        .args([
            "--json",
            "--pack",
            pgmc_path.to_str().unwrap(),
            "--pack",
            non_path.to_str().unwrap(),
            "entry",
            "non/steinn-1",
        ])
        .output()
        .expect("run cli json");
    assert!(json_out.status.success());
    let env_val: serde_json::Value = serde_json::from_slice(&json_out.stdout).expect("parse json");
    assert_eq!(env_val["ok"], true);
    assert_eq!(
        env_val["result"]["found"]["runic_spellings"][0]["runes"],
        "ᛋᛏᛅᛁᚾ"
    );

    let schema_text = include_str!("../schemas/cli/envelope.schema.json");
    let schema: serde_json::Value = serde_json::from_str(schema_text).expect("parse schema");
    let validator = jsonschema::validator_for(&schema).expect("compile schema");
    assert!(
        validator.is_valid(&env_val),
        "schema validation failed: {:?}",
        validator.iter_errors(&env_val).collect::<Vec<_>>()
    );

    let _ = std::fs::remove_dir_all(&tmp);
}
