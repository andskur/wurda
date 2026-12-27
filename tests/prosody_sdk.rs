use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use wurda::{
    AlliterateRequest, Core, CoreConfig, ErrorCode, Gender, LabelKind, Pos, RhymeKindInfo,
    RhymeRequest, StaveInfo,
};
use wurda_lexicon::{AffixKind, Gender as LexGender, Pos as LexPos, ReviewStatus};
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, FactInput, GlossInput, PackInput, PackMetaInput, PackWriter,
    ReviewInput, SenseInput, SourceInput,
};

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

fn build_prosody_pack() -> Arc<[u8]> {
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
            "gem-pro/thu-1",
            "þū",
            LexPos::Pron,
            None,
            None,
            None,
            "you (singular), thou",
        ),
        entry("gem-pro/sa-1", "sa", LexPos::Det, None, None, None, "that"),
        entry(
            "gem-pro/ana-2",
            "-āną",
            LexPos::X,
            Some(AffixKind::Suffix),
            None,
            None,
            "verb suffix",
        ),
        entry(
            "gem-pro/berana-1",
            "beraną",
            LexPos::Verb,
            None,
            None,
            Some("verb.str.4"),
            "to carry, to bear",
        ),
        entry(
            "gem-pro/fraberana-1",
            "fraberaną",
            LexPos::Verb,
            None,
            None,
            Some("verb.str.4"),
            "to hold back or keep away (from)",
        ),
        entry(
            "gem-pro/isana-1",
            "īsāną",
            LexPos::Verb,
            None,
            None,
            Some("verb.wk.1"),
            "to freeze",
        ),
        entry(
            "gem-pro/fraisana-1",
            "fraisaną",
            LexPos::Verb,
            None,
            None,
            Some("verb.str.7"),
            "to try, attempt",
        ),
        entry(
            "gem-pro/weraz-1",
            "weraz",
            LexPos::Noun,
            None,
            Some(LexGender::Masc),
            Some("noun.a.m"),
            "man",
        ),
        entry(
            "gem-pro/weraz-2",
            "wēraz",
            LexPos::Adj,
            None,
            None,
            Some("adj.a"),
            "true",
        ),
        entry(
            "gem-pro/halaz-2",
            "halaz",
            LexPos::Noun,
            None,
            Some(LexGender::Masc),
            Some("noun.a.m"),
            "homograph two",
        ),
        entry(
            "gem-pro/halaz-1",
            "halaz",
            LexPos::Noun,
            None,
            Some(LexGender::Masc),
            Some("noun.a.m"),
            "homograph one",
        ),
        entry(
            "gem-pro/berga-1",
            "bergą",
            LexPos::Noun,
            None,
            Some(LexGender::Neut),
            Some("noun.a.n"),
            "mountain",
        ),
        entry(
            "gem-pro/fraberga-1",
            "frabergą",
            LexPos::Noun,
            None,
            Some(LexGender::Neut),
            Some("noun.a.n"),
            "non-verb fra- contrast",
        ),
    ];

    let bytes = PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Prosody test pack".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries,
        redirects: vec![],
    })
    .expect("write prosody pack");
    Arc::from(bytes)
}

fn core() -> Core {
    Core::open_builtin(vec![build_prosody_pack()], true).expect("open core")
}

#[test]
fn core_info_reports_prosody_versions() {
    let info = core().info();
    assert_eq!(info.prosody_version, "0.3.0");
    assert_eq!(info.prosody_rule_pack_version, "2026.12.6");
}

#[test]
fn alliterate_flags_pos_filter_prefix_skip_and_limits() {
    let c = core();

    // Default alliterate harjaz (self excluded, gahauzijaną skips ga-)
    let res = c.alliterate(&AlliterateRequest::new("harjaz")).expect("ok");
    assert_eq!(res.stave, StaveInfo::Consonant("h".to_owned()));
    assert_eq!(res.stressed, "harjaz");
    assert_eq!(res.skipped_prefix, None);
    let lemmas: Vec<&str> = res.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(
        lemmas,
        vec![
            "gahauzijaną",
            "halaz",
            "halaz",
            "harduz",
            "hauzijaną",
            "hildiz",
            "hurjaz",
        ]
    );
    assert_eq!(res.total, 7);
    assert!(!res.truncated);
    assert_eq!(res.hits[0].skipped_prefix.as_deref(), Some("ga"));
    assert_eq!(res.hits[0].label.kind, LabelKind::Reconstructed);
    // Entry-ID tie-break for homographs regardless of insertion order
    assert_eq!(res.hits[1].entry_id, "gem-pro/halaz-1");
    assert_eq!(res.hits[2].entry_id, "gem-pro/halaz-2");
    assert_eq!(res.hits[5].gender, Some(Gender::Fem));
    assert_eq!(res.hits[5].class.as_deref(), Some("noun.i.f"));
    assert_eq!(res.hits[5].gloss_preview, "battle, fight");

    // --pos verb
    let mut verb_req = AlliterateRequest::new("harjaz");
    verb_req.pos = vec![Pos::Verb];
    let verb_res = c.alliterate(&verb_req).expect("ok");
    let verb_lemmas: Vec<&str> = verb_res.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(verb_lemmas, vec!["gahauzijaną", "hauzijaną"]);

    // --pos noun,adj
    let mut multi_req = AlliterateRequest::new("harjaz");
    multi_req.pos = vec![Pos::Noun, Pos::Adj];
    let multi_res = c.alliterate(&multi_req).expect("ok");
    let multi_lemmas: Vec<&str> = multi_res.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(
        multi_lemmas,
        vec!["halaz", "halaz", "harduz", "hildiz", "hurjaz"]
    );

    // --no-prefix-skip drops gahauzijaną from h list and queries g- words
    let mut no_skip = AlliterateRequest::new("harjaz");
    no_skip.prefix_skip = false;
    let no_skip_res = c.alliterate(&no_skip).expect("ok");
    assert!(!no_skip_res.hits.iter().any(|h| h.lemma == "gahauzijaną"));

    let mut q_no_skip = AlliterateRequest::new("gahauzijaną");
    q_no_skip.prefix_skip = false;
    let q_no_skip_res = c.alliterate(&q_no_skip).expect("ok");
    assert_eq!(q_no_skip_res.stave, StaveInfo::Consonant("g".to_owned()));
    assert_eq!(q_no_skip_res.hits[0].lemma, "gastiz");

    // gastiz no-skip contrast with prefix skipping enabled
    let gastiz_res = c.alliterate(&AlliterateRequest::new("gastiz")).expect("ok");
    assert_eq!(gastiz_res.stave, StaveInfo::Consonant("g".to_owned()));
    assert_eq!(gastiz_res.skipped_prefix, None);

    // --limit truncation
    let mut lim_req = AlliterateRequest::new("harjaz");
    lim_req.limit = 2;
    let lim_res = c.alliterate(&lim_req).expect("ok");
    assert_eq!(lim_res.hits.len(), 2);
    assert_eq!(lim_res.total, 7);
    assert!(lim_res.truncated);

    // Out-of-lexicon query still resolves
    let ool = c
        .alliterate(&AlliterateRequest::new("hlewagastiz"))
        .expect("ok");
    assert_eq!(ool.stave, StaveInfo::Consonant("h".to_owned()));
    assert_eq!(ool.total, 8); // includes harjaz

    // Vowel alliteration, --same-vowel, and --norse
    let v_res = c.alliterate(&AlliterateRequest::new("arjaz")).expect("ok");
    assert_eq!(v_res.stave, StaveInfo::Vowel("a".to_owned()));
    let v_lemmas: Vec<&str> = v_res.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(v_lemmas, vec!["ebnaz", "īsāną"]);

    let mut same = AlliterateRequest::new("arjaz");
    same.same_vowel = true;
    assert!(c.alliterate(&same).expect("ok").hits.is_empty());

    let mut norse = AlliterateRequest::new("arjaz");
    norse.norse = true;
    let norse_lemmas: Vec<String> = c
        .alliterate(&norse)
        .expect("ok")
        .hits
        .into_iter()
        .map(|h| h.lemma)
        .collect();
    assert_eq!(norse_lemmas, vec!["ebnaz", "īsāną", "jērą"]);
}

#[test]
fn rhyme_full_half_loose_and_affix_exclusion() {
    let c = core();

    let full = c.rhyme(&RhymeRequest::new("harjaz")).expect("ok");
    assert_eq!(full.kind, RhymeKindInfo::Full);
    assert!(!full.loose);
    assert_eq!(full.rime.nucleus, "a");
    assert_eq!(full.rime.coda, "rj");
    let full_lemmas: Vec<&str> = full.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(full_lemmas, vec!["arjaz", "warjaz"]);

    let mut half_req = RhymeRequest::new("harjaz");
    half_req.half = true;
    let half = c.rhyme(&half_req).expect("ok");
    assert_eq!(half.kind, RhymeKindInfo::Half);
    let half_lemmas: Vec<&str> = half.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(half_lemmas, vec!["hurjaz"]);

    let mut loose_req = RhymeRequest::new("harjaz");
    loose_req.loose = true;
    let loose = c.rhyme(&loose_req).expect("ok");
    assert!(loose.loose);
    assert_eq!(loose.rime.nucleus, "a");
    assert_eq!(loose.rime.coda, "r");
    let loose_lemmas: Vec<&str> = loose.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert_eq!(loose_lemmas, vec!["arjaz", "harduz", "warjaz"]);

    // Open monosyllable yields no half-rhyme hits
    let mut open_half = RhymeRequest::new("þū");
    open_half.half = true;
    assert!(c.rhyme(&open_half).expect("ok").hits.is_empty());

    // Affix entry (-āną) never appears in rhyme hits
    let any_a = c.rhyme(&RhymeRequest::new("bāną")).expect("ok");
    assert!(!any_a.hits.iter().any(|h| h.lemma == "-āną"));
}

#[test]
fn prosody_typed_errors() {
    let c = core();

    assert_eq!(
        c.alliterate(&AlliterateRequest::new("   "))
            .expect_err("empty")
            .code,
        ErrorCode::InvalidInput
    );
    assert_eq!(
        c.alliterate(&AlliterateRequest::new("a".repeat(65)))
            .expect_err("too long")
            .code,
        ErrorCode::InputTooLong
    );
    let mut over_lim = AlliterateRequest::new("harjaz");
    over_lim.limit = 1001;
    assert_eq!(
        c.alliterate(&over_lim).expect_err("limit").code,
        ErrorCode::InputTooLong
    );
    assert_eq!(
        c.alliterate(&AlliterateRequest::new("-āną"))
            .expect_err("affix")
            .code,
        ErrorCode::InvalidInput
    );
    assert_eq!(
        c.rhyme(&RhymeRequest::new("ga-")).expect_err("affix").code,
        ErrorCode::InvalidInput
    );
    let mut bad_lang = AlliterateRequest::new("harjaz");
    bad_lang.language = Some("non".to_owned());
    assert_eq!(
        c.alliterate(&bad_lang).expect_err("lang").code,
        ErrorCode::UnknownLanguage
    );
    assert_eq!(
        Core::open(CoreConfig {
            packs: vec![],
            alphabet_rules: None,
            morphology_tables: None,
            prosody_rules: Some(Arc::from(b"bad-prosody".as_slice())),
            inscriptions_pack: None,
            inscriptions_packs: vec![],
            rune_lore_pack: None,
            verify_packs: false,
        })
        .expect_err("bad prosody pack")
        .code,
        ErrorCode::RulePack
    );
}

#[test]
fn query_pos_prefix_rule_exact_normalise_and_rhyme_no_prefix_skip() {
    let c = core();

    // Query found as verb gets the verb prefix set (fra- -> beraną); same-root hits hidden by default
    let fra_verb = c
        .alliterate(&AlliterateRequest::new("fraberaną"))
        .expect("ok");
    assert_eq!(fra_verb.skipped_prefix.as_deref(), Some("fra"));
    assert_eq!(fra_verb.stressed, "beraną");
    assert_eq!(fra_verb.stave, StaveInfo::Consonant("b".to_owned()));
    assert_eq!(fra_verb.same_root_hidden, 2);
    assert!(fra_verb.hits.is_empty());

    let mut fra_verb_sr = AlliterateRequest::new("fraberaną");
    fra_verb_sr.same_root = true;
    let fra_verb_sr_res = c.alliterate(&fra_verb_sr).expect("ok");
    assert_eq!(fra_verb_sr_res.same_root_hidden, 0);
    let fra_lemmas: Vec<&str> = fra_verb_sr_res
        .hits
        .iter()
        .map(|h| h.lemma.as_str())
        .collect();
    assert_eq!(fra_lemmas, vec!["beraną", "bergą"]);

    // Non-verb noun with fra- does not skip fra-
    let fra_noun = c
        .alliterate(&AlliterateRequest::new("frabergą"))
        .expect("ok");
    assert_eq!(fra_noun.skipped_prefix, None);
    assert_eq!(fra_noun.stave, StaveInfo::Consonant("f".to_owned()));
    assert!(fra_noun.hits.iter().any(|h| h.lemma == "fraisaną"));

    // Exact normalised is_lemma prevents fraisaną from skipping fra- via folded īsāną
    let fraisana = c
        .alliterate(&AlliterateRequest::new("fraisaną"))
        .expect("ok");
    assert_eq!(fraisana.skipped_prefix, None);
    assert_eq!(fraisana.stave, StaveInfo::Consonant("f".to_owned()));
    assert!(fraisana.hits.iter().any(|h| h.lemma == "frabergą"));
    let ebnaz = c.alliterate(&AlliterateRequest::new("ebnaz")).expect("ok");
    assert!(!ebnaz.hits.iter().any(|h| h.lemma == "fraisaną"));

    // Exact normalised query exclusion keeps length-distinct wēraz when querying weraz
    let weraz = c.alliterate(&AlliterateRequest::new("weraz")).expect("ok");
    let weraz_lemmas: Vec<&str> = weraz.hits.iter().map(|h| h.lemma.as_str()).collect();
    assert!(weraz_lemmas.contains(&"wēraz"));
    assert!(!weraz_lemmas.contains(&"weraz"));

    // prefix_skip: false on Core::rhyme keeps the unstripped prefix; default hides same-root beraną
    let r_skip = c.rhyme(&RhymeRequest::new("fraberaną")).expect("ok");
    assert_eq!(r_skip.skipped_prefix.as_deref(), Some("fra"));
    assert_eq!(r_skip.rime.nucleus, "e");
    assert_eq!(r_skip.rime.coda, "r");
    assert_eq!(r_skip.same_root_hidden, 1);
    assert!(!r_skip.hits.iter().any(|h| h.lemma == "beraną"));

    let mut r_skip_sr = RhymeRequest::new("fraberaną");
    r_skip_sr.same_root = true;
    let r_skip_sr_res = c.rhyme(&r_skip_sr).expect("ok");
    assert_eq!(r_skip_sr_res.same_root_hidden, 0);
    assert!(r_skip_sr_res.hits.iter().any(|h| h.lemma == "beraną"));

    let mut r_no_skip = RhymeRequest::new("fraberaną");
    r_no_skip.prefix_skip = false;
    let r_no_skip_res = c.rhyme(&r_no_skip).expect("ok");
    assert_eq!(r_no_skip_res.skipped_prefix, None);
    assert_eq!(r_no_skip_res.rime.nucleus, "a");
    assert_eq!(r_no_skip_res.rime.coda, "b");
    // With prefix_skip off, root_key is "frab", hiding same-root "frabergą"
    assert_eq!(r_no_skip_res.same_root_hidden, 1);
    assert!(!r_no_skip_res.hits.iter().any(|h| h.lemma == "beraną"));
    assert!(!r_no_skip_res.hits.iter().any(|h| h.lemma == "frabergą"));

    r_no_skip.same_root = true;
    let r_no_skip_sr = c.rhyme(&r_no_skip).expect("ok");
    assert_eq!(r_no_skip_sr.same_root_hidden, 0);
    assert!(r_no_skip_sr.hits.iter().any(|h| h.lemma == "frabergą"));
}

#[test]
fn same_root_hiding_and_flag_interactions() {
    let c = core();

    // total(default) + same_root_hidden(default) == total(same_root = true)
    let def_a = c
        .alliterate(&AlliterateRequest::new("fraberaną"))
        .expect("ok");
    let mut sr_a_req = AlliterateRequest::new("fraberaną");
    sr_a_req.same_root = true;
    let sr_a = c.alliterate(&sr_a_req).expect("ok");
    assert_eq!(def_a.total + def_a.same_root_hidden, sr_a.total);
    assert_eq!(def_a.same_root_hidden, 2);
    assert_eq!(sr_a.same_root_hidden, 0);

    // --pos filters before same_root_hidden is counted
    let mut pos_req = AlliterateRequest::new("fraberaną");
    pos_req.pos = vec![Pos::Verb];
    let pos_res = c.alliterate(&pos_req).expect("ok");
    assert_eq!(pos_res.same_root_hidden, 1);

    // --half does not count non-matching same-root words
    let mut half_req = RhymeRequest::new("fraberaną");
    half_req.half = true;
    let half_res = c.rhyme(&half_req).expect("ok");
    assert_eq!(half_res.same_root_hidden, 0);

    // --limit preserves full same_root_hidden count
    let mut lim_req = AlliterateRequest::new("fraberaną");
    lim_req.limit = 1;
    let lim_res = c.alliterate(&lim_req).expect("ok");
    assert_eq!(lim_res.same_root_hidden, 2);
    assert_eq!(lim_res.total, 0);
    assert!(!lim_res.truncated);

    // Serde defaults same_root to false when omitted
    let parsed_a: AlliterateRequest = serde_json::from_str(
        r#"{"word":"harjaz","language":"gem-pro","pos":[],"limit":50,"prefix_skip":true,"same_vowel":false,"norse":false}"#,
    )
    .expect("deserialize AlliterateRequest without same_root");
    assert!(!parsed_a.same_root);
    let parsed_r: RhymeRequest = serde_json::from_str(
        r#"{"word":"harjaz","language":"gem-pro","pos":[],"limit":50,"prefix_skip":true,"half":false,"loose":false}"#,
    )
    .expect("deserialize RhymeRequest without same_root");
    assert!(!parsed_r.same_root);
}

#[test]
#[ignore = "requires WURDA_FULL_PGMC_PACK pointing to the real Proto-Germanic draft pack"]
fn bench_real_pack_scan_under_50ms() {
    let Ok(path) = std::env::var("WURDA_FULL_PGMC_PACK") else {
        eprintln!("WURDA_FULL_PGMC_PACK not set; skipping real-pack prosody benchmark");
        return;
    };
    let bytes = std::fs::read(&path).expect("read real pack");
    let core = Core::open_builtin(vec![Arc::from(bytes)], false).expect("open real pack");

    let run = |label: &str, f: &dyn Fn()| {
        f(); // warmup
        let mut samples = Vec::with_capacity(20);
        for _ in 0..20 {
            let t0 = Instant::now();
            f();
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        let min = samples[0];
        let mean = samples.iter().sum::<f64>() / samples.len() as f64;
        let p95 = samples[(samples.len() * 95 / 100).min(samples.len() - 1)];
        println!(
            "{label} ({}/{}): min={min:.2} ms, mean={mean:.2} ms, p95={p95:.2} ms",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        assert!(
            mean < 50.0,
            "{label} mean {mean:.2} ms exceeded 50 ms budget"
        );
    };

    let allit = AlliterateRequest::new("harjaz");
    let full = RhymeRequest::new("harjaz");
    let mut half = RhymeRequest::new("harjaz");
    half.half = true;
    let mut loose = RhymeRequest::new("harjaz");
    loose.loose = true;

    let r_a = core.alliterate(&allit).expect("allit");
    let r_f = core.rhyme(&full).expect("full");
    let r_h = core.rhyme(&half).expect("half");
    let r_l = core.rhyme(&loose).expect("loose");
    println!(
        "totals: alliterate={}, full={}, half={}, loose={}",
        r_a.total, r_f.total, r_h.total, r_l.total
    );

    run("Core::alliterate(harjaz)", &|| {
        let _ = core.alliterate(&allit).expect("ok");
    });
    run("Core::rhyme(harjaz)", &|| {
        let _ = core.rhyme(&full).expect("ok");
    });
    run("Core::rhyme(harjaz, half)", &|| {
        let _ = core.rhyme(&half).expect("ok");
    });
    run("Core::rhyme(harjaz, loose)", &|| {
        let _ = core.rhyme(&loose).expect("ok");
    });
}
