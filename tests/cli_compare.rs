//! Integration tests for `Core::compare` and `wurda compare`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use wurda::{CompareRequest, CompareResponse, Core, CoreConfig};

use self::common::{TempDir, parse_json, run_cli};

fn stdout_str(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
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

fn build_fixture_pack(tmp_root: &Path) -> PathBuf {
    let fix = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture");
    let raw_jsonl = fs::read(fix.join("gem-pro-subset.jsonl")).expect("read fixture jsonl");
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
    assert_eq!(build.status.code(), Some(0));
    PathBuf::from(
        parse_json(&build)["result"]["pack_path"]
            .as_str()
            .expect("pack path"),
    )
}

#[test]
fn compare_returns_table_cases_without_labels_and_handles_groups() {
    let tmp = TempDir::new("cli-compare");
    let wpk = build_fixture_pack(tmp.path());
    let pack = wpk.to_str().expect("utf8");

    // Noun, adjective, verb, and another noun sharing vowel alliteration.
    let out = run_cli(
        &[
            "--json", "--pack", pack, "compare", "agjō", "aiganą", "gōdaz", "beraną", "swerdą",
        ],
        &[],
    );
    assert_eq!(out.status.code(), Some(0), "stdout: {}", stdout_str(&out));
    let env: Value = parse_json(&out);
    assert_eq!(env["command"], "compare");
    assert_eq!(env["ok"], true);
    let compared = &env["result"]["compared"];
    let words = compared["words"].as_array().expect("words array");
    assert_eq!(words.len(), 5);

    // Order is preserved.
    let lemmas: Vec<&str> = words
        .iter()
        .map(|w| w["lemma"].as_str().expect("lemma"))
        .collect();
    assert_eq!(lemmas, vec!["agjō", "aiganą", "gōdaz", "beraną", "swerdą"]);

    // Noun uses singular scope; no label exists on cases.
    let agjo = &words[0];
    assert_eq!(agjo["cases"]["scope"], "singular");
    assert!(
        agjo["cases"]["nominative"]
            .as_array()
            .unwrap()
            .iter()
            .all(Value::is_string)
    );

    // Verb leaves case rows empty with null scope.
    let berana = &words[3];
    assert!(berana["cases"]["scope"].is_null());
    assert_eq!(berana["cases"]["nominative"].as_array().unwrap().len(), 0);
    assert_eq!(berana["cases"]["accusative"].as_array().unwrap().len(), 0);
    assert_eq!(berana["cases"]["genitive"].as_array().unwrap().len(), 0);
    assert_eq!(berana["cases"]["dative"].as_array().unwrap().len(), 0);

    // Adjective uses strong masculine singular scope.
    let godaz = &words[2];
    assert_eq!(godaz["cases"]["scope"], "strong_masculine_singular");
    assert!(
        godaz["cases"]["nominative"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "gōdaz")
    );

    // Any vowel alliterates with any vowel via wurda-prosody.
    let groups = compared["alliteration_groups"].as_array().unwrap();
    let vowel_group = groups
        .iter()
        .find(|g| g["is_vowel"] == true)
        .expect("expected vowel alliteration group for agjō and aiganą");
    assert_eq!(vowel_group["stave"], "vowel");
    let vowel_ids: Vec<&str> = vowel_group["entry_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(vowel_ids, vec!["gem-pro/agjo-1", "gem-pro/aigana-1"]);

    // Human output includes strong masculine singular note and vowel group line.
    let txt = run_cli(
        &[
            "--pack", pack, "compare", "agjō", "aiganą", "gōdaz", "beraną", "swerdą",
        ],
        &[],
    );
    assert_eq!(txt.status.code(), Some(0));
    let text = stdout_str(&txt);
    assert!(
        text.contains("Case forms for gōdaz: strong masculine singular."),
        "{text}"
    );
    assert!(
        text.contains("Alliterate together on vowels: agjō, aiganą"),
        "{text}"
    );

    // Narrow terminal wraps words into multiple blocks with repeated row labels.
    let narrow = run_cli(
        &[
            "--pack", pack, "compare", "agjō", "aiganą", "gōdaz", "beraną", "swerdą",
        ],
        &[("COLUMNS", "50")],
    );
    assert_eq!(narrow.status.code(), Some(0));
    let narrow_text = stdout_str(&narrow);
    assert!(
        narrow_text.matches("alliterates on").count() >= 2,
        "expected wrapped multi-block output:\n{narrow_text}"
    );
}

#[test]
fn compare_handles_ambiguity_unknown_duplicate_and_count_bounds() {
    let tmp = TempDir::new("cli-compare-errors");
    let wpk = build_fixture_pack(tmp.path());
    let pack = wpk.to_str().expect("utf8");

    // Ambiguous lemma names the word and returns candidate choices.
    let amb = run_cli(&["--json", "--pack", pack, "compare", "ab", "dagaz"], &[]);
    assert_eq!(amb.status.code(), Some(0));
    let amb_env = parse_json(&amb);
    assert_eq!(amb_env["result"]["ambiguous"]["word"], "ab");
    assert!(
        amb_env["result"]["ambiguous"]["candidates"]
            .as_array()
            .unwrap()
            .len()
            >= 2
    );

    // Unknown word returns error naming it.
    let unk = run_cli(
        &["--json", "--pack", pack, "compare", "notaword", "dagaz"],
        &[],
    );
    assert_ne!(unk.status.code(), Some(0));
    let unk_env = parse_json(&unk);
    assert_eq!(unk_env["error"]["code"], "not_found");
    assert!(
        unk_env["error"]["message"]
            .as_str()
            .unwrap()
            .contains("notaword")
    );

    // Duplicate entry (by lemma and by ID) is rejected.
    let dup = run_cli(
        &[
            "--json",
            "--pack",
            pack,
            "compare",
            "dagaz",
            "gem-pro/dagaz-1",
        ],
        &[],
    );
    assert_ne!(dup.status.code(), Some(0));
    let dup_env = parse_json(&dup);
    assert_eq!(dup_env["error"]["code"], "invalid_input");
    assert!(
        dup_env["error"]["message"]
            .as_str()
            .unwrap()
            .contains("duplicate")
    );

    // Too few words (< 2) fails via clap usage error.
    let few = run_cli(&["--json", "--pack", pack, "compare", "dagaz"], &[]);
    assert_eq!(few.status.code(), Some(2));

    // Core::compare validates 2..=8 word bounds too.
    let bytes: Arc<[u8]> = Arc::from(fs::read(&wpk).expect("read pack"));
    let core = Core::open(CoreConfig::new(vec![bytes])).expect("open core");
    let err_one = core
        .compare(&CompareRequest {
            words: vec!["dagaz".to_owned()],
            language: None,
        })
        .expect_err("1 word must fail");
    assert_eq!(err_one.code, wurda::ErrorCode::InvalidInput);
    let err_nine = core
        .compare(&CompareRequest {
            words: vec!["dagaz".to_owned(); 9],
            language: None,
        })
        .expect_err("9 words must fail");
    assert_eq!(err_nine.code, wurda::ErrorCode::InputTooLong);
    let ok_res = core
        .compare(&CompareRequest {
            words: vec!["dagaz".to_owned(), "hundaz".to_owned()],
            language: None,
        })
        .expect("2 words ok");
    assert!(matches!(ok_res, CompareResponse::Compared(_)));
}
