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
                    "source_kind": "poem_stanza",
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
                    "source_kind": "poem_stanza",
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
    source_kind: poem_stanza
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

    // Dynamic licence/attribution must reflect the loaded third-party file.
    let manifest: Value =
        serde_json::from_slice(&fs::read(out_dir.join("manifest.json")).unwrap()).unwrap();
    assert!(
        manifest["licence"]
            .as_str()
            .unwrap()
            .contains("EXCEPT swedish (en) translation (R)")
    );
    assert!(manifest["attribution"].as_str().unwrap().contains("Credit"));
    assert!(
        !manifest["licence"]
            .as_str()
            .unwrap()
            .contains("Nordic Animism")
    );
}

fn frame_raw_rune_lore(version: &str, payload: &[u8]) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    let compressed = zstd::bulk::compress(payload, 3).expect("zstd compress");
    let hash = Sha256::digest(&compressed);
    let mut out = Vec::new();
    out.extend_from_slice(&wurda::rune_lore::RUNE_LORE_PACK_MAGIC);
    out.extend_from_slice(&wurda::rune_lore::RUNE_LORE_FORMAT_MAJOR.to_le_bytes());
    out.extend_from_slice(&wurda::rune_lore::RUNE_LORE_FORMAT_MINOR.to_le_bytes());
    out.extend_from_slice(&(version.len() as u16).to_le_bytes());
    out.extend_from_slice(version.as_bytes());
    out.extend_from_slice(&hash);
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(&compressed);
    out
}

fn push_var(o: &mut Vec<u8>, mut n: usize) {
    loop {
        let mut b = (n & 0x7f) as u8;
        n >>= 7;
        if n != 0 {
            b |= 0x80;
        }
        o.push(b);
        if n == 0 {
            break;
        }
    }
}

fn push_str(o: &mut Vec<u8>, s: &str) {
    push_var(o, s.len());
    o.extend_from_slice(s.as_bytes());
}

fn build_single_rec_payload(version: &str, tag: u8, json: &str, trailing: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    push_str(&mut raw, version);
    push_str(&mut raw, "CC BY-SA 4.0");
    push_str(&mut raw, "Test");
    raw.extend_from_slice(&0u16.to_le_bytes());
    raw.extend_from_slice(&0u16.to_le_bytes());
    raw.extend_from_slice(&0u16.to_le_bytes());
    raw.extend_from_slice(&0u16.to_le_bytes());
    push_var(&mut raw, 1);
    raw.push(tag);
    push_str(&mut raw, "id1");
    push_str(&mut raw, "");
    push_str(&mut raw, "");
    push_str(&mut raw, "");
    push_str(&mut raw, json);
    raw.extend_from_slice(trailing);
    raw
}

#[test]
fn rune_lore_rejects_corrupt_and_crafted_packs() {
    let valid = synthetic_rune_lore_pack("2026.12.27-1");

    // 1. Bad SHA-256 hash
    let mut bad_hash = valid.clone();
    let last = bad_hash.len() - 1;
    bad_hash[last] ^= 0xff;
    let err = RuneLorePack::open(Arc::from(bad_hash)).expect_err("bad hash");
    assert_eq!(err.code, ErrorCode::PackHash);

    // 2. Truncated pack
    let truncated = valid[..valid.len() / 2].to_vec();
    assert_eq!(
        RuneLorePack::open(Arc::from(truncated))
            .expect_err("truncated")
            .code,
        ErrorCode::Pack
    );

    // 3. Bad magic
    let mut bad_magic = valid.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        RuneLorePack::open(Arc::from(bad_magic))
            .expect_err("bad magic")
            .code,
        ErrorCode::Pack
    );

    // 4. Bad major and minor versions
    let mut bad_major = valid.clone();
    bad_major[8] = 9;
    assert_eq!(
        RuneLorePack::open(Arc::from(bad_major))
            .expect_err("bad major")
            .code,
        ErrorCode::Pack
    );
    let mut bad_minor = valid.clone();
    bad_minor[10] = 9;
    assert_eq!(
        RuneLorePack::open(Arc::from(bad_minor))
            .expect_err("bad minor")
            .code,
        ErrorCode::Pack
    );

    // 5. Invalid record tag (> 6)
    let bad_tag_raw = build_single_rec_payload("2026.12.27-1", 7, "{}", &[]);
    let bad_tag = frame_raw_rune_lore("2026.12.27-1", &bad_tag_raw);
    assert_eq!(
        RuneLorePack::open(Arc::from(bad_tag))
            .expect_err("tag > 6")
            .code,
        ErrorCode::Pack
    );

    // 6. Trailing bytes after record table inside decompressed payload
    let trailing_raw = build_single_rec_payload("2026.12.27-1", 0, "{}", b"extra");
    let trailing = frame_raw_rune_lore("2026.12.27-1", &trailing_raw);
    assert_eq!(
        RuneLorePack::open(Arc::from(trailing))
            .expect_err("trailing")
            .code,
        ErrorCode::Pack
    );

    // 7. Oversize decompressed zstd payload (> 2 MiB)
    let oversize_raw = vec![0u8; wurda::rune_lore::MAX_RUNE_LORE_DECOMPRESSED_BYTES + 1024];
    let oversize = frame_raw_rune_lore("2026.12.27-1", &oversize_raw);
    assert_eq!(
        RuneLorePack::open(Arc::from(oversize))
            .expect_err("oversize")
            .code,
        ErrorCode::Pack
    );

    // 8. Malformed JSON and JSON injection payload rejected by BOTH encoder and open()
    for bad_json in [
        "{not json",
        r#"1},"ok":false,"injected":{"x":1"#,
        r#"{"a":1} trailing"#,
        r#"{"a":}"#,
        r#"[1,2,3]"#,
        r#"{"a":"bad\xescape"}"#,
        r#"{"a":01}"#,
        r#"{"a":1,}"#,
    ] {
        let crafted_raw = build_single_rec_payload("2026.12.27-1", 2, bad_json, &[]);
        let crafted = frame_raw_rune_lore("2026.12.27-1", &crafted_raw);
        assert_eq!(
            RuneLorePack::open(Arc::from(crafted))
                .expect_err(bad_json)
                .code,
            ErrorCode::Pack,
            "open() must reject bad_json: {bad_json}"
        );

        let idx = RuneLoreIndex {
            meta: RuneLoreMeta {
                data_version: "2026.12.27-1".to_owned(),
                licence: "CC BY-SA 4.0".to_owned(),
                attribution: "Test".to_owned(),
                poems: 0,
                kennings: 0,
                meanings: 0,
                works: 1,
            },
            works: vec![("w".to_owned(), bad_json.to_owned())],
            poems: vec![],
            meanings: vec![],
            kennings: vec![],
        };
        assert_eq!(
            encode_rune_lore_index("2026.12.27-1", &idx)
                .expect_err(bad_json)
                .code,
            ErrorCode::Pack,
            "encoder must reject bad_json: {bad_json}"
        );
    }

    // 9. Valid nested JSON object with escapes, floats, exponents, booleans, null passes
    let valid_raw = build_single_rec_payload(
        "2026.12.27-1",
        2,
        r#"{"s":"a\nb\u00e9","n":-1.5e+2,"arr":[true,false,null,0,{ }]}"#,
        &[],
    );
    let valid_framed = frame_raw_rune_lore("2026.12.27-1", &valid_raw);
    RuneLorePack::open(Arc::from(valid_framed)).expect("valid json object");
}

#[test]
fn rune_lore_query_folding_case_insensitive_poem_and_script_validation() {
    let bytes: Arc<[u8]> = Arc::from(synthetic_rune_lore_pack("2026.12.27-1"));
    let core = Core::open(CoreConfig::new(vec![]).with_rune_lore_pack(bytes)).expect("open");

    // Uppercase diacritic folding: `BJǪRK` matches `bjǫrk`, `Ø` matches `ø`.
    let bjork: Value = serde_json::from_str(
        &core
            .rune_json(&RuneRequest {
                query: "BJǪRK".to_owned(),
                script: Some("younger-futhark.long-branch".to_owned()),
            })
            .expect("fold uppercase BJǪRK"),
    )
    .expect("json");
    assert_eq!(bjork["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(bjork["blocks"][0]["letter_id"], "yf-lb.bjork");

    let oe: Value = serde_json::from_str(
        &core
            .rune_json(&RuneRequest {
                query: "Ø".to_owned(),
                script: Some("medieval-runes".to_owned()),
            })
            .expect("fold uppercase Ø"),
    )
    .expect("json");
    assert_eq!(oe["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(oe["blocks"][0]["letter_id"], "med.oe");

    // Case-insensitive poem IDs (`Swedish`, `ABECEDARIUM`).
    let sw: Value =
        serde_json::from_str(&bindings::call(&core, "poem", r#"{"id":"Swedish"}"#)).unwrap();
    assert_eq!(sw["ok"], true);
    assert_eq!(sw["result"]["poem"]["id"], "swedish");
    let abc: Value =
        serde_json::from_str(&bindings::call(&core, "poem", r#"{"id":"ABECEDARIUM"}"#)).unwrap();
    assert_eq!(abc["ok"], true);
    assert_eq!(abc["result"]["poem"]["id"], "abecedarium-nordmannicum");

    // Unsupported `--script` returns InvalidInput, not NotFound.
    let err = core
        .rune_json(&RuneRequest {
            query: "ᚠ".to_owned(),
            script: Some("gothic".to_owned()),
        })
        .expect_err("gothic unsupported");
    assert_eq!(err.code, ErrorCode::InvalidInput);
}

#[test]
fn build_rune_lore_strict_validation_and_dynamic_licence() {
    let tmp = TmpDir::new("strict");
    let non_wpk = tmp.0.join("non.wpk");
    let non_bytes = wurda_lexicon_builder::PackWriter::write(&wurda_lexicon_builder::PackInput {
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
    fs::write(&non_wpk, non_bytes).unwrap();

    let make_corpus = |name: &str| {
        let c = tmp.0.join(name);
        for d in ["sources", "poems", "third-party", "meanings", "kennings"] {
            fs::create_dir_all(c.join(d)).unwrap();
        }
        fs::write(
            c.join("sources/works.yaml"),
            "works:\n  - id: w1\n    title: T\n    author: A\n    year: 2026\n    publication: P\n    licence: CC0\n    opened: true\n",
        )
        .unwrap();
        c
    };

    let run_build = |corpus: &PathBuf, out_name: &str| {
        Command::new(wurda_bin())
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
                tmp.0.join(out_name).to_str().unwrap(),
            ])
            .output()
            .expect("run build")
    };

    // 1. Clean corpus without third-party files: dynamic licence omits Nordic Animism.
    let clean = make_corpus("clean");
    let ok = run_build(&clean, "out-clean");
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let manifest: Value =
        serde_json::from_slice(&fs::read(tmp.0.join("out-clean/manifest.json")).unwrap()).unwrap();
    assert!(!manifest["licence"].as_str().unwrap().contains("EXCEPT"));
    assert!(
        !manifest["licence"]
            .as_str()
            .unwrap()
            .contains("Nordic Animism")
    );

    // 2. Unknown YAML field rejected (`deny_unknown_fields`).
    let bad_field = make_corpus("bad-field");
    fs::write(
        bad_field.join("sources/works.yaml"),
        "works:\n  - id: w1\n    title: T\n    author: A\n    year: 2026\n    publication: P\n    licence: CC0\n    opened: true\n    typo_field: 123\n",
    )
    .unwrap();
    assert!(!run_build(&bad_field, "out-bad-field").status.success());

    // 3. Duplicate work ID rejected.
    let dup_work = make_corpus("dup-work");
    fs::write(
        dup_work.join("sources/works.yaml"),
        "works:\n  - id: w1\n    title: T\n    author: A\n    year: 2026\n    publication: P\n    licence: CC0\n    opened: true\n  - id: w1\n    title: T2\n    author: A\n    year: 2026\n    publication: P\n    licence: CC0\n    opened: true\n",
    )
    .unwrap();
    assert!(!run_build(&dup_work, "out-dup-work").status.success());

    // 4. Unknown edition.work_id rejected.
    let bad_ed = make_corpus("bad-ed");
    fs::write(
        bad_ed.join("poems/p.yaml"),
        "id: p\nname: P\nlanguage: ON\ndate: \"1200\"\nplace: NO\nscript_id: medieval-runes\nmanuscripts: []\nedition:\n  work_id: missing\n  locator: p.1\n  licence: PD\nsources:\n  - work_id: w1\nstanzas: []\n",
    )
    .unwrap();
    assert!(!run_build(&bad_ed, "out-bad-ed").status.success());

    // 5. Meaning letter_id from wrong script_id rejected.
    let wrong_script = make_corpus("wrong-script");
    fs::write(
        wrong_script.join("meanings/m.yaml"),
        "script_id: elder-futhark\nentries:\n  - letter_id: fu.feoh\n    status: attested\n    meanings:\n      en:\n        gloss: wealth\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    assert!(
        !run_build(&wrong_script, "out-wrong-script")
            .status
            .success()
    );

    // 6. Invalid meaning status rejected.
    let bad_status = make_corpus("bad-status");
    fs::write(
        bad_status.join("meanings/m.yaml"),
        "script_id: elder-futhark\nentries:\n  - letter_id: elder.fehu\n    status: invented_status\n    meanings:\n      en:\n        gloss: wealth\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    assert!(!run_build(&bad_status, "out-bad-status").status.success());

    // 7. Accepted `gem-pro/...` word link without a `gem-pro` lexicon pack rejected.
    let missing_gem = make_corpus("missing-gem");
    fs::write(
        missing_gem.join("kennings/k.yaml"),
        "items:\n  - id: k1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    letter_id: med.fe\n    expression:\n      normalised: x\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: x\n        status: unreviewed_wurda_translation\n    words:\n      - surface: x\n        lemma_candidates:\n          - entry_id: gem-pro/fehu-1\n            status: accepted\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    assert!(!run_build(&missing_gem, "out-missing-gem").status.success());

    // 8. Unprefixed accepted `entry_id` rejected.
    let unprefixed = make_corpus("unprefixed");
    fs::write(
        unprefixed.join("kennings/k.yaml"),
        "items:\n  - id: k1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    letter_id: med.fe\n    expression:\n      normalised: x\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: x\n        status: unreviewed_wurda_translation\n    words:\n      - surface: x\n        lemma_candidates:\n          - entry_id: fehu-1\n            status: accepted\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    assert!(!run_build(&unprefixed, "out-unprefixed").status.success());

    // 9. Manuscript source_kind without manuscript_source rejected.
    let ms_missing = make_corpus("ms-missing");
    fs::write(
        ms_missing.join("kennings/ms.yaml"),
        "items:\n  - id: ms.1\n    source_kind: manuscript\n    letter_id: med.fe\n    expression:\n      normalised: x\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: x\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    assert!(!run_build(&ms_missing, "out-ms-missing").status.success());

    // 10. Manuscript source_kind with manuscript_source, variant_of, and witnesses builds and round-trips.
    let ms_ok = make_corpus("ms-ok");
    fs::write(
        ms_ok.join("sources/works.yaml"),
        "works:\n  - id: w1\n    title: JS 43 4to\n    author: Unknown\n    year: \"1660-1680\"\n    publication: National and University Library of Iceland\n    url: \"https://handrit.is/manuscript/view/is/JS04-0043\"\n    licence: Public domain\n    opened: true\n",
    )
    .unwrap();
    fs::write(
        ms_ok.join("kennings/ms.yaml"),
        r#"items:
  - id: js43.1
    source_kind: manuscript
    letter_id: med.iss
    manuscript_source:
      shelfmark: "JS 43 4to"
      leaf: "196v"
      date: "1660-1680"
      url: "https://handrit.is/manuscript/view/is/JS04-0043"
      reading_status: verified_two_readings
      latin: "torrentis tabula"
    expression:
      edition: "straums piol"
      normalised: "straums fjöl"
    kind: kenning
    kind_doubtful: false
    witnesses:
      - shelfmark: "JS 43 4to"
        leaf: "196v"
        as_written: "straums piol"
        work_id: w1
        locator: "196v"
    translations:
      en:
        literal: "board of the stream"
        status: unreviewed_wurda_translation
    words: []
    sources:
      - work_id: w1
        locator: "196v"
  - id: js43.1.var.1
    source_kind: manuscript
    letter_id: med.iss
    variant_of: js43.1
    manuscript_source:
      shelfmark: "JS 43 4to"
      leaf: "196v"
      date: "1660-1680"
      url: "https://handrit.is/manuscript/view/is/JS04-0043"
      reading_status: verified_two_readings
    expression:
      edition: "vatna dün"
      normalised: "vatna dún"
      manuscript: "JS 43 4to, 196v"
    kind: description
    kind_doubtful: false
    translations:
      en:
        literal: "down of the waters"
        status: unreviewed_wurda_translation
    words: []
    sources:
      - work_id: w1
        locator: "196v"
"#,
    )
    .unwrap();
    let ok_ms = run_build(&ms_ok, "out-ms-ok");
    assert!(
        ok_ms.status.success(),
        "{}",
        String::from_utf8_lossy(&ok_ms.stderr)
    );
    let ms_bytes: Arc<[u8]> =
        Arc::from(fs::read(tmp.0.join("out-ms-ok/wurda-rune-lore-2026.12.27-1.wpk")).unwrap());
    let core = Core::open(CoreConfig::new(vec![]).with_rune_lore_pack(ms_bytes)).unwrap();
    let k_all: Value = serde_json::from_str(&bindings::call(
        &core,
        "kennings",
        r#"{"query":"med.iss","all":true}"#,
    ))
    .unwrap();
    let items = k_all["result"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["source_kind"], "manuscript");
    assert_eq!(items[0]["manuscript"], "JS 43 4to, 196v");
    assert_eq!(items[1]["kind"], "description");
    assert_eq!(items[1]["source_kind"], "manuscript");
    assert_eq!(
        k_all["result"]["sources"][0]["url"],
        "https://handrit.is/manuscript/view/is/JS04-0043"
    );

    // 11. Invalid variant_of target rejected.
    let bad_var = make_corpus("bad-var");
    fs::write(
        bad_var.join("kennings/k.yaml"),
        "items:\n  - id: does.not.exist.var.1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    variant_of: does.not.exist\n    letter_id: med.fe\n    expression:\n      normalised: x\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: x\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    let bad_var_out = run_build(&bad_var, "out-bad-var");
    assert!(!bad_var_out.status.success());
    assert!(
        String::from_utf8_lossy(&bad_var_out.stderr).contains("invalid variant_of target"),
        "stderr: {}",
        String::from_utf8_lossy(&bad_var_out.stderr)
    );

    // 12. Variant id must follow `<target>.var.<digits>`.
    let bad_var_id = make_corpus("bad-var-id");
    fs::write(
        bad_var_id.join("kennings/k.yaml"),
        "items:\n  - id: js43.1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    letter_id: med.fe\n    expression:\n      normalised: x\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: x\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n  - id: js43.2\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    variant_of: js43.1\n    letter_id: med.fe\n    expression:\n      normalised: y\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: y\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    let out = run_build(&bad_var_id, "out-bad-var-id");
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("must have the form 'js43.1.var.<n>'"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 13. Id containing `.var.` without `variant_of` rejected.
    let var_without_target = make_corpus("var-no-target");
    fs::write(
        var_without_target.join("kennings/k.yaml"),
        "items:\n  - id: k1.var.1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    letter_id: med.fe\n    expression:\n      normalised: x\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: x\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    let out = run_build(&var_without_target, "out-var-no-target");
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("containing '.var.' requires variant_of"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 14. Variant chain rejected (target is itself a variant).
    let var_chain = make_corpus("var-chain");
    fs::write(
        var_chain.join("kennings/k.yaml"),
        "items:\n  - id: k1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    letter_id: med.fe\n    expression:\n      normalised: x\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: x\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n  - id: k1.var.1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    variant_of: k1\n    letter_id: med.fe\n    expression:\n      normalised: y\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: y\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n  - id: k1.var.1.var.1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    variant_of: k1.var.1\n    letter_id: med.fe\n    expression:\n      normalised: z\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: z\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    let out = run_build(&var_chain, "out-var-chain");
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("cannot itself be a variant"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 15. Cross-stanza variant_of rejected.
    let var_stanza = make_corpus("var-stanza");
    fs::write(
        var_stanza.join("kennings/k.yaml"),
        "items:\n  - id: k1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    letter_id: med.fe\n    expression:\n      normalised: x\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: x\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n  - id: k1.var.1\n    source_kind: poem_stanza\n    stanza_id: icelandic.2\n    variant_of: k1\n    letter_id: med.fe\n    expression:\n      normalised: y\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: y\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    let out = run_build(&var_stanza, "out-var-stanza");
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("has stanza_id"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 16. Cross-letter variant_of rejected.
    let var_letter = make_corpus("var-letter");
    fs::write(
        var_letter.join("kennings/k.yaml"),
        "items:\n  - id: k1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    letter_id: med.fe\n    expression:\n      normalised: x\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: x\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n  - id: k1.var.1\n    source_kind: poem_stanza\n    stanza_id: icelandic.1\n    variant_of: k1\n    letter_id: med.ur\n    expression:\n      normalised: y\n    kind: kenning\n    kind_doubtful: false\n    translations:\n      en:\n        literal: y\n        status: unreviewed_wurda_translation\n    words: []\n    sources:\n      - work_id: w1\n",
    )
    .unwrap();
    let out = run_build(&var_letter, "out-var-letter");
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("has letter_id"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
