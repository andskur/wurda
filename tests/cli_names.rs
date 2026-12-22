#![cfg(feature = "authoring")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use jsonschema::Validator;
use serde_json::Value;

use self::common::{TempDir, parse_json};

const RUNDATA_ATTR: &str = "Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas";

fn schema_validator() -> Validator {
    let schema_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json");
    let raw = fs::read_to_string(&schema_path).expect("read envelope.schema.json");
    let schema: Value = serde_json::from_str(&raw).expect("parse envelope.schema.json");
    jsonschema::draft202012::new(&schema).expect("compile envelope.schema.json")
}

fn assert_matches_schema(validator: &Validator, instance: &Value, label: &str) {
    let msgs: Vec<String> = validator
        .iter_errors(instance)
        .map(|e| format!("{e} at {}", e.instance_path()))
        .collect();
    assert!(
        msgs.is_empty(),
        "schema validation failed for {label}: {}",
        msgs.join("; ")
    );
}

fn build_name_fixture_packs(dir: &Path) -> (PathBuf, PathBuf) {
    let lex = dir.join("lex.wpk");
    let ins = dir.join("ins.wpk");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("wasm/tests/build-fixture.mjs");
    let out = Command::new("node")
        .arg(&script)
        .arg(env!("CARGO_BIN_EXE_wurda"))
        .arg(&lex)
        .arg("--with-inscriptions")
        .arg(&ins)
        .output()
        .expect("run wasm/tests/build-fixture.mjs");
    assert!(
        out.status.success(),
        "build-fixture.mjs failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (lex, ins)
}

fn run_with_packs(lex: &Path, ins: &Path, args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wurda"));
    cmd.arg("--pack").arg(lex).arg("--pack").arg(ins).args(args);
    cmd.env_remove("WURDA_DATA");
    cmd.env_remove("CI");
    cmd.output().expect("spawn wurda")
}

#[test]
fn cli_name_golden_cases_and_schema() {
    let validator = schema_validator();
    let tmp = TempDir::new("cli-names");
    let (lex, ins) = build_name_fixture_packs(tmp.path());

    // 1. Hlewagastiz (lemma + bare form) -> attested, DR 12
    for first in ["hlewaz", "hlewa"] {
        let out_j = run_with_packs(&lex, &ins, &["--json", "name", first, "gastiz"]);
        assert_eq!(out_j.status.code(), Some(0));
        let env = parse_json(&out_j);
        assert_matches_schema(&validator, &env, &format!("name {first} gastiz"));
        assert_eq!(env["command"], "name");
        assert_eq!(env["ok"], true);
        let r = &env["result"];
        assert_eq!(r["name"], "Hlewagastiz");
        assert_eq!(r["nominative"], "hlewagastiz");
        assert_eq!(r["class"], "noun.i.m");
        assert_eq!(r["gender"], "masc");
        assert_eq!(r["label"], "attested");
        assert_eq!(r["carved_form"], "hlewagastiz");
        assert_eq!(r["carved_runes"], "ᚺᛚᛖᚹᚨᚷᚨᛊᛏᛁᛉ");
        assert_eq!(r["runes"]["text"], "ᚺᛚᛖᚹᚨᚷᚨᛊᛏᛁᛉ");
        assert_eq!(r["inscriptions"][0]["signum"], "DR 12");
        assert_eq!(r["inscriptions"][0]["object"], "gold horn");
        assert_eq!(
            r["inscriptions"][0]["find_place"],
            "Gallehus, Sønderjylland, Denmark"
        );
        assert_eq!(
            r["inscriptions"][0]["dating"],
            "Proto-Norse period, 375/400\u{2013}460/470 (Imer 2007)"
        );
        assert_eq!(r["inscriptions_attribution"], RUNDATA_ATTR);
        let paradigm = r["paradigm"].as_array().expect("paradigm array");
        assert!(!paradigm.is_empty());
        let nom_sg = paradigm
            .iter()
            .find(|row| row["slot"] == "Case=Nom|Number=Sing")
            .expect("nom sg row");
        assert_eq!(nom_sg["forms"][0]["form"], "hlewagastiz");
        assert_eq!(nom_sg["forms"][0]["label"]["kind"], "reconstructed");
        assert!(
            nom_sg["forms"][0]["label"]["inscriptions"]
                .as_array()
                .is_some_and(|a| a.is_empty())
        );
        assert_eq!(
            nom_sg["forms"][0]["label"]["checked_against"],
            "2026.12.19-fixture"
        );
        let gen_sg = paradigm
            .iter()
            .find(|row| row["slot"] == "Case=Gen|Number=Sing")
            .expect("gen sg row");
        assert_eq!(gen_sg["forms"][0]["label"]["kind"], "reconstructed");
        assert_eq!(
            gen_sg["forms"][0]["label"]["checked_against"],
            "2026.12.19-fixture"
        );
        assert!(r["warnings"].as_array().is_some_and(|w| w.is_empty()));
    }
    let out_h = run_with_packs(
        &lex,
        &ins,
        &["--color", "never", "name", "hlewaz", "gastiz"],
    );
    assert_eq!(out_h.status.code(), Some(0));
    let txt = String::from_utf8(out_h.stdout).expect("utf8");
    assert!(txt.contains("Hlewagastiz  masculine, i-stem (like *gastiz)"));
    assert!(txt.contains(
        "attested  DR 12, gold horn, Gallehus, Sønderjylland, Denmark, Proto-Norse period, 375/400\u{2013}460/470 (Imer 2007), carved: hlewagastiz"
    ));
    assert!(txt.contains("hlewa-"));
    assert!(txt.contains("-gastiz"));
    assert!(txt.contains("ᚺᛚᛖᚹᚨᚷᚨᛊᛏᛁᛉ"));
    assert!(txt.contains("Trace"));
    assert!(txt.contains("letters"));
    assert!(txt.contains("Paradigm"));
    assert!(txt.contains("Singular"));
    assert!(txt.contains("Plural"));
    assert!(txt.contains("Nominative"));
    assert!(txt.contains(RUNDATA_ATTR));

    // 2. Swēbaharjaz -> attested, Bo KJ73 + known entry
    let out_sw = run_with_packs(&lex, &ins, &["--json", "name", "swebaz", "harjaz"]);
    assert_eq!(out_sw.status.code(), Some(0));
    let env_sw = parse_json(&out_sw);
    assert_matches_schema(&validator, &env_sw, "name swebaz harjaz");
    assert_eq!(env_sw["result"]["name"], "Swēbaharjaz");
    assert_eq!(env_sw["result"]["label"], "attested");
    assert_eq!(env_sw["result"]["inscriptions"][0]["signum"], "Bo KJ73");
    assert_eq!(
        env_sw["result"]["wiktionary_entry_id"],
        "gem-pro/swebaharjaz-1"
    );

    // 3. Harjagastiz -> known
    let out_hg = run_with_packs(&lex, &ins, &["--json", "name", "harjaz", "gastiz"]);
    assert_eq!(out_hg.status.code(), Some(0));
    let env_hg = parse_json(&out_hg);
    assert_matches_schema(&validator, &env_hg, "name harjaz gastiz");
    assert_eq!(env_hg["result"]["name"], "Harjagastiz");
    assert_eq!(env_hg["result"]["label"], "known");
    assert_eq!(
        env_hg["result"]["wiktionary_entry_id"],
        "gem-pro/harjagastiz-1"
    );
    assert!(
        env_hg["result"]["inscriptions"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // 4. Ansuwulfaz -> new
    let out_aw = run_with_packs(&lex, &ins, &["--json", "name", "ansuz", "wulfaz"]);
    assert_eq!(out_aw.status.code(), Some(0));
    let env_aw = parse_json(&out_aw);
    assert_matches_schema(&validator, &env_aw, "name ansuz wulfaz");
    assert_eq!(env_aw["result"]["name"], "Ansuwulfaz");
    assert_eq!(env_aw["result"]["label"], "new");
    assert!(
        env_aw["result"]["inscriptions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(env_aw["result"]["wiktionary_entry_id"].is_null());

    // 5. Dagagastiz -> guessed a-stem first element
    let out_dg = run_with_packs(&lex, &ins, &["--json", "name", "dagaz", "gastiz"]);
    assert_eq!(out_dg.status.code(), Some(0));
    let env_dg = parse_json(&out_dg);
    assert_matches_schema(&validator, &env_dg, "name dagaz gastiz");
    assert_eq!(env_dg["result"]["name"], "Dagagastiz");
    assert_eq!(env_dg["result"]["label"], "guessed");
    assert_eq!(env_dg["result"]["first"]["origin"]["kind"], "rule");
    assert_eq!(
        env_dg["result"]["first"]["origin"]["rule_id"],
        "gem.name.first.a"
    );
    assert!(
        env_dg["result"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["rule_id"] == "gem.name.first.a")
    );

    // 6. Ansuwulfō (--female) -> guessed noun.o.f
    let out_wf = run_with_packs(
        &lex,
        &ins,
        &["--json", "name", "ansuz", "wulfaz", "--female"],
    );
    assert_eq!(out_wf.status.code(), Some(0));
    let env_wf = parse_json(&out_wf);
    assert_matches_schema(&validator, &env_wf, "name ansuz wulfaz --female");
    assert_eq!(env_wf["result"]["name"], "Ansuwulfō");
    assert_eq!(env_wf["result"]["class"], "noun.o.f");
    assert_eq!(env_wf["result"]["gender"], "fem");
    assert_eq!(env_wf["result"]["label"], "guessed");
    assert!(
        env_wf["result"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["rule_id"] == "gem.name.female.a")
    );

    // 7. Ansumunduz (--female) -> Rosseland N KJ69 agilamundon warning
    let out_mf = run_with_packs(
        &lex,
        &ins,
        &["--json", "name", "ansuz", "mundō", "--female"],
    );
    assert_eq!(out_mf.status.code(), Some(0));
    let env_mf = parse_json(&out_mf);
    assert_matches_schema(&validator, &env_mf, "name ansuz mundō --female");
    assert_eq!(env_mf["result"]["name"], "Ansumunduz");
    assert_eq!(env_mf["result"]["class"], "noun.u.f");
    assert_eq!(env_mf["result"]["gender"], "fem");
    assert_eq!(env_mf["result"]["label"], "guessed");
    assert!(
        env_mf["result"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| {
                let msg = w["message"].as_str().unwrap_or("");
                msg.contains("N KJ69") && msg.contains("agilamundon")
            })
    );

    // 8. Ansuhildiz (--female) -> inherently feminine, no female-rule warning
    let out_hf = run_with_packs(
        &lex,
        &ins,
        &["--json", "name", "ansuz", "hildiz", "--female"],
    );
    assert_eq!(out_hf.status.code(), Some(0));
    let env_hf = parse_json(&out_hf);
    assert_matches_schema(&validator, &env_hf, "name ansuz hildiz --female");
    assert_eq!(env_hf["result"]["name"], "Ansuhildiz");
    assert_eq!(env_hf["result"]["gender"], "fem");
    assert_eq!(env_hf["result"]["label"], "new");
    assert!(env_hf["result"]["warnings"].as_array().unwrap().is_empty());

    // 9. Verb as first element refused
    let out_v = run_with_packs(&lex, &ins, &["--json", "name", "beraną", "gastiz"]);
    assert_ne!(out_v.status.code(), Some(0));
    let env_v = parse_json(&out_v);
    assert_matches_schema(&validator, &env_v, "name verb refused");
    assert_eq!(env_v["ok"], false);
    assert_eq!(env_v["error"]["code"], "invalid_input");
    assert!(
        env_v["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("verb")
    );

    // 10. Root noun -rīks --female refused
    let out_rf = run_with_packs(&lex, &ins, &["--json", "name", "ansuz", "rīks", "--female"]);
    assert_ne!(out_rf.status.code(), Some(0));
    let env_rf = parse_json(&out_rf);
    assert_matches_schema(&validator, &env_rf, "name riks female refused");
    assert_eq!(env_rf["ok"], false);
    assert_eq!(env_rf["error"]["code"], "invalid_input");
    assert!(
        env_rf["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("noun.root.s")
    );

    // 11. Ambiguous waldaz lists entry IDs
    let out_amb = run_with_packs(&lex, &ins, &["--json", "name", "waldaz", "gastiz"]);
    assert_ne!(out_amb.status.code(), Some(0));
    let env_amb = parse_json(&out_amb);
    assert_matches_schema(&validator, &env_amb, "name ambiguous waldaz");
    assert_eq!(env_amb["ok"], false);
    assert_eq!(env_amb["error"]["code"], "invalid_input");
    let cands: Vec<&str> = env_amb["error"]["details"]["candidates"]
        .as_array()
        .expect("candidates")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert_eq!(cands, vec!["gem-pro/waldaz-1", "gem-pro/waldaz-2"]);

    // 12. --elements (human + JSON)
    let out_ej = run_with_packs(&lex, &ins, &["--json", "name", "--elements"]);
    assert_eq!(out_ej.status.code(), Some(0));
    let env_ej = parse_json(&out_ej);
    assert_matches_schema(&validator, &env_ej, "name --elements");
    assert_eq!(env_ej["command"], "name_elements");
    assert!(env_ej["result"]["first_elements"].as_array().unwrap().len() >= 10);
    assert!(
        env_ej["result"]["second_elements"]
            .as_array()
            .unwrap()
            .len()
            >= 12
    );
    assert_eq!(env_ej["result"]["inscriptions_attribution"], RUNDATA_ATTR);

    let out_eh = run_with_packs(&lex, &ins, &["--color", "never", "name", "--elements"]);
    assert_eq!(out_eh.status.code(), Some(0));
    let eh_txt = String::from_utf8(out_eh.stdout).expect("utf8");
    assert!(eh_txt.contains("First elements"));
    assert!(eh_txt.contains("Second elements"));
    assert!(eh_txt.contains("gem-pro/hlewaz-1"));
    assert!(eh_txt.contains("gem-pro/gastiz-1"));
    assert!(eh_txt.contains(RUNDATA_ATTR));
}
