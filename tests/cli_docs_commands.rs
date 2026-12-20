mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use self::common::run_cli;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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

fn discover_cli_commands() -> (BTreeSet<String>, BTreeSet<String>) {
    let top_out = run_cli(&["--help"], &[]);
    assert_eq!(top_out.status.code(), Some(0));
    let top_help = String::from_utf8(top_out.stdout).expect("utf8 help");
    let top_cmds = parse_help_commands(&top_help);
    assert!(!top_cmds.is_empty(), "failed parsing --help:\n{top_help}");

    let mut top_set = BTreeSet::new();
    let mut full_set = BTreeSet::new();
    for cmd in top_cmds {
        let sub_out = run_cli(&[&cmd, "--help"], &[]);
        assert_eq!(sub_out.status.code(), Some(0));
        let sub_help = String::from_utf8(sub_out.stdout).expect("utf8 sub help");
        let sub_cmds = parse_help_commands(&sub_help);
        top_set.insert(cmd.clone());
        if sub_cmds.is_empty() {
            full_set.insert(cmd);
        } else {
            for sub in sub_cmds {
                full_set.insert(format!("{cmd} {sub}"));
            }
        }
    }
    (top_set, full_set)
}

fn parse_version_tuple(name: &str) -> Option<(u64, u64, u64)> {
    let ver = name.strip_prefix("release-notes-v")?.strip_suffix(".md")?;
    let mut parts = ver.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    Some((major, minor, patch))
}

fn latest_release_notes(docs_dir: &Path) -> PathBuf {
    let mut candidates = Vec::new();
    for entry in fs::read_dir(docs_dir).expect("read docs/") {
        let path = entry.expect("dir entry").path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && let Some(ver) = parse_version_tuple(name)
        {
            candidates.push((ver, path));
        }
    }
    candidates.sort_by_key(|(ver, _)| *ver);
    candidates
        .pop()
        .map(|(_, path)| path)
        .expect("at least one docs/release-notes-v*.md file")
}

fn extract_wurda_command(line: &str, top_with_subs: &BTreeSet<String>) -> Option<String> {
    let mut trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix('$') {
        trimmed = rest.trim();
    }
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }

    let raw_tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let start_idx = if raw_tokens.first().copied() == Some("wurda") {
        1
    } else if raw_tokens.first().copied() == Some("cargo")
        && raw_tokens.contains(&"run")
        && let Some(pos) = raw_tokens.iter().position(|&t| t == "--")
    {
        pos + 1
    } else {
        return None;
    };

    let mut i = start_idx;
    while i < raw_tokens.len() {
        let tok = raw_tokens[i];
        match tok {
            "--json" | "-q" | "--quiet" | "--help" | "-h" | "--version" | "-V" => {
                return if tok == "--help" || tok == "-h" || tok == "--version" || tok == "-V" {
                    None
                } else {
                    i += 1;
                    continue;
                };
            }
            "--data" | "--pack" | "--lang" | "--pairing" | "--color" => i += 2,
            s if s.starts_with('-') => i += 1,
            cmd => {
                let cmd_str = cmd.to_owned();
                if top_with_subs.contains(&cmd_str)
                    && let Some(sub) = raw_tokens.get(i + 1)
                    && !sub.starts_with('-')
                {
                    return Some(format!("{cmd_str} {sub}"));
                }
                return Some(cmd_str);
            }
        }
    }
    None
}

fn scan_doc_file(
    path: &Path,
    available_cmds: &BTreeSet<String>,
    top_with_subs: &BTreeSet<String>,
    checked: &mut Vec<(String, String)>,
) {
    let content = fs::read_to_string(path).expect("read doc");
    let is_cli_guide = path.file_name().and_then(|n| n.to_str()) == Some("cli-guide.md");
    let mut in_fence = false;
    let mut in_authoring_section = false;
    let mut fence_lang = String::new();

    for (line_no, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if !in_fence {
            if let Some(heading) = trimmed.strip_prefix("## ") {
                in_authoring_section = is_cli_guide && heading.contains("Authoring");
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("```") {
                in_fence = true;
                fence_lang = rest.trim().to_ascii_lowercase();
                continue;
            }
            continue;
        }
        if trimmed.starts_with("```") {
            in_fence = false;
            fence_lang.clear();
            continue;
        }
        if in_authoring_section {
            continue;
        }
        if !matches!(
            fence_lang.as_str(),
            "" | "sh" | "bash" | "shell" | "console"
        ) {
            continue;
        }
        if let Some(cmd) = extract_wurda_command(trimmed, top_with_subs) {
            assert!(
                available_cmds.contains(&cmd),
                "{}:{} invokes `wurda {cmd}` which is not available in this CLI build (available: {:?})",
                path.display(),
                line_no + 1,
                available_cmds
            );
            checked.push((format!("{}:{}", path.display(), line_no + 1), cmd));
        }
    }
}

#[test]
fn all_documented_wurda_subcommands_exist_in_cli() {
    let root = repo_root();
    let (top_set, full_set) = discover_cli_commands();

    let top_with_subs: BTreeSet<String> = top_set
        .into_iter()
        .filter(|t| {
            let prefix = format!("{t} ");
            full_set.iter().any(|f| f.starts_with(&prefix))
        })
        .collect();

    let mut files = vec![
        root.join("README.md"),
        latest_release_notes(&root.join("docs")),
    ];
    let mut book_pages = Vec::new();
    for entry in fs::read_dir(root.join("docs/book/src")).expect("read docs/book/src") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("md") {
            book_pages.push(path);
        }
    }
    book_pages.sort();
    files.extend(book_pages);

    let mut checked = Vec::new();
    for file in &files {
        scan_doc_file(file, &full_set, &top_with_subs, &mut checked);
    }
    assert!(
        checked.iter().any(|(_, cmd)| cmd == "data install"),
        "expected docs scan to verify `wurda data install`, checked: {checked:?}"
    );
}
