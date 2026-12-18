mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;
use wurda_lexicon::sha256_hex;
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, FactInput, FormInput, GlossInput, PackInput, PackMetaInput,
    PackWriter, SenseInput,
};

use self::common::{TempDir, parse_json, reviewed, run_cli, wiktionary_source};

fn write_gzip(path: &Path, data: &[u8]) {
    assert!(data.len() <= u16::MAX as usize);
    let mut out = Vec::new();
    // Gzip header (RFC 1952): ID1, ID2, CM=8 (deflate), FLG=0, MTIME=0, XFL=0, OS=255.
    out.extend_from_slice(&[0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0x00, 0xff]);
    // Single uncompressed final DEFLATE stored block: BFINAL=1, BTYPE=00 -> 0x01.
    out.push(0x01);
    let len = data.len() as u16;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(data);
    // CRC-32 (IEEE 802.3) + ISIZE.
    let crc = crc32_ieee(data);
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    fs::write(path, out).expect("write gzip");
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn write_minimal_repo(repo_dir: &Path, zst_sha: &str, content_sha: &str, curated_reviewed: bool) {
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

    let rev_block = if curated_reviewed {
        "review: { status: reviewed, by: andskur, date: \"2026-12-18\" }"
    } else {
        "review: { status: imported }"
    };
    let curated = format!(
        "id: gem-pro/swerda-1\nchanges:\n  - op: overrides.set\n    {rev_block}\n    overrides:\n      - kind: addition\n        slot: \"Case=Gen|Number=Sing\"\n        form: \"swirdis\"\n        source: {{ work: test-work, locator: \"p. 1\" }}\n"
    );
    fs::write(repo_dir.join("curated/gem-pro/swerda-1.yaml"), curated).expect("write curated");
}

fn build_diff_pack(version: &str, gloss: &str) -> Vec<u8> {
    PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: version.to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Test fixture".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: Some("2026.12.6".to_owned()),
            morphology_table_pack: Some("2026.12.7".to_owned()),
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![EntryInput {
            id: "gem-pro/swerda-1".to_owned(),
            lang: "gem-pro".to_owned(),
            lemma: "swerdą".to_owned(),
            pos: wurda_lexicon::Pos::Noun,
            affix: None,
            gender: Some(FactInput {
                value: wurda_lexicon::Gender::Neut,
                source: wiktionary_source("swerdą"),
                review: reviewed(),
            }),
            class: Some(FactInput {
                value: "noun.a.n".to_owned(),
                source: wiktionary_source("swerdą"),
                review: reviewed(),
            }),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: gloss.to_owned(),
                    source: wiktionary_source("swerdą"),
                    review: reviewed(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![wiktionary_source("swerdą")],
            review: reviewed(),
            forms: vec![FormInput {
                slot: "Case=Nom|Number=Sing".to_owned(),
                form: "swerdą".to_owned(),
                origin: wurda_lexicon::FormOrigin::Generated,
                rune_keys: vec![],
            }],
            etymology: EtymologyInput::default(),
        }],
        redirects: vec![],
    })
    .expect("pack write")
}

#[test]
fn cli_data_extract_build_validate_diff_and_install() {
    let tmp = TempDir::new("authoring");
    let raw_gz = tmp.path().join("raw.jsonl.gz");
    let extract_zst = tmp.path().join("repo/gem-pro-2026-10-01.jsonl.zst");

    // 1. `wurda data extract` filters gem-pro and outputs SHA-256 digests.
    let raw_lines = concat!(
        "{\"word\":\"*swerdą\",\"original_title\":\"Reconstruction:Proto-Germanic/swerdą\",\"lang_code\":\"gem-pro\",\"pos\":\"noun\",\"senses\":[{\"glosses\":[\"sword\"]}]}\n",
        "{\"word\":\"stone\",\"lang_code\":\"en\",\"pos\":\"noun\",\"senses\":[{\"glosses\":[\"rock\"]}]}\n"
    );
    write_gzip(&raw_gz, raw_lines.as_bytes());
    let ext_out = run_cli(
        &[
            "--json",
            "data",
            "extract",
            "--dump",
            raw_gz.to_str().expect("utf8"),
            "--lang",
            "gem-pro",
            "--out",
            extract_zst.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(ext_out.status.code(), Some(0));
    let ev: Value = parse_json(&ext_out);
    assert_eq!(ev["command"], "data");
    assert_eq!(ev["result"]["matched_records"], 1);
    let zst_sha = ev["result"]["extract_sha256"].as_str().expect("zst sha");
    let content_sha = ev["result"]["extract_content_sha256"]
        .as_str()
        .expect("content sha");

    // Invalid lang tag -> exit 3.
    assert_eq!(
        run_cli(
            &[
                "data",
                "extract",
                "--dump",
                raw_gz.to_str().expect("utf8"),
                "--lang",
                "../bad",
                "--out",
                extract_zst.to_str().expect("utf8"),
            ],
            &[],
        )
        .status
        .code(),
        Some(3)
    );

    // 2. `wurda build lexicon` preview vs strict release gating.
    let repo_dir = tmp.path().join("repo");
    write_minimal_repo(&repo_dir, zst_sha, content_sha, false);
    let cfg_path = repo_dir.join("config/build.toml");
    let out_preview = tmp.path().join("dist-preview");

    let build_prev = run_cli(
        &[
            "--json",
            "build",
            "lexicon",
            "--config",
            cfg_path.to_str().expect("utf8"),
            "--preview",
            "--out",
            out_preview.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(
        build_prev.status.code(),
        Some(0),
        "preview stdout: {}",
        String::from_utf8_lossy(&build_prev.stdout)
    );
    let bv = parse_json(&build_prev);
    assert_eq!(bv["command"], "build");
    assert_eq!(bv["result"]["mode"], "preview");
    assert_eq!(bv["result"]["entries"], 1);
    assert!(out_preview.join("SHA256SUMS").is_file());
    assert!(out_preview.join("manifest.json").is_file());
    assert!(out_preview.join("report.md").is_file());

    // Unreviewed curated change blocks --release with exit 5.
    let out_blocked = tmp.path().join("dist-blocked");
    let blocked = run_cli(
        &[
            "build",
            "lexicon",
            "--config",
            cfg_path.to_str().expect("utf8"),
            "--release",
            "--out",
            out_blocked.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(blocked.status.code(), Some(5));

    // Reviewing curated change lets --release succeed with exit 0.
    write_minimal_repo(&repo_dir, zst_sha, content_sha, true);
    let out_rel = tmp.path().join("dist-release");
    let rel = run_cli(
        &[
            "build",
            "lexicon",
            "--config",
            cfg_path.to_str().expect("utf8"),
            "--release",
            "--out",
            out_rel.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(rel.status.code(), Some(0));
    let built_wpk = out_rel.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
    assert!(built_wpk.is_file());

    // 3. `wurda validate` on repo config, curated, all, rules/tables, and invalid curated exit 5.
    let repo_str = repo_dir.to_str().expect("utf8");
    for scope in ["config", "curated", "all"] {
        let v = run_cli(&["validate", scope, repo_str], &[]);
        assert_eq!(v.status.code(), Some(0));
    }
    assert_eq!(
        run_cli(&["validate", "rules", "../wurda-alphabet"], &[])
            .status
            .code(),
        Some(0)
    );
    assert_eq!(
        run_cli(&["validate", "tables", "../wurda-morphology"], &[])
            .status
            .code(),
        Some(0)
    );
    fs::write(
        repo_dir.join("curated/gem-pro/swerda-1.yaml"),
        "bad: [unclosed",
    )
    .expect("bad yaml");
    assert_eq!(
        run_cli(&["validate", "curated", repo_str], &[])
            .status
            .code(),
        Some(5)
    );

    // 4. `wurda diff` in md and json modes + hash corruption exit 6.
    let old_wpk = tmp.path().join("old.wpk");
    let new_wpk = tmp.path().join("new.wpk");
    fs::write(&old_wpk, build_diff_pack("2026.10.01-1", "sword")).expect("write old");
    fs::write(&new_wpk, build_diff_pack("2026.12.18-1", "long sword")).expect("write new");

    let diff_md = run_cli(
        &[
            "diff",
            old_wpk.to_str().expect("utf8"),
            new_wpk.to_str().expect("utf8"),
            "--format",
            "md",
        ],
        &[],
    );
    assert_eq!(diff_md.status.code(), Some(0));
    let md_txt = String::from_utf8_lossy(&diff_md.stdout);
    assert!(md_txt.contains("2026.12.18-1"));
    assert!(md_txt.contains("gem-pro/swerda-1"));

    let diff_json = run_cli(
        &[
            "diff",
            old_wpk.to_str().expect("utf8"),
            new_wpk.to_str().expect("utf8"),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(diff_json.status.code(), Some(0));
    let dv: Value = serde_json::from_slice(&diff_json.stdout).expect("diff json");
    assert_eq!(dv["data_version"], "2026.12.18-1");
    assert_eq!(dv["counts"]["changed_entries"], 1);

    // `--json diff` emits the canonical envelope; corrupted pack exits 6.
    let diff_env = run_cli(
        &[
            "--json",
            "diff",
            old_wpk.to_str().expect("utf8"),
            new_wpk.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(diff_env.status.code(), Some(0));
    assert_eq!(parse_json(&diff_env)["command"], "diff");
    assert_eq!(
        parse_json(&diff_env)["result"]["counts"]["changed_entries"],
        1
    );

    // 5. `wurda data install`: installs valid pack into --data dir (usable by search); bad hash/sig exits 6.
    let install_dir = tmp.path().join("installed-data");
    let inst_out = run_cli(
        &[
            "--data",
            install_dir.to_str().expect("utf8"),
            "--json",
            "data",
            "install",
            new_wpk.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(inst_out.status.code(), Some(0));
    let iv = parse_json(&inst_out);
    assert_eq!(iv["command"], "data");
    assert_eq!(iv["result"]["data_version"], "2026.12.18-1");
    assert_eq!(
        iv["result"]["sha256"],
        sha256_hex(&fs::read(&new_wpk).expect("read new"))
    );
    assert!(String::from_utf8_lossy(&inst_out.stderr).contains("unsigned pack"));

    // Installed pack is immediately usable via `wurda --data <dir> search sword`.
    let search_inst = run_cli(
        &[
            "--data",
            install_dir.to_str().expect("utf8"),
            "search",
            "sword",
        ],
        &[],
    );
    assert_eq!(search_inst.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&search_inst.stdout).contains("*swerdą"));

    // Corrupted pack -> exit 6.
    let mut corrupt = fs::read(&new_wpk).expect("read");
    let last = corrupt.len() - 1;
    corrupt[last] ^= 0xff;
    let corrupt_wpk = tmp.path().join("corrupt.wpk");
    fs::write(&corrupt_wpk, corrupt).expect("write corrupt");
    assert_eq!(
        run_cli(
            &[
                "diff",
                old_wpk.to_str().expect("utf8"),
                corrupt_wpk.to_str().expect("utf8"),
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
                "--data",
                install_dir.to_str().expect("utf8"),
                "data",
                "install",
                corrupt_wpk.to_str().expect("utf8"),
            ],
            &[],
        )
        .status
        .code(),
        Some(6)
    );

    // Unverifiable .minisig next to pack -> exit 6.
    fs::write(
        tmp.path().join("new.wpk.minisig"),
        "untrusted comment\nRWQf6LRCGA9i5\n",
    )
    .expect("write sig");
    assert_eq!(
        run_cli(
            &[
                "--data",
                install_dir.to_str().expect("utf8"),
                "data",
                "install",
                new_wpk.to_str().expect("utf8"),
            ],
            &[],
        )
        .status
        .code(),
        Some(6)
    );
}
