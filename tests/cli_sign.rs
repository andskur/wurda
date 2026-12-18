mod common;

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use minisign::KeyPair;
use serde_json::Value;

use self::common::{TempDir, parse_json, run_cli};

fn write_gzip(path: &Path, data: &[u8]) {
    assert!(data.len() <= u16::MAX as usize);
    let mut out = Vec::new();
    out.extend_from_slice(&[0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0x00, 0xff, 0x01]);
    let len = data.len() as u16;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(data);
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

fn run_cli_stdin(args: &[&str], env_vars: &[(&str, &str)], stdin_bytes: &[u8]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wurda"));
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd.env_remove("WURDA_DATA");
    cmd.env_remove("CI");
    for &(k, v) in env_vars {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("spawn wurda binary");
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(stdin_bytes).expect("write stdin");
    }
    child.wait_with_output().expect("wait wurda binary")
}

fn write_release_repo(repo_dir: &Path, zst_sha: &str, content_sha: &str) {
    fs::create_dir_all(repo_dir.join("config")).expect("mkdir config");
    fs::create_dir_all(repo_dir.join("ids")).expect("mkdir ids");
    fs::create_dir_all(repo_dir.join("sources")).expect("mkdir sources");
    fs::create_dir_all(repo_dir.join("curated/gem-pro")).expect("mkdir curated");

    let build_toml = format!(
        r#"[source]
name = "Test Wiktionary Extract"
dump_date = "2026-10-01"
extracted = "2026-10-30"
wiktextract_commit = "19f9a30"
extract = "gem-pro-2026-10-01.jsonl.zst"
extract_sha256 = "{zst_sha}"
extract_content_sha256 = "{content_sha}"

[language.gem-pro]
pairings = ["gem-pro.elder-futhark"]

[release]
min_sdk = "0.1.0"
fail_on_unexplained_form_differences = false
"#
    );
    fs::write(repo_dir.join("config/build.toml"), build_toml).expect("write build.toml");
    fs::write(
        repo_dir.join("ids/gem-pro.tsv"),
        "id\tlemma\tpos\tpage\tetymology_number\tstate\tdate\n\
         gem-pro/swerda-1\tswerdą\tnoun\tReconstruction:Proto-Germanic/swerdą\t\tactive\t2026-10-30\n",
    )
    .expect("write id map");
    fs::write(
        repo_dir.join("reviewers.yaml"),
        "reviewers:\n  andskur:\n    name: Andrew\n    role: maintainer\n",
    )
    .expect("write reviewers");
    fs::write(
        repo_dir.join("sources/works.yaml"),
        "works:\n  test-work:\n    author: Test Author\n    title: Test Work\n    year: 2026\n    publisher: Wurda\n    kind: dictionary\n    url: https://example.org\n",
    )
    .expect("write works");
    fs::write(
        repo_dir.join("curated/gem-pro/swerda-1.yaml"),
        "id: gem-pro/swerda-1\nchanges:\n  - op: overrides.set\n    review: { status: reviewed, by: andskur, date: \"2026-12-18\" }\n    overrides:\n      - kind: addition\n        slot: \"Case=Gen|Number=Sing\"\n        form: \"swirdis\"\n        source: { work: test-work, locator: \"p. 1\" }\n",
    )
    .expect("write curated");
}

fn generate_test_keypair(dir: &Path, passphrase: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let pk_path = dir.join("test-release.pub");
    let sk_path = dir.join("test-release.key");
    let pk_file = File::create(&pk_path).expect("create pub");
    let sk_file = File::create(&sk_path).expect("create key");
    KeyPair::generate_and_write_encrypted_keypair(
        pk_file,
        sk_file,
        Some("wurda-test-key-do-not-trust"),
        Some(passphrase.to_owned()),
    )
    .expect("generate encrypted keypair");
    (pk_path, sk_path)
}

#[test]
fn sign_and_verify_release_workflow_and_guards() {
    let tmp = TempDir::new("sign-verify");
    let raw_gz = tmp.path().join("raw.jsonl.gz");
    let line = r#"{"word":"*swerdą","original_title":"Reconstruction:Proto-Germanic/swerdą","lang_code":"gem-pro","pos":"noun","senses":[{"glosses":["sword"]}]}"#;
    write_gzip(&raw_gz, format!("{line}\n").as_bytes());
    let repo_dir = tmp.path().join("repo");
    fs::create_dir_all(&repo_dir).expect("mkdir repo");
    let extract_zst = repo_dir.join("gem-pro-2026-10-01.jsonl.zst");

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

    write_release_repo(&repo_dir, zst_sha, content_sha);
    let cfg = repo_dir.join("config/build.toml");
    let prev_dir = tmp.path().join("prev");
    let rel_dir = tmp.path().join("release");

    let prev_build = run_cli(
        &[
            "--json",
            "build",
            "lexicon",
            "--config",
            cfg.to_str().expect("utf8"),
            "--preview",
            "--out",
            prev_dir.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(prev_build.status.code(), Some(0));
    let prev_wpk = std::path::PathBuf::from(
        parse_json(&prev_build)["result"]["pack_path"]
            .as_str()
            .expect("prev pack_path"),
    );

    let build = run_cli(
        &[
            "--json",
            "build",
            "lexicon",
            "--config",
            cfg.to_str().expect("utf8"),
            "--release",
            "--data-version",
            "2026.10.01-1",
            "--prev-pack",
            prev_wpk.to_str().expect("utf8"),
            "--out",
            rel_dir.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(build.status.code(), Some(0));
    let wpk_path = std::path::PathBuf::from(
        parse_json(&build)["result"]["pack_path"]
            .as_str()
            .expect("rel pack_path"),
    );

    let diff = run_cli(
        &[
            "diff",
            prev_wpk.to_str().expect("utf8"),
            wpk_path.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(diff.status.code(), Some(0));

    // Generate throwaway encrypted keypair outside any git repo.
    let key_dir = tmp.path().join("keys");
    fs::create_dir_all(&key_dir).expect("mkdir keys");
    let pass = "wurda-test-passphrase";
    let (pk_path, sk_path) = generate_test_keypair(&key_dir, pass);

    let manifest_path = rel_dir.join("manifest.json");

    // Sign both .wpk and manifest.json (JSON mode + human verification).
    let sign_json = run_cli_stdin(
        &[
            "--json",
            "sign",
            wpk_path.to_str().expect("utf8"),
            manifest_path.to_str().expect("utf8"),
            "--key",
            sk_path.to_str().expect("utf8"),
        ],
        &[],
        format!("{pass}\n").as_bytes(),
    );
    assert_eq!(
        sign_json.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&sign_json.stderr)
    );
    let sv: Value = parse_json(&sign_json);
    assert_eq!(sv["command"], "sign");
    assert_eq!(sv["ok"], true);
    assert_eq!(sv["result"]["signed"].as_array().expect("arr").len(), 2);
    assert!(
        rel_dir
            .join("wurda-lexicon-gem-pro-2026.10.01-1.wpk.minisig")
            .is_file()
    );
    assert!(rel_dir.join("manifest.json.minisig").is_file());

    // Also test human sign output on a single file.
    let sign_human = run_cli_stdin(
        &[
            "sign",
            wpk_path.to_str().expect("utf8"),
            "--key",
            sk_path.to_str().expect("utf8"),
        ],
        &[],
        format!("{pass}\n").as_bytes(),
    );
    assert_eq!(sign_human.status.code(), Some(0));
    let sign_stdout = String::from_utf8(sign_human.stdout).expect("utf8");
    assert!(sign_stdout.contains("Signed "));
    assert!(sign_stdout.contains("wurda-lexicon-gem-pro-2026.10.01-1.wpk.minisig"));

    // Verify both .wpk and manifest.json with --pubkey.
    let ver_wpk = run_cli(
        &[
            "verify",
            wpk_path.to_str().expect("utf8"),
            "--pubkey",
            pk_path.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(ver_wpk.status.code(), Some(0));
    let vw_out = String::from_utf8(ver_wpk.stdout).expect("utf8");
    assert!(vw_out.contains("(pack, file:wurda-lexicon-gem-pro-2026.10.01-1.wpk)"));

    let ver_manifest = run_cli(
        &[
            "--json",
            "verify",
            manifest_path.to_str().expect("utf8"),
            "--pubkey",
            pk_path.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(
        ver_manifest.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ver_manifest.stderr)
    );
    let mv = parse_json(&ver_manifest);
    assert_eq!(mv["command"], "verify");
    assert_eq!(mv["ok"], true);
    assert_eq!(mv["result"]["kind"], "manifest");

    // Verify without --pubkey fails with exit 6 (no built-in release key yet).
    let no_pub = run_cli(&["--json", "verify", wpk_path.to_str().expect("utf8")], &[]);
    assert_eq!(no_pub.status.code(), Some(6));
    assert_eq!(parse_json(&no_pub)["error"]["code"], "signature");

    // Tamper with .wpk bytes -> both verify .wpk and verify manifest.json fail with exit 6.
    let original_wpk = fs::read(&wpk_path).expect("read wpk");
    let mut tampered = original_wpk.clone();
    let idx = tampered.len() / 2;
    tampered[idx] ^= 0xff;
    fs::write(&wpk_path, &tampered).expect("write tampered wpk");
    assert_eq!(
        run_cli(
            &[
                "verify",
                wpk_path.to_str().expect("utf8"),
                "--pubkey",
                pk_path.to_str().expect("utf8"),
            ],
            &[],
        )
        .status
        .code(),
        Some(6)
    );
    assert_eq!(
        run_cli(
            &[
                "verify",
                manifest_path.to_str().expect("utf8"),
                "--pubkey",
                pk_path.to_str().expect("utf8"),
            ],
            &[],
        )
        .status
        .code(),
        Some(6)
    );
    fs::write(&wpk_path, &original_wpk).expect("restore wpk");

    // Tamper with .minisig -> verify exits 6.
    let sig_path = rel_dir.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk.minisig");
    let original_sig = fs::read_to_string(&sig_path).expect("read sig");
    fs::write(
        &sig_path,
        "untrusted comment: bad\nAAAA\ntrusted comment: x\nBBBB\n",
    )
    .expect("bad sig");
    assert_eq!(
        run_cli(
            &[
                "verify",
                wpk_path.to_str().expect("utf8"),
                "--pubkey",
                pk_path.to_str().expect("utf8"),
            ],
            &[],
        )
        .status
        .code(),
        Some(6)
    );
    fs::write(&sig_path, &original_sig).expect("restore sig");

    // Wrong passphrase exits 6.
    assert_eq!(
        run_cli_stdin(
            &[
                "sign",
                wpk_path.to_str().expect("utf8"),
                "--key",
                sk_path.to_str().expect("utf8"),
            ],
            &[],
            b"wrong-pass\n",
        )
        .status
        .code(),
        Some(6)
    );

    // CI=1 refuses BEFORE opening --key (even if key path does not exist).
    let ci_refused = run_cli_stdin(
        &[
            "--json",
            "sign",
            wpk_path.to_str().expect("utf8"),
            "--key",
            tmp.path().join("nonexistent.key").to_str().expect("utf8"),
        ],
        &[("CI", "1")],
        b"",
    );
    assert_eq!(ci_refused.status.code(), Some(6));
    assert_eq!(parse_json(&ci_refused)["error"]["code"], "signature");

    // Key inside any git repo refuses BEFORE opening --key.
    let git_dir = tmp.path().join("fake-repo");
    fs::create_dir_all(git_dir.join(".git")).expect("mkdir .git");
    let in_repo_key = git_dir.join("secrets/release.key");
    let git_refused = run_cli_stdin(
        &[
            "sign",
            wpk_path.to_str().expect("utf8"),
            "--key",
            in_repo_key.to_str().expect("utf8"),
        ],
        &[],
        b"",
    );
    assert_eq!(git_refused.status.code(), Some(6));
    assert!(String::from_utf8_lossy(&git_refused.stderr).contains("git repository"));

    // Missing --key / missing <FILE> / missing --pubkey exit 4.
    assert_eq!(
        run_cli_stdin(
            &[
                "sign",
                wpk_path.to_str().expect("utf8"),
                "--key",
                tmp.path().join("missing.key").to_str().expect("utf8"),
            ],
            &[],
            b"",
        )
        .status
        .code(),
        Some(4)
    );
    assert_eq!(
        run_cli(
            &[
                "verify",
                tmp.path().join("missing.wpk").to_str().expect("utf8"),
                "--pubkey",
                pk_path.to_str().expect("utf8"),
            ],
            &[],
        )
        .status
        .code(),
        Some(4)
    );
    assert_eq!(
        run_cli(
            &[
                "verify",
                wpk_path.to_str().expect("utf8"),
                "--pubkey",
                tmp.path().join("missing.pub").to_str().expect("utf8"),
            ],
            &[],
        )
        .status
        .code(),
        Some(4)
    );
}
