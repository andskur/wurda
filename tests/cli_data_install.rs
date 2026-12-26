mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};
use wurda::inscriptions::{
    INSCRIPTIONS_FORMAT_MAJOR, INSCRIPTIONS_FORMAT_MINOR, INSCRIPTIONS_PACK_MAGIC,
    InscriptionsCounts, InscriptionsPackMeta, InscriptionsPackPayload, InscriptionsSourceMeta,
    PackedDating, PackedFindPlace, PackedInscription, PackedLine, PackedLinkSource, PackedObject,
    PackedReading, PackedSection, PackedToken, PackedTokenLink,
};
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, GlossInput, PackInput, PackMetaInput, PackWriter, ReviewInput,
    SenseInput, SourceInput,
};

use self::common::{TempDir, parse_json, run_cli};

fn make_entry(id: &str, lemma: &str, pos: wurda_lexicon::Pos, gloss: &str) -> EntryInput {
    let page = format!("Reconstruction:Proto-Germanic/{lemma}");
    let src = SourceInput::Wiktionary {
        page: page.clone(),
        url: format!("https://en.wiktionary.org/wiki/{page}"),
        dump_date: "2026-10-01".to_owned(),
    };
    let rev = ReviewInput {
        status: wurda_lexicon::ReviewStatus::Imported,
        by: None,
        date: None,
    };
    EntryInput {
        id: id.to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: lemma.to_owned(),
        pos,
        affix: None,
        gender: None,
        class: None,
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![GlossInput {
                lang: "en".to_owned(),
                text: gloss.to_owned(),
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
    }
}

fn build_lexicon_pack(data_version: &str) -> Vec<u8> {
    PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: data_version.to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Test lexicon fixture".to_owned(),
            builder_version: "0.3.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![
            make_entry(
                "gem-pro/harjaz-1",
                "harjaz",
                wurda_lexicon::Pos::Noun,
                "army; warrior",
            ),
            make_entry(
                "gem-pro/swerda-1",
                "swerdą",
                wurda_lexicon::Pos::Noun,
                "sword",
            ),
        ],
        redirects: vec![],
    })
    .expect("build lexicon pack")
}

/// Encodes a minimal `WURDAIP\0` pack without requiring the `authoring` feature.
fn build_inscriptions_pack(data_version: &str) -> Vec<u8> {
    let source = InscriptionsSourceMeta {
        database: "Scandinavian Runic-text Database, Uppsala University".to_owned(),
        version: "Rundata 3.1".to_owned(),
        archive: "srd2014.zip".to_owned(),
        sha256: "7ca23e9ef9355581bacb7dcffe00bf19bbfd67c1f4d4225291b1f0c1f5c3ed2b".to_owned(),
        downloaded: "2026-12-19".to_owned(),
        url: "https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas".to_owned(),
        licence: "ODbL-1.0 AND DbCL-1.0".to_owned(),
        attribution: "Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas".to_owned(),
    };
    let dr207 = PackedInscription {
        id: "dr-207".to_owned(),
        corpus: "scandinavia".to_owned(),
        corpus_label: "Scandinavia".to_owned(),
        region_label: None,
        signum: "DR 207".to_owned(),
        rundata_signum: "DR 207 U".to_owned(),
        source_id: Some("DR 207 U".to_owned()),
        source_url: None,
        title_en: None,
        title_de: None,
        certainty_note: None,
        rune_variant: Vec::new(),
        rune_types_raw: None,
        other_signa: vec!["KJ 26".to_owned()],
        object: PackedObject {
            object_type: Some("kam".to_owned()),
            object_type_en: Some("comb".to_owned()),
            material_type: Some("ben/horn".to_owned()),
            material_type_en: Some("bone/horn".to_owned()),
            material: Some("ben".to_owned()),
            material_en: Some("bone".to_owned()),
            find_place: PackedFindPlace {
                place: Some("Vimose".to_owned()),
                parish: Some("Næsbyhoved Broby sn".to_owned()),
                district: Some("Odense hd, Fyn".to_owned()),
                municipality: Some("Odense".to_owned()),
                country: Some("DK".to_owned()),
                coordinates: None,
                unknown_provenance: false,
            },
            current_location: Some("Nationalmuseet (22657)".to_owned()),
            lost: false,
        },
        dating: PackedDating {
            text: "U ca 160 (Imer 2007)".to_owned(),
            period: "proto_norse".to_owned(),
            year_from: Some(160),
            year_to: Some(160),
        },
        transliteration: "harja".to_owned(),
        sections: vec![PackedSection {
            label: "A".to_owned(),
            variant_group: None,
            period: "proto_norse".to_owned(),
            lines: vec![PackedLine {
                index: 0,
                text: "harja".to_owned(),
                cleaned: None,
                runes: None,
                runes_basis: None,
                runes_reason: None,
                damage: Vec::new(),
            }],
        }],
        readings: vec![PackedReading {
            kind: "english".to_owned(),
            language_label: "en".to_owned(),
            text: "Harja.".to_owned(),
            source_file: "ENGLISH".to_owned(),
            source_signum: "DR 207 U".to_owned(),
        }],
        tokens: vec![PackedToken {
            index: 0,
            section: "A".to_owned(),
            raw: "harja".to_owned(),
            span_start: 0,
            span_end: 5,
            normalised: Some("harja".to_owned()),
            rune_key: None,
            fvn: None,
            is_name: false,
            links: vec![PackedTokenLink {
                entry: "gem-pro/harjaz-1".to_owned(),
                kind: "direct".to_owned(),
                basis: "sources_agree".to_owned(),
                matched_form: "harja".to_owned(),
                by: None,
                date: None,
                sources: vec![PackedLinkSource::Rundata {
                    database: "Rundata 3.1".to_owned(),
                    file: "RUNTEXT".to_owned(),
                    signum: "DR 207 U".to_owned(),
                }],
            }],
        }],
    };
    let payload = InscriptionsPackPayload {
        meta: InscriptionsPackMeta {
            corpus_id: "scandinavia".to_owned(),
            corpus_label: "Scandinavia".to_owned(),
            data_version: data_version.to_owned(),
            builder_version: "0.3.0".to_owned(),
            alphabet_rule_pack: "2026.12.6".to_owned(),
            lexicon_version: "2026.10.01-1".to_owned(),
            source,
            counts: InscriptionsCounts {
                inscriptions: 1,
                tokens: 1,
                accepted_direct: 1,
                accepted_compound: 0,
                attested_entries: 1,
            },
        },
        inscriptions: vec![dr207],
    };
    // Encode true v2.0 wire layout (without v2.1 Viking Age fields) so this test also covers
    // v2.0 backward compatibility under `--features cli`.
    #[derive(serde::Serialize)]
    struct V2Token<'a> {
        index: u32,
        section: &'a str,
        raw: &'a str,
        span_start: u32,
        span_end: u32,
        normalised: &'a Option<String>,
        rune_key: &'a Option<String>,
        links: &'a Vec<PackedTokenLink>,
    }
    #[derive(serde::Serialize)]
    struct V2Inscription<'a> {
        id: &'a str,
        corpus: &'a str,
        corpus_label: &'a str,
        region_label: &'a Option<String>,
        signum: &'a str,
        rundata_signum: &'a str,
        source_id: &'a Option<String>,
        source_url: &'a Option<String>,
        title_en: &'a Option<String>,
        title_de: &'a Option<String>,
        certainty_note: &'a Option<String>,
        other_signa: &'a Vec<String>,
        object: &'a PackedObject,
        dating: &'a PackedDating,
        transliteration: &'a str,
        sections: &'a Vec<PackedSection>,
        readings: &'a Vec<PackedReading>,
        tokens: Vec<V2Token<'a>>,
    }
    #[derive(serde::Serialize)]
    struct V2Payload<'a> {
        meta: &'a InscriptionsPackMeta,
        inscriptions: Vec<V2Inscription<'a>>,
    }
    let v2_payload = V2Payload {
        meta: &payload.meta,
        inscriptions: payload
            .inscriptions
            .iter()
            .map(|ins| V2Inscription {
                id: &ins.id,
                corpus: &ins.corpus,
                corpus_label: &ins.corpus_label,
                region_label: &ins.region_label,
                signum: &ins.signum,
                rundata_signum: &ins.rundata_signum,
                source_id: &ins.source_id,
                source_url: &ins.source_url,
                title_en: &ins.title_en,
                title_de: &ins.title_de,
                certainty_note: &ins.certainty_note,
                other_signa: &ins.other_signa,
                object: &ins.object,
                dating: &ins.dating,
                transliteration: &ins.transliteration,
                sections: &ins.sections,
                readings: &ins.readings,
                tokens: ins
                    .tokens
                    .iter()
                    .map(|t| V2Token {
                        index: t.index,
                        section: &t.section,
                        raw: &t.raw,
                        span_start: t.span_start,
                        span_end: t.span_end,
                        normalised: &t.normalised,
                        rune_key: &t.rune_key,
                        links: &t.links,
                    })
                    .collect(),
            })
            .collect(),
    };
    let payload_bytes = postcard::to_allocvec(&v2_payload).expect("encode payload");
    let hash = Sha256::digest(&payload_bytes);
    let version_bytes = data_version.as_bytes();
    let mut out =
        Vec::with_capacity(8 + 2 + 2 + 2 + version_bytes.len() + 32 + 4 + payload_bytes.len());
    out.extend_from_slice(&INSCRIPTIONS_PACK_MAGIC);
    out.extend_from_slice(&INSCRIPTIONS_FORMAT_MAJOR.to_le_bytes());
    out.extend_from_slice(&INSCRIPTIONS_FORMAT_MINOR.to_le_bytes());
    out.extend_from_slice(&(version_bytes.len() as u16).to_le_bytes());
    out.extend_from_slice(version_bytes);
    out.extend_from_slice(&hash);
    out.extend_from_slice(&(payload_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&payload_bytes);
    out
}

#[test]
fn cli_only_data_install_both_pack_kinds_replace_and_verify() {
    let tmp = TempDir::new("data-install-cli");
    let src_dir = tmp.path().join("src");
    let data_dir = tmp.path().join("data");
    fs::create_dir_all(&src_dir).expect("mkdir src");
    fs::create_dir_all(&data_dir).expect("mkdir data");

    let lex_v1 = src_dir.join("wurda-lexicon-gem-pro-2026.09.01-1.wpk");
    let lex_v2 = src_dir.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
    let ins_v1 = src_dir.join("wurda-inscriptions-2026.12.01-1.wpk");
    let ins_v2 = src_dir.join("wurda-inscriptions-2026.12.20-1.wpk");
    fs::write(&lex_v1, build_lexicon_pack("2026.09.01-1")).expect("write lex v1");
    fs::write(&lex_v2, build_lexicon_pack("2026.10.01-1")).expect("write lex v2");
    fs::write(&ins_v1, build_inscriptions_pack("2026.12.01-1")).expect("write ins v1");
    fs::write(&ins_v2, build_inscriptions_pack("2026.12.20-1")).expect("write ins v2");

    let data_str = data_dir.to_str().expect("utf8");

    // Bad signature is rejected with exit code 6 without installing the pack.
    let bad_dir = tmp.path().join("bad");
    fs::create_dir_all(&bad_dir).expect("mkdir bad");
    let bad_wpk = bad_dir.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
    let bad_sig = bad_dir.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk.minisig");
    fs::copy(&lex_v2, &bad_wpk).expect("copy bad wpk");
    fs::write(
        &bad_sig,
        "untrusted comment: fake\nAAAA\ntrusted comment: fake\nAAAA\n",
    )
    .expect("write bad sig");
    let bad_out = run_cli(
        &["data", "install", bad_wpk.to_str().expect("utf8")],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(
        bad_out.status.code(),
        Some(6),
        "stderr: {}",
        String::from_utf8_lossy(&bad_out.stderr)
    );
    assert!(
        !data_dir
            .join("wurda-lexicon-gem-pro-2026.10.01-1.wpk")
            .exists()
    );

    // Install unsigned v1 lexicon and v1 inscriptions packs; check stderr warning.
    let out_l1 = run_cli(
        &["data", "install", lex_v1.to_str().expect("utf8")],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(out_l1.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&out_l1.stderr).contains("unsigned pack"),
        "expected unsigned warning, got: {}",
        String::from_utf8_lossy(&out_l1.stderr)
    );

    let out_i1 = run_cli(
        &["data", "install", ins_v1.to_str().expect("utf8")],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(out_i1.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out_i1.stderr).contains("unsigned pack"));

    // Replace lexicon v1 -> v2; inscriptions v1 must remain untouched.
    let out_l2 = run_cli(
        &["--json", "data", "install", lex_v2.to_str().expect("utf8")],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(out_l2.status.code(), Some(0));
    let j_l2: Value = parse_json(&out_l2);
    assert_eq!(j_l2["command"], "data install");
    assert_eq!(j_l2["result"]["signed"], false);
    assert_eq!(
        j_l2["result"]["replaced"],
        serde_json::json!(["wurda-lexicon-gem-pro-2026.09.01-1.wpk"])
    );
    assert!(
        !data_dir
            .join("wurda-lexicon-gem-pro-2026.09.01-1.wpk")
            .exists()
    );
    assert!(
        data_dir
            .join("wurda-inscriptions-2026.12.01-1.wpk")
            .exists()
    );

    // Replace inscriptions v1 -> v2; lexicon v2 must remain untouched.
    let out_i2 = run_cli(
        &["--json", "data", "install", ins_v2.to_str().expect("utf8")],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(out_i2.status.code(), Some(0));
    let j_i2: Value = parse_json(&out_i2);
    assert_eq!(j_i2["command"], "data install");
    assert_eq!(j_i2["result"]["signed"], false);
    assert_eq!(
        j_i2["result"]["replaced"],
        serde_json::json!(["wurda-inscriptions-2026.12.01-1.wpk"])
    );
    assert!(
        !data_dir
            .join("wurda-inscriptions-2026.12.01-1.wpk")
            .exists()
    );
    assert!(
        data_dir
            .join("wurda-lexicon-gem-pro-2026.10.01-1.wpk")
            .exists()
    );

    // Discover both packs solely via WURDA_DATA.
    let atts = run_cli(&["attests", "harjaz"], &[("WURDA_DATA", data_str)]);
    assert_eq!(
        atts.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&atts.stderr)
    );
    let atts_txt = String::from_utf8_lossy(&atts.stdout);
    assert!(atts_txt.contains("DR 207"), "{atts_txt}");
    assert!(atts_txt.contains("harja"), "{atts_txt}");

    let srch = run_cli(&["search", "--attested-only"], &[("WURDA_DATA", data_str)]);
    assert_eq!(
        srch.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&srch.stderr)
    );
    let srch_txt = String::from_utf8_lossy(&srch.stdout);
    assert!(srch_txt.contains("harjaz"), "{srch_txt}");
    assert!(!srch_txt.contains("swerdą"), "{srch_txt}");
}

#[cfg(not(feature = "authoring"))]
#[test]
fn cli_only_data_extract_explains_required_feature() {
    let out = run_cli(
        &[
            "data",
            "extract",
            "--dump",
            "in.jsonl.gz",
            "--out",
            "out.zst",
        ],
        &[],
    );
    assert_eq!(out.status.code(), Some(4));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("authoring"),
        "expected error mentioning `authoring`, got: {stderr}"
    );

    let out_json = run_cli(
        &[
            "--json",
            "data",
            "extract",
            "--dump",
            "in.jsonl.gz",
            "--out",
            "out.zst",
        ],
        &[],
    );
    assert_eq!(out_json.status.code(), Some(4));
    let env = parse_json(&out_json);
    assert_eq!(env["ok"], false);
    assert_eq!(env["error"]["code"], "not_available");
    assert!(
        env["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("authoring")
    );
}

fn find_real_signed_packs_dir() -> Option<PathBuf> {
    let lex = "wurda-lexicon-gem-pro-2026.10.01-1.wpk";
    let ins = "wurda-inscriptions-2026.12.20-1.wpk";
    let has_all = |dir: &Path| {
        dir.join(lex).is_file()
            && dir.join(format!("{lex}.minisig")).is_file()
            && dir.join(ins).is_file()
            && dir.join(format!("{ins}.minisig")).is_file()
    };

    if let Some(env_dir) = std::env::var_os("WURDA_REAL_PACKS_DIR") {
        let p = PathBuf::from(env_dir);
        if has_all(&p) {
            return Some(p);
        }
    }
    None
}

#[test]
fn cli_only_installs_real_signed_packs_when_available() {
    let Some(real_dir) = find_real_signed_packs_dir() else {
        return;
    };
    let tmp = TempDir::new("data-install-real");
    let data_dir = tmp.path().join("data");
    let data_str = data_dir.to_str().expect("utf8");

    let lex = real_dir.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
    let ins = real_dir.join("wurda-inscriptions-2026.12.20-1.wpk");

    let out_lex = run_cli(
        &["--json", "data", "install", lex.to_str().expect("utf8")],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(
        out_lex.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out_lex.stderr)
    );
    let j_lex = parse_json(&out_lex);
    assert_eq!(j_lex["result"]["signed"], true);
    assert_eq!(j_lex["result"]["data_version"], "2026.10.01-1");
    assert!(
        !String::from_utf8_lossy(&out_lex.stderr).contains("unsigned"),
        "unexpected unsigned warning: {}",
        String::from_utf8_lossy(&out_lex.stderr)
    );

    let out_ins = run_cli(
        &["--json", "data", "install", ins.to_str().expect("utf8")],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(
        out_ins.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out_ins.stderr)
    );
    let j_ins = parse_json(&out_ins);
    assert_eq!(j_ins["result"]["signed"], true);
    assert_eq!(j_ins["result"]["data_version"], "2026.12.20-1");
    assert!(
        !String::from_utf8_lossy(&out_ins.stderr).contains("unsigned"),
        "unexpected unsigned warning: {}",
        String::from_utf8_lossy(&out_ins.stderr)
    );

    let atts = run_cli(&["attests", "harjaz"], &[("WURDA_DATA", data_str)]);
    assert_eq!(atts.status.code(), Some(0));
    let atts_txt = String::from_utf8_lossy(&atts.stdout);
    assert!(atts_txt.contains("DR 207"), "{atts_txt}");
    assert!(atts_txt.contains("Bo KJ73"), "{atts_txt}");

    let srch = run_cli(
        &["search", "--attested-only", "--limit", "100"],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(srch.status.code(), Some(0));
    let srch_txt = String::from_utf8_lossy(&srch.stdout);
    assert!(srch_txt.contains("75 results."), "{srch_txt}");
}

#[test]
fn data_install_keeps_gem_pro_and_non_packs_side_by_side() {
    let tmp = TempDir::new("data-install-side-by-side");
    let data_dir = tmp.path().join("data");
    let data_str = data_dir.to_str().expect("utf8");

    let gem_path = tmp.path().join("wurda-lexicon-gem-pro-2026.10.01-3.wpk");
    fs::write(&gem_path, build_lexicon_pack("2026.10.01-3")).expect("write gem-pro pack");

    let non_src = SourceInput::Work {
        work: "zoega-1910".to_owned(),
        locator: "1910".to_owned(),
    };
    let rev = ReviewInput {
        status: wurda_lexicon::ReviewStatus::Imported,
        by: None,
        date: None,
    };
    let non_bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.24-1".to_owned(),
            languages: vec!["non".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Test Old Norse fixture".to_owned(),
            builder_version: "0.3.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![EntryInput {
            id: "non/lurkr-1".to_owned(),
            lang: "non".to_owned(),
            lemma: "lurkr".to_owned(),
            pos: wurda_lexicon::Pos::Noun,
            affix: None,
            gender: Some(wurda_lexicon_builder::FactInput {
                value: wurda_lexicon::Gender::Masc,
                source: non_src.clone(),
                review: rev.clone(),
            }),
            class: Some(wurda_lexicon_builder::FactInput {
                value: "noun.a.m".to_owned(),
                source: non_src.clone(),
                review: rev.clone(),
            }),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "cudgel".to_owned(),
                    source: non_src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![non_src],
            review: rev,
            forms: vec![],
            etymology: EtymologyInput::default(),
        }],
        redirects: vec![],
    })
    .expect("build non pack");
    let non_path = tmp.path().join("wurda-lexicon-non-2026.12.24-1.wpk");
    fs::write(&non_path, non_bytes).expect("write non pack");

    let out_gem = run_cli(
        &[
            "--json",
            "data",
            "install",
            gem_path.to_str().expect("utf8"),
        ],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(out_gem.status.code(), Some(0));

    let out_non = run_cli(
        &[
            "--json",
            "data",
            "install",
            non_path.to_str().expect("utf8"),
        ],
        &[("WURDA_DATA", data_str)],
    );
    assert_eq!(out_non.status.code(), Some(0));
    let j_non = parse_json(&out_non);
    assert_eq!(j_non["result"]["replaced"], serde_json::json!([]));

    assert!(
        data_dir
            .join("wurda-lexicon-gem-pro-2026.10.01-3.wpk")
            .exists()
    );
    assert!(data_dir.join("wurda-lexicon-non-2026.12.24-1.wpk").exists());

    let info = run_cli(&["--json", "info"], &[("WURDA_DATA", data_str)]);
    assert_eq!(info.status.code(), Some(0));
    let j_info = parse_json(&info);
    assert_eq!(j_info["result"]["packs"].as_array().map(Vec::len), Some(2));
}
