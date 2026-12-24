mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;
use wurda_lexicon::sha256_hex;
use wurda_lexicon_builder::{
    DescendantInput, EntryInput, EtymologyInput, FactInput, FormInput, GlossInput, PackInput,
    PackMetaInput, PackWriter, SenseInput,
};

use self::common::{TempDir, parse_json, reviewed, run_cli, wiktionary_source};

fn write_gzip(path: &Path, data: &[u8]) {
    assert!(data.len() <= u16::MAX as usize);
    let mut out = Vec::new();
    out.extend_from_slice(&[0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0x00, 0xff, 0x01]);
    let len = data.len() as u16;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(data);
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
        "reviewers:\n  andskur:\n    name: Maintainer\n    role: maintainer\n",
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

fn build_pack_with_descendants(version: &str, gloss: &str, descendant_count: usize) -> Vec<u8> {
    let descendants: Vec<DescendantInput> = (0..descendant_count)
        .map(|i| DescendantInput {
            lang: "non".to_owned(),
            term: format!("reflex-{i}"),
            roman: None,
            target_id: None,
            uncertain: false,
            source: wiktionary_source("swerdą"),
            review: reviewed(),
            children: vec![],
        })
        .collect();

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
            etymology: EtymologyInput {
                text: None,
                links: vec![],
                descendants,
            },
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

    // 1. `wurda data extract`: human + `--json` ("data extract") + error codes.
    let raw_lines = concat!(
        "{\"word\":\"*swerdą\",\"original_title\":\"Reconstruction:Proto-Germanic/swerdą\",\"lang_code\":\"gem-pro\",\"pos\":\"noun\",\"senses\":[{\"glosses\":[\"sword\"]}]}\n",
        "{\"word\":\"stone\",\"lang_code\":\"en\",\"pos\":\"noun\",\"senses\":[{\"glosses\":[\"rock\"]}]}\n"
    );
    write_gzip(&raw_gz, raw_lines.as_bytes());
    let ext_human = run_cli(
        &[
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
    assert_eq!(ext_human.status.code(), Some(0));
    let ext_h_txt = String::from_utf8_lossy(&ext_human.stdout);
    assert!(ext_h_txt.contains("language: gem-pro"));
    assert!(ext_h_txt.contains("records: 1 matched (of 2 lines)"));
    assert!(ext_h_txt.contains("extract_sha256: "));
    assert!(ext_h_txt.contains("extract_content_sha256: "));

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
    assert_eq!(ev["command"], "data extract");
    assert_eq!(ev["result"]["matched_records"], 1);
    let zst_sha = ev["result"]["extract_sha256"].as_str().expect("zst sha");
    let content_sha = ev["result"]["extract_content_sha256"]
        .as_str()
        .expect("content sha");

    // Missing dump exits 4; invalid lang tag exits 3.
    let missing_dump = run_cli(
        &[
            "data",
            "extract",
            "--dump",
            tmp.path().join("missing.gz").to_str().expect("utf8"),
            "--out",
            extract_zst.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(missing_dump.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&missing_dump.stderr).contains("missing file"));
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

    // 2. `wurda build lexicon`: preview, blocked release (exit 5), checksum mismatch (exit 6), clean release + determinism.
    let repo_dir = tmp.path().join("repo");
    write_minimal_repo(&repo_dir, "0".repeat(64).as_str(), content_sha, false);
    let cfg_path = repo_dir.join("config/build.toml");
    let mismatch = run_cli(
        &[
            "--json",
            "build",
            "lexicon",
            "--config",
            cfg_path.to_str().expect("utf8"),
            "--preview",
            "--out",
            tmp.path().join("dist-hash").to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(mismatch.status.code(), Some(6));
    assert_eq!(parse_json(&mismatch)["error"]["code"], "pack_hash");

    write_minimal_repo(&repo_dir, zst_sha, content_sha, false);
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
    assert_eq!(build_prev.status.code(), Some(0));
    let bv = parse_json(&build_prev);
    assert_eq!(bv["command"], "build lexicon");
    assert_eq!(bv["result"]["mode"], "preview");
    assert_eq!(bv["result"]["entries"], 1);
    assert!(bv["result"]["id_map_path"].is_null());
    assert!(out_preview.join("SHA256SUMS").is_file());

    // Blocked --release exits 5 with error code `build_failed`.
    let blocked = run_cli(
        &[
            "--json",
            "build",
            "lexicon",
            "--config",
            cfg_path.to_str().expect("utf8"),
            "--release",
            "--out",
            tmp.path().join("dist-blocked").to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(blocked.status.code(), Some(5));
    assert_eq!(parse_json(&blocked)["error"]["code"], "build_failed");

    // Clean --release builds pack, writes SHA256SUMS + `--out/ids/gem-pro.tsv`, leaves input repo untouched, and is deterministic.
    write_minimal_repo(&repo_dir, zst_sha, content_sha, true);
    let orig_id_map = fs::read_to_string(repo_dir.join("ids/gem-pro.tsv")).expect("read orig ids");
    let out_rel_1 = tmp.path().join("dist-rel-1");
    let out_rel_2 = tmp.path().join("dist-rel-2");

    let rel1 = run_cli(
        &[
            "build",
            "lexicon",
            "--config",
            cfg_path.to_str().expect("utf8"),
            "--release",
            "--out",
            out_rel_1.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(rel1.status.code(), Some(0));
    let rel1_txt = String::from_utf8_lossy(&rel1.stdout);
    assert!(rel1_txt.contains("Built 2026.10.01-1 (gem-pro, release)"));
    assert!(rel1_txt.contains("id_map: "));
    assert_eq!(
        fs::read_to_string(repo_dir.join("ids/gem-pro.tsv")).expect("read ids after"),
        orig_id_map
    );
    let out_id_map = out_rel_1.join("ids/gem-pro.tsv");
    assert!(out_id_map.is_file());
    assert!(
        fs::read_to_string(&out_id_map)
            .expect("out ids")
            .contains("gem-pro/swerda-1")
    );

    let sums = fs::read_to_string(out_rel_1.join("SHA256SUMS")).expect("read SHA256SUMS");
    let built_wpk_1 = out_rel_1.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
    let pack_sha_1 = sha256_hex(&fs::read(&built_wpk_1).expect("read pack1"));
    assert!(sums.contains(&format!(
        "{pack_sha_1}  wurda-lexicon-gem-pro-2026.10.01-1.wpk"
    )));

    let rel2 = run_cli(
        &[
            "build",
            "lexicon",
            "--config",
            cfg_path.to_str().expect("utf8"),
            "--release",
            "--out",
            out_rel_2.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(rel2.status.code(), Some(0));
    let pack_sha_2 = sha256_hex(
        &fs::read(out_rel_2.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk")).expect("read pack2"),
    );
    assert_eq!(pack_sha_1, pack_sha_2);

    // 3. `wurda validate`: scope + lone PATH + unknown 2-arg exit 2 + all 4 cross-reference errors exit 5.
    let repo_str = repo_dir.to_str().expect("utf8");
    let val_lone = run_cli(&["--json", "validate", repo_str], &[]);
    assert_eq!(val_lone.status.code(), Some(0));
    assert_eq!(parse_json(&val_lone)["command"], "validate");
    if Path::new("../wurda-alphabet").is_dir() {
        assert!(
            run_cli(&["validate", "../wurda-alphabet"], &[])
                .status
                .code()
                == Some(0)
        );
    }
    if Path::new("../wurda-morphology").is_dir() {
        assert!(
            run_cli(&["validate", "../wurda-morphology"], &[])
                .status
                .code()
                == Some(0)
        );
    }
    assert_eq!(
        run_cli(&["validate", "bogus", repo_str], &[]).status.code(),
        Some(2)
    );

    let cur_file = repo_dir.join("curated/gem-pro/swerda-1.yaml");
    for bad_yaml in [
        // 1) Unknown reviewer key
        "id: gem-pro/swerda-1\nchanges:\n  - op: overrides.set\n    review: { status: reviewed, by: ghost, date: \"2026-12-18\" }\n    overrides:\n      - kind: addition\n        slot: \"Case=Gen|Number=Sing\"\n        form: \"swirdis\"\n        source: { work: test-work, locator: \"p. 1\" }\n",
        // 2) Unknown work key
        "id: gem-pro/swerda-1\nchanges:\n  - op: overrides.set\n    review: { status: reviewed, by: andskur, date: \"2026-12-18\" }\n    overrides:\n      - kind: addition\n        slot: \"Case=Gen|Number=Sing\"\n        form: \"swirdis\"\n        source: { work: unknown-work, locator: \"p. 1\" }\n",
        // 3) Invalid Morphology slot
        "id: gem-pro/swerda-1\nchanges:\n  - op: overrides.set\n    review: { status: reviewed, by: andskur, date: \"2026-12-18\" }\n    overrides:\n      - kind: addition\n        slot: \"Case=Bogus\"\n        form: \"swirdis\"\n        source: { work: test-work, locator: \"p. 1\" }\n",
        // 4) Unknown Morphology class
        "id: gem-pro/swerda-1\nchanges:\n  - op: class.set\n    class: noun.bogus.z\n    source: { work: test-work, locator: \"p. 1\" }\n    review: { status: reviewed, by: andskur, date: \"2026-12-18\" }\n",
    ] {
        fs::write(&cur_file, bad_yaml).expect("write bad curated");
        let v_err = run_cli(&["--json", "validate", "curated", repo_str], &[]);
        assert_eq!(v_err.status.code(), Some(5));
        assert_eq!(parse_json(&v_err)["error"]["code"], "validation_failed");
    }
    // 5) Curated ID absent from ids/<lang>.tsv
    fs::remove_file(&cur_file).expect("rm curated");
    let ghost_cur = repo_dir.join("curated/gem-pro/ghost-1.yaml");
    fs::write(
        &ghost_cur,
        "id: gem-pro/ghost-1\nchanges:\n  - op: class.set\n    class: noun.a.n\n    source: { work: test-work, locator: \"p. 1\" }\n    review: { status: reviewed, by: andskur, date: \"2026-12-18\" }\n",
    )
    .expect("write ghost curated");
    let id_err = run_cli(&["--json", "validate", "all", repo_str], &[]);
    assert_eq!(id_err.status.code(), Some(5));
    assert_eq!(parse_json(&id_err)["error"]["code"], "validation_failed");

    // 4. `wurda diff`: > 256 descendants self-diff must report 0 changes!
    let big_wpk = tmp.path().join("big.wpk");
    fs::write(
        &big_wpk,
        build_pack_with_descendants("2026.10.01-1", "sword", 270),
    )
    .expect("write big");
    let self_diff = run_cli(
        &[
            "--json",
            "diff",
            big_wpk.to_str().expect("utf8"),
            big_wpk.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(self_diff.status.code(), Some(0));
    let sdv = parse_json(&self_diff);
    assert_eq!(sdv["command"], "diff");
    assert_eq!(sdv["result"]["counts"]["changed_entries"], 0);
    assert_eq!(sdv["result"]["counts"]["added_entries"], 0);
    assert_eq!(sdv["result"]["counts"]["removed_entries"], 0);

    let new_wpk = tmp.path().join("wurda-lexicon-gem-pro-2026.12.18-1.wpk");
    fs::write(
        &new_wpk,
        build_pack_with_descendants("2026.12.18-1", "long sword", 2),
    )
    .expect("write new");
    let diff_md = run_cli(
        &[
            "diff",
            big_wpk.to_str().expect("utf8"),
            new_wpk.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(diff_md.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&diff_md.stdout).contains("gem-pro/swerda-1"));

    let diff_raw_json = run_cli(
        &[
            "diff",
            big_wpk.to_str().expect("utf8"),
            new_wpk.to_str().expect("utf8"),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(diff_raw_json.status.code(), Some(0));
    let drv: Value = serde_json::from_slice(&diff_raw_json.stdout).expect("raw diff json");
    assert_eq!(drv["counts"]["changed_entries"], 1);

    // 5. `wurda data install`: installs v1, then v2 replaces v1 cleanly with zero duplicate_language error.
    let v1_wpk = tmp.path().join("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
    fs::write(
        &v1_wpk,
        build_pack_with_descendants("2026.10.01-1", "sword", 1),
    )
    .expect("write v1");
    let install_dir = tmp.path().join("installed-data");
    let inst_str = install_dir.to_str().expect("utf8");

    let inst1 = run_cli(
        &[
            "--data",
            inst_str,
            "data",
            "install",
            v1_wpk.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(inst1.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&inst1.stderr).contains("installed without .minisig"));
    assert!(
        install_dir
            .join("wurda-lexicon-gem-pro-2026.10.01-1.wpk")
            .is_file()
    );

    let inst2 = run_cli(
        &[
            "--data",
            inst_str,
            "--json",
            "data",
            "install",
            new_wpk.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(inst2.status.code(), Some(0));
    let iv2 = parse_json(&inst2);
    assert_eq!(iv2["command"], "data install");
    assert_eq!(iv2["result"]["data_version"], "2026.12.18-1");
    assert_eq!(
        iv2["result"]["replaced"],
        serde_json::json!(["wurda-lexicon-gem-pro-2026.10.01-1.wpk"])
    );
    assert!(
        !install_dir
            .join("wurda-lexicon-gem-pro-2026.10.01-1.wpk")
            .exists()
    );
    assert!(
        install_dir
            .join("wurda-lexicon-gem-pro-2026.12.18-1.wpk")
            .is_file()
    );

    // Search sees updated v2 pack cleanly without duplicate-language error.
    let search_inst = run_cli(&["--data", inst_str, "search", "long"], &[]);
    assert_eq!(search_inst.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&search_inst.stdout).contains("*swerdą"));

    // Corrupt pack hash -> exit 6 on diff & install; `.minisig` without key -> exit 6 on install.
    let mut corrupt = fs::read(&new_wpk).expect("read");
    let last = corrupt.len() - 1;
    corrupt[last] ^= 0xff;
    let corrupt_wpk = tmp.path().join("corrupt.wpk");
    fs::write(&corrupt_wpk, corrupt).expect("write corrupt");
    assert_eq!(
        run_cli(
            &[
                "diff",
                big_wpk.to_str().expect("utf8"),
                corrupt_wpk.to_str().expect("utf8")
            ],
            &[]
        )
        .status
        .code(),
        Some(6)
    );
    assert_eq!(
        run_cli(
            &[
                "--data",
                inst_str,
                "data",
                "install",
                corrupt_wpk.to_str().expect("utf8")
            ],
            &[]
        )
        .status
        .code(),
        Some(6)
    );
    fs::write(
        tmp.path()
            .join("wurda-lexicon-gem-pro-2026.12.18-1.wpk.minisig"),
        "untrusted comment\nRWQf6LRCGA9i5\n",
    )
    .expect("write sig");
    assert_eq!(
        run_cli(
            &[
                "--data",
                inst_str,
                "data",
                "install",
                new_wpk.to_str().expect("utf8")
            ],
            &[]
        )
        .status
        .code(),
        Some(6)
    );
}
