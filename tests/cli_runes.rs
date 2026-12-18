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

    // Full-stdout assert_eq for `write hundaz`.
    let w_hundaz = run_cli(&["--pack", pack_str, "write", "hundaz"], &[]);
    assert_eq!(w_hundaz.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&w_hundaz.stdout),
        concat!(
            "ᚺᚢᛞᚨᛉ   hudaz   reconstructed, no inscriptions checked yet\n",
            "\n",
            "Trace\n",
            "  x u n d a z      sounds from hundaz\n",
            "  eld.nasal-stop   A nasal directly before a stop is not written.\n",
            "  eld.z            z is written ᛉ; it never starts a word.\n",
            "  eld.letters      Every remaining sound maps to its rune by the script letter table.\n",
            "  eld.letters      Every remaining sound maps to its rune by the script letter table.\n",
            "  eld.letters      Every remaining sound maps to its rune by the script letter table.\n",
            "  eld.letters      Every remaining sound maps to its rune by the script letter table.\n",
            "  ᚺ ᚢ ᛞ ᚨ ᛉ        letters\n",
            "\n",
            "Alternative\n",
            "  ᚺᚢᚾᛞᚨᛉ   hundaz   eld.nasal-stop-written=on\n",
            "\n",
            "Basis: Proto-Germanic is reconstructed and was never written in runes. ",
            "The oldest runic inscriptions are in early Northwest Germanic. ",
            "This rendering writes the Proto-Germanic sounds with the sound values of the ",
            "Elder Futhark and the spelling habits of inscriptions from the 2nd to the 5th century. ",
            "It does not apply the sound changes that separate those inscriptions from Proto-Germanic, ",
            "so a word can look different on a real object: Proto-Germanic *hurną, ",
            "horna on the Gallehus horn. Pairing gem-pro.elder-futhark, profiles 1.0.0.\n",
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
            "  eld.z         z is written ᛉ; it never starts a word.\n",
            "  eld.letters   Every remaining sound maps to its rune by the script letter table.\n",
            "  eld.letters   Every remaining sound maps to its rune by the script letter table.\n",
            "  eld.letters   Every remaining sound maps to its rune by the script letter table.\n",
            "  eld.letters   Every remaining sound maps to its rune by the script letter table.\n",
            "  eld.letters   Every remaining sound maps to its rune by the script letter table.\n",
            "  ᚺ ᛁ ᛚ ᛞ ᛁ ᛉ   letters\n",
            "\n",
            "Basis: Proto-Germanic is reconstructed and was never written in runes. ",
            "The oldest runic inscriptions are in early Northwest Germanic. ",
            "This rendering writes the Proto-Germanic sounds with the sound values of the ",
            "Elder Futhark and the spelling habits of inscriptions from the 2nd to the 5th century. ",
            "It does not apply the sound changes that separate those inscriptions from Proto-Germanic, ",
            "so a word can look different on a real object: Proto-Germanic *hurną, ",
            "horna on the Gallehus horn. Pairing gem-pro.elder-futhark, profiles 1.0.0.\n",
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

    // `read --max 2` on rendered `hildiz` runes matches exact 2 rune-key rows; default max also includes expansions.
    let written_runes = wv["result"]["text"].as_str().expect("runes");
    let r_out = run_cli(
        &["--pack", pack_str, "read", written_runes, "--max", "2"],
        &[],
    );
    assert_eq!(r_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&r_out.stdout),
        concat!(
            "hildiz\n",
            "  *hildiz   gem-pro/hildiz-1   battle                                                  rune key\n",
            "  *hildīz   gem-pro/hildiz-1   nominative plural, vocative plural, genitive singular   rune key\n",
            "  (candidates truncated)\n",
        )
    );
    let r_full = run_cli(&["--pack", pack_str, "read", written_runes], &[]);
    assert_eq!(r_full.status.code(), Some(0));
    let r_full_txt = String::from_utf8_lossy(&r_full.stdout);
    assert!(r_full_txt.starts_with("hildiz\n  *hildiz"));
    assert!(r_full_txt.contains("unknown"));
    assert!(r_full_txt.contains("(candidates truncated)"));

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
        "elder-futhark   Elder Futhark   24 letters (U+16A0..U+16DF)   rule pack 2026.12.6; rows: kylver, standard\n"
    );

    let scripts_json = run_cli(&["--pack", pack_str, "--json", "scripts"], &[]);
    assert_eq!(scripts_json.status.code(), Some(0));
    let sv = parse_json(&scripts_json);
    assert_eq!(sv["command"], "scripts");
    assert_eq!(sv["result"][0]["id"], "elder-futhark");

    let profiles_out = run_cli(&["--pack", pack_str, "profiles"], &[]);
    assert_eq!(profiles_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&profiles_out.stdout),
        concat!(
            "Rule pack: 2026.12.6\n",
            "\n",
            "Pairings\n",
            "  gem-pro.elder-futhark   phon=gem-pro.wiktionary, orth=elder-futhark.early, translit=elder-futhark.standard   dir=ltr, sep=none   basis=convention (basis.gem-pro.elder-futhark)\n",
            "\n",
            "Phonology profiles\n",
            "  gem-pro.wiktionary   1.0.0   gem-pro   wiktionary-gem-pro\n",
            "\n",
            "Orthography profiles\n",
            "  elder-futhark.early   1.0.0   elder-futhark   jhsl-2015-0004, rundata\n",
            "\n",
            "Transliteration profiles\n",
            "  elder-futhark.standard   1.0.0   elder-futhark   -\n",
        )
    );

    let profiles_json = run_cli(&["--pack", pack_str, "--json", "profiles"], &[]);
    assert_eq!(profiles_json.status.code(), Some(0));
    let pv = parse_json(&profiles_json);
    assert_eq!(pv["command"], "profiles");
    assert_eq!(pv["result"]["pairings"][0]["id"], "gem-pro.elder-futhark");

    let info_out = run_cli(&["--pack", pack_str, "info"], &[]);
    assert_eq!(info_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&info_out.stdout),
        concat!(
            "wurda 0.1.0 (alphabet 0.1.0, morphology 0.1.0, lexicon 0.1.0)\n",
            "Rule/table packs: alphabet rules 2026.12.6, morphology tables 2026.12.7\n",
            "Packs\n",
            "  2026.12.17-1   gem-pro   5 entries, 5 senses, 40 forms   CC BY-SA 4.0\n",
            "Licences: CC BY-SA 4.0\n",
            "Attribution: Wiktionary via kaikki.org, CC BY-SA 4.0\n",
        )
    );

    let info_json = run_cli(&["--pack", pack_str, "--json", "info"], &[]);
    assert_eq!(info_json.status.code(), Some(0));
    let iv = parse_json(&info_json);
    assert_eq!(iv["command"], "info");
    assert_eq!(iv["result"]["packs"][0]["data_version"], "2026.12.17-1");
}

#[test]
fn cli_runes_packless_errors_and_broken_pipe() {
    // Isolate default data dir via XDG_DATA_HOME & HOME pointing to an empty temp dir.
    let empty_home = TempDir::new("empty-home");
    let home_str = empty_home.path().to_str().expect("utf8 path");
    let env_iso = [("HOME", home_str), ("XDG_DATA_HOME", home_str)];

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

    // Pack-requiring commands fail with exit 4 when no pack exists.
    assert_eq!(
        run_cli(&["read", "ᚺᛁᛚᛞᛁᛉ"], &env_iso).status.code(),
        Some(4)
    );
    assert_eq!(
        run_cli(&["write", "gem-pro/hildiz-1"], &env_iso)
            .status
            .code(),
        Some(4)
    );

    // Unknown pairing -> exit 3 on read, write, translit.
    let bad_pair = run_cli(&["--pairing", "bogus", "translit", "ᚺᛁᛚᛞᛁᛉ"], &env_iso);
    assert_eq!(bad_pair.status.code(), Some(3));
    let bad_pair_json = run_cli(
        &["--pairing", "bogus", "--json", "write", "hildiz"],
        &env_iso,
    );
    assert_eq!(bad_pair_json.status.code(), Some(3));
    let bpv = parse_json(&bad_pair_json);
    assert_eq!(bpv["command"], "write");
    assert_eq!(bpv["error"]["code"], "unknown_pairing");

    // Input length limit -> exit 3 on write (`> 256` chars).
    let long_text = "a".repeat(300);
    let long_write = run_cli(&["--json", "write", &long_text], &env_iso);
    assert_eq!(long_write.status.code(), Some(3));
    assert_eq!(parse_json(&long_write)["error"]["code"], "input_too_long");

    // Non-rune input to `read` -> exit 3 (`unknown_character`).
    let bad_read = run_cli(&["--pairing", "none", "--json", "read", "xyz"], &env_iso);
    assert_eq!(bad_read.status.code(), Some(3));
    assert_eq!(parse_json(&bad_read)["error"]["code"], "unknown_character");

    // BrokenPipe on multi-line `profiles` exits cleanly with code 0.
    let mut child = Command::new(env!("CARGO_BIN_EXE_wurda"))
        .arg("profiles")
        .env_remove("WURDA_DATA")
        .env("HOME", home_str)
        .env("XDG_DATA_HOME", home_str)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wurda");
    let mut stdout = child.stdout.take().expect("stdout");
    let mut one_byte = [0u8; 1];
    let _ = stdout.read(&mut one_byte);
    drop(stdout);
    let status = child.wait().expect("wait child");
    assert_eq!(status.code(), Some(0));
}
