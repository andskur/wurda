mod common;

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use jsonschema::Validator;
use minisign::KeyPair;
use serde_json::{Value, json};
use wurda_lexicon_builder::{IdMap, ImportConfig, import_jsonl, parse_entry_id};
use wurda_morphology::Morphology;

use self::common::{TempDir, parse_json, run_cli};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture")
}

fn vectors_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors")
}

fn schema_validator() -> Validator {
    let schema_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json");
    let raw = fs::read_to_string(&schema_path).expect("read envelope.schema.json");
    let schema: Value = serde_json::from_str(&raw).expect("parse envelope.schema.json");
    jsonschema::draft202012::new(&schema).expect("compile envelope.schema.json")
}

fn assert_matches_schema(validator: &Validator, instance: &Value, label: &str) {
    let msgs: Vec<String> = validator
        .iter_errors(instance)
        .map(|e| format!("{e} at {}", e.instance_path()))
        .collect();
    assert!(
        msgs.is_empty(),
        "schema validation failed for {label}: {}",
        msgs.join("; ")
    );
}

fn assert_rejects_schema(validator: &Validator, instance: &Value, label: &str) {
    assert!(
        validator.validate(instance).is_err(),
        "expected schema validation to reject invalid payload '{label}'"
    );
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

fn build_fixture_pack(tmp_root: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let fix = fixture_dir();
    let raw_jsonl = fs::read(fix.join("gem-pro-subset.jsonl")).expect("read gem-pro-subset.jsonl");
    let raw_gz = tmp_root.join("gem-pro-subset.jsonl.gz");
    write_gzip(&raw_gz, &raw_jsonl);

    let repo_dir = tmp_root.join("repo");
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

    let committed_cfg =
        fs::read_to_string(fix.join("config/build.toml")).expect("read fixture build.toml");
    assert!(
        committed_cfg.contains(content_sha),
        "fixture config/build.toml extract_content_sha256 must match gem-pro-subset.jsonl ({content_sha})"
    );
    let orig_sha = format!("extract_sha256 = \"{content_sha}\"");
    let temp_cfg = committed_cfg.replacen(&orig_sha, &format!("extract_sha256 = \"{zst_sha}\""), 1);
    let cfg_path = repo_dir.join("config/build.toml");
    fs::write(&cfg_path, temp_cfg).expect("write temp build.toml");

    let out_dir = tmp_root.join("dist");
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
    assert_eq!(
        build.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let wpk_path = PathBuf::from(
        parse_json(&build)["result"]["pack_path"]
            .as_str()
            .expect("pack_path"),
    );
    (wpk_path, cfg_path, out_dir)
}

fn run_cli_stdin(args: &[&str], stdin_bytes: &[u8]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wurda"));
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd.env_remove("WURDA_DATA");
    cmd.env_remove("CI");
    let mut child = cmd.spawn().expect("spawn wurda");
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(stdin_bytes).expect("write stdin");
    }
    child.wait_with_output().expect("wait wurda")
}

#[test]
fn cross_engine_id_alignment_on_fixture_subset() {
    let fix = fixture_dir();
    let subset_bytes = fs::read(fix.join("gem-pro-subset.jsonl")).expect("read subset");
    let mut imported = import_jsonl(
        subset_bytes.as_slice(),
        &ImportConfig {
            dump_date: "2026-10-01".to_owned(),
            lang_code: "gem-pro".to_owned(),
        },
    )
    .expect("import_jsonl");
    assert_eq!(imported.imported.len(), 29);

    let id_tsv = fs::read_to_string(fix.join("ids/gem-pro.tsv")).expect("read ids/gem-pro.tsv");
    let mut id_map = IdMap::from_tsv_str(&id_tsv).expect("IdMap::from_tsv_str");
    let report = id_map
        .assign_ids(&mut imported.imported, "gem-pro", "2026-10-30")
        .expect("assign_ids");
    assert_eq!(report.assigned, 29);
    assert!(report.pending_new.is_empty());
    assert!(report.ambiguous_records.is_empty());

    let morph = Morphology::builtin();
    for item in &imported.imported {
        let id = item.entry.id.as_str();
        assert!(parse_entry_id(id).is_ok(), "invalid entry ID {id}");
        assert!(id_map.get(id).is_some(), "missing {id} in fixture IdMap");
        let filtered = morph
            .filter_accepted_differences("gem-pro", id, Vec::new())
            .expect("filter_accepted_differences");
        assert!(filtered.is_empty());
    }
    for acc in morph.accepted("gem-pro").expect("accepted") {
        assert!(
            parse_entry_id(&acc.entry_id).is_ok(),
            "morphology accepted.toml entry ID '{}' invalid",
            acc.entry_id
        );
    }
}

#[test]
fn stored_conformance_vectors_check_drift_and_schemas() {
    let fix = fixture_dir();
    let license = fs::read_to_string(fix.join("LICENSE")).expect("read fixture LICENSE");
    assert!(license.contains("Attribution-ShareAlike 4.0"));
    let attribution =
        fs::read_to_string(fix.join("ATTRIBUTION.md")).expect("read fixture ATTRIBUTION.md");
    assert!(attribution.contains("2026-10-01"));
    assert!(attribution.contains("CC BY-SA 4.0"));
    assert!(attribution.contains("kaikki.org"));
    assert!(!attribution.contains("ProtoGermanicDictionary"));

    let validator = schema_validator();
    let tmp = TempDir::new("conformance");
    let empty_home = tmp.path().join("empty_home");
    fs::create_dir_all(&empty_home).expect("mkdir empty_home");
    let empty_home_str = empty_home.to_str().expect("utf8");
    let (wpk_path, cfg_path, out_dir) = build_fixture_pack(tmp.path());
    let vec_dir = vectors_dir();

    // 1. Check all stored conformance vectors byte-for-byte with auto-discovered `<DIR>/cases`.
    let chk = run_cli(
        &[
            "--json",
            "--pack",
            wpk_path.to_str().expect("utf8"),
            "vectors",
            "check",
            vec_dir.to_str().expect("utf8"),
        ],
        &[("HOME", empty_home_str), ("XDG_DATA_HOME", empty_home_str)],
    );
    assert_eq!(
        chk.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&chk.stdout),
        String::from_utf8_lossy(&chk.stderr)
    );
    let chk_json = parse_json(&chk);
    assert_matches_schema(&validator, &chk_json, "vectors check");
    assert_eq!(chk_json["command"], "vectors check");
    assert_eq!(chk_json["result"]["suites"], 4);
    assert_eq!(chk_json["result"]["cases"], 103);

    // 2. Validate every stored `cli` vector envelope (from real CLI runs) and check rich morphology/verify cases.
    let cli_vec_raw = fs::read_to_string(vec_dir.join("cli.json")).expect("read cli.json");
    let cli_vec: Value = serde_json::from_str(&cli_vec_raw).expect("parse cli.json");
    for case in cli_vec["cases"].as_array().expect("cli cases") {
        let id = case["id"].as_str().expect("case id");
        assert_matches_schema(&validator, &case["response"]["envelope"], id);
        if id == "cli/verify-signed-artifact" {
            assert_eq!(case["response"]["exit_code"], 0);
            assert_eq!(
                case["response"]["envelope"]["result"]["trusted_comment"],
                "timestamp:1700000000\tfile:artifact.txt"
            );
        }
    }
    let morph_vec: Value = serde_json::from_str(
        &fs::read_to_string(vec_dir.join("morphology.json")).expect("read morphology.json"),
    )
    .expect("parse morphology.json");
    let morph_cases = morph_vec["cases"].as_array().expect("morph cases");
    let swirdis_case = morph_cases
        .iter()
        .find(|c| c["id"] == "morphology.analyse/swirdis")
        .expect("swirdis case");
    assert!(
        swirdis_case["response"]["result"]["analyses"]
            .as_array()
            .expect("analyses")
            .iter()
            .any(|a| a["lemma"] == "swerdą" && a["undone_rules"] == json!(["gem.raise-e"]))
    );
    let berana_stems = morph_cases
        .iter()
        .find(|c| c["id"] == "morphology.generate/berana-stems")
        .expect("berana-stems case");
    assert_eq!(berana_stems["response"]["ok"], true);
    let berana_rows = berana_stems["response"]["result"]["rows"]
        .as_array()
        .expect("rows");
    assert!(berana_rows.iter().any(|r| {
        r["forms"]
            .as_array()
            .expect("forms")
            .iter()
            .any(|f| f["origin"] == "Override" || !f["rules"].as_array().expect("rules").is_empty())
    }));

    // 3. Regenerate into temp dir and verify exact byte-for-byte parity against committed vectors.
    let gen_out = tmp.path().join("generated");
    let gen_res = run_cli(
        &[
            "--json",
            "--pack",
            wpk_path.to_str().expect("utf8"),
            "vectors",
            "generate",
            vec_dir.join("cases").to_str().expect("utf8"),
            "--out",
            gen_out.to_str().expect("utf8"),
        ],
        &[("HOME", empty_home_str), ("XDG_DATA_HOME", empty_home_str)],
    );
    assert_eq!(gen_res.status.code(), Some(0));
    let gen_json = parse_json(&gen_res);
    assert_matches_schema(&validator, &gen_json, "vectors generate");
    for suite in ["alphabet.json", "cli.json", "morphology.json", "sdk.json"] {
        assert_eq!(
            fs::read(gen_out.join(suite)).expect("read generated"),
            fs::read(vec_dir.join(suite)).expect("read committed"),
            "regenerated {suite} drifted from committed tests/vectors/{suite}"
        );
    }

    // 4. `--cases` rejects missing/mismatched case coverage with exit 5.
    let bad_cases = tmp.path().join("bad_cases.json");
    fs::write(
        &bad_cases,
        r#"{"suite":"alphabet","cases":[{"id":"only-one","op":"alphabet.write","request":{}}]}"#,
    )
    .expect("write bad cases");
    let mismatch = run_cli(
        &[
            "--json",
            "vectors",
            "check",
            vec_dir.join("alphabet.json").to_str().expect("utf8"),
            "--cases",
            bad_cases.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(mismatch.status.code(), Some(5));
    assert_eq!(parse_json(&mismatch)["error"]["code"], "validation_failed");

    // 5. Missing `--cases` (when `<DIR>/cases` is absent) fails with exit 5; drift detection fails with exit 5.
    let drift_dir = tmp.path().join("drift");
    fs::create_dir_all(&drift_dir).expect("mkdir drift");
    let sdk_raw = fs::read_to_string(vec_dir.join("sdk.json")).expect("read sdk.json");
    let tampered_sdk = sdk_raw.replacen("\"text\": \"ᚺᚢᛞᚨᛉ\"", "\"text\": \"ᚺᚢᚾᛞᚨᛉ\"", 1);
    assert_ne!(tampered_sdk, sdk_raw);
    fs::write(drift_dir.join("sdk.json"), tampered_sdk).expect("write tampered sdk.json");
    let no_cases = run_cli(
        &[
            "--json",
            "--pack",
            wpk_path.to_str().expect("utf8"),
            "vectors",
            "check",
            drift_dir.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(no_cases.status.code(), Some(5));
    assert_eq!(parse_json(&no_cases)["error"]["code"], "validation_failed");

    let drift = run_cli(
        &[
            "--json",
            "--pack",
            wpk_path.to_str().expect("utf8"),
            "vectors",
            "check",
            drift_dir.to_str().expect("utf8"),
            "--cases",
            vec_dir.join("cases/sdk.json").to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(drift.status.code(), Some(5));
    let drift_json = parse_json(&drift);
    assert_matches_schema(&validator, &drift_json, "vectors check drift");
    assert_eq!(drift_json["error"]["code"], "validation_failed");
    assert_eq!(drift_json["error"]["details"]["id"], "write/hundaz");

    // 6. Validate live `--json` output (exit code, ok, and schema) across all 19 commands.
    let wpk = wpk_path.to_str().expect("utf8");
    let raw_gz = tmp.path().join("gem-pro-subset.jsonl.gz");
    let dummy_zst = tmp.path().join("dummy-extract.jsonl.zst");
    let live_build_dir = tmp.path().join("dist-live");
    let data_dir = tmp.path().join("data");
    fs::create_dir_all(&data_dir).expect("mkdir data");
    let repo_root = cfg_path
        .parent()
        .expect("config")
        .parent()
        .expect("repo")
        .to_str()
        .expect("utf8");

    let live_cases: Vec<(&str, i32, bool, Vec<&str>)> = vec![
        (
            "search",
            0,
            true,
            vec!["--json", "--pack", wpk, "search", "sword"],
        ),
        (
            "entry",
            0,
            true,
            vec!["--json", "--pack", wpk, "entry", "swerdą"],
        ),
        (
            "forms",
            0,
            true,
            vec!["--json", "--pack", wpk, "forms", "swerdą"],
        ),
        (
            "analyse",
            0,
            true,
            vec!["--json", "--pack", wpk, "analyse", "swerdamaz"],
        ),
        (
            "alliterate",
            0,
            true,
            vec!["--json", "--pack", wpk, "alliterate", "harjaz"],
        ),
        (
            "rhyme",
            0,
            true,
            vec!["--json", "--pack", wpk, "rhyme", "beraną"],
        ),
        (
            "write",
            0,
            true,
            vec!["--json", "--pack", wpk, "write", "hundaz"],
        ),
        (
            "read",
            0,
            true,
            vec!["--json", "--pack", wpk, "read", "ᚺᛁᛚᛞᛁᛉ"],
        ),
        ("translit", 0, true, vec!["--json", "translit", "ᚺᛁᛚᛞᛁᛉ"]),
        ("scripts", 0, true, vec!["--json", "scripts"]),
        ("profiles", 0, true, vec!["--json", "profiles"]),
        ("info", 0, true, vec!["--json", "--pack", wpk, "info"]),
        (
            "data extract",
            0,
            true,
            vec![
                "--json",
                "data",
                "extract",
                "--dump",
                raw_gz.to_str().expect("utf8"),
                "--out",
                dummy_zst.to_str().expect("utf8"),
            ],
        ),
        (
            "data install",
            0,
            true,
            vec![
                "--json",
                "--data",
                data_dir.to_str().expect("utf8"),
                "data",
                "install",
                wpk,
            ],
        ),
        (
            "build lexicon",
            0,
            true,
            vec![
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
                live_build_dir.to_str().expect("utf8"),
            ],
        ),
        (
            "validate",
            0,
            true,
            vec!["--json", "validate", "config", repo_root],
        ),
        ("diff", 0, true, vec!["--json", "diff", wpk, wpk]),
        (
            "verify-unsigned",
            0,
            true,
            vec!["--json", "verify", "--unsigned", wpk],
        ),
        (
            "error-not-found",
            3,
            false,
            vec!["--json", "--pack", wpk, "entry", "gem-pro/missing-1"],
        ),
        (
            "error-usage",
            2,
            false,
            vec!["--json", "write", "--alternatives", "99", "hildiz"],
        ),
    ];
    for (label, exp_exit, exp_ok, args) in live_cases {
        let out = run_cli(&args, &[]);
        assert_eq!(out.status.code(), Some(exp_exit), "{label}");
        let val = parse_json(&out);
        assert_eq!(val["ok"].as_bool(), Some(exp_ok), "{label}");
        assert_matches_schema(&validator, &val, label);
    }

    // Live `sign` + signed `verify` envelopes.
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
    .expect("gen keypair");
    let manifest_path = out_dir.join("manifest.json");
    let sign_out = run_cli_stdin(
        &[
            "--json",
            "sign",
            wpk,
            manifest_path.to_str().expect("utf8"),
            "--key",
            sk_path.to_str().expect("utf8"),
        ],
        b"pw\n",
    );
    assert_eq!(sign_out.status.code(), Some(0));
    let sign_val = parse_json(&sign_out);
    assert_eq!(sign_val["ok"], true);
    assert_matches_schema(&validator, &sign_val, "sign");

    let ver_out = run_cli(
        &[
            "--json",
            "verify",
            manifest_path.to_str().expect("utf8"),
            "--pubkey",
            pk_path.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(ver_out.status.code(), Some(0));
    let ver_val = parse_json(&ver_out);
    assert_eq!(ver_val["ok"], true);
    assert_matches_schema(&validator, &ver_val, "verify");

    // 7. Negative schema validation tests ensuring strictness of envelope.schema.json.
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "search", "ok": true, "error": null,
            "result": { "hits": [1, "x", null], "truncated": false }
        }),
        "search invalid hits items",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "search", "ok": true, "error": null,
            "result": { "hits": [], "truncated": false, "unexpected": 1 }
        }),
        "search extra property",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "forms", "ok": true, "error": null,
            "result": {
                "entry_id": "gem-pro/swerda-1", "language": "gem-pro", "lemma": "swerdą",
                "pos": "noun", "gender": "neut", "class": "noun.a.n",
                "rows": [42],
                "label": { "kind": "reconstructed", "inscriptions": [], "checked_against": null }
            }
        }),
        "forms invalid rows items",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "write", "ok": true, "error": null,
            "result": {
                "text": "ᚺ", "transliteration": "h", "direction": "ltr",
                "glyphs": [], "trace": ["x"], "alternatives": [], "warnings": [],
                "pairing": { "id": "p", "phonology": "ph", "orthography": "o", "transliteration": "t" },
                "basis": { "kind": "convention", "text_id": "b", "text": "t" },
                "rule_pack_version": "1", "entry_id": null,
                "label": { "kind": "reconstructed", "inscriptions": [], "checked_against": null }
            }
        }),
        "write invalid trace items",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "entry", "ok": true, "error": null,
            "result": { "found": 5 }
        }),
        "entry found scalar",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "alliterate", "ok": true, "error": null,
            "result": {
                "language": "gem-pro", "stressed": "harjaz", "skipped_prefix": null,
                "stave": { "kind": "invalid", "value": "h" },
                "hits": [], "total": 0, "truncated": false, "same_root_hidden": 0
            }
        }),
        "alliterate invalid stave kind",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "alliterate", "ok": true, "error": null,
            "result": {
                "language": "gem-pro", "stressed": "harjaz", "skipped_prefix": null,
                "stave": { "kind": "consonant", "value": "h" },
                "hits": [], "total": 0, "truncated": false
            }
        }),
        "alliterate missing same_root_hidden",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "rhyme", "ok": true, "error": null,
            "result": {
                "language": "gem-pro", "stressed": "harjaz", "skipped_prefix": null,
                "rime": { "nucleus": "a", "coda": "rj" },
                "kind": "slant", "loose": false,
                "hits": [], "total": 0, "truncated": false, "same_root_hidden": 0
            }
        }),
        "rhyme invalid kind",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "rhyme", "ok": true, "error": null,
            "result": {
                "language": "gem-pro", "stressed": "harjaz", "skipped_prefix": null,
                "rime": { "nucleus": "a", "coda": "rj" },
                "kind": "full", "loose": false,
                "hits": [], "total": 0, "truncated": false, "same_root_hidden": -1
            }
        }),
        "rhyme negative same_root_hidden",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.1.0", "command": "entry", "ok": false, "result": null,
            "error": {
                "code": "not_found",
                "message": "missing",
                "details": {
                    "pack_code": null, "field": null, "limit": null, "id": null,
                    "character": null, "sound": null, "profile": null, "span": null,
                    "candidates": null, "detail": null, "extra_key": true
                }
            }
        }),
        "error details extra key",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.4.2", "command": "metres", "ok": true, "error": null,
            "result": { "rule_pack_version": "2.0", "metres": [], "extra_field": 1 }
        }),
        "metres extra field",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.4.2", "command": "metre", "ok": true, "error": null,
            "result": {
                "source": { "kind": "composition", "label": "composition", "inscription": null },
                "language": "gem-pro",
                "rule_pack_version": "2.0",
                "not_found_words": [],
                "suggestions": [],
                "metres": [{
                    "metre_id": "germanic_long_line",
                    "metre_name": "Germanic long line",
                    "usage": "period_form",
                    "usage_note": null,
                    "verdict": "maybe",
                    "fragment": true,
                    "division": "given",
                    "equally_good_divisions": 1,
                    "assumptions": [],
                    "lines": []
                }]
            }
        }),
        "metre invalid verdict",
    );
    assert_rejects_schema(
        &validator,
        &json!({
            "format": 1, "wurda": "0.4.2", "command": "metre", "ok": true, "error": null,
            "result": {
                "source": { "kind": "composition", "label": "composition", "inscription": null },
                "language": "gem-pro",
                "rule_pack_version": "2.0",
                "not_found_words": [],
                "suggestions": [],
                "metres": [],
                "score": 100
            }
        }),
        "metre rejects extra score property",
    );
}

#[test]
fn cli_envelope_schema_reports_error_path_on_invalid_payload() {
    let validator = schema_validator();
    let invalid = json!({
        "format": 1, "wurda": "0.1.0", "command": "search", "ok": true, "error": null,
        "result": { "hits": [1], "truncated": false }
    });
    let err = validator
        .validate(&invalid)
        .expect_err("invalid search hit must fail schema validation");
    assert_eq!(
        err.instance_path().as_str(),
        "/result/hits/0",
        "expected useful error path for invalid hit, got: {err}"
    );
}

#[test]
fn cli_vectors_reject_unsafe_argv_and_missing_staged_inputs() {
    let tmp = TempDir::new("vec-guards");
    let unsafe_cases = tmp.path().join("unsafe.json");
    fs::write(
        &unsafe_cases,
        r#"{
  "suite": "alphabet",
  "cases": [
    {
      "id": "bad/traversal",
      "op": "cli.run",
      "request": { "argv": ["--json", "entry", "../secret"] }
    }
  ]
}"#,
    )
    .expect("write unsafe cases");
    let unsafe_out = run_cli(
        &[
            "--json",
            "vectors",
            "generate",
            unsafe_cases.to_str().expect("utf8"),
            "--out",
            tmp.path().join("out-unsafe").to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(unsafe_out.status.code(), Some(5));
    assert_eq!(
        parse_json(&unsafe_out)["error"]["code"],
        "validation_failed"
    );

    let missing_fix = tmp.path().join("missing_fix.json");
    fs::write(
        &missing_fix,
        r#"{
  "suite": "alphabet",
  "cases": [
    {
      "id": "needs/fixture",
      "op": "cli.run",
      "request": { "argv": ["--json", "validate", "config", "fixture"] }
    }
  ]
}"#,
    )
    .expect("write missing fixture cases");
    let miss_out = run_cli(
        &[
            "--json",
            "vectors",
            "generate",
            missing_fix.to_str().expect("utf8"),
            "--out",
            tmp.path().join("out-miss").to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(miss_out.status.code(), Some(4));
    assert_eq!(parse_json(&miss_out)["error"]["code"], "pack");
}

#[test]
fn requests_schema_compiles_as_draft_2020_12() {
    let schema_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/requests.schema.json");
    let raw = fs::read_to_string(&schema_path).expect("read requests.schema.json");
    let schema: Value = serde_json::from_str(&raw).expect("parse requests.schema.json");
    let _validator = jsonschema::draft202012::new(&schema).expect("compile requests.schema.json");

    let metre_req_schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$ref": "#/$defs/MetreRequest",
        "$defs": schema["$defs"]
    });
    let metre_validator =
        jsonschema::draft202012::new(&metre_req_schema).expect("compile MetreRequest schema");
    assert!(
        metre_validator.is_valid(&json!({ "language": "gem-pro", "text": "horna tawido" })),
        "valid text MetreRequest"
    );
    assert!(
        !metre_validator.is_valid(&json!({ "text": "horna", "unknown_key": true })),
        "unknown field on MetreRequest must be rejected"
    );
    assert!(
        !metre_validator.is_valid(&json!({
            "words": [{ "form": "horna", "extra": 1 }]
        })),
        "unknown field on MetreWordInput must be rejected"
    );
}

#[test]
#[ignore = "run explicitly to regenerate committed conformance vectors"]
fn regenerate_vectors() {
    let tmp = TempDir::new("regen");
    let empty_home = tmp.path().join("empty_home");
    fs::create_dir_all(&empty_home).expect("mkdir empty_home");
    let empty_home_str = empty_home.to_str().expect("utf8");
    let (wpk_path, _, _) = build_fixture_pack(tmp.path());
    let vec_dir = vectors_dir();
    let res = run_cli(
        &[
            "--json",
            "--pack",
            wpk_path.to_str().expect("utf8"),
            "vectors",
            "generate",
            vec_dir.join("cases").to_str().expect("utf8"),
            "--out",
            vec_dir.to_str().expect("utf8"),
        ],
        &[("HOME", empty_home_str), ("XDG_DATA_HOME", empty_home_str)],
    );
    assert_eq!(res.status.code(), Some(0));
}
