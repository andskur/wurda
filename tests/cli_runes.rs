mod common;

use std::fs;
use std::io::Read;
use std::process::{Command, Stdio};

use serde_json::Value;

use self::common::{TempDir, build_cli_fixture_pack, parse_json, run_cli};

#[test]
fn cli_runes_human_and_json_commands() {
    let tmp = TempDir::new("runes");
    let pack_path = tmp.path().join("gem-pro.wpk");
    fs::write(&pack_path, build_cli_fixture_pack()).expect("write pack");
    let pack_str = pack_path.to_str().expect("utf8 path");

    // Full-stdout assert_eq for `write hundaz` (collapsed trace, rule notes, toggle phrase, concise Basis).
    let w_hundaz = run_cli(&["--pack", pack_str, "write", "hundaz"], &[]);
    assert_eq!(w_hundaz.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&w_hundaz.stdout),
        concat!(
            "ᚺᚢᛞᚨᛉ   hudaz   reconstructed, no inscriptions checked yet\n",
            "\n",
            "Trace\n",
            "  x u n d a z      sounds from hundaz\n",
            "  eld.nasal-stop   n before d is not written\n",
            "  eld.z            z is written ᛉ; it never starts a word\n",
            "  ᚺ ᚢ ᛞ ᚨ ᛉ        letters\n",
            "\n",
            "Alternative\n",
            "  ᚺᚢᚾᛞᚨᛉ   hundaz   with the nasal written (eld.nasal-stop-written)\n",
            "\n",
            "Basis: Proto-Germanic in Elder Futhark, a convention based on inscriptions of the 2nd to 5th century. Pairing gem-pro.elder-futhark, profiles 1.0.0.\n",
        )
    );

    // Full-stdout assert_eq for `write hildiz`.
    let w_hildiz = run_cli(&["--pack", pack_str, "write", "hildiz"], &[]);
    assert_eq!(w_hildiz.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&w_hildiz.stdout),
        concat!(
            "ᚺᛁᛚᛞᛁᛉ   hildiz   reconstructed, no inscriptions checked yet\n",
            "\n",
            "Trace\n",
            "  x i l d i z   sounds from hildiz\n",
            "  eld.z         z is written ᛉ; it never starts a word\n",
            "  ᚺ ᛁ ᛚ ᛞ ᛁ ᛉ   letters\n",
            "\n",
            "Basis: Proto-Germanic in Elder Futhark, a convention based on inscriptions of the 2nd to 5th century. Pairing gem-pro.elder-futhark, profiles 1.0.0.\n",
        )
    );

    // `write` by entry ID with --separator, --direction, --no-trace, --alternatives 0, -q.
    let w_id = run_cli(
        &[
            "--pack",
            pack_str,
            "-q",
            "write",
            "gem-pro/hundaz-1",
            "--separator",
            "dot",
            "--direction",
            "rtl",
            "--alternatives",
            "0",
            "--no-trace",
        ],
        &[],
    );
    assert_eq!(w_id.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&w_id.stdout),
        "ᚺᚢᛞᚨᛉ (gem-pro/hundaz-1)   hudaz   reconstructed, no inscriptions checked yet\n"
    );

    let w_json = run_cli(
        &["--pack", pack_str, "--json", "write", "gem-pro/hildiz-1"],
        &[],
    );
    assert_eq!(w_json.status.code(), Some(0));
    let wv: Value = parse_json(&w_json);
    assert_eq!(wv["command"], "write");
    assert_eq!(wv["ok"], true);
    assert_eq!(wv["result"]["text"], "ᚺᛁᛚᛞᛁᛉ");
    assert_eq!(wv["result"]["entry_id"], "gem-pro/hildiz-1");

    // `read` hides Unknown expansions when RuneKey hits exist, and resolves lemma slot via paradigm.
    let written_runes = wv["result"]["text"].as_str().expect("runes");
    let r_out = run_cli(&["--pack", pack_str, "read", written_runes], &[]);
    assert_eq!(r_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&r_out.stdout),
        concat!(
            "hildiz\n",
            "  *hildiz   gem-pro/hildiz-1   nominative singular                                     rune key\n",
            "  *hildīz   gem-pro/hildiz-1   nominative plural, vocative plural, genitive singular   rune key\n",
            "  (18 unverified expansions hidden; pass --all to show)\n",
        )
    );

    // `read -q` omits the hidden count note; `read --all` surfaces unknown expansions.
    let r_quiet = run_cli(&["--pack", pack_str, "-q", "read", written_runes], &[]);
    assert_eq!(r_quiet.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&r_quiet.stdout).contains("unverified expansions"));

    let r_all = run_cli(&["--pack", pack_str, "read", "--all", written_runes], &[]);
    assert_eq!(r_all.status.code(), Some(0));
    let r_all_txt = String::from_utf8_lossy(&r_all.stdout);
    assert!(r_all_txt.contains("unknown"));
    assert!(r_all_txt.contains("(candidates truncated)"));

    let r_json = run_cli(
        &["--pack", pack_str, "--json", "read", "ᚺᛁᛚᛞᛁᛉ", "--max", "5"],
        &[],
    );
    assert_eq!(r_json.status.code(), Some(0));
    let rv = parse_json(&r_json);
    assert_eq!(rv["command"], "read");
    assert_eq!(rv["result"]["transliteration"], "hildiz");
    assert_eq!(rv["result"]["words"][0]["candidates"][0]["text"], "hildiz");
    assert_eq!(
        rv["result"]["words"][0]["candidates"][0]["source"],
        "rune_key_lemma"
    );

    // Translit-only read via `--pairing none`.
    let r_none = run_cli(
        &["--pack", pack_str, "--pairing", "none", "read", "ᚺᛁᛚᛞᛁᛉ"],
        &[],
    );
    assert_eq!(r_none.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&r_none.stdout), "hildiz\n");

    // Full-stdout assert_eq for `translit` forward and `--reverse`, plus JSON.
    let tr_fwd = run_cli(&["--pack", pack_str, "translit", "ᚺᛁᛚᛞᛁᛉ"], &[]);
    assert_eq!(tr_fwd.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&tr_fwd.stdout), "hildiz\n");

    let tr_rev = run_cli(
        &["--pack", pack_str, "translit", "--reverse", "hildiz"],
        &[],
    );
    assert_eq!(tr_rev.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&tr_rev.stdout), "ᚺᛁᛚᛞᛁᛉ\n");

    let tr_json = run_cli(&["--pack", pack_str, "--json", "translit", "ᚺᛁᛚᛞᛁᛉ"], &[]);
    assert_eq!(tr_json.status.code(), Some(0));
    let tv = parse_json(&tr_json);
    assert_eq!(tv["command"], "translit");
    assert_eq!(tv["result"]["output"], "hildiz");
    assert_eq!(tv["result"]["script"], "elder-futhark");

    // Full-stdout assert_eq for `scripts`, `profiles`, and `info` + JSON.
    let scripts_out = run_cli(&["--pack", pack_str, "scripts"], &[]);
    assert_eq!(scripts_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&scripts_out.stdout),
        concat!(
            "elder-futhark                 Elder Futhark                                 24 letters (U+16A0..U+16DF)     rule pack 2026.12.11; rows: kylver, standard\n",
            "younger-futhark.long-branch   Younger Futhark, long-branch                  16 letters (U+16A0..U+16E6)     rule pack 2026.12.11; rows: standard\n",
            "younger-futhark.short-twig    Younger Futhark, short-twig                   16 letters (U+16A0..U+16E7)     rule pack 2026.12.11; rows: standard\n",
            "younger-futhark.staveless     Younger Futhark, staveless (Hälsinge runes)   16 letters (U+16A0..U+16E6)     rule pack 2026.12.11; rows: standard\n",
            "medieval-runes                Medieval runes                                29 letters (U+16A0..U+16E6)     rule pack 2026.12.11; rows: standard\n",
            "gothic                        Gothic alphabet                               27 letters (U+10330..U+1034A)   rule pack 2026.12.11; rows: standard\n",
            "anglo-frisian-futhorc         Anglo-Saxon futhorc                           31 letters (U+16A0..U+16E4)     rule pack 2026.12.11; rows: standard, thames\n",
        )
    );

    let scripts_json = run_cli(&["--pack", pack_str, "--json", "scripts"], &[]);
    assert_eq!(scripts_json.status.code(), Some(0));
    let sv = parse_json(&scripts_json);
    assert_eq!(sv["command"], "scripts");
    assert_eq!(sv["result"][0]["id"], "elder-futhark");

    let profiles_out = run_cli(&["--pack", pack_str, "profiles"], &[]);
    assert_eq!(profiles_out.status.code(), Some(0));
    let profiles_stdout = String::from_utf8_lossy(&profiles_out.stdout);
    assert!(
        profiles_stdout.starts_with("Rule pack: 2026.12.11\n\nPairings\n  gem-pro.elder-futhark")
    );
    for needle in [
        "got.gothic",
        "got.elder-futhark",
        "non.medieval-runes",
        "non.younger-futhark.long-branch",
        "non.younger-futhark.short-twig",
        "non.younger-futhark.staveless",
        "non.wiktionary",
        "medieval-runes",
        "younger-futhark.long-branch",
        "younger-futhark.short-twig",
        "younger-futhark.staveless",
    ] {
        assert!(
            profiles_stdout.contains(needle),
            "profiles output missing '{needle}':\n{profiles_stdout}"
        );
    }

    let profiles_json = run_cli(&["--pack", pack_str, "--json", "profiles"], &[]);
    assert_eq!(profiles_json.status.code(), Some(0));
    let pv = parse_json(&profiles_json);
    assert_eq!(pv["command"], "profiles");
    assert_eq!(pv["result"]["pairings"][0]["id"], "gem-pro.elder-futhark");

    let info_out = run_cli(&["--pack", pack_str, "info"], &[]);
    assert_eq!(info_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&info_out.stdout),
        format!(
            "wurda {} (alphabet 0.3.0, morphology 0.4.0, lexicon 0.5.0)\n\
             Rule/table packs: alphabet rules 2026.12.11, morphology tables 2026.12.12\n\
             Packs\n  \
               2026.12.17-1   gem-pro   5 entries, 5 senses, 40 forms   CC BY-SA 4.0\n\
             Licences: CC BY-SA 4.0\n\
             Attribution: Wiktionary via kaikki.org, CC BY-SA 4.0\n",
            wurda::version()
        )
    );

    let info_json = run_cli(&["--pack", pack_str, "--json", "info"], &[]);
    assert_eq!(info_json.status.code(), Some(0));
    let iv = parse_json(&info_json);
    assert_eq!(iv["command"], "info");
    assert_eq!(iv["result"]["packs"][0]["data_version"], "2026.12.17-1");

    // Genuine BrokenPipe (EPIPE) test: `--json read` across 16 words with --max 50 (> 300 KB).
    let sixteen_words = vec!["ᚺᛁᛚᛞᛁᛉ"; 16].join(" ");
    let mut child = Command::new(env!("CARGO_BIN_EXE_wurda"))
        .args([
            "--pack",
            pack_str,
            "--json",
            "read",
            &sixteen_words,
            "--max",
            "50",
        ])
        .env_remove("WURDA_DATA")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wurda");
    let mut stdout = child.stdout.take().expect("stdout");
    let mut first = [0u8; 16];
    let _ = stdout.read(&mut first);
    drop(stdout);
    let status = child.wait().expect("wait child");
    assert_eq!(status.code(), Some(0));
}

#[test]
fn cli_runes_packless_errors_bounds_and_signatures() {
    // Isolate default data dir via all platform home/data env vars pointing to an empty temp dir.
    let empty_home = TempDir::new("empty-home");
    let home_str = empty_home.path().to_str().expect("utf8 path");
    let env_iso = [
        ("HOME", home_str),
        ("XDG_DATA_HOME", home_str),
        ("APPDATA", home_str),
        ("LOCALAPPDATA", home_str),
    ];

    // Packless scripts, profiles, info, translit, write (text), and read (--pairing none) work.
    assert_eq!(run_cli(&["scripts"], &env_iso).status.code(), Some(0));
    assert_eq!(run_cli(&["profiles"], &env_iso).status.code(), Some(0));
    let packless_info = run_cli(&["info"], &env_iso);
    assert_eq!(packless_info.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&packless_info.stdout).contains("Packs: (none loaded)"));

    let packless_tr = run_cli(&["translit", "ᚺᛁᛚᛞᛁᛉ"], &env_iso);
    assert_eq!(packless_tr.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&packless_tr.stdout), "hildiz\n");

    let packless_write = run_cli(&["write", "hildiz"], &env_iso);
    assert_eq!(packless_write.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&packless_write.stdout).contains("ᚺᛁᛚᛞᛁᛉ"));

    let packless_read_none = run_cli(&["--pairing", "none", "read", "ᚺᛁᛚᛞᛁᛉ"], &env_iso);
    assert_eq!(packless_read_none.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&packless_read_none.stdout),
        "hildiz\n"
    );

    // Pack-requiring read fails with exit 4 and suggests `--pairing none` too.
    let bad_read_pack = run_cli(&["read", "ᚺᛁᛚᛞᛁᛉ"], &env_iso);
    assert_eq!(bad_read_pack.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&bad_read_pack.stderr).contains("--pairing none"));
    assert_eq!(
        run_cli(&["write", "gem-pro/hildiz-1"], &env_iso)
            .status
            .code(),
        Some(4)
    );

    // Non-directory default data dir fails with exit 4 (only NotFound falls back to packless).
    let broken_home = TempDir::new("broken-home");
    let broken_str = broken_home.path().to_str().expect("utf8 path");
    let blocking_file = broken_home.path().join("wurda");
    fs::write(&blocking_file, b"not a dir").expect("write blocking file");
    let mac_app_support = broken_home.path().join("Library/Application Support");
    fs::create_dir_all(&mac_app_support).expect("create app support");
    fs::write(mac_app_support.join("wurda"), b"not a dir").expect("write mac blocking file");
    let broken_iso = [
        ("HOME", broken_str),
        ("XDG_DATA_HOME", broken_str),
        ("APPDATA", broken_str),
        ("LOCALAPPDATA", broken_str),
    ];
    #[cfg(unix)]
    assert_eq!(run_cli(&["scripts"], &broken_iso).status.code(), Some(4));
    assert_eq!(
        run_cli(
            &["--data", blocking_file.to_str().expect("utf8"), "scripts"],
            &env_iso
        )
        .status
        .code(),
        Some(4)
    );

    // Unverifiable .minisig in data dir refuses even packless commands (`scripts`, `write`) with exit 6.
    let sig_dir = TempDir::new("sig-dir");
    let sig_pack = sig_dir.path().join("gem-pro.wpk");
    fs::write(&sig_pack, build_cli_fixture_pack()).expect("write pack");
    fs::write(
        sig_dir.path().join("gem-pro.wpk.minisig"),
        "untrusted comment\nRWQf6LRCGA9i5\n",
    )
    .expect("write sig");
    let sig_dir_str = sig_dir.path().to_str().expect("utf8");
    assert_eq!(
        run_cli(&["--data", sig_dir_str, "scripts"], &env_iso)
            .status
            .code(),
        Some(6)
    );
    assert_eq!(
        run_cli(&["--data", sig_dir_str, "write", "hildiz"], &env_iso)
            .status
            .code(),
        Some(6)
    );

    // `clap` bounds reject out-of-range --alternatives (17) and --max (51) as usage errors (exit 2).
    let oob_alt = run_cli(
        &["--json", "write", "hildiz", "--alternatives", "17"],
        &env_iso,
    );
    assert_eq!(oob_alt.status.code(), Some(2));
    assert_eq!(parse_json(&oob_alt)["command"], "write");
    assert_eq!(parse_json(&oob_alt)["error"]["code"], "invalid_input");

    let oob_max = run_cli(
        &[
            "--pairing",
            "none",
            "--json",
            "read",
            "ᚺᛁᛚᛞᛁᛉ",
            "--max",
            "51",
        ],
        &env_iso,
    );
    assert_eq!(oob_max.status.code(), Some(2));
    assert_eq!(parse_json(&oob_max)["command"], "read");

    // Unknown `--lang` fails with exit 3 across `translit`, `read --pairing none`, and `write`.
    for cmd_args in [
        &["--lang", "xx", "--json", "translit", "ᚺᛁᛚᛞᛁᛉ"][..],
        &[
            "--lang",
            "xx",
            "--pairing",
            "none",
            "--json",
            "read",
            "ᚺᛁᛚᛞᛁᛉ",
        ][..],
        &["--lang", "xx", "--json", "write", "hildiz"][..],
    ] {
        let out = run_cli(cmd_args, &env_iso);
        assert_eq!(out.status.code(), Some(3));
        assert_eq!(parse_json(&out)["error"]["code"], "unknown_language");
    }

    // Unknown pairing -> exit 3 on write, read, translit.
    let bad_pair = run_cli(&["--pairing", "bogus", "translit", "ᚺᛁᛚᛞᛁᛉ"], &env_iso);
    assert_eq!(bad_pair.status.code(), Some(3));
    let bad_pair_json = run_cli(
        &["--pairing", "bogus", "--json", "write", "hildiz"],
        &env_iso,
    );
    assert_eq!(bad_pair_json.status.code(), Some(3));
    assert_eq!(
        parse_json(&bad_pair_json)["error"]["code"],
        "unknown_pairing"
    );

    // Input length limit -> exit 3 on write (> 256 chars).
    let long_text = "a".repeat(300);
    let long_write = run_cli(&["--json", "write", &long_text], &env_iso);
    assert_eq!(long_write.status.code(), Some(3));
    assert_eq!(parse_json(&long_write)["error"]["code"], "input_too_long");

    // Non-rune input to `read` -> exit 3 (`unknown_character`).
    let bad_read = run_cli(&["--pairing", "none", "--json", "read", "xyz"], &env_iso);
    assert_eq!(bad_read.status.code(), Some(3));
    assert_eq!(parse_json(&bad_read)["error"]["code"], "unknown_character");

    // `info -q` does not duplicate warnings to stdout (or stderr).
    let info_q = run_cli(&["-q", "info"], &env_iso);
    assert_eq!(info_q.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&info_q.stdout).contains("Warning:"));
    assert!(info_q.stderr.is_empty());

    // Old Norse works without a lexicon pack across write, read, and translit.
    let on_write = run_cli(&["--lang", "non", "--json", "write", "konungʀ"], &env_iso);
    assert_eq!(on_write.status.code(), Some(0));
    let on_wv = parse_json(&on_write);
    assert_eq!(
        on_wv["result"]["pairing"]["id"],
        "non.younger-futhark.long-branch"
    );
    assert_eq!(on_wv["result"]["text"], "ᚴᚢᚾᚢᚴᛦ");
    assert_eq!(on_wv["result"]["transliteration"], "kunukR");

    let on_sl = run_cli(
        &[
            "--pairing",
            "non.younger-futhark.staveless",
            "--json",
            "write",
            "steinn",
        ],
        &env_iso,
    );
    assert_eq!(on_sl.status.code(), Some(0));
    let on_slv = parse_json(&on_sl);
    assert_eq!(on_slv["result"]["transliteration"], "stain");
    assert!(
        on_slv["result"]["warnings"]
            .as_array()
            .is_some_and(|w| w.iter().any(|x| x["kind"] == "font_required"))
    );

    let on_read = run_cli(&["--lang", "non", "--json", "read", "ᚴᚢᚾᚢᚴᛦ"], &env_iso);
    assert_eq!(on_read.status.code(), Some(0));
    let on_rv = parse_json(&on_read);
    assert_eq!(on_rv["result"]["transliteration"], "kunukR");
    assert!(on_rv["result"]["warnings"].as_array().is_some_and(|w| {
        w.iter().any(|x| {
            x["message"]
                .as_str()
                .is_some_and(|m| m.contains("No Old Norse words are installed"))
        })
    }));

    let on_profiles = run_cli(&["--json", "profiles"], &env_iso);
    assert_eq!(on_profiles.status.code(), Some(0));
    let on_pv = parse_json(&on_profiles);
    assert_eq!(
        on_pv["result"]["pairings"][0]["id"],
        "gem-pro.elder-futhark"
    );
    assert!(
        on_pv["result"]["orthography"]
            .as_array()
            .is_some_and(|arr| arr.iter().any(|o| o["key_family"] == "younger-futhark"))
    );
}
