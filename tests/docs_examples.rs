mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};

use minisign::KeyPair;

use self::common::{TempDir, parse_json, run_cli};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn collect_doc_files() -> Vec<PathBuf> {
    let root = repo_root();
    let mut files = vec![root.join("README.md"), root.join("docs/book/book.toml")];
    let book_src = root.join("docs/book/src");
    let mut book_pages = Vec::new();
    for entry in fs::read_dir(&book_src).expect("read docs/book/src") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("md") {
            book_pages.push(path);
        }
    }
    book_pages.sort();
    files.extend(book_pages);
    files
}

fn heading_slug(raw: &str) -> String {
    let mut slug = String::new();
    let mut in_link_text = false;
    let mut chars = raw.trim().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '`' => {}
            '[' => in_link_text = true,
            ']' if in_link_text => {
                in_link_text = false;
                if chars.peek() == Some(&'(') {
                    for inner in chars.by_ref() {
                        if inner == ')' {
                            break;
                        }
                    }
                }
            }
            ' ' => slug.push('-'),
            '-' | '_' => slug.push(c),
            _ if c.is_alphanumeric() => {
                for lc in c.to_lowercase() {
                    slug.push(lc);
                }
            }
            _ => {}
        }
    }
    slug
}

fn heading_slugs(markdown: &str) -> BTreeSet<String> {
    let mut slugs = BTreeSet::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut in_fence = false;
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || !trimmed.starts_with('#') {
            continue;
        }
        let hashes = trimmed.chars().take_while(|&c| c == '#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let rest = &trimmed[hashes..];
        if !rest.starts_with(' ') && !rest.starts_with('\t') {
            continue;
        }
        let base = heading_slug(rest);
        if base.is_empty() {
            continue;
        }
        let count = counts.entry(base.clone()).or_insert(0);
        if *count == 0 {
            slugs.insert(base);
        } else {
            slugs.insert(format!("{base}-{count}"));
        }
        *count += 1;
    }
    slugs
}

fn extract_markdown_links(markdown: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut in_fence = false;
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let bytes = line.as_bytes();
        let mut i = 0;
        let mut in_code = false;
        while i < bytes.len() {
            if bytes[i] == b'`' {
                in_code = !in_code;
                i += 1;
                continue;
            }
            if !in_code
                && bytes[i] == b'['
                && let Some(close_bracket) = line[i + 1..].find(']')
            {
                let after_bracket = i + 1 + close_bracket + 1;
                if line[after_bracket..].starts_with('(')
                    && let Some(close_paren) = line[after_bracket + 1..].find(')')
                {
                    let raw_target = &line[after_bracket + 1..after_bracket + 1 + close_paren];
                    let target = raw_target
                        .trim()
                        .trim_start_matches('<')
                        .trim_end_matches('>')
                        .split_whitespace()
                        .next()
                        .unwrap_or("");
                    if !target.is_empty() {
                        links.push(target.to_owned());
                    }
                    i = after_bracket + 1 + close_paren + 1;
                    continue;
                }
            }
            i += line[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    links
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

#[test]
fn docs_have_no_em_or_en_dashes() {
    let mut files = collect_doc_files();
    files.push(repo_root().join("tests/docs_examples.rs"));
    for path in files {
        let content = fs::read_to_string(&path).expect("read doc file");
        assert!(
            !content.contains('\u{2014}') && !content.contains('\u{2013}'),
            "em or en dash found in {}",
            path.display()
        );
    }
}

#[test]
fn docs_relative_markdown_links_and_summary_are_valid() {
    let root = repo_root();
    let md_files: Vec<PathBuf> = collect_doc_files()
        .into_iter()
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("md"))
        .collect();
    let mut heading_cache: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();

    for file in &md_files {
        let content = fs::read_to_string(file).expect("read markdown");
        let parent = file.parent().expect("parent dir");
        for target in extract_markdown_links(&content) {
            if target.starts_with("http://")
                || target.starts_with("https://")
                || target.starts_with("mailto:")
            {
                continue;
            }
            let (rel_part, frag_part) = match target.split_once('#') {
                Some((p, f)) => (p, Some(f)),
                None => (target.as_str(), None),
            };
            let resolved = if rel_part.is_empty() {
                file.clone()
            } else {
                normalize_path(&parent.join(rel_part))
            };
            assert!(
                resolved.exists(),
                "broken relative link '{}' in {} (resolved to {})",
                target,
                file.display(),
                resolved.display()
            );
            assert!(
                resolved.starts_with(&root),
                "link '{}' in {} escapes repository root",
                target,
                file.display()
            );
            if let Some(frag) = frag_part
                && resolved.extension().and_then(|s| s.to_str()) == Some("md")
            {
                let slugs = heading_cache.entry(resolved.clone()).or_insert_with(|| {
                    let target_md = fs::read_to_string(&resolved).expect("read link target");
                    heading_slugs(&target_md)
                });
                assert!(
                    slugs.contains(frag),
                    "broken heading anchor '#{}' in link '{}' from {} (known headings: {:?})",
                    frag,
                    target,
                    file.display(),
                    slugs
                );
            }
        }
    }

    let summary = fs::read_to_string(root.join("docs/book/src/SUMMARY.md")).expect("SUMMARY.md");
    let book_dir = root.join("docs/book/src");
    for entry in fs::read_dir(&book_dir).expect("read book src") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("utf8 name");
        if name == "SUMMARY.md" {
            continue;
        }
        assert!(summary.contains(name), "SUMMARY.md must list page {name}");
    }
}

#[test]
fn cli_guide_documents_all_nineteen_commands() {
    let guide = fs::read_to_string(repo_root().join("docs/book/src/cli-guide.md"))
        .expect("read cli-guide.md");
    let expected = [
        "wurda search",
        "wurda entry",
        "wurda forms",
        "wurda analyse",
        "wurda write",
        "wurda read",
        "wurda translit",
        "wurda scripts",
        "wurda profiles",
        "wurda info",
        "wurda data extract",
        "wurda data install",
        "wurda build lexicon",
        "wurda validate",
        "wurda diff",
        "wurda sign",
        "wurda verify",
        "wurda vectors generate",
        "wurda vectors check",
    ];
    for cmd in expected {
        assert!(
            guide.contains(cmd),
            "docs/book/src/cli-guide.md must document `{cmd}`"
        );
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

fn stdout_str(out: &Output) -> String {
    assert_eq!(
        out.status.code(),
        Some(0),
        "command failed ({:?}):\nstdout: {}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout.clone()).expect("utf8 stdout")
}

#[test]
fn cli_guide_examples_execute_cleanly_against_fixture() {
    let root = repo_root();
    let fix = root.join("tests/fixture");
    let tmp = TempDir::new("docs-examples");
    let root_tmp = tmp.path();

    let raw_jsonl = fs::read(fix.join("gem-pro-subset.jsonl")).expect("read fixture jsonl");
    let raw_gz = root_tmp.join("gem-pro-subset.jsonl.gz");
    write_gzip(&raw_gz, &raw_jsonl);

    let repo_dir = root_tmp.join("repo");
    fs::create_dir_all(repo_dir.join("config")).expect("mkdir config");
    fs::create_dir_all(repo_dir.join("ids")).expect("mkdir ids");
    fs::copy(
        fix.join("ids/gem-pro.tsv"),
        repo_dir.join("ids/gem-pro.tsv"),
    )
    .expect("copy ids");

    // 1. wurda data extract
    let zst_path = repo_dir.join("gem-pro-subset.jsonl.zst");
    let extract_out = stdout_str(&run_cli(
        &[
            "data",
            "extract",
            "--dump",
            raw_gz.to_str().expect("utf8"),
            "--out",
            zst_path.to_str().expect("utf8"),
        ],
        &[],
    ));
    assert!(extract_out.contains("extract_sha256:"));

    let ex_json = parse_json(&run_cli(
        &[
            "--json",
            "data",
            "extract",
            "--dump",
            raw_gz.to_str().expect("utf8"),
            "--out",
            zst_path.to_str().expect("utf8"),
        ],
        &[],
    ));
    let zst_sha = ex_json["result"]["extract_sha256"]
        .as_str()
        .expect("zst sha");
    let content_sha = ex_json["result"]["extract_content_sha256"]
        .as_str()
        .expect("content sha");
    let cfg_raw = fs::read_to_string(fix.join("config/build.toml")).expect("read build.toml");
    let cfg_patched = cfg_raw.replacen(
        &format!("extract_sha256 = \"{content_sha}\""),
        &format!("extract_sha256 = \"{zst_sha}\""),
        1,
    );
    let cfg_path = repo_dir.join("config/build.toml");
    fs::write(&cfg_path, cfg_patched).expect("write build.toml");

    // 2. wurda build lexicon
    let dist_dir = root_tmp.join("dist");
    let build_out = stdout_str(&run_cli(
        &[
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
            dist_dir.to_str().expect("utf8"),
        ],
        &[],
    ));
    assert!(
        build_out.contains("Built 2026.10.01-1 (gem-pro, preview)"),
        "got: {build_out}"
    );
    assert!(
        build_out.contains("counts: 29 entries, 40 senses, 644 forms"),
        "got: {build_out}"
    );
    let wpk_path = build_out
        .lines()
        .find_map(|line| line.strip_prefix("pack: "))
        .map(PathBuf::from)
        .expect("pack path line in build output");
    let manifest_path = dist_dir.join("manifest.json");
    assert!(wpk_path.exists());
    assert!(manifest_path.exists());

    // 3. wurda data install
    let data_dir = root_tmp.join("data");
    let install_out = stdout_str(&run_cli(
        &[
            "--data",
            data_dir.to_str().expect("utf8"),
            "data",
            "install",
            wpk_path.to_str().expect("utf8"),
        ],
        &[],
    ));
    assert!(install_out.contains("Installed"));
    let pack = wpk_path.to_str().expect("utf8");

    // 4. wurda search
    let search_out = stdout_str(&run_cli(
        &["--pack", pack, "search", "sword", "--limit", "3"],
        &[],
    ));
    assert!(search_out.contains("*swerdą"));
    assert!(search_out.contains("CC BY-SA 4.0"));

    // 5. wurda entry
    let entry_out = stdout_str(&run_cli(&["--pack", pack, "entry", "swerdą"], &[]));
    assert!(entry_out.contains("gem-pro/swerda-1"), "got: {entry_out}");
    assert!(entry_out.contains("sword"), "got: {entry_out}");
    assert!(entry_out.contains("Sources:"), "got: {entry_out}");

    // 6. wurda forms
    let forms_out = stdout_str(&run_cli(&["--pack", pack, "forms", "swerdą"], &[]));
    assert!(forms_out.contains("*swerdą, noun, neuter, a-stem (gem-pro/swerda-1)"));
    assert!(forms_out.contains("swerdamaz"));

    // 7. wurda analyse
    let analyse_out = stdout_str(&run_cli(&["--pack", pack, "analyse", "swerdamaz"], &[]));
    assert!(analyse_out.contains("dative plural (Case=Dat|Number=Plur)"));
    assert!(analyse_out.contains("from the pack"));

    // 8. wurda write
    let write_out = stdout_str(&run_cli(&["--pack", pack, "write", "hundaz"], &[]));
    assert!(write_out.contains("ᚺᚢᛞᚨᛉ"));
    assert!(write_out.contains("eld.nasal-stop"));
    assert!(write_out.contains("with the nasal written (eld.nasal-stop-written)"));

    // 9. wurda read
    let read_out = stdout_str(&run_cli(&["--pack", pack, "read", "ᚺᛁᛚᛞᛁᛉ"], &[]));
    assert!(read_out.contains("*hildiz"), "got: {read_out}");
    assert!(read_out.contains("*hildīz"), "got: {read_out}");
    assert!(
        read_out.contains("nominative plural, vocative plural, genitive singular"),
        "got: {read_out}"
    );

    // 10. wurda translit
    let translit_out = stdout_str(&run_cli(&["translit", "ᚺᛁᛚᛞᛁᛉ"], &[]));
    assert_eq!(translit_out.trim(), "hildiz");

    // 11. wurda scripts
    let scripts_out = stdout_str(&run_cli(&["scripts"], &[]));
    assert!(scripts_out.contains("elder-futhark"));

    // 12. wurda profiles
    let profiles_out = stdout_str(&run_cli(&["profiles"], &[]));
    assert!(profiles_out.contains("gem-pro.elder-futhark"));

    // 13. wurda info
    let info_out = stdout_str(&run_cli(&["--pack", pack, "info"], &[]));
    assert!(info_out.contains("wurda"));
    assert!(info_out.contains("2026.10.01-1"));

    // 14. wurda validate
    let validate_out = stdout_str(&run_cli(
        &["validate", "config", cfg_path.to_str().expect("utf8")],
        &[],
    ));
    assert!(validate_out.contains("ok: config"), "got: {validate_out}");

    // 15. wurda diff
    let diff_out = stdout_str(&run_cli(&["diff", pack, pack], &[]));
    assert!(
        diff_out.contains("Changed entries: 0")
            || diff_out.contains("changed_entries")
            || diff_out.contains("Entries"),
        "got: {diff_out}"
    );

    // 16 & 17. wurda sign and wurda verify (with throwaway key strictly inside TempDir)
    let key_dir = TempDir::new("docs-keys");
    let pk_path = key_dir.path().join("test.pub");
    let sk_path = key_dir.path().join("test.key");
    let passphrase = "docs-test-passphrase";
    KeyPair::generate_and_write_encrypted_keypair(
        File::create(&pk_path).expect("create pub"),
        File::create(&sk_path).expect("create key"),
        Some("wurda-docs-test-key-do-not-trust"),
        Some(passphrase.to_owned()),
    )
    .expect("generate test keypair");

    let unsigned_verify = stdout_str(&run_cli(
        &[
            "verify",
            "--unsigned",
            manifest_path.to_str().expect("utf8"),
        ],
        &[],
    ));
    assert!(
        unsigned_verify.contains("Verified unsigned"),
        "got: {unsigned_verify}"
    );

    let sign_out = run_cli_stdin(
        &[
            "sign",
            pack,
            manifest_path.to_str().expect("utf8"),
            "--key",
            sk_path.to_str().expect("utf8"),
        ],
        format!("{passphrase}\n").as_bytes(),
    );
    let sign_str = stdout_str(&sign_out);
    assert!(sign_str.contains("Signed "), "got: {sign_str}");
    assert!(sign_str.contains(".minisig"), "got: {sign_str}");

    let verify_out = stdout_str(&run_cli(
        &[
            "verify",
            manifest_path.to_str().expect("utf8"),
            "--pubkey",
            pk_path.to_str().expect("utf8"),
            "--require-packs",
        ],
        &[],
    ));
    assert!(verify_out.contains("Verified "), "got: {verify_out}");

    // 18 & 19. wurda vectors generate and wurda vectors check
    let vec_out_dir = root_tmp.join("vectors");
    let sdk_cases = root.join("tests/vectors/cases/sdk.json");
    let gen_out = stdout_str(&run_cli(
        &[
            "--pack",
            pack,
            "vectors",
            "generate",
            sdk_cases.to_str().expect("utf8"),
            "--out",
            vec_out_dir.to_str().expect("utf8"),
        ],
        &[],
    ));
    assert!(gen_out.contains("Generated "), "got: {gen_out}");

    let chk_tmp_out = stdout_str(&run_cli(
        &[
            "--pack",
            pack,
            "vectors",
            "check",
            vec_out_dir.to_str().expect("utf8"),
            "--cases",
            sdk_cases.to_str().expect("utf8"),
        ],
        &[],
    ));
    assert!(chk_tmp_out.contains("0 diffs"), "got: {chk_tmp_out}");

    let chk_repo_out = stdout_str(&run_cli(
        &[
            "--pack",
            pack,
            "vectors",
            "check",
            root.join("tests/vectors").to_str().expect("utf8"),
            "--cases",
            root.join("tests/vectors/cases").to_str().expect("utf8"),
        ],
        &[],
    ));
    assert!(chk_repo_out.contains("0 diffs"), "got: {chk_repo_out}");
}
