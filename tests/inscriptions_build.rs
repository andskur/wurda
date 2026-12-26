mod common;

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

use minisign::KeyPair;
use serde_json::{Value, json};
use wurda::inscriptions::InscriptionsPack;

use self::common::{TempDir, parse_json, run_cli};

fn fixture_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixture")
        .leak()
}

fn write_gzip(path: &Path, data: &[u8]) {
    let mut out = vec![0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0x00, 0xff];
    let chunks: Vec<&[u8]> = if data.is_empty() {
        vec![&[]]
    } else {
        data.chunks(u16::MAX as usize).collect()
    };
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_final = u8::from(idx + 1 == chunks.len());
        out.push(is_final);
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    out.extend_from_slice(&(!crc).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    fs::write(path, out).expect("write gzip");
}

fn build_fixture_lexicon(tmp_root: &Path) -> std::path::PathBuf {
    let fix = fixture_dir();
    let raw_jsonl = fs::read(fix.join("gem-pro-subset.jsonl")).expect("read subset");
    let raw_gz = tmp_root.join("gem-pro-subset.jsonl.gz");
    write_gzip(&raw_gz, &raw_jsonl);

    let repo_dir = tmp_root.join("lex-repo");
    fs::create_dir_all(repo_dir.join("config")).expect("mkdir config");
    fs::create_dir_all(repo_dir.join("ids")).expect("mkdir ids");
    fs::copy(
        fix.join("ids/gem-pro.tsv"),
        repo_dir.join("ids/gem-pro.tsv"),
    )
    .expect("copy ids");

    let extract_zst = repo_dir.join("gem-pro-subset.jsonl.zst");
    let ex = run_cli(
        &[
            "--json",
            "data",
            "extract",
            "--dump",
            raw_gz.to_str().expect("utf8"),
            "--out",
            extract_zst.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(ex.status.code(), Some(0));
    let ev = parse_json(&ex);
    let zst_sha = ev["result"]["extract_sha256"].as_str().expect("zst sha");
    let content_sha = ev["result"]["extract_content_sha256"]
        .as_str()
        .expect("content sha");
    let committed_cfg = fs::read_to_string(fix.join("config/build.toml")).expect("read build.toml");
    let temp_cfg = committed_cfg.replacen(
        &format!("extract_sha256 = \"{content_sha}\""),
        &format!("extract_sha256 = \"{zst_sha}\""),
        1,
    );
    let cfg_path = repo_dir.join("config/build.toml");
    fs::write(&cfg_path, temp_cfg).expect("write temp build.toml");

    let out_dir = tmp_root.join("lex-dist");
    let build = run_cli(
        &[
            "--json",
            "build",
            "lexicon",
            "--config",
            cfg_path.to_str().expect("utf8"),
            "--preview",
            "--data-version",
            "2026.10.01-1",
            "--build-date",
            "2026-10-30",
            "--out",
            out_dir.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(build.status.code(), Some(0));
    std::path::PathBuf::from(
        parse_json(&build)["result"]["pack_path"]
            .as_str()
            .expect("pack_path"),
    )
}

fn minimal_schema() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "additionalProperties": false,
        "required": ["format_version", "id", "signum", "rundata_signum", "other_signa", "object", "dating", "inscription", "readings", "tokens", "source"],
        "properties": {
            "format_version": { "const": 1 },
            "id": { "type": "string", "minLength": 1 },
            "signum": { "type": "string", "minLength": 1 },
            "rundata_signum": { "type": "string", "minLength": 1 },
            "other_signa": { "type": "array", "items": { "type": "string" } },
            "object": { "type": "object" },
            "dating": { "type": "object" },
            "inscription": { "type": "object" },
            "readings": { "type": "array" },
            "tokens": { "type": "array" },
            "source": { "type": "object" }
        }
    })
}

fn write_corpus(root: &Path, entry_id: &str, include_bad_schema: bool) {
    fs::create_dir_all(root.join("config")).expect("mkdir config");
    fs::create_dir_all(root.join("schemas")).expect("mkdir schemas");
    fs::create_dir_all(root.join("inscriptions")).expect("mkdir inscriptions");

    let sha = "7ca23e9ef9355581bacb7dcffe00bf19bbfd67c1f4d4225291b1f0c1f5c3ed2b";
    fs::write(
        root.join("config/source.json"),
        serde_json::to_string_pretty(&json!({
            "database": "Samnordisk runtextdatabas (Scandinavian Runic-text Database), Uppsala University",
            "version": "Rundata 3.1",
            "archive": "srd2014.zip",
            "sha256": sha,
            "downloaded": "2026-12-19",
            "official_url": "https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas",
            "licence": "ODbL-1.0 AND DbCL-1.0",
            "attribution": "Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas"
        }))
        .expect("json"),
    )
    .expect("write source.json");
    fs::write(
        root.join("schemas/inscription.schema.json"),
        serde_json::to_string_pretty(&minimal_schema()).expect("json"),
    )
    .expect("write schema");
    fs::write(
        root.join("reviewers.yaml"),
        "reviewers:\n  andskur:\n    role: maintainer\n",
    )
    .expect("write reviewers.yaml");

    let rec = if include_bad_schema {
        json!({ "id": "broken", "unexpected_field": true })
    } else {
        json!({
            "format_version": 1,
            "id": "dr-207",
            "signum": "DR 207",
            "rundata_signum": "DR 207 U",
            "other_signa": ["KJ 26"],
            "object": {
                "type": "kam",
                "object_type_sv": "kam",
                "object_type_en": "comb",
                "material_type": "ben/horn",
                "material_type_sv": "ben/horn",
                "material_type_en": "bone/horn",
                "material": "ben",
                "material_sv": "ben",
                "material_en": "bone",
                "find_place": {
                    "place": "Vimose",
                    "parish": "Næsbyhoved Broby sn",
                    "district": "Odense hd, Fyn",
                    "municipality": "Odense",
                    "country": "DK"
                },
                "current_location": "Nationalmuseet (22657)",
                "lost": false
            },
            "dating": {
                "text": "U ca 160 (Imer 2007)",
                "period": "proto_norse",
                "year_from": 160,
                "year_to": 160
            },
            "inscription": {
                "transliteration": "harja -?",
                "ornamental": false,
                "sections": [
                    {
                        "label": "A",
                        "variant_group": null,
                        "period": "proto_norse",
                        "lines": [{ "index": 0, "text": "harja -?" }]
                    }
                ]
            },
            "readings": [
                {
                    "kind": "fornspr",
                    "language_label": "urnordisk",
                    "text": "\"Harja.",
                    "source": { "database": "Rundata 3.1", "file": "FORNSPR", "signum": "DR 207 U" }
                },
                {
                    "kind": "english",
                    "language_label": "en",
                    "text": "Harja.",
                    "source": { "database": "Rundata 3.1", "file": "ENGLISH", "signum": "DR 207 U" }
                }
            ],
            "tokens": [
                {
                    "index": 0,
                    "section": "A",
                    "raw": "harja",
                    "span": { "start": 0, "end": 5 },
                    "normalised": "harja",
                    "links": [
                        {
                            "entry": entry_id,
                            "kind": "direct",
                            "basis": "sources_agree",
                            "status": "accepted",
                            "matched_form": "harja",
                            "sources": [
                                { "kind": "rundata", "database": "Rundata 3.1", "file": "RUNTEXT", "signum": "DR 207 U" },
                                { "kind": "wiktionary", "page": "Reconstruction:Proto-Germanic/harjaz", "url": "https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/harjaz", "dump_date": "2026-10-01", "lexicon_pack": "2026.10.01-1" }
                            ]
                        },
                        {
                            "entry": entry_id,
                            "kind": "compound",
                            "basis": "analyser",
                            "status": "proposed",
                            "matched_form": "harja",
                            "why": "synthetic proposal that must be stripped",
                            "sources": [
                                { "kind": "rundata", "database": "Rundata 3.1", "file": "RUNTEXT", "signum": "DR 207 U" }
                            ]
                        }
                    ],
                    "unlinked_reason": null
                },
                {
                    "index": 1,
                    "section": "A",
                    "raw": "-?",
                    "span": { "start": 6, "end": 8 },
                    "normalised": null,
                    "links": [],
                    "unlinked_reason": "lacuna"
                }
            ],
            "source": {
                "database": "Samnordisk runtextdatabas (Scandinavian Runic-text Database), Uppsala University",
                "version": "Rundata 3.1",
                "archive": "srd2014.zip",
                "sha256": sha,
                "downloaded": "2026-12-19",
                "url": "https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas",
                "licence": "ODbL-1.0 AND DbCL-1.0"
            }
        })
    };
    fs::write(
        root.join("inscriptions/dr-207.json"),
        serde_json::to_string_pretty(&rec).expect("json"),
    )
    .expect("write dr-207.json");
}

#[test]
fn build_inscriptions_is_reproducible_strips_proposals_and_reports_lacunae() {
    let tmp = TempDir::new("ins-build-ok");
    let lex_wpk = build_fixture_lexicon(tmp.path());
    let corpus = tmp.path().join("corpus");
    write_corpus(&corpus, "gem-pro/swerda-1", false);

    let out1 = tmp.path().join("out1");
    let out2 = tmp.path().join("out2");
    for out in [&out1, &out2] {
        let res = run_cli(
            &[
                "--json",
                "build",
                "inscriptions",
                "--corpus",
                corpus.to_str().expect("utf8"),
                "--lexicon",
                lex_wpk.to_str().expect("utf8"),
                "--out",
                out.to_str().expect("utf8"),
                "--data-version",
                "2026.12.19-1",
            ],
            &[],
        );
        assert_eq!(
            res.status.code(),
            Some(0),
            "stdout: {}\nstderr: {}",
            String::from_utf8_lossy(&res.stdout),
            String::from_utf8_lossy(&res.stderr)
        );
        let env = parse_json(&res);
        assert_eq!(env["command"], "build inscriptions");
        assert_eq!(env["result"]["inscriptions"], 1);
        assert_eq!(env["result"]["accepted_direct"], 1);
        assert_eq!(env["result"]["accepted_compound"], 0);
        assert_eq!(env["result"]["stripped_proposed"], 1);
        assert_eq!(env["result"]["unconvertible_tokens"], 1);
        assert_eq!(env["result"]["exempt_tokens_by_reason"]["lacuna"], 1);
    }
    let report_md = fs::read_to_string(out1.join("report.md")).expect("read report.md");
    assert!(report_md.contains("## Exempt tokens by reason"));
    assert!(report_md.contains("| `lacuna` | 1 |"));

    let b1 = fs::read(out1.join("wurda-inscriptions-2026.12.19-1.wpk")).expect("read pack 1");
    let b2 = fs::read(out2.join("wurda-inscriptions-2026.12.19-1.wpk")).expect("read pack 2");
    assert_eq!(b1, b2, "inscriptions pack build must be byte-reproducible");

    let opened = InscriptionsPack::open(Arc::from(b1)).expect("open pack");
    let hits = opened.links_for_entry("gem-pro/swerda-1");
    assert_eq!(hits.len(), 1, "proposed link must not enter pack");
    assert_eq!(hits[0].0.signum, "DR 207");
    assert_eq!(hits[0].2.kind, "direct");

    let ver = run_cli(
        &[
            "--json",
            "verify",
            "--unsigned",
            out1.join("wurda-inscriptions-2026.12.19-1.wpk")
                .to_str()
                .expect("utf8"),
        ],
        &[],
    );
    assert_eq!(ver.status.code(), Some(0));
    assert_eq!(parse_json(&ver)["result"]["kind"], "inscriptions_pack");

    // Verify manifest.json was emitted, can be signed, and verifies with --require-packs.
    let manifest_path = out1.join("manifest.json");
    assert!(
        manifest_path.is_file(),
        "manifest.json must be emitted for YYYY.MM.DD-N versions"
    );
    let sums = fs::read_to_string(out1.join("SHA256SUMS")).expect("read SHA256SUMS");
    assert!(sums.contains("manifest.json"));
    let uns_manifest = run_cli(
        &[
            "--json",
            "verify",
            "--unsigned",
            "--require-packs",
            manifest_path.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(
        uns_manifest.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&uns_manifest.stdout),
        String::from_utf8_lossy(&uns_manifest.stderr)
    );
    assert_eq!(
        parse_json(&uns_manifest)["result"]["verified_packs"],
        json!(["inscriptions-gmq-pro"])
    );

    let key_dir = tmp.path().join("keys");
    fs::create_dir_all(&key_dir).expect("mkdir keys");
    let pk_path = key_dir.join("test.pub");
    let sk_path = key_dir.join("test.key");
    KeyPair::generate_and_write_encrypted_keypair(
        File::create(&pk_path).expect("pub"),
        File::create(&sk_path).expect("key"),
        Some("wurda-test-key-do-not-trust"),
        Some("pw".to_owned()),
    )
    .expect("generate test keypair");

    let mut sign_cmd = Command::new(env!("CARGO_BIN_EXE_wurda"));
    sign_cmd
        .args([
            "--json",
            "sign",
            out1.join("wurda-inscriptions-2026.12.19-1.wpk")
                .to_str()
                .expect("utf8"),
            manifest_path.to_str().expect("utf8"),
            "--key",
            sk_path.to_str().expect("utf8"),
        ])
        .env_remove("CI")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = sign_cmd.spawn().expect("spawn sign");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"pw\n")
        .expect("write pw");
    let sign_out = child.wait_with_output().expect("wait sign");
    assert_eq!(
        sign_out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&sign_out.stderr)
    );

    let signed_ver = run_cli(
        &[
            "--json",
            "verify",
            "--require-packs",
            manifest_path.to_str().expect("utf8"),
            "--pubkey",
            pk_path.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(
        signed_ver.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&signed_ver.stdout),
        String::from_utf8_lossy(&signed_ver.stderr)
    );
    assert_eq!(
        parse_json(&signed_ver)["result"]["verified_packs"],
        json!(["inscriptions-gmq-pro"])
    );
}

#[test]
fn build_inscriptions_fails_on_unknown_entry_and_broken_schema() {
    let tmp = TempDir::new("ins-build-err");
    let lex_wpk = build_fixture_lexicon(tmp.path());

    let bad_entry_corpus = tmp.path().join("bad-entry");
    write_corpus(&bad_entry_corpus, "gem-pro/doesnotexist-1", false);
    let r1 = run_cli(
        &[
            "--json",
            "build",
            "inscriptions",
            "--corpus",
            bad_entry_corpus.to_str().expect("utf8"),
            "--lexicon",
            lex_wpk.to_str().expect("utf8"),
            "--out",
            tmp.path().join("out-bad-entry").to_str().expect("utf8"),
            "--data-version",
            "2026.12.19-1",
        ],
        &[],
    );
    assert_eq!(r1.status.code(), Some(5));
    assert_eq!(parse_json(&r1)["error"]["code"], "build_failed");

    let bad_schema_corpus = tmp.path().join("bad-schema");
    write_corpus(&bad_schema_corpus, "gem-pro/swerda-1", true);
    let r2 = run_cli(
        &[
            "--json",
            "build",
            "inscriptions",
            "--corpus",
            bad_schema_corpus.to_str().expect("utf8"),
            "--lexicon",
            lex_wpk.to_str().expect("utf8"),
            "--out",
            tmp.path().join("out-bad-schema").to_str().expect("utf8"),
            "--data-version",
            "2026.12.19-1",
        ],
        &[],
    );
    assert_eq!(r2.status.code(), Some(5));
    assert_eq!(parse_json(&r2)["error"]["code"], "build_failed");

    let bad_translit_corpus = tmp.path().join("bad-translit");
    write_corpus(&bad_translit_corpus, "gem-pro/swerda-1", false);
    let dr_path = bad_translit_corpus.join("inscriptions/dr-207.json");
    let mut rec: Value =
        serde_json::from_slice(&fs::read(&dr_path).expect("read dr-207")).expect("parse dr-207");
    rec["inscription"]["transliteration"] = json!("harxja -?");
    rec["inscription"]["sections"][0]["lines"][0]["text"] = json!("harxja -?");
    rec["tokens"][0]["raw"] = json!("harxja");
    rec["tokens"][0]["span"] = json!({ "start": 0, "end": 6 });
    rec["tokens"][0]["normalised"] = json!("harxja");
    rec["tokens"][1]["span"] = json!({ "start": 7, "end": 9 });
    fs::write(&dr_path, serde_json::to_string_pretty(&rec).expect("json")).expect("write dr-207");
    let r3 = run_cli(
        &[
            "--json",
            "build",
            "inscriptions",
            "--corpus",
            bad_translit_corpus.to_str().expect("utf8"),
            "--lexicon",
            lex_wpk.to_str().expect("utf8"),
            "--out",
            tmp.path().join("out-bad-translit").to_str().expect("utf8"),
            "--data-version",
            "2026.12.19-1",
        ],
        &[],
    );
    assert_eq!(r3.status.code(), Some(5));
    assert_eq!(parse_json(&r3)["error"]["code"], "build_failed");

    // A corrupt raw transliteration must fail even when `normalised` looks clean.
    let bad_raw_corpus = tmp.path().join("bad-raw-translit");
    write_corpus(&bad_raw_corpus, "gem-pro/swerda-1", false);
    let raw_dr_path = bad_raw_corpus.join("inscriptions/dr-207.json");
    let mut raw_rec: Value =
        serde_json::from_slice(&fs::read(&raw_dr_path).expect("read dr-207")).expect("parse");
    raw_rec["inscription"]["transliteration"] = json!("harxja -?");
    raw_rec["inscription"]["sections"][0]["lines"][0]["text"] = json!("harxja -?");
    raw_rec["tokens"][0]["raw"] = json!("harxja");
    raw_rec["tokens"][0]["span"] = json!({ "start": 0, "end": 6 });
    raw_rec["tokens"][0]["normalised"] = json!("harja");
    raw_rec["tokens"][1]["span"] = json!({ "start": 7, "end": 9 });
    fs::write(
        &raw_dr_path,
        serde_json::to_string_pretty(&raw_rec).expect("json"),
    )
    .expect("write dr-207");
    let r4 = run_cli(
        &[
            "--json",
            "build",
            "inscriptions",
            "--corpus",
            bad_raw_corpus.to_str().expect("utf8"),
            "--lexicon",
            lex_wpk.to_str().expect("utf8"),
            "--out",
            tmp.path().join("out-bad-raw").to_str().expect("utf8"),
            "--data-version",
            "2026.12.19-1",
        ],
        &[],
    );
    assert_eq!(r4.status.code(), Some(5));
    assert_eq!(parse_json(&r4)["error"]["code"], "build_failed");
}

#[test]
fn build_inscriptions_manifest_uses_corpus_source_metadata_and_format_min_sdk() {
    let tmp = TempDir::new("ins-manifest-continental");
    let lex_wpk = build_fixture_lexicon(tmp.path());
    let corpus = tmp.path().join("continental-corpus");
    write_corpus(&corpus, "gem-pro/swerda-1", false);

    let sha = "7ca23e9ef9355581bacb7dcffe00bf19bbfd67c1f4d4225291b1f0c1f5c3ed2b";
    fs::write(
        corpus.join("config/source.json"),
        serde_json::to_string_pretty(&json!({
            "corpus_id": "continental",
            "corpus_label": "Germany and neighbours",
            "pack_prefix": "wurda-inscriptions-continental",
            "release_repo": "andskur/wurda-inscriptions-continental",
            "manifest_name": "inscriptions-continental",
            "language": "und",
            "database": "RunesDB.de find data",
            "version": "2025-11-05",
            "archive": "merged_lido.xml",
            "sha256": sha,
            "downloaded": "2026-12-24",
            "official_url": "https://zenodo.org/records/17531311",
            "licence": "CC-BY-SA-4.0",
            "attribution": "Based on RunesDB.de find data, CC BY-SA 4.0."
        }))
        .expect("json"),
    )
    .expect("write source.json");

    let out = tmp.path().join("out-continental");
    let res = run_cli(
        &[
            "--json",
            "build",
            "inscriptions",
            "--corpus",
            corpus.to_str().expect("utf8"),
            "--lexicon",
            lex_wpk.to_str().expect("utf8"),
            "--out",
            out.to_str().expect("utf8"),
            "--data-version",
            "2026.12.24-2",
        ],
        &[],
    );
    assert_eq!(
        res.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&res.stdout),
        String::from_utf8_lossy(&res.stderr)
    );

    let manifest: Value =
        serde_json::from_slice(&fs::read(out.join("manifest.json")).expect("read manifest"))
            .expect("parse manifest");
    assert_eq!(manifest["min_sdk"], "0.7.0");
    assert_eq!(manifest["packs"][0]["name"], "inscriptions-continental");
    assert_eq!(manifest["packs"][0]["language"], "und");
    assert_eq!(manifest["packs"][0]["format"], "2.0");
    assert_eq!(
        manifest["packs"][0]["url"],
        "https://github.com/andskur/wurda-inscriptions-continental/releases/download/2026.12.24-2/wurda-inscriptions-continental-2026.12.24-2.wpk"
    );

    // Non-scandinavia corpus without release_repo must fail cleanly rather than emitting a 404 Rundata URL.
    let missing_repo_corpus = tmp.path().join("missing-repo-corpus");
    write_corpus(&missing_repo_corpus, "gem-pro/swerda-1", false);
    fs::write(
        missing_repo_corpus.join("config/source.json"),
        serde_json::to_string_pretty(&json!({
            "corpus_id": "continental",
            "corpus_label": "Germany and neighbours",
            "pack_prefix": "wurda-inscriptions-continental",
            "database": "RunesDB.de find data",
            "version": "2025-11-05",
            "archive": "merged_lido.xml",
            "sha256": sha,
            "downloaded": "2026-12-24",
            "official_url": "https://zenodo.org/records/17531311",
            "licence": "CC-BY-SA-4.0",
            "attribution": "Based on RunesDB.de find data, CC BY-SA 4.0."
        }))
        .expect("json"),
    )
    .expect("write source.json");

    let bad_res = run_cli(
        &[
            "--json",
            "build",
            "inscriptions",
            "--corpus",
            missing_repo_corpus.to_str().expect("utf8"),
            "--lexicon",
            lex_wpk.to_str().expect("utf8"),
            "--out",
            tmp.path().join("out-missing-repo").to_str().expect("utf8"),
            "--data-version",
            "2026.12.24-2",
        ],
        &[],
    );
    assert_eq!(bad_res.status.code(), Some(5));
    let bad_err = parse_json(&bad_res);
    assert_eq!(bad_err["error"]["code"], "build_failed");
    assert!(
        bad_err["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("release_repo"),
        "expected release_repo in error message, got: {bad_err}"
    );

    // Compressed v2.1 packs must require a newer SDK than released 0.7.0.
    let out_compressed = tmp.path().join("out-continental-zstd");
    let res_compressed = run_cli(
        &[
            "--json",
            "build",
            "inscriptions",
            "--corpus",
            corpus.to_str().expect("utf8"),
            "--lexicon",
            lex_wpk.to_str().expect("utf8"),
            "--out",
            out_compressed.to_str().expect("utf8"),
            "--data-version",
            "2026.12.24-3",
            "--compress",
        ],
        &[],
    );
    assert_eq!(
        res_compressed.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&res_compressed.stdout),
        String::from_utf8_lossy(&res_compressed.stderr)
    );
    let manifest_v21: Value = serde_json::from_slice(
        &fs::read(out_compressed.join("manifest.json")).expect("read v2.1 manifest"),
    )
    .expect("parse v2.1 manifest");
    assert_eq!(manifest_v21["packs"][0]["format"], "2.1");
    assert_eq!(manifest_v21["min_sdk"], "0.8.0");
}

#[test]
fn build_inscriptions_reads_a_corpus_in_another_script() {
    let tmp = TempDir::new("ins-futhorc");
    let lex_wpk = build_fixture_lexicon(tmp.path());
    let corpus = tmp.path().join("futhorc-corpus");
    write_corpus(&corpus, "gem-pro/swerda-1", false);

    // The letters c and œ have a rune in the Anglo-Saxon row only, and this source writes j as ᴊ.
    let record_path = corpus.join("inscriptions/dr-207.json");
    let record = fs::read_to_string(&record_path)
        .expect("read record")
        .replace("harja -?", "cœᴊ -?")
        .replace("\"raw\": \"harja\"", "\"raw\": \"cœᴊ\"")
        .replace("\"harja\"", "\"cœj\"")
        .replace("\"end\": 5", "\"end\": 6")
        .replace("\"start\": 6", "\"start\": 7")
        .replace("\"end\": 8", "\"end\": 9");
    fs::write(&record_path, record).expect("write record");

    let build = |out: &str| {
        run_cli(
            &[
                "--json",
                "build",
                "inscriptions",
                "--corpus",
                corpus.to_str().expect("utf8"),
                "--lexicon",
                lex_wpk.to_str().expect("utf8"),
                "--out",
                tmp.path().join(out).to_str().expect("utf8"),
                "--data-version",
                "2026.12.25-1",
            ],
            &[],
        )
    };
    assert_eq!(build("out-elder").status.code(), Some(5));

    let config_path = corpus.join("config/source.json");
    let mut config: Value =
        serde_json::from_slice(&fs::read(&config_path).expect("read config")).expect("json");
    config["script"] = json!("anglo-frisian-futhorc");
    config["orthography"] = json!("futhorc.old-english");
    fs::write(&config_path, config.to_string()).expect("write config");
    assert_eq!(build("out-letters").status.code(), Some(5));

    config["letters"] = json!({ "ᴊ": "j" });
    fs::write(&config_path, config.to_string()).expect("write config");
    let res = build("out-futhorc");
    assert_eq!(
        res.status.code(),
        Some(0),
        "stdout: {}",
        String::from_utf8_lossy(&res.stdout)
    );
}
