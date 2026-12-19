use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;
use wurda::{
    AlliterateRequest, Core, ErrorCode, LabelKind, Pos, RhymeKindInfo, RhymeRequest, StaveInfo,
};
use wurda_lexicon::{AffixKind, Gender as LexGender, Pos as LexPos, ReviewStatus};
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, FactInput, GlossInput, PackInput, PackMetaInput, PackWriter,
    ReviewInput, SenseInput, SourceInput,
};

const GOLDEN_JSON: &str = include_str!("fixture/prosody-golden.json");

#[derive(Deserialize)]
struct GoldenSource {
    kind: String,
    page: String,
    url: String,
    dump_date: String,
}

#[derive(Deserialize)]
struct GoldenRecord {
    id: String,
    lemma: String,
    pos: String,
    affix: Option<String>,
    gender: Option<String>,
    class: Option<String>,
    gloss: String,
    source: GoldenSource,
}

fn parse_pos(raw: &str) -> LexPos {
    match raw {
        "noun" => LexPos::Noun,
        "propn" => LexPos::Propn,
        "verb" => LexPos::Verb,
        "adj" => LexPos::Adj,
        "adv" => LexPos::Adv,
        "pron" => LexPos::Pron,
        "det" => LexPos::Det,
        "num" => LexPos::Num,
        "adp" => LexPos::Adp,
        "cconj" => LexPos::Cconj,
        "part" => LexPos::Part,
        "intj" => LexPos::Intj,
        "x" => LexPos::X,
        other => panic!("unexpected pos '{other}' in prosody-golden.json"),
    }
}

fn parse_gender(raw: &str) -> LexGender {
    match raw {
        "masc" => LexGender::Masc,
        "fem" => LexGender::Fem,
        "neut" => LexGender::Neut,
        other => panic!("unexpected gender '{other}' in prosody-golden.json"),
    }
}

fn parse_affix(raw: &str) -> AffixKind {
    match raw {
        "prefix" => AffixKind::Prefix,
        "suffix" => AffixKind::Suffix,
        other => panic!("unexpected affix '{other}' in prosody-golden.json"),
    }
}

fn build_golden_core() -> Core {
    let records: Vec<GoldenRecord> =
        serde_json::from_str(GOLDEN_JSON).expect("parse prosody-golden.json");
    assert_eq!(records.len(), 50, "expected 50 golden records");

    let imported = ReviewInput {
        status: ReviewStatus::Imported,
        by: None,
        date: None,
    };

    let entries = records
        .into_iter()
        .map(|rec| {
            assert_eq!(rec.source.kind, "wiktionary", "source kind for {}", rec.id);
            assert_eq!(
                rec.source.dump_date, "2026-10-01",
                "dump date for {}",
                rec.id
            );
            assert!(
                rec.source
                    .url
                    .starts_with("https://en.wiktionary.org/wiki/"),
                "wiktionary url for {}",
                rec.id
            );
            assert!(
                rec.source
                    .page
                    .starts_with("Reconstruction:Proto-Germanic/"),
                "wiktionary page for {}",
                rec.id
            );

            let src = SourceInput::Wiktionary {
                page: rec.source.page,
                url: rec.source.url,
                dump_date: rec.source.dump_date,
            };
            EntryInput {
                id: rec.id,
                lang: "gem-pro".to_owned(),
                lemma: rec.lemma,
                pos: parse_pos(&rec.pos),
                affix: rec.affix.as_deref().map(parse_affix),
                gender: rec.gender.as_deref().map(|g| FactInput {
                    value: parse_gender(g),
                    source: src.clone(),
                    review: imported.clone(),
                }),
                class: rec.class.map(|c| FactInput {
                    value: c,
                    source: src.clone(),
                    review: imported.clone(),
                }),
                stems: None,
                overrides: vec![],
                senses: vec![SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: rec.gloss,
                        source: src.clone(),
                        review: imported.clone(),
                    }],
                    tags: vec![],
                }],
                name: None,
                wiktionary_forms: vec![],
                rune_keys: vec![],
                sources: vec![src],
                review: imported.clone(),
                forms: vec![],
                etymology: EtymologyInput::default(),
            }
        })
        .collect();

    let bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022)".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries,
        redirects: vec![],
    })
    .expect("write prosody golden pack");

    Core::open_builtin(vec![Arc::from(bytes)], true).expect("open prosody golden core")
}

#[test]
fn golden_alliterate_examples_and_flags() {
    let core = build_golden_core();

    // harjaz: h-, hw-, hl-, hr-, plus ga-hauzijaną (prefix skipped); self excluded
    let harjaz = core
        .alliterate(&AlliterateRequest::new("harjaz"))
        .expect("alliterate harjaz");
    assert_eq!(harjaz.stave, StaveInfo::Consonant("h".to_owned()));
    assert_eq!(harjaz.stressed, "harjaz");
    assert_eq!(harjaz.skipped_prefix, None);
    assert!(!harjaz.truncated);
    let harjaz_lemmas: Vec<&str> = harjaz.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(
        harjaz_lemmas,
        vec![
            "gahauzijaną",
            "haitaną",
            "haitanaz",
            "haitandz",
            "harduz",
            "hataz",
            "hauzijaną",
            "hildiz",
            "hlaibaz",
            "hrabnaz",
            "hurjaz",
            "hwarjaz",
            "hwītaz",
            "uzhaitaną",
        ]
    );
    assert_eq!(harjaz.total, 14);
    assert_eq!(harjaz.same_root_hidden, 2);
    assert_eq!(harjaz.hits[0].skipped_prefix.as_deref(), Some("ga"));
    assert_eq!(harjaz.hits[0].label.kind, LabelKind::Reconstructed);

    // harjaz --same-root includes Harjabrandaz and harjōną
    let mut harjaz_sr = AlliterateRequest::new("harjaz");
    harjaz_sr.same_root = true;
    let harjaz_sr_res = core.alliterate(&harjaz_sr).expect("alliterate harjaz sr");
    assert_eq!(harjaz_sr_res.same_root_hidden, 0);
    assert_eq!(harjaz_sr_res.total, 16);
    assert!(harjaz_sr_res.hits.iter().any(|h| h.lemma == "Harjabrandaz"));
    assert!(harjaz_sr_res.hits.iter().any(|h| h.lemma == "harjōną"));

    // harjaz --pos verb
    let mut verb_req = AlliterateRequest::new("harjaz");
    verb_req.pos = vec![Pos::Verb];
    let verb_res = core.alliterate(&verb_req).expect("alliterate harjaz verb");
    let verb_lemmas: Vec<&str> = verb_res.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(
        verb_lemmas,
        vec!["gahauzijaną", "haitaną", "hauzijaną", "uzhaitaną"]
    );
    assert_eq!(verb_res.same_root_hidden, 1);

    // harjaz --limit 3 keeps full same_root_hidden count
    let mut lim_req = AlliterateRequest::new("harjaz");
    lim_req.limit = 3;
    let lim_res = core.alliterate(&lim_req).expect("alliterate harjaz limit");
    assert_eq!(lim_res.hits.len(), 3);
    assert_eq!(lim_res.total, 14);
    assert_eq!(lim_res.same_root_hidden, 2);
    assert!(lim_res.truncated);

    // harjaz --no-prefix-skip drops gahauzijaną
    let mut no_skip = AlliterateRequest::new("harjaz");
    no_skip.prefix_skip = false;
    let no_skip_res = core.alliterate(&no_skip).expect("no prefix skip");
    assert!(!no_skip_res.hits.iter().any(|h| h.lemma == "gahauzijaną"));

    // gahauzijaną: default skips ga- to h-, hiding hauzijaną as same-root; --same-root shows it
    let ga_def = core
        .alliterate(&AlliterateRequest::new("gahauzijaną"))
        .expect("gahauzijaną default");
    assert_eq!(ga_def.stave, StaveInfo::Consonant("h".to_owned()));
    assert_eq!(ga_def.skipped_prefix.as_deref(), Some("ga"));
    assert_eq!(ga_def.stressed, "hauzijaną");
    assert_eq!(ga_def.same_root_hidden, 1);
    assert!(ga_def.hits.iter().any(|h| h.lemma == "harjaz"));
    assert!(!ga_def.hits.iter().any(|h| h.lemma == "hauzijaną"));

    let mut ga_sr = AlliterateRequest::new("gahauzijaną");
    ga_sr.same_root = true;
    let ga_sr_res = core.alliterate(&ga_sr).expect("gahauzijaną sr");
    assert_eq!(ga_sr_res.same_root_hidden, 0);
    assert!(ga_sr_res.hits.iter().any(|h| h.lemma == "hauzijaną"));

    let mut ga_noskip = AlliterateRequest::new("gahauzijaną");
    ga_noskip.prefix_skip = false;
    let ga_noskip_res = core
        .alliterate(&ga_noskip)
        .expect("gahauzijaną no prefix skip");
    assert_eq!(ga_noskip_res.stave, StaveInfo::Consonant("g".to_owned()));
    assert_eq!(ga_noskip_res.skipped_prefix, None);
    let g_lemmas: Vec<&str> = ga_noskip_res
        .hits
        .iter()
        .map(|h| h.lemma.as_str())
        .collect();
    assert_eq!(g_lemmas, vec!["gardaz", "garūnô", "gastiz", "gauraz"]);

    // gastiz stays on g- even with prefix skipping enabled
    let gastiz = core
        .alliterate(&AlliterateRequest::new("gastiz"))
        .expect("gastiz");
    assert_eq!(gastiz.stave, StaveInfo::Consonant("g".to_owned()));
    assert_eq!(gastiz.skipped_prefix, None);

    // stainaz: st- matches only st- (stīganą, sturjô), not swerdą, spadô, skalō
    let stainaz = core
        .alliterate(&AlliterateRequest::new("stainaz"))
        .expect("stainaz");
    assert_eq!(stainaz.stave, StaveInfo::Consonant("st".to_owned()));
    let st_lemmas: Vec<&str> = stainaz.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(st_lemmas, vec!["stīganą", "sturjô"]);

    // arjaz: vowel alliteration, hides arjōstaz, --same-vowel, --norse
    let arjaz = core
        .alliterate(&AlliterateRequest::new("arjaz"))
        .expect("arjaz");
    assert_eq!(arjaz.stave, StaveInfo::Vowel("a".to_owned()));
    let arjaz_lemmas: Vec<&str> = arjaz.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(arjaz_lemmas, vec!["aihtiz", "ebnaz", "īsāną"]);
    assert_eq!(arjaz.same_root_hidden, 1);

    let mut arjaz_sr = AlliterateRequest::new("arjaz");
    arjaz_sr.same_root = true;
    let arjaz_sr_res = core.alliterate(&arjaz_sr).expect("arjaz sr");
    assert_eq!(arjaz_sr_res.same_root_hidden, 0);
    assert!(arjaz_sr_res.hits.iter().any(|h| h.lemma == "arjōstaz"));

    let mut same_v = AlliterateRequest::new("arjaz");
    same_v.same_vowel = true;
    let same_v_res = core.alliterate(&same_v).expect("same vowel");
    assert!(same_v_res.hits.is_empty());
    assert_eq!(same_v_res.same_root_hidden, 1);

    let mut norse = AlliterateRequest::new("arjaz");
    norse.norse = true;
    let norse_res = core.alliterate(&norse).expect("norse");
    let norse_lemmas: Vec<&str> = norse_res.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(norse_lemmas, vec!["aihtiz", "ebnaz", "īsāną", "jērą"]);
    assert_eq!(norse_res.same_root_hidden, 1);

    // Verb query prefix rule (fra- -> beraną, hiding beraną as same-root), fold-collision guard
    // (fraisaną vs īsāną), and exact-normalised query exclusion (weraz keeps wēraz)
    let fra_verb = core
        .alliterate(&AlliterateRequest::new("fraberaną"))
        .expect("fraberaną");
    assert_eq!(fra_verb.stave, StaveInfo::Consonant("b".to_owned()));
    assert_eq!(fra_verb.skipped_prefix.as_deref(), Some("fra"));
    assert_eq!(fra_verb.same_root_hidden, 1);
    assert!(!fra_verb.hits.iter().any(|h| h.lemma == "beraną"));

    let mut fra_verb_sr = AlliterateRequest::new("fraberaną");
    fra_verb_sr.same_root = true;
    let fra_verb_sr_res = core.alliterate(&fra_verb_sr).expect("fraberaną sr");
    assert_eq!(fra_verb_sr_res.same_root_hidden, 0);
    assert!(fra_verb_sr_res.hits.iter().any(|h| h.lemma == "beraną"));

    let fraisana = core
        .alliterate(&AlliterateRequest::new("fraisaną"))
        .expect("fraisaną");
    assert_eq!(fraisana.stave, StaveInfo::Consonant("f".to_owned()));
    assert_eq!(fraisana.skipped_prefix, None);

    let weraz = core
        .alliterate(&AlliterateRequest::new("weraz"))
        .expect("weraz");
    assert!(weraz.hits.iter().any(|h| h.lemma == "wēraz"));
    assert!(!weraz.hits.iter().any(|h| h.lemma == "weraz"));
}

#[test]
fn golden_rhyme_examples_flags_and_affix_exclusion() {
    let core = build_golden_core();

    // harjaz full rhyme (-arj-): keeps andaswarjaną and hwarjaz, hides Harjabrandaz and harjōną
    let full = core
        .rhyme(&RhymeRequest::new("harjaz"))
        .expect("rhyme harjaz");
    assert_eq!(full.kind, RhymeKindInfo::Full);
    assert_eq!(full.rime.nucleus, "a");
    assert_eq!(full.rime.coda, "rj");
    assert_eq!(full.same_root_hidden, 2);
    let full_lemmas: Vec<&str> = full.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(
        full_lemmas,
        vec![
            "andaswarjaną",
            "arjaz",
            "arjōstaz",
            "farjaną",
            "hwarjaz",
            "karjaną",
            "swarjaną",
            "warjaz",
        ]
    );
    assert_eq!(full.hits[0].skipped_prefix.as_deref(), Some("anda"));

    let mut full_sr = RhymeRequest::new("harjaz");
    full_sr.same_root = true;
    let full_sr_res = core.rhyme(&full_sr).expect("rhyme harjaz sr");
    assert_eq!(full_sr_res.same_root_hidden, 0);
    assert_eq!(full_sr_res.total, 10);
    assert!(full_sr_res.hits.iter().any(|h| h.lemma == "Harjabrandaz"));
    assert!(full_sr_res.hits.iter().any(|h| h.lemma == "harjōną"));

    // arjaz full rhyme (-arj-) hides arjōstaz and harj* words stay visible
    let arjaz_r = core
        .rhyme(&RhymeRequest::new("arjaz"))
        .expect("rhyme arjaz");
    assert_eq!(arjaz_r.same_root_hidden, 1);
    assert!(!arjaz_r.hits.iter().any(|h| h.lemma == "arjōstaz"));
    assert!(arjaz_r.hits.iter().any(|h| h.lemma == "Harjabrandaz"));
    let mut arjaz_r_sr = RhymeRequest::new("arjaz");
    arjaz_r_sr.same_root = true;
    let arjaz_r_sr_res = core.rhyme(&arjaz_r_sr).expect("rhyme arjaz sr");
    assert_eq!(arjaz_r_sr_res.same_root_hidden, 0);
    assert!(arjaz_r_sr_res.hits.iter().any(|h| h.lemma == "arjōstaz"));

    // harjaz --half (-rj-)
    let mut half_req = RhymeRequest::new("harjaz");
    half_req.half = true;
    let half = core.rhyme(&half_req).expect("rhyme harjaz half");
    assert_eq!(half.kind, RhymeKindInfo::Half);
    assert_eq!(half.same_root_hidden, 0);
    let half_lemmas: Vec<&str> = half.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(half_lemmas, vec!["burjaną", "hurjaz", "spurjaną", "sturjô"]);

    // harjaz --loose (-ar-) includes barna, gardaz, garūnô, harduz plus the -arj- hits,
    // hiding Harjabrandaz and harjōną
    let mut loose_req = RhymeRequest::new("harjaz");
    loose_req.loose = true;
    let loose = core.rhyme(&loose_req).expect("rhyme harjaz loose");
    assert!(loose.loose);
    assert_eq!(loose.rime.nucleus, "a");
    assert_eq!(loose.rime.coda, "r");
    assert_eq!(loose.same_root_hidden, 2);
    let loose_lemmas: Vec<&str> = loose.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(
        loose_lemmas,
        vec![
            "andaswarjaną",
            "arjaz",
            "arjōstaz",
            "barną",
            "farjaną",
            "gardaz",
            "garūnô",
            "harduz",
            "hwarjaz",
            "karjaną",
            "swarjaną",
            "warjaz",
        ]
    );

    // haitaną full rhyme (-ait-) matches baitaz, hides haitanaz, haitandz, uzhaitaną
    let haitana = core
        .rhyme(&RhymeRequest::new("haitaną"))
        .expect("rhyme haitaną");
    let haitana_lemmas: Vec<&str> = haitana.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(haitana_lemmas, vec!["baitaz"]);
    assert_eq!(haitana.same_root_hidden, 3);

    let mut haitana_sr = RhymeRequest::new("haitaną");
    haitana_sr.same_root = true;
    let haitana_sr_res = core.rhyme(&haitana_sr).expect("rhyme haitaną sr");
    assert_eq!(haitana_sr_res.same_root_hidden, 0);
    let haitana_sr_lemmas: Vec<&str> = haitana_sr_res
        .hits
        .iter()
        .map(|h| h.lemma.as_str())
        .collect();
    assert_eq!(
        haitana_sr_lemmas,
        vec!["baitaz", "haitanaz", "haitandz", "uzhaitaną"]
    );

    // Open monosyllables do not match under --half
    let mut open_half = RhymeRequest::new("þū");
    open_half.half = true;
    assert!(core.rhyme(&open_half).expect("open half").hits.is_empty());

    // -āną (which has affix: null in the real 2026-10-01 pack) is excluded by hyphen check
    let a_rhyme = core.rhyme(&RhymeRequest::new("bāną")).expect("rhyme bāną");
    assert!(!a_rhyme.hits.iter().any(|h| h.lemma == "-āną"));
    assert_eq!(
        core.alliterate(&AlliterateRequest::new("-āną"))
            .expect_err("affix query")
            .code,
        ErrorCode::InvalidInput
    );
}
