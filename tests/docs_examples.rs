mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};

use minisign::KeyPair;
use serde_json::Value;

use self::common::{TempDir, parse_json, run_cli};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn collect_doc_files() -> Vec<PathBuf> {
    let root = repo_root();
    let mut files = vec![
        root.join("README.md"),
        root.join("CHANGELOG.md"),
        root.join("docs/budgets.md"),
        root.join("docs/release-notes-v0.1.md"),
        root.join("docs/release-checklist.md"),
        root.join("docs/decisions.md"),
        root.join("docs/book/book.toml"),
    ];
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
    files.push(repo_root().join("docs/decisions.md"));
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
    let book_src = root.join("docs/book/src");
    let md_files: Vec<PathBuf> = collect_doc_files()
        .into_iter()
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("md"))
        .collect();
    let mut heading_cache: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();

    for file in &md_files {
        let content = fs::read_to_string(file).expect("read markdown");
        let parent = file.parent().expect("parent dir");
        let in_book = file.starts_with(&book_src);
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
            if in_book {
                assert!(
                    !rel_part.contains(".."),
                    "book page {} must not use '..' relative link '{}'; mdBook only copies docs/book/src/",
                    file.display(),
                    target
                );
            }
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
            let allowed_root = if in_book { &book_src } else { &root };
            assert!(
                resolved.starts_with(allowed_root),
                "link '{}' in {} escapes allowed root {}",
                target,
                file.display(),
                allowed_root.display()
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

    let summary = fs::read_to_string(book_src.join("SUMMARY.md")).expect("SUMMARY.md");
    for entry in fs::read_dir(&book_src).expect("read book src") {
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

fn parse_help_commands(help_stdout: &str) -> Vec<String> {
    let mut cmds = Vec::new();
    let mut in_commands = false;
    for line in help_stdout.lines() {
        let trimmed = line.trim();
        if trimmed == "Commands:" {
            in_commands = true;
            continue;
        }
        if !in_commands {
            continue;
        }
        if trimmed.is_empty() || trimmed == "Options:" || trimmed == "Arguments:" {
            break;
        }
        if line.starts_with("  ")
            && !line.starts_with("   ")
            && let Some(name) = trimmed.split_whitespace().next()
            && name != "help"
        {
            cmds.push(name.to_owned());
        }
    }
    cmds
}

fn discover_cli_commands() -> BTreeSet<String> {
    let top_help = stdout_str(&run_cli(&["--help"], &[]));
    let top_cmds = parse_help_commands(&top_help);
    assert!(
        !top_cmds.is_empty(),
        "failed parsing top-level commands from --help:\n{top_help}"
    );
    let mut discovered = BTreeSet::new();
    for cmd in top_cmds {
        let sub_help = stdout_str(&run_cli(&[&cmd, "--help"], &[]));
        let sub_cmds = parse_help_commands(&sub_help);
        if sub_cmds.is_empty() {
            discovered.insert(cmd);
        } else {
            for sub in sub_cmds {
                discovered.insert(format!("{cmd} {sub}"));
            }
        }
    }
    discovered
}

#[derive(Debug, Clone)]
enum ExpectedOutput {
    Txt(String),
    Json(String),
}

#[derive(Debug, Clone)]
struct GuideExample {
    commands: Vec<String>,
    paired_idx: usize,
    expected: Option<ExpectedOutput>,
}

fn parse_cli_guide_examples(markdown: &str) -> Vec<GuideExample> {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim() == "```sh" {
            i += 1;
            let mut commands = Vec::new();
            while i < lines.len() && lines[i].trim() != "```" {
                let line = lines[i].trim();
                if !line.is_empty() && !line.starts_with('#') {
                    commands.push(line.to_owned());
                }
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            if commands.is_empty() {
                continue;
            }
            let mut paired_idx = 0usize;
            let mut expected = None;
            let mut j = i;
            while j < lines.len() {
                let t = lines[j].trim();
                if t.starts_with('#') || t == "```sh" {
                    break;
                }
                if let Some((idx, _)) = commands.iter().enumerate().find(|(_, cmd)| {
                    let needle = format!("`{cmd}`");
                    t.contains(&needle)
                }) {
                    paired_idx = idx;
                }
                if t == "```txt" || t == "```json" {
                    let is_json = t == "```json";
                    j += 1;
                    let mut body = Vec::new();
                    while j < lines.len() && lines[j].trim() != "```" {
                        body.push(lines[j]);
                        j += 1;
                    }
                    let text = body.join("\n");
                    expected = Some(if is_json {
                        ExpectedOutput::Json(text)
                    } else {
                        ExpectedOutput::Txt(text)
                    });
                    i = j + 1;
                    break;
                }
                j += 1;
            }
            out.push(GuideExample {
                commands,
                paired_idx,
                expected,
            });
        } else {
            i += 1;
        }
    }
    out
}

fn split_shell_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut in_double_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => {
                in_double_quotes = !in_double_quotes;
                in_token = true;
            }
            c if c.is_whitespace() && !in_double_quotes => {
                if in_token {
                    tokens.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            c => {
                cur.push(c);
                in_token = true;
            }
        }
    }
    if in_token {
        tokens.push(cur);
    }
    tokens
}

fn cli_command_key(tokens: &[String]) -> String {
    let mut i = if tokens.first().map(String::as_str) == Some("wurda") {
        1
    } else {
        0
    };
    while i < tokens.len() {
        match tokens[i].as_str() {
            "--json" | "-q" | "--quiet" => i += 1,
            "--data" | "--pack" | "--lang" | "--pairing" | "--color" => i += 2,
            s if s.starts_with('-') => i += 1,
            cmd => {
                if matches!(cmd, "data" | "build" | "vectors")
                    && let Some(sub) = tokens.get(i + 1)
                {
                    return format!("{cmd} {sub}");
                }
                return cmd.to_owned();
            }
        }
    }
    panic!("could not extract CLI subcommand from {tokens:?}");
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

fn write_clean_release_repo(repo_dir: &Path, zst_sha: &str, content_sha: &str) {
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
    fs::write(repo_dir.join("config/build.toml"), build_toml).expect("write release build.toml");
    fs::write(
        repo_dir.join("ids/gem-pro.tsv"),
        "id\tlemma\tpos\tpage\tetymology_number\tstate\tdate\n\
         gem-pro/swerda-1\tswerdą\tnoun\tReconstruction:Proto-Germanic/swerdą\t\tactive\t2026-10-30\n",
    )
    .expect("write release ids");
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
    fs::write(
        repo_dir.join("curated/gem-pro/swerda-1.yaml"),
        "id: gem-pro/swerda-1\nchanges:\n  - op: overrides.set\n    review: { status: reviewed, by: andskur, date: \"2026-12-18\" }\n    overrides:\n      - kind: addition\n        slot: \"Case=Gen|Number=Sing\"\n        form: \"swirdis\"\n        source: { work: test-work, locator: \"p. 1\" }\n",
    )
    .expect("write curated");
}

#[test]
fn cli_guide_covers_all_commands_and_matches_live_outputs() {
    let root = repo_root();
    let fix = root.join("tests/fixture");
    let discovered = discover_cli_commands();

    let guide_path = root.join("docs/book/src/cli-guide.md");
    let guide_md = fs::read_to_string(&guide_path).expect("read cli-guide.md");
    let examples = parse_cli_guide_examples(&guide_md);
    assert!(
        !examples.is_empty(),
        "no ```sh examples found in cli-guide.md"
    );

    let tmp = TempDir::new("docs-guide");
    let root_tmp = tmp.path();
    let empty_home = root_tmp.join("empty_home");
    fs::create_dir_all(&empty_home).expect("mkdir empty_home");
    let empty_home_str = empty_home.to_str().expect("utf8 empty_home");
    let isolated_env = [
        ("HOME", empty_home_str),
        ("XDG_DATA_HOME", empty_home_str),
        ("XDG_CACHE_HOME", empty_home_str),
        ("WURDA_CACHE", empty_home_str),
    ];

    // Stage preview fixture extract + repo + initial fixture.wpk
    let raw_jsonl = fs::read(fix.join("gem-pro-subset.jsonl")).expect("read fixture jsonl");
    let raw_gz = root_tmp.join("raw-wiktextract.jsonl.gz");
    write_gzip(&raw_gz, &raw_jsonl);

    let preview_repo = root_tmp.join("preview_repo");
    fs::create_dir_all(preview_repo.join("config")).expect("mkdir preview config");
    fs::create_dir_all(preview_repo.join("ids")).expect("mkdir preview ids");
    fs::copy(
        fix.join("ids/gem-pro.tsv"),
        preview_repo.join("ids/gem-pro.tsv"),
    )
    .expect("copy preview ids");
    let preview_zst = preview_repo.join("gem-pro-subset.jsonl.zst");
    let preview_ex = parse_json(&run_cli(
        &[
            "--json",
            "data",
            "extract",
            "--dump",
            raw_gz.to_str().expect("utf8"),
            "--out",
            preview_zst.to_str().expect("utf8"),
        ],
        &[],
    ));
    let preview_zst_sha = preview_ex["result"]["extract_sha256"]
        .as_str()
        .expect("preview zst sha");
    let preview_content_sha = preview_ex["result"]["extract_content_sha256"]
        .as_str()
        .expect("preview content sha");
    let preview_cfg_raw =
        fs::read_to_string(fix.join("config/build.toml")).expect("read fixture build.toml");
    let preview_cfg_path = preview_repo.join("config/build.toml");
    fs::write(
        &preview_cfg_path,
        preview_cfg_raw.replacen(
            &format!("extract_sha256 = \"{preview_content_sha}\""),
            &format!("extract_sha256 = \"{preview_zst_sha}\""),
            1,
        ),
    )
    .expect("write preview build.toml");

    let dist_dir = root_tmp.join("dist");
    stdout_str(&run_cli(
        &[
            "build",
            "lexicon",
            "--config",
            preview_cfg_path.to_str().expect("utf8"),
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
    let built_wpk = dist_dir.join("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
    let fixture_wpk = root_tmp.join("fixture.wpk");
    let old_wpk = root_tmp.join("old_gem-pro.wpk");
    fs::copy(&built_wpk, &fixture_wpk).expect("copy fixture.wpk");
    fs::copy(&built_wpk, &old_wpk).expect("copy old wpk");

    // Stage clean release repository for --release and validate all
    let release_gz = root_tmp.join("release-raw.jsonl.gz");
    let single_line = r#"{"word":"*swerdą","original_title":"Reconstruction:Proto-Germanic/swerdą","lang_code":"gem-pro","pos":"noun","senses":[{"glosses":["sword"]}]}"#;
    write_gzip(&release_gz, format!("{single_line}\n").as_bytes());
    let release_repo = root_tmp.join("release_repo");
    fs::create_dir_all(&release_repo).expect("mkdir release repo");
    let release_zst = release_repo.join("gem-pro-2026-10-01.jsonl.zst");
    let rel_ex = parse_json(&run_cli(
        &[
            "--json",
            "data",
            "extract",
            "--dump",
            release_gz.to_str().expect("utf8"),
            "--out",
            release_zst.to_str().expect("utf8"),
        ],
        &[],
    ));
    let rel_zst_sha = rel_ex["result"]["extract_sha256"]
        .as_str()
        .expect("rel zst sha");
    let rel_content_sha = rel_ex["result"]["extract_content_sha256"]
        .as_str()
        .expect("rel content sha");
    write_clean_release_repo(&release_repo, rel_zst_sha, rel_content_sha);
    let release_cfg_path = release_repo.join("config/build.toml");
    let release_prev_dir = root_tmp.join("release_prev");
    stdout_str(&run_cli(
        &[
            "build",
            "lexicon",
            "--config",
            release_cfg_path.to_str().expect("utf8"),
            "--preview",
            "--data-version",
            "2026.09.30-1",
            "--build-date",
            "2026-10-29",
            "--out",
            release_prev_dir.to_str().expect("utf8"),
        ],
        &[],
    ));
    let prev_wpk = release_prev_dir.join("wurda-lexicon-gem-pro-2026.09.30-1.wpk");
    let release_dist = root_tmp.join("release_dist");

    // Stage throwaway minisign keypair outside git
    let key_dir = TempDir::new("docs-guide-keys");
    let pk_path = key_dir.path().join("release.pub");
    let sk_path = key_dir.path().join("release.key");
    let passphrase = "docs-guide-test-passphrase";
    KeyPair::generate_and_write_encrypted_keypair(
        File::create(&pk_path).expect("create pub"),
        File::create(&sk_path).expect("create key"),
        Some("wurda-docs-test-key-do-not-trust"),
        Some(passphrase.to_owned()),
    )
    .expect("generate test keypair");

    let extract_out_zst = root_tmp.join("extracted-gem-pro-2026-10-01.jsonl.zst");
    let install_data_dir = root_tmp.join("installed_data");
    let vec_gen_out = root_tmp.join("vectors_gen");
    let ins_corpus_dir = root_tmp.join("inscriptions_repo");
    let ins_dist_dir = root_tmp.join("dist_inscriptions");
    fs::create_dir_all(ins_corpus_dir.join("config")).expect("mkdir ins config");
    fs::create_dir_all(ins_corpus_dir.join("schemas")).expect("mkdir ins schemas");
    fs::create_dir_all(ins_corpus_dir.join("inscriptions")).expect("mkdir ins data");
    let ins_sha = "7ca23e9ef9355581bacb7dcffe00bf19bbfd67c1f4d4225291b1f0c1f5c3ed2b";
    fs::write(
        ins_corpus_dir.join("config/source.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "database": "Samnordisk runtextdatabas (Scandinavian Runic-text Database), Uppsala University",
            "version": "Rundata 3.1",
            "archive": "srd2014.zip",
            "sha256": ins_sha,
            "downloaded": "2026-12-19",
            "official_url": "https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas",
            "licence": "ODbL-1.0 AND DbCL-1.0",
            "attribution": "Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas"
        })).expect("ins source json"),
    ).expect("write ins source.json");
    fs::write(
        ins_corpus_dir.join("schemas/inscription.schema.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "required": ["format_version", "id", "signum", "rundata_signum", "other_signa", "object", "dating", "inscription", "readings", "tokens", "source"]
        })).expect("ins schema json"),
    ).expect("write ins schema");
    fs::write(
        ins_corpus_dir.join("reviewers.yaml"),
        "reviewers:\n  andskur:\n    role: maintainer\n",
    )
    .expect("write ins reviewers");
    fs::write(
        ins_corpus_dir.join("inscriptions/dr-207.json"),
        serde_json::to_string_pretty(&serde_json::json!({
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
                "find_place": { "place": "Vimose", "parish": null, "district": "Fyn", "municipality": null, "country": "DK" },
                "current_location": null,
                "lost": false
            },
            "dating": { "text": "U ca 160 (Imer 2007)", "period": "proto_norse", "year_from": 160, "year_to": 160 },
            "inscription": {
                "transliteration": "harja",
                "ornamental": false,
                "sections": [{ "label": "A", "variant_group": null, "period": "proto_norse", "lines": [{ "index": 0, "text": "harja" }] }]
            },
            "readings": [{ "kind": "english", "language_label": "en", "text": "Harja.", "source": { "database": "Rundata 3.1", "file": "ENGLISH", "signum": "DR 207 U" } }],
            "tokens": [{ "index": 0, "section": "A", "raw": "harja", "span": { "start": 0, "end": 5 }, "normalised": "harja", "links": [], "unlinked_reason": "no_entry" }],
            "source": {
                "database": "Samnordisk runtextdatabas (Scandinavian Runic-text Database), Uppsala University",
                "version": "Rundata 3.1",
                "archive": "srd2014.zip",
                "sha256": ins_sha,
                "downloaded": "2026-12-19",
                "url": "https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas",
                "licence": "ODbL-1.0 AND DbCL-1.0"
            }
        })).expect("ins rec json"),
    ).expect("write ins rec");

    let ins_build_out = run_cli(
        &[
            "build",
            "inscriptions",
            "--corpus",
            ins_corpus_dir.to_str().expect("utf8"),
            "--lexicon",
            fixture_wpk.to_str().expect("utf8"),
            "--out",
            ins_dist_dir.to_str().expect("utf8"),
            "--data-version",
            "2026.12.19-1",
        ],
        &[],
    );
    assert!(
        ins_build_out.status.success(),
        "failed building staging inscriptions pack: {}",
        String::from_utf8_lossy(&ins_build_out.stderr)
    );
    let ins_wpk = ins_dist_dir.join("wurda-inscriptions-2026.12.19-1.wpk");

    let names_fixture_wpk = root_tmp.join("names-fixture.wpk");
    let names_ins_wpk = root_tmp.join("names-inscriptions.wpk");
    let names_build = Command::new("node")
        .arg(root.join("wasm/tests/build-fixture.mjs"))
        .arg(env!("CARGO_BIN_EXE_wurda"))
        .arg(&names_fixture_wpk)
        .arg("--with-inscriptions")
        .arg(&names_ins_wpk)
        .output()
        .expect("run build-fixture.mjs for name builder docs");
    assert!(
        names_build.status.success(),
        "failed building name fixture packs: {}",
        String::from_utf8_lossy(&names_build.stderr)
    );

    let rl_corpus_dir = root_tmp.join("rune_lore_repo");
    let rl_dist_dir = root_tmp.join("dist_rune_lore");
    for d in ["sources", "poems", "third-party", "meanings", "kennings"] {
        fs::create_dir_all(rl_corpus_dir.join(d)).expect("mkdir rl corpus");
    }
    fs::write(
        rl_corpus_dir.join("sources/works.yaml"),
        "works:\n  - id: w1\n    title: T\n    author: A\n    year: 2026\n    publication: P\n    licence: CC0\n    opened: true\n",
    )
    .expect("write rl works");
    let rl_non_wpk = root_tmp.join("non-fixture.wpk");
    let rl_non_bytes =
        wurda_lexicon_builder::PackWriter::write(&wurda_lexicon_builder::PackInput {
            meta: wurda_lexicon_builder::PackMetaInput {
                data_version: "non-docs-1".to_owned(),
                languages: vec!["non".to_owned()],
                sources: vec![],
                licence: "CC BY-SA 4.0".to_owned(),
                attribution: "Docs fixture".to_owned(),
                builder_version: "0.7.0".to_owned(),
                alphabet_rule_pack: None,
                morphology_table_pack: None,
                orthography_majors: std::collections::BTreeMap::new(),
            },
            entries: vec![],
            redirects: vec![],
        })
        .expect("write minimal non pack");
    fs::write(&rl_non_wpk, rl_non_bytes).expect("write rl non.wpk");
    let rl_build_out = run_cli(
        &[
            "build",
            "rune-lore",
            "--corpus",
            rl_corpus_dir.to_str().expect("utf8"),
            "--lexicon",
            rl_non_wpk.to_str().expect("utf8"),
            "--out",
            rl_dist_dir.to_str().expect("utf8"),
            "--data-version",
            "2026.12.27-1",
        ],
        &[],
    );
    assert!(
        rl_build_out.status.success(),
        "failed building staging rune-lore pack: {}",
        String::from_utf8_lossy(&rl_build_out.stderr)
    );
    let rl_wpk = rl_dist_dir.join("wurda-rune-lore-2026.12.27-1.wpk");

    let mut executed_commands = BTreeSet::new();

    for example in examples {
        for (idx, raw_cmd) in example.commands.iter().enumerate() {
            let raw_tokens = split_shell_tokens(raw_cmd);
            assert_eq!(
                raw_tokens.first().map(String::as_str),
                Some("wurda"),
                "expected ```sh command in cli-guide.md to invoke `wurda`: '{raw_cmd}'"
            );
            let cmd_key = cli_command_key(&raw_tokens);
            let is_release_build = raw_tokens.iter().any(|t| t == "--release");
            let is_validate_all = cmd_key == "validate" && raw_tokens.iter().any(|t| t == "all");

            let args: Vec<String> = raw_tokens[1..]
                .iter()
                .map(|tok| match tok.as_str() {
                    "fixture.wpk" | "new/gem-pro.wpk" => fixture_wpk.to_string_lossy().into_owned(),
                    "inscriptions.wpk" => ins_wpk.to_string_lossy().into_owned(),
                    "names-fixture.wpk" => names_fixture_wpk.to_string_lossy().into_owned(),
                    "names-inscriptions.wpk" => names_ins_wpk.to_string_lossy().into_owned(),
                    "inscriptions-repo" => ins_corpus_dir.to_string_lossy().into_owned(),
                    "dist-inscriptions" => ins_dist_dir.to_string_lossy().into_owned(),
                    "rune-lore.wpk" => rl_wpk.to_string_lossy().into_owned(),
                    "rune-lore-repo" => rl_corpus_dir.to_string_lossy().into_owned(),
                    "non-fixture.wpk" => rl_non_wpk.to_string_lossy().into_owned(),
                    "dist-rune-lore" => rl_dist_dir.to_string_lossy().into_owned(),
                    "raw-wiktextract.jsonl.gz" => raw_gz.to_string_lossy().into_owned(),
                    "gem-pro-2026-10-01.jsonl.zst" => {
                        extract_out_zst.to_string_lossy().into_owned()
                    }
                    "/tmp/wurda-data" => install_data_dir.to_string_lossy().into_owned(),
                    "dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk" => {
                        built_wpk.to_string_lossy().into_owned()
                    }
                    "dist/manifest.json" => dist_dir
                        .join("manifest.json")
                        .to_string_lossy()
                        .into_owned(),
                    "old/gem-pro.wpk" => old_wpk.to_string_lossy().into_owned(),
                    "prev/gem-pro.wpk" => prev_wpk.to_string_lossy().into_owned(),
                    "repo/config/build.toml" => if is_release_build {
                        &release_cfg_path
                    } else {
                        &preview_cfg_path
                    }
                    .to_string_lossy()
                    .into_owned(),
                    "repo" => if is_validate_all {
                        &release_repo
                    } else {
                        &preview_repo
                    }
                    .to_string_lossy()
                    .into_owned(),
                    "dist" => if is_release_build {
                        &release_dist
                    } else {
                        &dist_dir
                    }
                    .to_string_lossy()
                    .into_owned(),
                    "/path/to/release.key" => sk_path.to_string_lossy().into_owned(),
                    "/path/to/release.pub" => pk_path.to_string_lossy().into_owned(),
                    "tests/vectors/cases" => root
                        .join("tests/vectors/cases")
                        .to_string_lossy()
                        .into_owned(),
                    "tests/vectors" => {
                        if cmd_key == "vectors generate" {
                            vec_gen_out.to_string_lossy().into_owned()
                        } else {
                            root.join("tests/vectors").to_string_lossy().into_owned()
                        }
                    }
                    other => other.to_owned(),
                })
                .collect();

            let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
            if cmd_key == "data install-voice" && raw_cmd.contains("--manifest https://") {
                executed_commands.insert(cmd_key);
                continue;
            }
            let output = if cmd_key == "sign" {
                run_cli_stdin(&arg_refs, format!("{passphrase}\n").as_bytes())
            } else {
                run_cli(&arg_refs, &isolated_env)
            };
            if cmd_key == "speak" {
                let stderr = String::from_utf8_lossy(&output.stderr);
                assert_eq!(
                    output.status.code(),
                    Some(4),
                    "expected exit 4 for unprovisioned `{raw_cmd}`, got {:?}: {stderr}",
                    output.status.code()
                );
                assert!(
                    stderr.contains("voice pack not installed")
                        || stderr.contains("not enabled in this build"),
                    "unexpected stderr for `{raw_cmd}`: {stderr}"
                );
                executed_commands.insert(cmd_key);
                continue;
            }
            if cmd_key == "data install-voice" {
                let stderr = String::from_utf8_lossy(&output.stderr);
                assert!(
                    !output.status.success()
                        && (stderr.contains("manifest") || stderr.contains("not found")),
                    "unexpected result for `{raw_cmd}` ({:?}): {stderr}",
                    output.status.code()
                );
                executed_commands.insert(cmd_key);
                continue;
            }
            if cmd_key == "data verify-voice" {
                let stderr = String::from_utf8_lossy(&output.stderr);
                assert_eq!(
                    output.status.code(),
                    Some(4),
                    "expected exit 4 for unprovisioned `{raw_cmd}`, got {:?}: {stderr}",
                    output.status.code()
                );
                assert!(
                    stderr.contains("voice pack not installed")
                        || stderr.contains("not enabled in this build"),
                    "unexpected stderr for `{raw_cmd}`: {stderr}"
                );
                executed_commands.insert(cmd_key);
                continue;
            }
            let stdout = stdout_str(&output);
            executed_commands.insert(cmd_key);

            if idx == example.paired_idx
                && let Some(expected) = &example.expected
            {
                match expected {
                    ExpectedOutput::Txt(txt) => {
                        assert_eq!(
                            stdout.trim_end_matches('\n'),
                            txt.trim_end_matches('\n'),
                            "txt output block in cli-guide.md mismatched for `{raw_cmd}`"
                        );
                    }
                    ExpectedOutput::Json(json_str) => {
                        let actual_val: Value = serde_json::from_str(&stdout).unwrap_or_else(|e| {
                            panic!("invalid JSON stdout for `{raw_cmd}`: {e}\n{stdout}")
                        });
                        let expected_val: Value = serde_json::from_str(json_str)
                            .expect("valid expected JSON snippet in cli-guide.md");
                        assert_eq!(
                            actual_val, expected_val,
                            "json output block in cli-guide.md mismatched for `{raw_cmd}`"
                        );
                    }
                }
            }
        }
    }

    assert_eq!(
        executed_commands, discovered,
        "commands executed from cli-guide.md ```sh blocks must match CLI --help subcommands"
    );
}
