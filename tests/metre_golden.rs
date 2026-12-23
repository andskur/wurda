mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use wurda::{
    Core, CoreConfig, ErrorCode, MetreDivision, MetreLineRole, MetreRequest, MetreRuleStatus,
    MetreSourceKind, MetreStressMark, MetreUsage, MetreVerdict, MetreWordInput,
};
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, FormInput, GlossInput, PackInput, PackMetaInput, PackWriter,
    ReviewInput, SenseInput, SourceInput,
};

use self::common::{TempDir, build_cli_fixture_pack, parse_json, run_cli};

const RUNDATA_ATTR: &str = "Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas";

fn load_envelope_validator() -> jsonschema::Validator {
    let schema_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/cli/envelope.schema.json");
    let schema: Value =
        serde_json::from_slice(&fs::read(schema_path).expect("read envelope schema"))
            .expect("parse envelope schema");
    jsonschema::draft202012::new(&schema).expect("compile envelope schema")
}

fn assert_valid_envelope(validator: &jsonschema::Validator, val: &Value, label: &str) {
    if let Err(err) = validator.validate(val) {
        panic!("schema validation failed for {label}: {err}\npayload: {val}");
    }
}

fn make_entry(id: &str, lemma: &str, pos: wurda_lexicon::Pos, gloss: &str) -> EntryInput {
    let page = format!("Reconstruction:Proto-Germanic/{lemma}");
    let src = SourceInput::Wiktionary {
        page: page.clone(),
        url: format!("https://en.wiktionary.org/wiki/{page}"),
        dump_date: "2026-10-01".to_owned(),
    };
    let rev = ReviewInput {
        status: wurda_lexicon::ReviewStatus::Imported,
        by: None,
        date: None,
    };
    EntryInput {
        id: id.to_owned(),
        lang: "gem-pro".to_owned(),
        lemma: lemma.to_owned(),
        pos,
        affix: None,
        gender: None,
        class: None,
        stems: None,
        overrides: vec![],
        senses: vec![SenseInput {
            id: "s1".to_owned(),
            glosses: vec![GlossInput {
                lang: "en".to_owned(),
                text: gloss.to_owned(),
                source: src.clone(),
                review: rev.clone(),
            }],
            tags: vec![],
        }],
        name: None,
        wiktionary_forms: vec![],
        rune_keys: vec![],
        sources: vec![src],
        review: rev,
        forms: vec![],
        etymology: EtymologyInput::default(),
    }
}

fn build_golden_inscriptions_packs(dir: &Path) -> (PathBuf, PathBuf) {
    let entries = vec![
        make_entry(
            "gem-pro/alu-1",
            "alu",
            wurda_lexicon::Pos::Noun,
            "beer, ale",
        ),
        make_entry("gem-pro/ek-1", "ek", wurda_lexicon::Pos::Pron, "I"),
        make_entry(
            "gem-pro/erlaz-1",
            "erlaz",
            wurda_lexicon::Pos::Noun,
            "man, nobleman",
        ),
        make_entry(
            "gem-pro/faihijana-1",
            "faihijaną",
            wurda_lexicon::Pos::Verb,
            "to color, paint",
        ),
        make_entry(
            "gem-pro/harjaz-1",
            "harjaz",
            wurda_lexicon::Pos::Noun,
            "army",
        ),
        make_entry(
            "gem-pro/hrozaz-1",
            "hrōzaz",
            wurda_lexicon::Pos::Adj,
            "active, stirring",
        ),
        make_entry("gem-pro/runo-1", "rūnō", wurda_lexicon::Pos::Noun, "rune"),
        make_entry("gem-pro/sa-1", "sa", wurda_lexicon::Pos::Pron, "that, the"),
        make_entry(
            "gem-pro/satjana-1",
            "satjaną",
            wurda_lexicon::Pos::Verb,
            "to set",
        ),
        make_entry(
            "gem-pro/stainawarjaz-1",
            "Stainawarjaz",
            wurda_lexicon::Pos::Propn,
            "male name",
        ),
        make_entry(
            "gem-pro/swebaharjaz-1",
            "Swēbaharjaz",
            wurda_lexicon::Pos::Propn,
            "male name",
        ),
        make_entry(
            "gem-pro/swebaz-1",
            "swēbaz",
            wurda_lexicon::Pos::Noun,
            "Suebian",
        ),
        make_entry(
            "gem-pro/swerda-1",
            "swerdą",
            wurda_lexicon::Pos::Noun,
            "sword",
        ),
        make_entry(
            "gem-pro/that-1",
            "þat",
            wurda_lexicon::Pos::Det,
            "neuter of *sa",
        ),
        make_entry("gem-pro/ut-1", "ūt", wurda_lexicon::Pos::Adv, "out"),
        make_entry(
            "gem-pro/warjaz-1",
            "warjaz",
            wurda_lexicon::Pos::Noun,
            "defender",
        ),
        make_entry(
            "gem-pro/wurkijana-1",
            "wurkijaną",
            wurda_lexicon::Pos::Verb,
            "to work",
        ),
    ];
    let meta = PackMetaInput {
        data_version: "2026.10.01-1".to_owned(),
        languages: vec!["gem-pro".to_owned()],
        licence: "CC BY-SA 4.0".to_owned(),
        attribution: "English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0".to_owned(),
        builder_version: "0.2.0".to_owned(),
        alphabet_rule_pack: None,
        morphology_table_pack: None,
        orthography_majors: BTreeMap::new(),
        sources: vec![],
    };
    let lex_bytes = PackWriter::write(&PackInput {
        meta,
        entries,
        redirects: vec![],
    })
    .expect("build golden lexicon");
    let lex_wpk = dir.join("lexicon.wpk");
    fs::write(&lex_wpk, &lex_bytes).expect("write lexicon.wpk");

    let ins_out = dir.join("ins-dist");
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture/inscriptions-golden");
    let build = run_cli(
        &[
            "--json",
            "build",
            "inscriptions",
            "--corpus",
            corpus.to_str().expect("utf8"),
            "--lexicon",
            lex_wpk.to_str().expect("utf8"),
            "--out",
            ins_out.to_str().expect("utf8"),
            "--data-version",
            "2026.12.19-golden",
        ],
        &[],
    );
    assert_eq!(
        build.status.code(),
        Some(0),
        "build inscriptions failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let ins_wpk = ins_out.join("wurda-inscriptions-2026.12.19-golden.wpk");
    assert!(
        ins_wpk.is_file(),
        "expected inscriptions pack at {ins_wpk:?}"
    );
    (lex_wpk, ins_wpk)
}

fn plain_req(lang: &str, metre: Option<&str>, text: &str) -> MetreRequest {
    MetreRequest {
        language: Some(lang.to_owned()),
        metre: metre.map(str::to_owned),
        text: Some(text.to_owned()),
        words: None,
        inscription: None,
        section: None,
    }
}

#[test]
fn golden_proto_germanic_and_old_norse_sdk_rows() {
    let core = Core::open(CoreConfig::new(Vec::new())).expect("packless core");

    // 1. DR 12 Gallehus (gem-pro): fits long line on h; later metres labelled modern_use.
    let gallehus = core
        .metre(&plain_req(
            "gem-pro",
            None,
            "ek hlewagastiz holtijaz / horna tawido",
        ))
        .expect("gallehus");
    assert_eq!(gallehus.source.kind, MetreSourceKind::Composition);
    assert_eq!(gallehus.source.label, "composition");
    assert_eq!(gallehus.metres[0].metre_id, "germanic_long_line");
    assert_eq!(gallehus.metres[0].usage, MetreUsage::PeriodForm);
    assert_eq!(gallehus.metres[0].verdict, MetreVerdict::Fits);
    assert_eq!(gallehus.metres[0].lines[0].staves.len(), 2);
    assert_eq!(gallehus.metres[0].lines[1].head_stave.as_deref(), Some("h"));
    assert!(
        gallehus.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "rhythm_not_judged")
    );
    for later in &gallehus.metres[1..] {
        assert_eq!(later.usage, MetreUsage::ModernUse, "{}", later.metre_id);
        assert_eq!(
            later.usage_note.as_deref(),
            Some("modern use of a later Norse metre")
        );
    }

    // 2. N KJ69 Rosseland: fits long line on vowels.
    let rosseland = core
        .metre(&plain_req(
            "gem-pro",
            Some("germanic_long_line"),
            "ek wagigaz irilaz / agilamudon",
        ))
        .expect("rosseland");
    assert_eq!(rosseland.metres[0].verdict, MetreVerdict::Fits);
    assert!(
        rosseland.metres[0].lines[1]
            .head_stave
            .as_deref()
            .is_some_and(|s| s.starts_with("vowel:"))
    );

    // 3. DR IK184 Tjurkö 1: fits on w; note that verb carries stave (via structured words with POS).
    let tjurko = core
        .metre(&MetreRequest {
            language: Some("gem-pro".to_owned()),
            metre: Some("germanic_long_line".to_owned()),
            text: None,
            words: Some(vec![
                MetreWordInput {
                    form: "wurte".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
                MetreWordInput {
                    form: "runoz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: true,
                },
                MetreWordInput {
                    form: "an".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
                MetreWordInput {
                    form: "walhakurne".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
            ]),
            inscription: None,
            section: None,
        })
        .expect("tjurko");
    assert_eq!(tjurko.metres[0].verdict, MetreVerdict::Fits);
    assert_eq!(tjurko.metres[0].lines[1].head_stave.as_deref(), Some("w"));

    // 4. N KJ75 Kjølevik: given division fails; auto-division finds long line + full line.
    let kjolevik_given = core
        .metre(&plain_req(
            "gem-pro",
            Some("germanic_long_line"),
            "ek hagustadaz hlaaiwido / magu minino",
        ))
        .expect("kjolevik given");
    assert_eq!(kjolevik_given.metres[0].verdict, MetreVerdict::DoesNotFit);

    let kjolevik_auto = core
        .metre(&plain_req(
            "gem-pro",
            Some("germanic_long_line"),
            "ek hagustadaz hlaaiwido magu minino",
        ))
        .expect("kjolevik auto");
    assert_eq!(
        kjolevik_auto.metres[0].division,
        MetreDivision::ChosenByWurda
    );
    assert_eq!(kjolevik_auto.metres[0].verdict, MetreVerdict::CannotTell);
    assert!(kjolevik_auto.metres[0].assumptions.iter().any(|a| {
        a.code == "division_not_given"
            && a.detail == "alliterates if divided like this; add line breaks to check it"
    }));
    assert_eq!(kjolevik_auto.metres[0].lines.len(), 3);
    assert_eq!(
        kjolevik_auto.metres[0].lines[2].role,
        MetreLineRole::FullLine
    );

    // 5. N KJ101 Eggja: plain-text gem-pro C-1 fits on s because `nis` and `ni` are in gem-pro.toml.
    // Classical Old Norse (`non`) keeps `né` only, so plain-text `non` needs explicit stress marks.
    let eggja_gem_plain = core
        .metre(&plain_req(
            "gem-pro",
            Some("germanic_long_line"),
            "nis solu sot / ok ni sakse stain skorinn",
        ))
        .expect("eggja gem plain");
    assert_eq!(eggja_gem_plain.metres[0].verdict, MetreVerdict::Fits);
    assert!(
        eggja_gem_plain.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "rhythm_not_judged"
                && a.detail.contains("Alliteration alone does not prove verse"))
    );

    let eggja_plain = core
        .metre(&plain_req(
            "non",
            Some("germanic_long_line"),
            "nis sólu sótt / ok ni sakse stain skorinn",
        ))
        .expect("eggja plain");
    assert_eq!(eggja_plain.metres[0].verdict, MetreVerdict::DoesNotFit);

    let u = |form: &str, brk: bool| MetreWordInput {
        form: form.to_owned(),
        entry_id: None,
        stress: Some(MetreStressMark::Unstressed),
        line_break_after: brk,
    };
    let w = |form: &str, brk: bool| MetreWordInput {
        form: form.to_owned(),
        entry_id: None,
        stress: None,
        line_break_after: brk,
    };
    let eggja_start = core
        .metre(&MetreRequest {
            language: Some("non".to_owned()),
            metre: Some("germanic_long_line".to_owned()),
            text: None,
            words: Some(vec![
                u("nis", false),
                w("sólu", false),
                w("sótt", true),
                u("ok", false),
                u("ni", false),
                w("sakse", false),
                w("stain", false),
                w("skorinn", false),
            ]),
            inscription: None,
            section: None,
        })
        .expect("eggja start");
    assert_eq!(eggja_start.metres[0].verdict, MetreVerdict::Fits);
    assert_eq!(
        eggja_start.metres[0].lines[1].head_stave.as_deref(),
        Some("s")
    );
    let eggja_whole = core
        .metre(&MetreRequest {
            language: Some("non".to_owned()),
            metre: Some("germanic_long_line".to_owned()),
            text: None,
            words: Some(vec![
                u("nis", false),
                w("sólu", false),
                w("sótt", true),
                u("ok", false),
                u("ni", false),
                w("sakse", false),
                w("stain", false),
                w("skorinn", true),
                u("ni", false),
                w("witi", false),
                w("mannr", true),
                w("nǫkdan", false),
                u("is", false),
                w("niþ", false),
                w("rīnʀ", true),
                u("ni", false),
                w("wiltiʀ", false),
                w("mænnʀ", false),
                w("lǣgis", false),
            ]),
            inscription: None,
            section: None,
        })
        .expect("eggja whole");
    assert_eq!(eggja_whole.metres[0].verdict, MetreVerdict::DoesNotFit);

    // Whole Eggja without line breaks never stretches one half-line across the stone.
    let eggja_auto = core
        .metre(&plain_req(
            "gem-pro",
            Some("germanic_long_line"),
            "min warb naseu wilz made þaim kaiba i bormoþa huni huwaz ob kam harie a hit lat gotna fiskz oz firnauim suwimade foki af lande ni s solu sot uk ni sakse stain skorin ni manz nakdan is na wrinz ni wiltiz manz lagi",
        ))
        .expect("eggja auto");
    let em = &eggja_auto.metres[0];
    assert_eq!(em.verdict, MetreVerdict::CannotTell);
    assert!(
        em.assumptions
            .iter()
            .any(|a| a.code == "division_not_given")
    );
    assert!(em.assumptions.iter().any(|a| a.code == "unmatched_text"));
    for line in &em.lines {
        assert!(line.resolved_syllables <= 8, "line too long: {line:?}");
    }

    // 6. DR 261 Lindholmen: does not fit.
    let lindholmen = core
        .metre(&plain_req(
            "gem-pro",
            Some("germanic_long_line"),
            "ek erilaz sa wilagaz / hateka",
        ))
        .expect("lindholmen");
    assert_eq!(lindholmen.metres[0].verdict, MetreVerdict::DoesNotFit);
    assert!(
        lindholmen
            .suggestions
            .iter()
            .any(|s| s.command.starts_with("wurda alliterate "))
    );

    // 7. DR 357 Stentoften: rhythm_not_judged note always present (never proven verse).
    let stentoften = core
        .metre(&plain_req(
            "gem-pro",
            Some("germanic_long_line"),
            "niuhaborumz niuhagestumz / hathuwolafz gaf j",
        ))
        .expect("stentoften");
    assert!(
        stentoften.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "rhythm_not_judged")
    );

    // 8. Rök, Theodoric stanza (Nordström 2023, pp. 17-18): fornyrðislag.
    let rok = core
        .metre(&plain_req(
            "non",
            Some("fornyrdislag"),
            "Rēð Þiauðrikr\nhinn þurmōði\nstilliʀ flutna\nstrąndu Hræiðmaraʀ\nsitiʀ nū garuʀ\ną̄ guta sīnum\nskialdi uƀ fatlaðʀ\nskati Mǣringa",
        ))
        .expect("rok");
    assert_eq!(rok.metres[0].verdict, MetreVerdict::Fits);
    assert!(!rok.metres[0].fragment);

    // 9. Vǫluspá 3 (Bugge 1867, p. 1, public domain): fornyrðislag.
    let voluspa = core
        .metre(&plain_req(
            "non",
            Some("fornyrdislag"),
            "Ár var alda\nþar er Ymir bygði\nvara sandr né sær\nné svalar unnir\njǫrð fannsk æva\nné upphiminn\ngap var ginnunga\nen gras hvergi",
        ))
        .expect("voluspa");
    assert_eq!(voluspa.metres[0].verdict, MetreVerdict::Fits);

    // 10. Atlamál 1 (Bugge 1867, p. 292, public domain): málaháttr; sú carries a stave.
    let atlamal = core
        .metre(&plain_req(
            "non",
            Some("malahattr"),
            "Frétt hefir ǫld ófu\nþá er endr um gørðu\nseggir samkundu\nsú var nýtt fæstum\nŒxtu einmæli\nyggt var þeim síðan\nok it sama sonum Gjúka\ner váru sannráðnir",
        ))
        .expect("atlamal");
    assert_eq!(atlamal.metres[0].verdict, MetreVerdict::Fits);
    assert!(
        atlamal.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "pronoun_or_particle_carries_stave" && a.detail.contains("sú"))
    );

    // 11. Hávamál 77 (Bugge 1867, public domain): ljóðaháttr.
    let havamal = core
        .metre(&plain_req(
            "non",
            Some("ljodahattr"),
            "Deyr fé\ndeyja frændr\ndeyr sjálfr it sama\nek veit einn\nat aldri deyr\ndómr um dauðan hvern",
        ))
        .expect("havamal");
    assert_eq!(havamal.metres[0].verdict, MetreVerdict::Fits);
    assert_eq!(havamal.metres[0].lines[2].role, MetreLineRole::FullLine);
    assert_eq!(havamal.metres[0].lines[5].role, MetreLineRole::FullLine);

    // 12. Karlevi stone (Öl 1; Söderberg & Brate 1900-1906, public domain / O'Donoghue 2023 CC BY-SA 4.0):
    // dróttkvætt, line 5 has 7 raw syllables before resolution.
    let karlevi = core
        .metre(&plain_req(
            "non",
            Some("drottkvaett"),
            "Folginn liggr hinns fylgðu\nflestr vissi þat mestar\ndæðir dolga Þrúðar\ndraugr í þeimsi haugi\nMunat reið-Viðurr ráða\nrógstarkr í Danmörku\nEndils jörmungrundar\nørgrandari landi",
        ))
        .expect("karlevi");
    assert_eq!(karlevi.metres[0].verdict, MetreVerdict::Fits);
    assert_eq!(karlevi.metres[0].lines[4].raw_syllables, 7);
    assert_eq!(karlevi.metres[0].lines[4].resolved_syllables, 6);

    // 13. Háttatal 1, first half (Sievers 1893, §60, p. 93, public domain):
    // dróttkvætt, hann carries head stave, sá er / sás merged.
    let hattatal = core
        .metre(&plain_req(
            "non",
            Some("drottkvaett"),
            "Lætr sá er Hákon heitir\nhann rekkir lið bannat\njǫrð kann frelsa fyrðum\nfriðrofs konungr ofsa",
        ))
        .expect("hattatal");
    assert!(hattatal.metres[0].fragment);
    assert_eq!(hattatal.metres[0].verdict, MetreVerdict::Fits);
    assert!(
        hattatal.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "merged_words" && a.detail.contains("sás"))
    );
    assert!(
        hattatal.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "pronoun_or_particle_carries_stave" && a.detail.contains("hann"))
    );

    // 14. Swapped Karlevi and prose sentence: not fits.
    let swapped = core
        .metre(&plain_req(
            "non",
            Some("drottkvaett"),
            "Folginn liggr hinns mestar\nflestr vissi þat fylgðu\ndæðir dolga Þrúðar\ndraugr í þeimsi haugi\nMunat reið-Viðurr ráða\nrógstarkr í Danmörku\nEndils jörmungrundar\nørgrandari landi",
        ))
        .expect("swapped karlevi");
    assert_ne!(swapped.metres[0].verdict, MetreVerdict::Fits);

    let prose = core
        .metre(&plain_req(
            "non",
            Some("drottkvaett"),
            "Maðr nokkurr fór til borgar\nok keypti sér mat ok drykk\nsíðan gekk hann heim í hús sitt\nok lagðisk til svefns um nóttina",
        ))
        .expect("prose");
    assert_ne!(prose.metres[0].verdict, MetreVerdict::Fits);
}

#[test]
fn golden_inscriptions_cli_and_sdk_and_schema() {
    let tmp = TempDir::new("metre-golden");
    let (lex_wpk, ins_wpk) = build_golden_inscriptions_packs(tmp.path());
    let validator = load_envelope_validator();

    // `wurda metre --list --json` works packless and validates against envelope.schema.json.
    let list_out = run_cli(&["--json", "metre", "--list"], &[]);
    assert_eq!(list_out.status.code(), Some(0));
    let list_val = parse_json(&list_out);
    assert_valid_envelope(&validator, &list_val, "metres --list");
    assert_eq!(list_val["result"]["metres"].as_array().unwrap().len(), 6);

    // `N KJ69` Rosseland via --inscription cites the inscription and Rundata attribution.
    let kj69_out = run_cli(
        &[
            "--json",
            "--pack",
            lex_wpk.to_str().expect("utf8"),
            "--pack",
            ins_wpk.to_str().expect("utf8"),
            "metre",
            "--inscription",
            "N KJ69",
            "--metre",
            "germanic_long_line",
        ],
        &[],
    );
    assert_eq!(kj69_out.status.code(), Some(0));
    let kj69_val = parse_json(&kj69_out);
    assert_valid_envelope(&validator, &kj69_val, "metre --inscription N KJ69");
    assert_eq!(kj69_val["result"]["source"]["kind"], "inscription");
    assert_eq!(
        kj69_val["result"]["source"]["inscription"]["signum"],
        "N KJ69"
    );
    assert_eq!(
        kj69_val["result"]["source"]["inscription"]["attribution"],
        RUNDATA_ATTR
    );
    assert_eq!(kj69_val["result"]["metres"][0]["verdict"], "cannot_tell");
    assert!(
        kj69_val["result"]["metres"][0]["assumptions"]
            .as_array()
            .expect("assumptions")
            .iter()
            .any(|a| a["code"] == "division_not_given"
                && a["detail"] == "alliterates if divided like this; add line breaks to check it")
    );
    // Accepted token links provide POS for `Ek` and `erilaz`, so neither is reported unknown
    // or assumed stressed.
    let kj69_not_found = kj69_val["result"]["not_found_words"]
        .as_array()
        .expect("not_found_words");
    assert!(
        !kj69_not_found.iter().any(|w| w
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("ek") || s.eq_ignore_ascii_case("erilaz"))),
        "linked words should not be in not_found_words: {kj69_not_found:?}"
    );
    let kj69_assumed: Vec<&str> = kj69_val["result"]["metres"][0]["assumptions"]
        .as_array()
        .expect("assumptions")
        .iter()
        .filter(|a| a["code"] == "assumed_stressed")
        .filter_map(|a| a["detail"].as_str())
        .collect();
    assert!(
        !kj69_assumed
            .iter()
            .any(|d| d.contains("'erilaz'") || d.contains("'Ek'")),
        "linked words should not be assumed_stressed: {kj69_assumed:?}"
    );
    // JSON keeps one assumed_stressed item per unlinked word (`Wagigaz`, `Agilamundon`).
    assert_eq!(kj69_assumed.len(), 2, "{kj69_assumed:?}");

    // Human output prints Rundata attribution, clean labels, and groups assumed_stressed onto one line.
    let kj69_human = run_cli(
        &[
            "--pack",
            lex_wpk.to_str().expect("utf8"),
            "--pack",
            ins_wpk.to_str().expect("utf8"),
            "metre",
            "--inscription",
            "N KJ69",
            "--metre",
            "germanic_long_line",
        ],
        &[],
    );
    assert_eq!(kj69_human.status.code(), Some(0));
    let human_stdout = String::from_utf8(kj69_human.stdout).expect("utf8");
    assert!(human_stdout.contains("N KJ69"));
    assert!(human_stdout.contains(RUNDATA_ATTR));
    assert!(!human_stdout.contains("OnVerse"));
    let assumed_lines: Vec<&str> = human_stdout
        .lines()
        .filter(|l| l.contains("Note (assumed_stressed):"))
        .collect();
    assert_eq!(
        assumed_lines.len(),
        1,
        "expected grouped assumed_stressed line: {human_stdout}"
    );
    assert!(assumed_lines[0].contains("Wagigaz") && assumed_lines[0].contains("Agilamundon"));

    // `DR 261` Lindholmen has §AP / §AQ alternative readings: without --section, returns error.
    let dr261_err = run_cli(
        &[
            "--json",
            "--pack",
            lex_wpk.to_str().expect("utf8"),
            "--pack",
            ins_wpk.to_str().expect("utf8"),
            "metre",
            "--inscription",
            "DR 261",
        ],
        &[],
    );
    assert_eq!(dr261_err.status.code(), Some(3));
    let dr261_err_val = parse_json(&dr261_err);
    assert_eq!(dr261_err_val["error"]["code"], "invalid_input");
    let cands = dr261_err_val["error"]["details"]["candidates"]
        .as_array()
        .expect("candidates");
    assert!(cands.iter().any(|v| v == "§AP"));
    assert!(cands.iter().any(|v| v == "§AQ"));

    // With --section AP, succeeds and cites §AP + attribution.
    let dr261_ap = run_cli(
        &[
            "--json",
            "--pack",
            lex_wpk.to_str().expect("utf8"),
            "--pack",
            ins_wpk.to_str().expect("utf8"),
            "metre",
            "--inscription",
            "DR 261",
            "--section",
            "AP",
            "--metre",
            "germanic_long_line",
        ],
        &[],
    );
    assert_eq!(dr261_ap.status.code(), Some(0));
    let dr261_ap_val = parse_json(&dr261_ap);
    assert_valid_envelope(
        &validator,
        &dr261_ap_val,
        "metre --inscription DR 261 --section AP",
    );
    assert_eq!(
        dr261_ap_val["result"]["source"]["inscription"]["section"],
        "§AP"
    );
    // Without line breaks, `Ek` is no longer promoted to make up a half-line of its own.
    assert_eq!(
        dr261_ap_val["result"]["metres"][0]["verdict"],
        "does_not_fit"
    );
    assert_eq!(
        dr261_ap_val["result"]["metres"][0]["division"],
        "chosen_by_wurda"
    );
    assert!(
        dr261_ap_val["result"]["metres"][0]["assumptions"]
            .as_array()
            .expect("assumptions")
            .iter()
            .any(|a| a["code"] == "rhythm_not_judged")
    );

    // `--file PATH` works and validates against schema.
    let verse_file = tmp.path().join("verse.txt");
    fs::write(&verse_file, "ek hlewagastiz holtijaz\nhorna tawido\n").expect("write verse file");
    let file_out = run_cli(
        &[
            "--json",
            "metre",
            "--file",
            verse_file.to_str().expect("utf8"),
            "--metre",
            "germanic_long_line",
        ],
        &[],
    );
    assert_eq!(file_out.status.code(), Some(0));
    let file_val = parse_json(&file_out);
    assert_valid_envelope(&validator, &file_val, "metre --file");
    assert_eq!(file_val["result"]["metres"][0]["verdict"], "fits");

    // Verify verb-carries-stave assumption with a real gem-pro verb entry ID from the pack.
    let (lex_bytes, _, _) = (fs::read(&lex_wpk).expect("read lex"), (), ());
    let lex_core = Core::open(CoreConfig::new(vec![Arc::from(lex_bytes)])).expect("lex core");
    let tjurko_pos = lex_core
        .metre(&MetreRequest {
            language: Some("gem-pro".to_owned()),
            metre: Some("germanic_long_line".to_owned()),
            text: None,
            words: Some(vec![
                MetreWordInput {
                    form: "wurte".to_owned(),
                    entry_id: Some("gem-pro/wurkijana-1".to_owned()),
                    stress: None,
                    line_break_after: false,
                },
                MetreWordInput {
                    form: "runoz".to_owned(),
                    entry_id: Some("gem-pro/runo-1".to_owned()),
                    stress: None,
                    line_break_after: true,
                },
                MetreWordInput {
                    form: "an".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
                MetreWordInput {
                    form: "walhakurne".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
            ]),
            inscription: None,
            section: None,
        })
        .expect("tjurko pos");
    assert_eq!(tjurko_pos.metres[0].verdict, MetreVerdict::Fits);
    assert!(
        tjurko_pos.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "verb_carries_stave")
    );

    // Proto-Germanic lexicon POS lookup + not_found_words + structured words with unknown name.
    let fix_bytes: Arc<[u8]> = Arc::from(build_cli_fixture_pack());
    let core = Core::open(CoreConfig::new(vec![fix_bytes])).expect("open fixture core");
    let draft = core
        .metre(&MetreRequest {
            language: Some("gem-pro".to_owned()),
            metre: Some("germanic_long_line".to_owned()),
            text: None,
            words: Some(vec![
                MetreWordInput {
                    form: "swerdą".to_owned(),
                    entry_id: Some("gem-pro/swerda-1".to_owned()),
                    stress: Some(MetreStressMark::Stressed),
                    line_break_after: false,
                },
                MetreWordInput {
                    form: "Hlewagastiz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: true,
                },
                MetreWordInput {
                    form: "wulfaz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
                MetreWordInput {
                    form: "dagaz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
            ]),
            inscription: None,
            section: None,
        })
        .expect("draft words");
    assert_eq!(draft.source.label, "composition");
    assert!(draft.not_found_words.iter().any(|w| w == "Hlewagastiz"));
    assert!(
        draft.metres[0].lines[0]
            .rules
            .iter()
            .any(|r| r.status == MetreRuleStatus::Miss)
    );
    assert!(
        draft
            .suggestions
            .iter()
            .any(|s| s.command.starts_with("wurda alliterate "))
    );

    // Reject both `text` and `words`.
    let err = core
        .metre(&MetreRequest {
            language: Some("gem-pro".to_owned()),
            metre: None,
            text: Some("horna tawido".to_owned()),
            words: Some(vec![]),
            inscription: None,
            section: None,
        })
        .expect_err("both text and words must fail");
    assert_eq!(err.code, ErrorCode::InvalidInput);
}

#[test]
fn corpus_word_lists_never_fit_long_line_without_line_breaks_and_havamal_checks() {
    let core = Core::open(CoreConfig::new(Vec::new())).expect("packless core");

    // Hávamál 77 must not fit galdralag (no extra full line) or malahattr without breaks.
    let hav_gald = core
        .metre(&plain_req(
            "non",
            Some("galdralag"),
            "Deyr fé\ndeyja frændr\ndeyr sjálfr it sama\nek veit einn\nat aldri deyr\ndómr um dauðan hvern",
        ))
        .expect("hav gald");
    assert_eq!(hav_gald.metres[0].verdict, MetreVerdict::DoesNotFit);
    assert!(
        hav_gald.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "galdralag_extra_full_line_missing")
    );
    let hav_mala_auto = core
        .metre(&plain_req(
            "non",
            Some("malahattr"),
            "Deyr fé deyja frændr deyr sjálfr it sama ek veit einn at aldri deyr dómr um dauðan hvern",
        ))
        .expect("hav mala auto");
    assert_ne!(hav_mala_auto.metres[0].verdict, MetreVerdict::Fits);

    // Deterministic random word lists drawn from golden inscription/lexicon vocabulary.
    let pool = [
        "ek",
        "alu",
        "erlaz",
        "harjaz",
        "runoz",
        "sa",
        "that",
        "ut",
        "warjaz",
        "wurte",
        "wagigaz",
        "agilamundon",
        "wilagaz",
        "hateka",
        "hlewagastiz",
        "holtijaz",
        "horna",
        "tawido",
        "hagustadaz",
        "hlaiwido",
        "magu",
        "minino",
    ];
    let mut state: u64 = 0x5755_5244_415F_494E;
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as usize
    };
    for len in [4usize, 6, 8, 12] {
        for _ in 0..30 {
            let text = (0..len)
                .map(|_| pool[next() % pool.len()])
                .collect::<Vec<_>>()
                .join(" ");
            let res = core
                .metre(&plain_req("gem-pro", Some("germanic_long_line"), &text))
                .expect("random control");
            assert_ne!(
                res.metres[0].verdict,
                MetreVerdict::Fits,
                "unexpected fits for chosen breaks: {text}"
            );
        }
    }
}

fn make_entry_with_forms(
    id: &str,
    lemma: &str,
    pos: wurda_lexicon::Pos,
    gloss: &str,
    forms: &[(&str, &str)],
) -> EntryInput {
    let mut entry = make_entry(id, lemma, pos, gloss);
    entry.forms = forms
        .iter()
        .map(|&(slot, form)| FormInput {
            slot: slot.to_owned(),
            form: form.to_owned(),
            origin: wurda_lexicon::FormOrigin::Generated,
            rune_keys: vec![],
        })
        .collect();
    entry
}

fn build_clashing_small_words_pack() -> Vec<u8> {
    let verb_imp = "Mood=Imp|Number=Sing|Person=2|Tense=Pres|VerbForm=Fin|Voice=Act";
    let verb_past = "Mood=Ind|Number=Sing|Person=1|Tense=Past|VerbForm=Fin|Voice=Act";
    let noun_voc = "Case=Voc|Number=Sing";
    let entries = vec![
        make_entry("gem-pro/after-1", "after", wurda_lexicon::Pos::Adv, "after"),
        make_entry("gem-pro/after-2", "after", wurda_lexicon::Pos::Adp, "after"),
        make_entry("gem-pro/ak-1", "ak", wurda_lexicon::Pos::Cconj, "but"),
        make_entry_with_forms(
            "gem-pro/akana-1",
            "akaną",
            wurda_lexicon::Pos::Verb,
            "to drive",
            &[(verb_imp, "ak"), (verb_past, "ok")],
        ),
        make_entry("gem-pro/an-1", "an", wurda_lexicon::Pos::Adv, "on, onto"),
        make_entry("gem-pro/an-2", "an", wurda_lexicon::Pos::Adp, "on, onto"),
        make_entry_with_forms(
            "gem-pro/ana-1",
            "-aną",
            wurda_lexicon::Pos::Verb,
            "infinitive suffix",
            &[],
        ),
        make_entry_with_forms(
            "gem-pro/ana-2",
            "-āną",
            wurda_lexicon::Pos::Verb,
            "stative suffix",
            &[(verb_imp, "ana")],
        ),
        make_entry_with_forms(
            "gem-pro/anana-1",
            "ananą",
            wurda_lexicon::Pos::Verb,
            "to breathe",
            &[(verb_imp, "an")],
        ),
        make_entry("gem-pro/at-1", "at", wurda_lexicon::Pos::Adp, "at"),
        make_entry("gem-pro/ek-1", "ek", wurda_lexicon::Pos::Pron, "I"),
        make_entry("gem-pro/furi-1", "furi", wurda_lexicon::Pos::Adv, "before"),
        make_entry("gem-pro/furi-2", "furi", wurda_lexicon::Pos::Adp, "before"),
        make_entry("gem-pro/in-1", "in", wurda_lexicon::Pos::Adp, "in"),
        make_entry_with_forms(
            "gem-pro/jehana-1",
            "jehaną",
            wurda_lexicon::Pos::Verb,
            "to say",
            &[(verb_past, "jah")],
        ),
        make_entry_with_forms(
            "gem-pro/meana-1",
            "mēaną",
            wurda_lexicon::Pos::Verb,
            "to mow",
            &[(verb_imp, "me")],
        ),
        make_entry_with_forms(
            "gem-pro/mithana-1",
            "mīþaną",
            wurda_lexicon::Pos::Verb,
            "to avoid",
            &[(verb_imp, "miþ")],
        ),
        make_entry("gem-pro/ne-1", "-nē", wurda_lexicon::Pos::Adv, "suffix"),
        make_entry("gem-pro/ne-2", "ne", wurda_lexicon::Pos::Part, "not"),
        make_entry_with_forms(
            "gem-pro/neana-1",
            "nēaną",
            wurda_lexicon::Pos::Verb,
            "to sew",
            &[(verb_imp, "ne")],
        ),
        make_entry("gem-pro/ni-1", "ni", wurda_lexicon::Pos::Part, "not"),
        make_entry_with_forms(
            "gem-pro/niz-1",
            "-niz",
            wurda_lexicon::Pos::Noun,
            "abstract noun suffix",
            &[(noun_voc, "ni")],
        ),
        make_entry_with_forms(
            "gem-pro/runo-1",
            "rūnō",
            wurda_lexicon::Pos::Noun,
            "rune",
            &[("Case=Acc|Number=Plur", "runoz")],
        ),
        make_entry("gem-pro/sa-1", "sa", wurda_lexicon::Pos::Det, "that, the"),
        make_entry(
            "gem-pro/stainaz-1",
            "stainaz",
            wurda_lexicon::Pos::Noun,
            "stone",
        ),
        make_entry("gem-pro/swa-1", "swa", wurda_lexicon::Pos::Adv, "so"),
        make_entry("gem-pro/than-1", "þan", wurda_lexicon::Pos::Adv, "then"),
        make_entry("gem-pro/than-2", "þan", wurda_lexicon::Pos::Cconj, "than"),
        make_entry("gem-pro/thau-1", "þau", wurda_lexicon::Pos::Adv, "though"),
        make_entry("gem-pro/thu-1", "þū", wurda_lexicon::Pos::Pron, "you"),
        make_entry_with_forms(
            "gem-pro/thuz-1",
            "-þuz",
            wurda_lexicon::Pos::Noun,
            "result noun suffix",
            &[(noun_voc, "þu"), (noun_voc, "þū")],
        ),
        make_entry_with_forms(
            "gem-pro/wurkijana-1",
            "wurkijaną",
            wurda_lexicon::Pos::Verb,
            "to work",
            &[(verb_past, "wurte")],
        ),
    ];
    let meta = PackMetaInput {
        data_version: "2026.10.01-clash".to_owned(),
        languages: vec!["gem-pro".to_owned()],
        licence: "CC BY-SA 4.0".to_owned(),
        attribution: "Clashing unstressed words test fixture".to_owned(),
        builder_version: "0.2.0".to_owned(),
        alphabet_rule_pack: None,
        morphology_table_pack: None,
        orthography_majors: BTreeMap::new(),
        sources: vec![],
    };
    PackWriter::write(&PackInput {
        meta,
        entries,
        redirects: vec![],
    })
    .expect("build clashing fixture pack")
}

#[test]
fn all_cited_unstressed_words_stay_unstressed_with_clashing_dictionary() {
    let pack_bytes = build_clashing_small_words_pack();
    let core = Core::open(CoreConfig::new(vec![Arc::from(pack_bytes.clone())]))
        .expect("open clashing core");

    let decoded =
        wurda_prosody::decode_rule_pack(wurda_prosody::BUILTIN_RULE_PACK).expect("decode pack");
    let gem_pro = decoded
        .payload
        .languages
        .iter()
        .find(|l| l.language == "gem-pro")
        .expect("gem-pro language rules");
    let all_words: Vec<&str> = gem_pro
        .unstressed_word_groups
        .iter()
        .flat_map(|g| g.words.iter().map(String::as_str))
        .collect();
    assert_eq!(all_words.len(), 48, "expected 48 cited gem-pro small words");

    let expect_clash = [
        "me", "an", "miþ", "jah", "ak", "ne", "þau", "swā", "ok", "after", "furi", "þan",
    ];
    let expect_no_clash = ["ek", "in", "at", "sa", "nis", "uk", "þu", "þū", "ni", "ana"];

    for word in &all_words {
        let text = format!("stainaz / {word} stainaz");
        let res = core
            .metre(&plain_req("gem-pro", Some("germanic_long_line"), &text))
            .expect("check small word");
        let m = &res.metres[0];
        assert_eq!(
            m.verdict,
            MetreVerdict::Fits,
            "cited unstressed word '{word}' failed with clashing pack: {m:?}"
        );
        let clashes: Vec<_> = m
            .assumptions
            .iter()
            .filter(|a| a.code == "unstressed_word_clash")
            .collect();
        if expect_clash.contains(word) {
            assert_eq!(
                clashes.len(),
                1,
                "expected 1 clash note for '{word}', got {clashes:?}"
            );
            assert!(
                clashes[0].detail.contains(word)
                    && clashes[0].detail.contains("unstressed")
                    && clashes[0].detail.contains("stressed"),
                "unexpected clash note wording for '{word}': {}",
                clashes[0].detail
            );
        } else if expect_no_clash.contains(word) {
            assert!(
                clashes.is_empty(),
                "expected no clash note for '{word}', got {clashes:?}"
            );
        }
    }

    // Representative CLI check against the clashing fixture pack.
    let tmp = TempDir::new("metre-clashes");
    let wpk_path = tmp.path().join("clash.wpk");
    fs::write(&wpk_path, &pack_bytes).expect("write clash wpk");
    let validator = load_envelope_validator();
    for word in ["an", "ok", "me", "þu", "swā", "ni"] {
        let text = format!("stainaz / {word} stainaz");
        let out = run_cli(
            &[
                "--json",
                "--pack",
                wpk_path.to_str().expect("utf8"),
                "metre",
                "--metre",
                "germanic_long_line",
                &text,
            ],
            &[],
        );
        assert_eq!(
            out.status.code(),
            Some(0),
            "CLI failed for '{word}': {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let val = parse_json(&out);
        assert_valid_envelope(&validator, &val, &format!("metre small word {word}"));
        assert_eq!(
            val["result"]["metres"][0]["verdict"], "fits",
            "CLI verdict for '{word}'"
        );
    }

    // Explicit entry_id override still wins (gem-pro/an-1 is adverb -> stressed).
    let by_id = core
        .metre(&MetreRequest {
            language: Some("gem-pro".to_owned()),
            metre: Some("germanic_long_line".to_owned()),
            text: None,
            words: Some(vec![
                MetreWordInput {
                    form: "stainaz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: true,
                },
                MetreWordInput {
                    form: "an".to_owned(),
                    entry_id: Some("gem-pro/an-1".to_owned()),
                    stress: None,
                    line_break_after: false,
                },
                MetreWordInput {
                    form: "stainaz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
            ]),
            inscription: None,
            section: None,
        })
        .expect("entry_id override");
    assert_eq!(by_id.metres[0].verdict, MetreVerdict::DoesNotFit);
    assert!(
        !by_id.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "unstressed_word_clash")
    );

    // Explicit stress override still wins (stressed -> DoesNotFit, unstressed -> Fits; no clash note).
    let stress_on = core
        .metre(&MetreRequest {
            language: Some("gem-pro".to_owned()),
            metre: Some("germanic_long_line".to_owned()),
            text: None,
            words: Some(vec![
                MetreWordInput {
                    form: "stainaz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: true,
                },
                MetreWordInput {
                    form: "an".to_owned(),
                    entry_id: None,
                    stress: Some(MetreStressMark::Stressed),
                    line_break_after: false,
                },
                MetreWordInput {
                    form: "stainaz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
            ]),
            inscription: None,
            section: None,
        })
        .expect("manual stressed override");
    assert_eq!(stress_on.metres[0].verdict, MetreVerdict::DoesNotFit);
    assert!(
        !stress_on.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "unstressed_word_clash")
    );

    let stress_off = core
        .metre(&MetreRequest {
            language: Some("gem-pro".to_owned()),
            metre: Some("germanic_long_line".to_owned()),
            text: None,
            words: Some(vec![
                MetreWordInput {
                    form: "stainaz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: true,
                },
                MetreWordInput {
                    form: "an".to_owned(),
                    entry_id: None,
                    stress: Some(MetreStressMark::Unstressed),
                    line_break_after: false,
                },
                MetreWordInput {
                    form: "stainaz".to_owned(),
                    entry_id: None,
                    stress: None,
                    line_break_after: false,
                },
            ]),
            inscription: None,
            section: None,
        })
        .expect("manual unstressed override");
    assert_eq!(stress_off.metres[0].verdict, MetreVerdict::Fits);
    assert!(
        !stress_off.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "unstressed_word_clash")
    );
}

#[test]
fn tjurko_and_eggja_with_clashing_dictionary_entries() {
    let pack_bytes = build_clashing_small_words_pack();
    let core = Core::open(CoreConfig::new(vec![Arc::from(pack_bytes.clone())]))
        .expect("open clashing core");
    let tmp = TempDir::new("metre-tjurko-eggja");
    let wpk_path = tmp.path().join("clash.wpk");
    fs::write(&wpk_path, &pack_bytes).expect("write clash wpk");
    let validator = load_envelope_validator();

    // Tjurkö plain text with clashing `an` entries.
    let tjurko = core
        .metre(&plain_req(
            "gem-pro",
            Some("germanic_long_line"),
            "wurte runoz / an walhakurne",
        ))
        .expect("tjurko clashing");
    assert_eq!(tjurko.metres[0].verdict, MetreVerdict::Fits);
    assert_eq!(tjurko.metres[0].lines[1].head_stave.as_deref(), Some("w"));
    assert!(
        tjurko.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "unstressed_word_clash" && a.detail.contains("'an'"))
    );

    let tjurko_cli = run_cli(
        &[
            "--json",
            "--pack",
            wpk_path.to_str().expect("utf8"),
            "metre",
            "--metre",
            "germanic_long_line",
            "wurte runoz / an walhakurne",
        ],
        &[],
    );
    assert_eq!(tjurko_cli.status.code(), Some(0));
    let tjurko_val = parse_json(&tjurko_cli);
    assert_valid_envelope(&validator, &tjurko_val, "tjurko plain text clash");
    assert_eq!(tjurko_val["result"]["metres"][0]["verdict"], "fits");
    assert_eq!(
        tjurko_val["result"]["metres"][0]["lines"][1]["head_stave"],
        "w"
    );

    // Eggja side C plain text with clashing `ok` and `ni` entries.
    let eggja = core
        .metre(&plain_req(
            "gem-pro",
            Some("germanic_long_line"),
            "nis solu sot / ok ni sakse stain skorinn",
        ))
        .expect("eggja clashing");
    assert_eq!(eggja.metres[0].verdict, MetreVerdict::Fits);
    assert_eq!(eggja.metres[0].lines[1].head_stave.as_deref(), Some("s"));
    assert!(
        eggja.metres[0]
            .assumptions
            .iter()
            .any(|a| a.code == "unstressed_word_clash" && a.detail.contains("'ok'"))
    );

    let eggja_cli = run_cli(
        &[
            "--json",
            "--pack",
            wpk_path.to_str().expect("utf8"),
            "metre",
            "--metre",
            "germanic_long_line",
            "nis solu sot / ok ni sakse stain skorinn",
        ],
        &[],
    );
    assert_eq!(eggja_cli.status.code(), Some(0));
    let eggja_val = parse_json(&eggja_cli);
    assert_valid_envelope(&validator, &eggja_val, "eggja plain text clash");
    assert_eq!(eggja_val["result"]["metres"][0]["verdict"], "fits");
    assert_eq!(
        eggja_val["result"]["metres"][0]["lines"][1]["head_stave"],
        "s"
    );
}

#[test]
fn short_text_cli_prints_fits_so_far_with_line_counts() {
    let human = run_cli(
        &[
            "--lang",
            "non",
            "metre",
            "--metre",
            "ljodahattr",
            "Deyr fé / deyja frændr",
        ],
        &[],
    );
    assert_eq!(human.status.code(), Some(0));
    let stdout = String::from_utf8(human.stdout).expect("utf8");
    assert!(
        stdout.contains("Fits so far (2 of 6 lines)"),
        "expected 'Fits so far (2 of 6 lines)' in:\n{stdout}"
    );
    assert!(
        stdout.contains("[incomplete]"),
        "expected [incomplete] tag in:\n{stdout}"
    );

    let json_out = run_cli(
        &[
            "--json",
            "--lang",
            "non",
            "metre",
            "--metre",
            "ljodahattr",
            "Deyr fé / deyja frændr",
        ],
        &[],
    );
    assert_eq!(json_out.status.code(), Some(0));
    let val = parse_json(&json_out);
    assert_eq!(val["result"]["metres"][0]["verdict"], "fits");
    assert_eq!(val["result"]["metres"][0]["fragment"], true);

    let gallehus_all = run_cli(&["metre", "ek hlewagastiz holtijaz / horna tawido"], &[]);
    assert_eq!(gallehus_all.status.code(), Some(0));
    let g_stdout = String::from_utf8(gallehus_all.stdout).expect("utf8");
    assert!(
        g_stdout.contains("germanic_long_line): Fits"),
        "expected complete germanic_long_line Fits in:\n{g_stdout}"
    );
    assert!(
        g_stdout.contains("Fits so far (2 of 6 lines)"),
        "expected ljodahattr 'Fits so far (2 of 6 lines)' in:\n{g_stdout}"
    );

    let bad_out = run_cli(
        &[
            "metre",
            "--metre",
            "germanic_long_line",
            "dagaz swerdą / wulfaz hurną",
        ],
        &[],
    );
    assert_eq!(bad_out.status.code(), Some(0));
    let bad_stdout = String::from_utf8(bad_out.stdout).expect("utf8");
    assert!(
        bad_stdout.contains("germanic_long_line): Does not fit"),
        "expected 'Does not fit' in:\n{bad_stdout}"
    );

    let no_breaks_out = run_cli(
        &[
            "metre",
            "--metre",
            "germanic_long_line",
            "ek hlewagastiz holtijaz horna tawido",
        ],
        &[],
    );
    assert_eq!(no_breaks_out.status.code(), Some(0));
    let nb_stdout = String::from_utf8(no_breaks_out.stdout).expect("utf8");
    assert!(
        nb_stdout.contains("germanic_long_line): Cannot tell"),
        "expected 'Cannot tell' in:\n{nb_stdout}"
    );

    let odd_dk_out = run_cli(
        &[
            "--lang",
            "non",
            "metre",
            "--metre",
            "drottkvaett",
            "Folginn kom hinns fólki / flestr vissi þat mestar",
        ],
        &[],
    );
    assert_eq!(odd_dk_out.status.code(), Some(0));
    let dk_stdout = String::from_utf8(odd_dk_out.stdout).expect("utf8");
    assert!(
        dk_stdout.contains("rhyme [allowed (missing)] (missing_odd_line_rhyme)"),
        "expected allowed (missing) odd-line rhyme in:\n{dk_stdout}"
    );
    assert!(
        !dk_stdout.contains("rhyme [pass] (missing_odd_line_rhyme)"),
        "unexpected [pass] for missing_odd_line_rhyme in:\n{dk_stdout}"
    );
}
