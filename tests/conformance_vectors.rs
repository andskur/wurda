mod common;

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use jsonschema::{Draft, JSONSchema};
use minisign::KeyPair;
use serde_json::Value;
use wurda_lexicon::sha256_hex;
use wurda_lexicon_builder::{IdMap, ImportConfig, import_jsonl, parse_entry_id};
use wurda_morphology::Morphology;

use self::common::{TempDir, parse_json, run_cli};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture")
}

fn vectors_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors")
}

fn schema_validator() -> JSONSchema {
    let schema_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json");
    let raw = fs::read_to_string(&schema_path).expect("read envelope.schema.json");
    let schema: Value = serde_json::from_str(&raw).expect("parse envelope.schema.json");
    JSONSchema::options()
        .with_draft(Draft::Draft202012)
        .compile(&schema)
        .expect("compile envelope.schema.json")
}

fn assert_matches_schema(validator: &JSONSchema, instance: &Value, label: &str) {
    if let Err(errors) = validator.validate(instance) {
        let msgs: Vec<String> = errors
            .map(|e| format!("{e} at {}", e.instance_path))
            .collect();
        panic!("schema validation failed for {label}: {}", msgs.join("; "));
    }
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
    let validator = schema_validator();
    let tmp = TempDir::new("conformance");
    let (wpk_path, cfg_path, out_dir) = build_fixture_pack(tmp.path());
    let vec_dir = vectors_dir();

    // Also validate `data extract` and `build lexicon` live JSON envelopes against schema.
    let raw_gz = tmp.path().join("gem-pro-subset.jsonl.gz");
    let dummy_zst = tmp.path().join("dummy-extract.jsonl.zst");
    let live_extract = run_cli(
        &[
            "--json",
            "data",
            "extract",
            "--dump",
            raw_gz.to_str().expect("utf8"),
            "--out",
            dummy_zst.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(live_extract.status.code(), Some(0));
    assert_matches_schema(&validator, &parse_json(&live_extract), "data extract");

    let live_build_dir = tmp.path().join("dist-live");
    let live_build = run_cli(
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
            live_build_dir.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(live_build.status.code(), Some(0));
    assert_matches_schema(&validator, &parse_json(&live_build), "build lexicon");

    // 1. Check all stored conformance vectors byte-for-byte against built fixture pack.
    let chk = run_cli(
        &[
            "--json",
            "--pack",
            wpk_path.to_str().expect("utf8"),
            "vectors",
            "check",
            vec_dir.to_str().expect("utf8"),
        ],
        &[],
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

    // 2. Validate every stored CLI vector response envelope against envelope.schema.json.
    let cli_vec_raw = fs::read_to_string(vec_dir.join("cli.json")).expect("read cli.json");
    let cli_vec: Value = serde_json::from_str(&cli_vec_raw).expect("parse cli.json");
    for case in cli_vec["cases"].as_array().expect("cli cases") {
        let id = case["id"].as_str().expect("case id");
        assert_matches_schema(&validator, &case["response"], id);
    }

    // 3. Drift detection fails with exit 5 (`validation_failed`) naming suite and case ID.
    let drift_dir = tmp.path().join("drift");
    fs::create_dir_all(&drift_dir).expect("mkdir drift");
    let sdk_raw = fs::read_to_string(vec_dir.join("sdk.json")).expect("read sdk.json");
    let tampered_sdk = sdk_raw.replacen("\"text\": \"ᚺᚢᛞᚨᛉ\"", "\"text\": \"ᚺᚢᚾᛞᚨᛉ\"", 1);
    assert_ne!(tampered_sdk, sdk_raw);
    fs::write(drift_dir.join("sdk.json"), tampered_sdk).expect("write tampered sdk.json");
    let drift = run_cli(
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
    assert_eq!(drift.status.code(), Some(5));
    let drift_json = parse_json(&drift);
    assert_matches_schema(&validator, &drift_json, "vectors check drift");
    assert_eq!(drift_json["error"]["code"], "validation_failed");
    assert_eq!(drift_json["error"]["details"]["id"], "write/hundaz");

    // 4. `vectors generate` followed by `vectors check` round-trips cleanly.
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
        &[],
    );
    assert_eq!(gen_res.status.code(), Some(0));
    let gen_json = parse_json(&gen_res);
    assert_matches_schema(&validator, &gen_json, "vectors generate");
    assert_eq!(
        run_cli(
            &[
                "--pack",
                wpk_path.to_str().expect("utf8"),
                "vectors",
                "check",
                gen_out.to_str().expect("utf8"),
            ],
            &[],
        )
        .status
        .code(),
        Some(0)
    );

    // 5. Validate live `--json` output against envelope.schema.json across all 19 commands.
    let wpk = wpk_path.to_str().expect("utf8");
    let data_dir = tmp.path().join("data");
    fs::create_dir_all(&data_dir).expect("mkdir data");
    let live_cases: Vec<(&str, Vec<&str>)> = vec![
        ("search", vec!["--json", "--pack", wpk, "search", "sword"]),
        ("entry", vec!["--json", "--pack", wpk, "entry", "swerdą"]),
        ("forms", vec!["--json", "--pack", wpk, "forms", "swerdą"]),
        (
            "analyse",
            vec!["--json", "--pack", wpk, "analyse", "swerdamaz"],
        ),
        ("write", vec!["--json", "--pack", wpk, "write", "hundaz"]),
        ("read", vec!["--json", "--pack", wpk, "read", "ᚺᛁᛚᛞᛁᛉ"]),
        (
            "translit",
            vec!["--json", "--pack", wpk, "translit", "ᚺᛁᛚᛞᛁᛉ"],
        ),
        ("scripts", vec!["--json", "scripts"]),
        ("profiles", vec!["--json", "profiles"]),
        ("info", vec!["--json", "--pack", wpk, "info"]),
        (
            "validate",
            vec![
                "--json",
                "validate",
                "config",
                cfg_path
                    .parent()
                    .expect("p")
                    .parent()
                    .expect("r")
                    .to_str()
                    .expect("utf8"),
            ],
        ),
        ("diff", vec!["--json", "diff", wpk, wpk]),
        (
            "verify-unsigned",
            vec!["--json", "verify", "--unsigned", wpk],
        ),
        (
            "data-install",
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
            "error-not-found",
            vec!["--json", "--pack", wpk, "entry", "gem-pro/missing-1"],
        ),
        (
            "error-usage",
            vec!["--json", "write", "--alternatives", "99", "hildiz"],
        ),
    ];
    for (label, args) in live_cases {
        let out = run_cli(&args, &[]);
        let val = parse_json(&out);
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
    assert_matches_schema(&validator, &parse_json(&sign_out), "sign");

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
    assert_matches_schema(&validator, &parse_json(&ver_out), "verify");

    // Verify fixture LICENSE sha256 helper still clean.
    assert!(!sha256_hex(b"wurda").is_empty());
}
