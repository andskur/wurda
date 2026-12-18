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
    assert_eq!(info.prosody_version, "0.1.0");
    assert_eq!(info.prosody_rule_pack_version, "2026.12.2");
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
        vec!["gahauzijaną", "harduz", "hauzijaną", "hildiz", "hurjaz"]
    );
    assert_eq!(res.total, 5);
    assert!(!res.truncated);
    assert_eq!(res.hits[0].skipped_prefix.as_deref(), Some("ga"));
    assert_eq!(res.hits[0].label.kind, LabelKind::Reconstructed);
    assert_eq!(res.hits[3].gender, Some(Gender::Fem));
    assert_eq!(res.hits[3].class.as_deref(), Some("noun.i.f"));
    assert_eq!(res.hits[3].gloss_preview, "battle, fight");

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
    assert_eq!(multi_lemmas, vec!["harduz", "hildiz", "hurjaz"]);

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

    // --limit truncation
    let mut lim_req = AlliterateRequest::new("harjaz");
    lim_req.limit = 2;
    let lim_res = c.alliterate(&lim_req).expect("ok");
    assert_eq!(lim_res.hits.len(), 2);
    assert_eq!(lim_res.total, 5);
    assert!(lim_res.truncated);

    // Out-of-lexicon query still resolves
    let ool = c
        .alliterate(&AlliterateRequest::new("hlewagastiz"))
        .expect("ok");
    assert_eq!(ool.stave, StaveInfo::Consonant("h".to_owned()));
    assert_eq!(ool.total, 6); // includes harjaz

    // Vowel alliteration, --same-vowel, and --norse
    let v_res = c.alliterate(&AlliterateRequest::new("arjaz")).expect("ok");
    assert_eq!(v_res.stave, StaveInfo::Vowel("a".to_owned()));
    assert_eq!(v_res.hits.len(), 1);
    assert_eq!(v_res.hits[0].lemma, "ebnaz");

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
    assert_eq!(norse_lemmas, vec!["ebnaz", "jērą"]);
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
            verify_packs: false,
        })
        .expect_err("bad prosody pack")
        .code,
        ErrorCode::RulePack
    );
}

#[test]
#[ignore = "requires local real draft pack at /Users/an/Code/wurda-test/packs/wurda-lexicon-gem-pro-2026.10.01-1.wpk"]
fn bench_real_pack_scan_under_50ms() {
    let path = "/Users/an/Code/wurda-test/packs/wurda-lexicon-gem-pro-2026.10.01-1.wpk";
    let bytes = std::fs::read(path).expect("read real pack");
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
        let mean = samples.iter().sum::<f64>() / samples.len() as f64;
        let p95 = samples[(samples.len() * 95 / 100).min(samples.len() - 1)];
        println!("{label}: mean={mean:.2} ms, p95={p95:.2} ms");
        assert!(p95 < 50.0, "{label} p95 {p95:.2} ms exceeded 50 ms budget");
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
