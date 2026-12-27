//! Integration tests for `rune`, `poem`, `kennings`, `data install` (`WURDARL\0`),
//! `build rune-lore` validation, and `bindings::call` schema conformance.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use serde_json::Value;
use wurda::bindings;
use wurda::rune_lore::{
    IndexedKenning, IndexedMeaning, IndexedPoem, IndexedStanza, RuneLoreIndex, RuneLoreMeta,
    RuneLorePack, encode_rune_lore_index,
};
use wurda::{Core, CoreConfig, ErrorCode, KenningsRequest, PoemRequest, RuneRequest};

fn wurda_bin() -> &'static str {
    env!("CARGO_BIN_EXE_wurda")
}

struct TmpDir(PathBuf);

impl TmpDir {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "wurda-rl-test-{prefix}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).expect("create tmp dir");
        Self(dir)
    }
}

impl Drop for TmpDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn synthetic_rune_lore_pack(version: &str) -> Vec<u8> {
    let idx = RuneLoreIndex {
        meta: RuneLoreMeta {
            data_version: version.to_owned(),
            licence: "CC BY-SA 4.0 except Swedish EN © Nordic Animism".to_owned(),
            attribution: "Test rune-lore attribution".to_owned(),
            poems: 2,
            kennings: 2,
            meanings: 2,
            works: 1,
        },
        works: vec![(
            "test-work".to_owned(),
            serde_json::json!({
                "id": "test-work",
                "title": "Test Edition",
                "author": "Test Author",
                "year": "2026",
                "publication": "Test Press",
                "url": null,
                "licence": "CC BY-SA 4.0",
                "opened": true,
                "notes": null
            })
            .to_string(),
        )],
        poems: vec![
            IndexedPoem {
                id: "abecedarium-nordmannicum".to_owned(),
                script_id: "younger-futhark.long-branch".to_owned(),
                summary_json: serde_json::json!({
                    "id": "abecedarium-nordmannicum",
                    "name": "Abecedarium Nordmannicum",
                    "native_name": null,
                    "language": "Hybrid",
                    "date": "9th century",
                    "script_id": "younger-futhark.long-branch",
                    "stanza_count": 1
                })
                .to_string(),
                full_json: serde_json::json!({
                    "id": "abecedarium-nordmannicum",
                    "name": "Abecedarium Nordmannicum",
                    "native_name": null,
                    "language": "Hybrid",
                    "language_code": null,
                    "date": "9th century",
                    "place": "St Gall",
                    "script_id": "younger-futhark.long-branch",
                    "script_choice_note": null,
                    "manuscripts": [],
                    "edition": {
                        "work_id": "test-work",
                        "locator": "p. 1",
                        "url": null,
                        "licence": "Public domain",
                        "notes": null
                    },
                    "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}],
                    "notes": null,
                    "stanzas": [{
                        "id": "abecedarium.1",
                        "order": 1,
                        "runes": [{"letter_id": "yf-lb.fe", "rune_in_source": "ᚠ", "rune_name_in_source": "Feu", "unmapped_reason": null, "note": null}],
                        "edition_text": "Feu forman,",
                        "edition_label": "test",
                        "edition_verbatim_punctuation": false,
                        "normalised_text": null,
                        "normalised_basis": null,
                        "translations": {
                            "en": {
                                "text": "Wealth comes first,",
                                "note_translation": null,
                                "status": "unreviewed_wurda_translation",
                                "uncertain": false,
                                "credit": null,
                                "rights": null,
                                "source_url": null,
                                "archive_url": null,
                                "open_licence": true,
                                "reviewed_by": null,
                                "reviewed_date": null,
                                "note": null,
                                "wurda_notes": null
                            }
                        },
                        "uncertain": false,
                        "notes": null,
                        "manuscript_basis": null,
                        "stanza_notes": [],
                        "variants": [],
                        "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}]
                    }]
                })
                .to_string(),
                work_ids: vec!["test-work".to_owned()],
                stanzas: vec![IndexedStanza {
                    letter_ids: vec!["yf-lb.fe".to_owned()],
                    work_ids: vec!["test-work".to_owned()],
                    match_json: serde_json::json!({
                        "poem_id": "abecedarium-nordmannicum",
                        "poem_name": "Abecedarium Nordmannicum",
                        "script_id": "younger-futhark.long-branch",
                        "stanza": {
                            "id": "abecedarium.1",
                            "order": 1,
                            "runes": [{"letter_id": "yf-lb.fe", "rune_in_source": "ᚠ", "rune_name_in_source": "Feu", "unmapped_reason": null, "note": null}],
                            "edition_text": "Feu forman,",
                            "edition_label": "test",
                            "edition_verbatim_punctuation": false,
                            "normalised_text": null,
                            "normalised_basis": null,
                            "translations": {
                                "en": {
                                    "text": "Wealth comes first,",
                                    "note_translation": null,
                                    "status": "unreviewed_wurda_translation",
                                    "uncertain": false,
                                    "credit": null,
                                    "rights": null,
                                    "source_url": null,
                                    "archive_url": null,
                                    "open_licence": true,
                                    "reviewed_by": null,
                                    "reviewed_date": null,
                                    "note": null,
                                    "wurda_notes": null
                                }
                            },
                            "uncertain": false,
                            "notes": null,
                            "manuscript_basis": null,
                            "stanza_notes": [],
                            "variants": [],
                            "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}]
                        }
                    })
                    .to_string(),
                }],
            },
            IndexedPoem {
                id: "swedish".to_owned(),
                script_id: "medieval-runes".to_owned(),
                summary_json: serde_json::json!({
                    "id": "swedish",
                    "name": "Swedish Rune Poem",
                    "native_name": null,
                    "language": "Early Modern Swedish",
                    "date": "1600",
                    "script_id": "medieval-runes",
                    "stanza_count": 1
                })
                .to_string(),
                full_json: serde_json::json!({
                    "id": "swedish",
                    "name": "Swedish Rune Poem",
                    "native_name": null,
                    "language": "Early Modern Swedish",
                    "language_code": null,
                    "date": "1600",
                    "place": "Sweden",
                    "script_id": "medieval-runes",
                    "script_choice_note": null,
                    "manuscripts": [],
                    "edition": {
                        "work_id": "test-work",
                        "locator": "p. 1",
                        "url": null,
                        "licence": "Public domain",
                        "notes": null
                    },
                    "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}],
                    "notes": null,
                    "stanzas": [{
                        "id": "swedish.1",
                        "order": 1,
                        "runes": [{"letter_id": "med.fe", "rune_in_source": "ᚠ", "rune_name_in_source": "Fä", "unmapped_reason": null, "note": null}],
                        "edition_text": "Fugle frände roo",
                        "edition_label": "test",
                        "edition_verbatim_punctuation": false,
                        "normalised_text": "Fä frände ro",
                        "normalised_basis": null,
                        "translations": {
                            "en": {
                                "text": "Fä kinsmens peace.",
                                "note_translation": null,
                                "status": "third_party_permission",
                                "uncertain": false,
                                "credit": "Nordic Animism",
                                "rights": "© Nordic Animism. Used with permission.",
                                "source_url": "https://nordicanimism.example/swedish",
                                "archive_url": null,
                                "open_licence": false,
                                "reviewed_by": null,
                                "reviewed_date": null,
                                "note": null,
                                "wurda_notes": null
                            }
                        },
                        "uncertain": false,
                        "notes": null,
                        "manuscript_basis": null,
                        "stanza_notes": [],
                        "variants": [],
                        "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}]
                    }]
                })
                .to_string(),
                work_ids: vec!["test-work".to_owned()],
                stanzas: vec![],
            },
        ],
        meanings: vec![
            IndexedMeaning {
                letter_id: "elder.pertho".to_owned(),
                script_id: "elder-futhark".to_owned(),
                work_ids: vec!["test-work".to_owned()],
                json: serde_json::json!({
                    "letter_id": "elder.pertho",
                    "script_id": "elder-futhark",
                    "status": "disputed",
                    "meanings": {},
                    "lexicon_refs": [],
                    "poem_refs": [],
                    "competing_explanations": [{
                        "proposal": "Unresolved hapax legomenon",
                        "proposed_by": "Test Scholar",
                        "note": null,
                        "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}]
                    }],
                    "unknown_reason": "disputed",
                    "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}]
                })
                .to_string(),
            },
            IndexedMeaning {
                letter_id: "yf-lb.fe".to_owned(),
                script_id: "younger-futhark.long-branch".to_owned(),
                work_ids: vec!["test-work".to_owned()],
                json: serde_json::json!({
                    "letter_id": "yf-lb.fe",
                    "script_id": "younger-futhark.long-branch",
                    "status": "attested",
                    "meanings": {"en": {"gloss": "wealth, livestock", "note": null}},
                    "lexicon_refs": [],
                    "poem_refs": [],
                    "competing_explanations": [],
                    "unknown_reason": null,
                    "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}]
                })
                .to_string(),
            },
        ],
        kennings: vec![
            IndexedKenning {
                letter_id: Some("med.fe".to_owned()),
                is_kenning: true,
                work_ids: vec!["test-work".to_owned()],
                inscription_ref_json: None,
                json: serde_json::json!({
                    "id": "k1",
                    "source_kind": "poem",
                    "stanza_id": "icelandic.1",
                    "inscription_id": null,
                    "inscription_signum": null,
                    "letter_id": "med.fe",
                    "unmapped_reason": null,
                    "rune_value_note": null,
                    "edition": null,
                    "normalised": "frænda róg",
                    "manuscript": null,
                    "kind": "kenning",
                    "kind_doubtful": false,
                    "kind_note": null,
                    "reading_uncertain": false,
                    "uncertainty_note": null,
                    "translations": {
                        "en": {
                            "literal": "strife of kinsfolk",
                            "status": "unreviewed_wurda_translation",
                            "reviewed_by": null,
                            "reviewed_date": null,
                            "note": null
                        }
                    },
                    "words": [],
                    "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}]
                })
                .to_string(),
            },
            IndexedKenning {
                letter_id: Some("med.fe".to_owned()),
                is_kenning: false,
                work_ids: vec!["test-work".to_owned()],
                inscription_ref_json: None,
                json: serde_json::json!({
                    "id": "d1",
                    "source_kind": "poem",
                    "stanza_id": "icelandic.1",
                    "inscription_id": null,
                    "inscription_signum": null,
                    "letter_id": "med.fe",
                    "unmapped_reason": null,
                    "rune_value_note": null,
                    "edition": null,
                    "normalised": "desc example",
                    "manuscript": null,
                    "kind": "description",
                    "kind_doubtful": false,
                    "kind_note": null,
                    "reading_uncertain": false,
                    "uncertainty_note": null,
                    "translations": {
                        "en": {
                            "literal": "plain description",
                            "status": "unreviewed_wurda_translation",
                            "reviewed_by": null,
                            "reviewed_date": null,
                            "note": null
                        }
                    },
                    "words": [],
                    "sources": [{"work_id": "test-work", "locator": null, "cited_via": null, "note": null}]
                })
                .to_string(),
            },
        ],
    };
    encode_rune_lore_index(version, &idx).expect("encode synthetic rune-lore pack")
}

#[test]
fn rune_lore_sdk_and_bindings_cover_queries_and_missing_pack() {
    // Without rune-lore pack: `rune` still returns alphabet data with notice; `poem`/`kennings` return NotAvailable.
    let packless = Core::open(CoreConfig::new(vec![])).expect("open packless core");
    let r: Value = serde_json::from_str(
        &packless
            .rune_json(&RuneRequest {
                query: "fehu".to_owned(),
                script: Some("elder-futhark".to_owned()),
            })
            .expect("rune packless"),
    )
    .expect("json");
    assert_eq!(r["pack_installed"], false);
    assert!(r["pack_missing_notice"].as_str().is_some());
    assert_eq!(r["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(r["blocks"][0]["letter_id"], "elder.fehu");
    assert_eq!(
        packless
            .poem_json(&PoemRequest { id: None })
            .expect_err("poem missing pack")
            .code,
        ErrorCode::NotAvailable
    );
    assert_eq!(
        packless
            .kennings_json(&KenningsRequest {
                query: "fe".to_owned(),
                script: None,
                all: false,
            })
            .expect_err("kennings missing pack")
            .code,
        ErrorCode::NotAvailable
    );

    // With pack: test CoreInfo, sign/name/ASCII-folded lookup, script filter, cluster traversal, poem alias, kennings --all.
    let bytes: Arc<[u8]> = Arc::from(synthetic_rune_lore_pack("2026.12.27-1"));
    RuneLorePack::verify_bytes(&bytes).expect("verify synthetic pack");
    let core = Core::open(CoreConfig::new(vec![]).with_rune_lore_pack(bytes)).expect("open");
    let info = core.info();
    assert_eq!(
        info.rune_lore_pack.as_ref().unwrap().data_version,
        "2026.12.27-1"
    );
    assert!(info.licences.iter().any(|l| l.contains("Nordic Animism")));
    assert!(
        info.attribution
            .iter()
            .any(|a| a.contains("Test rune-lore attribution"))
    );

    // `rune` via bindings emits full canonical envelope.
    let env: Value = serde_json::from_str(&bindings::call(&core, "rune", r#"{"query":"fe"}"#))
        .expect("parse envelope");
    assert_eq!(env["format"], 1);
    assert_eq!(env["wurda"], wurda::version());
    assert_eq!(env["command"], "rune");
    assert_eq!(env["ok"], true);
    assert!(env["error"].is_null());
    assert_eq!(env["result"]["pack_installed"], true);

    // `rune` by sign + script filter on disputed rune.
    let pertho: Value = serde_json::from_str(
        &core
            .rune_json(&RuneRequest {
                query: "ᛈ".to_owned(),
                script: Some("elder-futhark".to_owned()),
            })
            .expect("pertho"),
    )
    .expect("json");
    assert_eq!(pertho["blocks"][0]["meaning"]["status"], "disputed");

    // `poem` alias `abecedarium` and Swedish credit.
    let abc: Value =
        serde_json::from_str(&bindings::call(&core, "poem", r#"{"id":"abecedarium"}"#))
            .expect("json");
    assert_eq!(abc["result"]["poem"]["id"], "abecedarium-nordmannicum");
    let sw: Value =
        serde_json::from_str(&bindings::call(&core, "poem", r#"{"id":"swedish"}"#)).expect("json");
    assert_eq!(
        sw["result"]["poem"]["stanzas"][0]["translations"]["en"]["credit"],
        "Nordic Animism"
    );

    // `kennings` returns only `kenning` by default; `all: true` includes `description`.
    let k_only: Value =
        serde_json::from_str(&bindings::call(&core, "kennings", r#"{"query":"fe"}"#))
            .expect("json");
    assert_eq!(k_only["result"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(k_only["result"]["items"][0]["id"], "k1");

    let k_all: Value = serde_json::from_str(&bindings::call(
        &core,
        "kennings",
        r#"{"query":"fe","all":true}"#,
    ))
    .expect("json");
    assert_eq!(k_all["result"]["items"].as_array().unwrap().len(), 2);
}

#[test]
fn cli_data_install_replaces_older_rune_lore_pack() {
    let tmp = TmpDir::new("install");
    let data_dir = tmp.0.join("data");
    fs::create_dir_all(&data_dir).unwrap();
    let old_wpk = tmp.0.join("wurda-rune-lore-2026.12.26-1.wpk");
    let new_wpk = tmp.0.join("wurda-rune-lore-2026.12.27-1.wpk");
    fs::write(&old_wpk, synthetic_rune_lore_pack("2026.12.26-1")).unwrap();
    fs::write(&new_wpk, synthetic_rune_lore_pack("2026.12.27-1")).unwrap();

    let out1 = Command::new(wurda_bin())
        .args([
            "--data",
            data_dir.to_str().unwrap(),
            "--json",
            "data",
            "install",
            old_wpk.to_str().unwrap(),
        ])
        .output()
        .expect("install old");
    assert!(
        out1.status.success(),
        "{}",
        String::from_utf8_lossy(&out1.stderr)
    );

    let out2 = Command::new(wurda_bin())
        .args([
            "--data",
            data_dir.to_str().unwrap(),
            "--json",
            "data",
            "install",
            new_wpk.to_str().unwrap(),
        ])
        .output()
        .expect("install new");
    assert!(
        out2.status.success(),
        "{}",
        String::from_utf8_lossy(&out2.stderr)
    );
    let v: Value = serde_json::from_slice(&out2.stdout).expect("parse install json");
    assert_eq!(v["ok"], true);
    assert_eq!(
        v["result"]["replaced"],
        serde_json::json!(["wurda-rune-lore-2026.12.26-1.wpk"])
    );
    assert!(!data_dir.join("wurda-rune-lore-2026.12.26-1.wpk").exists());
    assert!(data_dir.join("wurda-rune-lore-2026.12.27-1.wpk").exists());
}

#[test]
fn build_rune_lore_rejects_missing_third_party_credit_and_drops_unaccepted_links() {
    let tmp = TmpDir::new("build");
    let corpus = tmp.0.join("corpus");
    for d in ["sources", "poems", "third-party", "meanings", "kennings"] {
        fs::create_dir_all(corpus.join(d)).unwrap();
    }
    fs::write(
        corpus.join("sources/works.yaml"),
        "works:\n  - id: w1\n    title: T\n    author: A\n    year: 2026\n    publication: P\n    licence: CC0\n    opened: true\n",
    )
    .unwrap();
    fs::write(
        corpus.join("poems/swedish.yaml"),
        r#"id: swedish
name: Swedish Rune Poem
language: Swedish
date: "1600"
place: Sweden
script_id: medieval-runes
manuscripts: []
edition:
  work_id: w1
  locator: p. 1
  licence: PD
sources:
  - work_id: w1
stanzas:
  - id: swedish.1
    order: 1
    runes:
      - letter_id: med.fe
    text:
      edition: "Fä"
      edition_label: test
    translations:
      en:
        status: third_party_permission
        third_party_file: third-party/sw.yaml
    sources:
      - work_id: w1
"#,
    )
    .unwrap();
    fs::write(
        corpus.join("kennings/k.yaml"),
        r#"items:
  - id: k1
    source_kind: poem
    stanza_id: swedish.1
    letter_id: med.fe
    expression:
      normalised: "test expr"
    kind: kenning
    kind_doubtful: false
    translations:
      en:
        literal: "test"
        status: unreviewed_wurda_translation
    words:
      - surface: "foo"
        lemma_candidates:
          - entry_id: "got/unaccepted-1"
            status: candidate
    sources:
      - work_id: w1
"#,
    )
    .unwrap();
    // Create a minimal valid lexicon pack with `non` language using wurda-lexicon-builder.
    let non_wpk = tmp.0.join("non.wpk");
    let bytes = wurda_lexicon_builder::PackWriter::write(&wurda_lexicon_builder::PackInput {
        meta: wurda_lexicon_builder::PackMetaInput {
            data_version: "non-test-1".to_owned(),
            languages: vec!["non".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Test".to_owned(),
            builder_version: "0.7.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: std::collections::BTreeMap::new(),
        },
        entries: vec![],
        redirects: vec![],
    })
    .expect("write minimal non pack");
    fs::write(&non_wpk, bytes).unwrap();

    // Missing credit must fail.
    fs::write(
        corpus.join("third-party/sw.yaml"),
        "id: sw\npoem_id: swedish\nlanguage: en\nrights: \"R\"\nopen_licence: false\ncredit: \"\"\nsource_url: \"https://example.org\"\nstanzas:\n  - stanza_id: swedish.1\n    text: \"hi\"\n    status: third_party_permission\n",
    )
    .unwrap();
    let bad = Command::new(wurda_bin())
        .args([
            "build",
            "rune-lore",
            "--corpus",
            corpus.to_str().unwrap(),
            "--lexicon",
            non_wpk.to_str().unwrap(),
            "--data-version",
            "2026.12.27-1",
            "--out",
            tmp.0.join("out-bad").to_str().unwrap(),
        ])
        .output()
        .expect("run bad build");
    assert!(!bad.status.success());

    // Valid credit/rights/source_url succeeds and drops `status: candidate` word link.
    fs::write(
        corpus.join("third-party/sw.yaml"),
        "id: sw\npoem_id: swedish\nlanguage: en\nrights: \"R\"\nopen_licence: false\ncredit: \"Credit\"\nsource_url: \"https://example.org\"\nstanzas:\n  - stanza_id: swedish.1\n    text: \"hi\"\n    status: third_party_permission\n",
    )
    .unwrap();
    let out_dir = tmp.0.join("out-ok");
    let ok = Command::new(wurda_bin())
        .args([
            "build",
            "rune-lore",
            "--corpus",
            corpus.to_str().unwrap(),
            "--lexicon",
            non_wpk.to_str().unwrap(),
            "--data-version",
            "2026.12.27-1",
            "--out",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run ok build");
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let wpk_bytes: Arc<[u8]> =
        Arc::from(fs::read(out_dir.join("wurda-rune-lore-2026.12.27-1.wpk")).unwrap());
    let core = Core::open(CoreConfig::new(vec![]).with_rune_lore_pack(wpk_bytes)).unwrap();
    let k: Value =
        serde_json::from_str(&bindings::call(&core, "kennings", r#"{"query":"fe"}"#)).unwrap();
    assert_eq!(
        k["result"]["items"][0]["words"][0]["accepted_entry_ids"],
        serde_json::json!([])
    );
}
