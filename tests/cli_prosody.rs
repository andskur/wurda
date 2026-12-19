mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use jsonschema::Validator;
use serde_json::Value;
use wurda_lexicon::{AffixKind, Gender as LexGender, Pos as LexPos, ReviewStatus};
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, FactInput, GlossInput, PackInput, PackMetaInput, PackWriter,
    ReviewInput, SenseInput, SourceInput,
};

use self::common::{TempDir, parse_json, run_cli};

const FIXTURE_ATTR: &str = "English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0";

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
    let raw_gz = tmp_root.join("raw.jsonl.gz");
    write_gzip(&raw_gz, &raw_jsonl);

    let repo_dir = tmp_root.join("repo");
    fs::create_dir_all(repo_dir.join("config")).expect("mkdir config");
    fs::create_dir_all(repo_dir.join("ids")).expect("mkdir ids");
    fs::copy(
        fix.join("ids/gem-pro.tsv"),
        repo_dir.join("ids/gem-pro.tsv"),
    )
    .expect("copy ids");
    let zst = repo_dir.join("gem-pro-subset.jsonl.zst");
    let ex = parse_json(&run_cli(
        &[
            "--json",
            "data",
            "extract",
            "--dump",
            raw_gz.to_str().expect("utf8"),
            "--out",
            zst.to_str().expect("utf8"),
        ],
        &[],
    ));
    let zst_sha = ex["result"]["extract_sha256"].as_str().expect("zst sha");
    let content_sha = ex["result"]["extract_content_sha256"]
        .as_str()
        .expect("content sha");
    let cfg_raw = fs::read_to_string(fix.join("config/build.toml")).expect("read build.toml");
    let cfg_path = repo_dir.join("config/build.toml");
    fs::write(
        &cfg_path,
        cfg_raw.replacen(
            &format!("extract_sha256 = \"{content_sha}\""),
            &format!("extract_sha256 = \"{zst_sha}\""),
            1,
        ),
    )
    .expect("write build.toml");

    let dist = tmp_root.join("dist");
    let out = run_cli(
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
            dist.to_str().expect("utf8"),
        ],
        &[],
    );
    assert_eq!(out.status.code(), Some(0));
    PathBuf::from(
        parse_json(&out)["result"]["pack_path"]
            .as_str()
            .expect("pack_path"),
    )
}

fn src(page: &str) -> SourceInput {
    SourceInput::Wiktionary {
        page: format!("Reconstruction:Proto-Germanic/{page}"),
        url: format!("https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/{page}"),
        dump_date: "2026-10-01".to_owned(),
    }
}

fn imported() -> ReviewInput {
    ReviewInput {
        status: ReviewStatus::Imported,
        by: None,
        date: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn entry(
    id: &str,
    lemma: &str,
    pos: LexPos,
    affix: Option<AffixKind>,
    gender: Option<LexGender>,
    class: Option<&str>,
    gloss: &str,
) -> EntryInput {
    EntryInput {
        id: id.to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: lemma.to_owned(),
        pos,
        affix,
        gender: gender.map(|value| FactInput {
            value,
            source: src(lemma),
            review: imported(),
        }),
        class: class.map(|value| FactInput {
            value: value.to_owned(),
            source: src(lemma),
            review: imported(),
        }),
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![GlossInput {
                lang: "en".to_owned(),
                text: gloss.to_owned(),
                source: src(lemma),
                review: imported(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: vec![],
        sources: vec![src(lemma)],
        review: imported(),
        forms: vec![],
        etymology: EtymologyInput::default(),
    }
}

fn write_synthetic_pack(path: &Path) {
    let entries = vec![
        entry(
            "gem-pro/harjaz-1",
            "harjaz",
            LexPos::Noun,
            None,
            Some(LexGender::Masc),
            Some("noun.ja.m"),
            "army",
        ),
        entry(
            "gem-pro/hildiz-1",
            "hildiz",
            LexPos::Noun,
            None,
            Some(LexGender::Fem),
            Some("noun.i.f"),
            "battle, fight",
        ),
        entry(
            "gem-pro/hauzijana-1",
            "hauzijaną",
            LexPos::Verb,
            None,
            None,
            Some("verb.wk.1"),
            "to hear",
        ),
        entry(
            "gem-pro/gahauzijana-1",
            "gahauzijaną",
            LexPos::Verb,
            None,
            None,
            Some("verb.wk.1"),
            "to listen, hear",
        ),
        entry(
            "gem-pro/gastiz-1",
            "gastiz",
            LexPos::Noun,
            None,
            Some(LexGender::Masc),
            Some("noun.i.m"),
            "stranger, guest",
        ),
        entry(
            "gem-pro/warjaz-1",
            "warjaz",
            LexPos::Noun,
            None,
            Some(LexGender::Masc),
            Some("noun.ja.m"),
            "defender",
        ),
        entry(
            "gem-pro/hurjaz-1",
            "hurjaz",
            LexPos::Noun,
            None,
            Some(LexGender::Masc),
            Some("noun.ja.m"),
            "burning coal",
        ),
        entry(
            "gem-pro/harduz-1",
            "harduz",
            LexPos::Adj,
            None,
            None,
            Some("adj.u"),
            "hard",
        ),
        entry(
            "gem-pro/arjaz-1",
            "arjaz",
            LexPos::Adj,
            None,
            None,
            Some("adj.ja"),
            "distinguished, esteemed",
        ),
        entry(
            "gem-pro/ebnaz-1",
            "ebnaz",
            LexPos::Adj,
            None,
            None,
            Some("adj.a"),
            "even, level",
        ),
        entry(
            "gem-pro/jera-1",
            "jērą",
            LexPos::Noun,
            None,
            Some(LexGender::Neut),
            Some("noun.a.n"),
            "year",
        ),
        entry(
            "gem-pro/berana-1",
            "beraną",
            LexPos::Verb,
            None,
            None,
            Some("verb.st.4"),
            "to carry, to bear",
        ),
        entry(
            "gem-pro/fraberana-1",
            "fraberaną",
            LexPos::Verb,
            None,
            None,
            Some("verb.st.4"),
            "to hold back",
        ),
        entry(
            "gem-pro/thu-1",
            "þū",
            LexPos::Pron,
            None,
            None,
            None,
            "you (singular), thou",
        ),
        entry(
            "gem-pro/ana-2",
            "-āną",
            LexPos::X,
            Some(AffixKind::Suffix),
            None,
            None,
            "verb suffix",
        ),
    ];

    let bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Prosody CLI test pack".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries,
        redirects: vec![],
    })
    .expect("write synthetic pack");
    fs::write(path, bytes).expect("write pack file");
}

fn schema_validator() -> Validator {
    let schema_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json");
    let raw = fs::read_to_string(&schema_path).expect("read envelope.schema.json");
    let schema: Value = serde_json::from_str(&raw).expect("parse envelope.schema.json");
    jsonschema::draft202012::new(&schema).expect("compile envelope.schema.json")
}

fn stdout_str(out: &std::process::Output) -> String {
    assert_eq!(
        out.status.code(),
        Some(0),
        "expected exit 0, got {:?}\nstdout: {}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout.clone()).expect("utf8 stdout")
}

#[test]
fn cli_prosody_fixture_full_stdout_and_json_schema() {
    let tmp = TempDir::new("cli-prosody-fix");
    let wpk_path = build_fixture_pack(tmp.path());
    let wpk = wpk_path.to_str().expect("utf8");
    let validator = schema_validator();

    let allit = stdout_str(&run_cli(&["--pack", wpk, "alliterate", "harjaz"], &[]));
    assert_eq!(
        allit,
        format!(
            "Stave h- (harjaz)\n\
             *heruz    gem-pro/heruz-1    noun, masculine, u-stem   sword, dagger   reconstructed\n\
             *hildiz   gem-pro/hildiz-1   noun, feminine, i-stem    battle, fight   reconstructed\n\
             *hundaz   gem-pro/hundaz-1   noun, masculine, a-stem   dog             reconstructed\n\
             3 results. Data: {FIXTURE_ATTR}\n"
        )
    );

    let limited = stdout_str(&run_cli(
        &["--pack", wpk, "alliterate", "harjaz", "--limit", "1"],
        &[],
    ));
    assert_eq!(
        limited,
        format!(
            "Stave h- (harjaz)\n\
             *heruz   gem-pro/heruz-1   noun, masculine, u-stem   sword, dagger   reconstructed\n\
             1 result (1 of 3). Data: {FIXTURE_ATTR}\n"
        )
    );

    let quiet = stdout_str(&run_cli(
        &["--pack", wpk, "-q", "alliterate", "harjaz"],
        &[],
    ));
    assert_eq!(
        quiet,
        format!(
            "Stave h- (harjaz)\n\
             *heruz    gem-pro/heruz-1    noun, masculine, u-stem   sword, dagger   reconstructed\n\
             *hildiz   gem-pro/hildiz-1   noun, feminine, i-stem    battle, fight   reconstructed\n\
             *hundaz   gem-pro/hundaz-1   noun, masculine, a-stem   dog             reconstructed\n\
             Data: {FIXTURE_ATTR}\n"
        )
    );

    let rhyme = stdout_str(&run_cli(&["--pack", wpk, "rhyme", "beraną"], &[]));
    assert_eq!(
        rhyme,
        format!(
            "Rhyme -er- (aðalhending)\n\
             *heruz     gem-pro/heruz-1     noun, masculine, u-stem   sword, dagger   reconstructed\n\
             *sweraną   gem-pro/swerana-1   verb, strong class 4      to hurt         reconstructed\n\
             2 results. Data: {FIXTURE_ATTR}\n"
        )
    );

    let rhyme_half = stdout_str(&run_cli(&["--pack", wpk, "rhyme", "beraną", "--half"], &[]));
    assert_eq!(
        rhyme_half,
        format!(
            "Rhyme -r- (skothending)\n\
             *fōr        gem-pro/for-1        noun, neuter, root stem   fire                                                         reconstructed\n\
             *fōrijaną   gem-pro/forijana-1   verb, weak class 1        to cause (one) to go; lead (someone; take (someone's) lead   reconstructed\n\
             2 results. Data: {FIXTURE_ATTR}\n"
        )
    );

    let open_half = stdout_str(&run_cli(&["--pack", wpk, "rhyme", "þū", "--half"], &[]));
    assert_eq!(
        open_half,
        format!(
            "Rhyme (no coda) (skothending)\n\
             0 results. Data: {FIXTURE_ATTR}\n"
        )
    );

    for args in [
        vec!["--json", "--pack", wpk, "alliterate", "harjaz"],
        vec!["--json", "--pack", wpk, "rhyme", "beraną"],
        vec!["--json", "--pack", wpk, "rhyme", "beraną", "--half"],
        vec!["--json", "--pack", wpk, "alliterate", "-āną"],
    ] {
        let out = run_cli(&args, &[]);
        let val = parse_json(&out);
        assert!(
            validator.validate(&val).is_ok(),
            "schema validation failed for {args:?}: {}",
            validator
                .iter_errors(&val)
                .map(|e| format!("{e} at {}", e.instance_path()))
                .collect::<Vec<_>>()
                .join("; ")
        );
    }
}

#[test]
fn cli_prosody_flags_prefix_skip_alignment_and_exit_codes() {
    let tmp = TempDir::new("cli-prosody-syn");
    let wpk_path = tmp.path().join("syn.wpk");
    write_synthetic_pack(&wpk_path);
    let wpk = wpk_path.to_str().expect("utf8");

    // Prefix skip column aligns cleanly with zero trailing spaces on non-skipped rows
    let allit = stdout_str(&run_cli(&["--pack", wpk, "alliterate", "harjaz"], &[]));
    assert_eq!(
        allit,
        "Stave h- (harjaz)\n\
         *gahauzijaną   gem-pro/gahauzijana-1   verb, weak class 1         to listen, hear   reconstructed   ga- skipped\n\
         *harduz        gem-pro/harduz-1        adjective, u-stem          hard              reconstructed\n\
         *hauzijaną     gem-pro/hauzijana-1     verb, weak class 1         to hear           reconstructed\n\
         *hildiz        gem-pro/hildiz-1        noun, feminine, i-stem     battle, fight     reconstructed\n\
         *hurjaz        gem-pro/hurjaz-1        noun, masculine, ja-stem   burning coal      reconstructed\n\
         5 results. Data: Prosody CLI test pack\n"
    );

    // Repeatable and comma-separated --pos match identically
    let comma = stdout_str(&run_cli(
        &["--pack", wpk, "alliterate", "harjaz", "--pos", "noun,verb"],
        &[],
    ));
    let repeat = stdout_str(&run_cli(
        &[
            "--pack",
            wpk,
            "alliterate",
            "harjaz",
            "--pos",
            "noun",
            "--pos",
            "verb",
        ],
        &[],
    ));
    assert_eq!(comma, repeat);
    assert!(!comma.contains("harduz"));
    assert!(comma.contains("gahauzijaną"));
    assert!(comma.contains("hildiz"));

    // Truncation count line (N of TOTAL)
    let trunc = stdout_str(&run_cli(
        &["--pack", wpk, "alliterate", "harjaz", "--limit", "2"],
        &[],
    ));
    assert!(trunc.ends_with("2 results (2 of 5). Data: Prosody CLI test pack\n"));

    // --no-prefix-skip on alliterate and rhyme
    let no_skip_a = stdout_str(&run_cli(
        &["--pack", wpk, "alliterate", "harjaz", "--no-prefix-skip"],
        &[],
    ));
    assert!(!no_skip_a.contains("gahauzijaną"));

    let no_skip_r = stdout_str(&run_cli(
        &["--pack", wpk, "rhyme", "fraberaną", "--no-prefix-skip"],
        &[],
    ));
    assert!(no_skip_r.starts_with("Rhyme -ab- (aðalhending)\n"));
    assert!(!no_skip_r.contains("beraną"));

    // --same-vowel and --norse
    let same_v = stdout_str(&run_cli(
        &["--pack", wpk, "alliterate", "arjaz", "--same-vowel"],
        &[],
    ));
    assert!(same_v.contains("0 results."));

    let norse = stdout_str(&run_cli(
        &["--pack", wpk, "alliterate", "arjaz", "--norse"],
        &[],
    ));
    assert!(norse.contains("*jērą"));

    // --loose
    let loose = stdout_str(&run_cli(
        &["--pack", wpk, "rhyme", "harjaz", "--loose"],
        &[],
    ));
    assert!(loose.starts_with("Rhyme -ar- (aðalhending, loose)\n"));
    assert!(loose.contains("*harduz"));
    assert!(loose.contains("*warjaz"));

    // Exit codes: 3 for input/lookup errors, 2 for invalid --pos
    assert_eq!(
        run_cli(&["--pack", wpk, "alliterate", "   "], &[])
            .status
            .code(),
        Some(3)
    );
    assert_eq!(
        run_cli(&["--pack", wpk, "alliterate", "-āną"], &[])
            .status
            .code(),
        Some(3)
    );
    assert_eq!(
        run_cli(&["--pack", wpk, "--lang", "non", "rhyme", "harjaz"], &[])
            .status
            .code(),
        Some(3)
    );
    assert_eq!(
        run_cli(
            &["--pack", wpk, "alliterate", "harjaz", "--pos", "bogus"],
            &[]
        )
        .status
        .code(),
        Some(2)
    );
}

#[test]
fn cli_prosody_same_root_hiding_and_flag() {
    let tmp = TempDir::new("cli-prosody-sr");
    let wpk_path = tmp.path().join("sr.wpk");
    let entries = vec![
        entry(
            "gem-pro/harjaz-1",
            "harjaz",
            LexPos::Noun,
            None,
            Some(LexGender::Masc),
            Some("noun.ja.m"),
            "army",
        ),
        entry(
            "gem-pro/harjabrandaz-1",
            "Harjabrandaz",
            LexPos::Propn,
            None,
            Some(LexGender::Masc),
            Some("noun.a.m"),
            "a male given name",
        ),
        entry(
            "gem-pro/harjona-1",
            "harjōną",
            LexPos::Verb,
            None,
            None,
            Some("verb.wk.2"),
            "to overrun with an army; lay waste; ravage; devastate",
        ),
        entry(
            "gem-pro/arjaz-1",
            "arjaz",
            LexPos::Adj,
            None,
            None,
            Some("adj.ja"),
            "distinguished, esteemed",
        ),
        entry(
            "gem-pro/warjaz-1",
            "warjaz",
            LexPos::Noun,
            None,
            Some(LexGender::Masc),
            Some("noun.ja.m"),
            "defender",
        ),
    ];
    let bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Prosody CLI test pack".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries,
        redirects: vec![],
    })
    .expect("write sr pack");
    fs::write(&wpk_path, bytes).expect("write sr pack file");
    let wpk = wpk_path.to_str().expect("utf8");
    let validator = schema_validator();

    let hidden = stdout_str(&run_cli(&["--pack", wpk, "rhyme", "harjaz"], &[]));
    assert_eq!(
        hidden,
        "Rhyme -arj- (aðalhending)\n\
         *arjaz    gem-pro/arjaz-1    adjective, ja-stem         distinguished, esteemed   reconstructed\n\
         *warjaz   gem-pro/warjaz-1   noun, masculine, ja-stem   defender                  reconstructed\n\
         2 results (2 same-root hidden, --same-root to show). Data: Prosody CLI test pack\n"
    );

    let trunc_hidden = stdout_str(&run_cli(
        &["--pack", wpk, "rhyme", "harjaz", "--limit", "1"],
        &[],
    ));
    assert_eq!(
        trunc_hidden,
        "Rhyme -arj- (aðalhending)\n\
         *arjaz   gem-pro/arjaz-1   adjective, ja-stem   distinguished, esteemed   reconstructed\n\
         1 result (1 of 2; 2 same-root hidden, --same-root to show). Data: Prosody CLI test pack\n"
    );

    let shown = stdout_str(&run_cli(
        &["--pack", wpk, "rhyme", "harjaz", "--same-root"],
        &[],
    ));
    assert!(shown.contains("*Harjabrandaz"));
    assert!(shown.contains("*harjōną"));
    assert!(shown.ends_with("4 results. Data: Prosody CLI test pack\n"));

    let hidden_json = parse_json(&run_cli(&["--json", "--pack", wpk, "rhyme", "harjaz"], &[]));
    assert!(validator.validate(&hidden_json).is_ok());
    assert_eq!(hidden_json["result"]["same_root_hidden"], 2);
    assert_eq!(hidden_json["result"]["total"], 2);

    let shown_json = parse_json(&run_cli(
        &["--json", "--pack", wpk, "rhyme", "harjaz", "--same-root"],
        &[],
    ));
    assert!(validator.validate(&shown_json).is_ok());
    assert_eq!(shown_json["result"]["same_root_hidden"], 0);
    assert_eq!(shown_json["result"]["total"], 4);

    let allit_hidden = parse_json(&run_cli(
        &["--json", "--pack", wpk, "alliterate", "harjaz"],
        &[],
    ));
    assert!(validator.validate(&allit_hidden).is_ok());
    assert_eq!(allit_hidden["result"]["same_root_hidden"], 2);
    assert_eq!(allit_hidden["result"]["total"], 0);
}
