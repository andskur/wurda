//! Minimal linked wasm32-unknown-unknown probe exercising `Core` without embedded packs.

use std::hint::black_box;
use std::sync::Arc;

use wurda::{
    AlliterateRequest, AnalyseRequest, Core, CoreConfig, EntryRequest, ReadRequest, RhymeRequest,
    SearchMode, SearchRequest, TranslitRequest, WriteRequest,
};

fn exercise(core: &Core) {
    let _ = black_box(core.info());
    let _ = black_box(core.scripts());
    let _ = black_box(core.profiles());
    let _ = black_box(core.pairings());
    let _ = black_box(core.search(black_box(&SearchRequest {
        query: "sword".into(),
        language: Some("gem-pro".into()),
        mode: SearchMode::Auto,
        limit: 10,
        typos: true,
        attested_only: false,
    })));
    let _ = black_box(core.entry(black_box(&EntryRequest {
        id_or_lemma: "gem-pro/swerda-1".into(),
        language: Some("gem-pro".into()),
        with_runes: true,
    })));
    let _ = black_box(core.etymology(black_box("gem-pro/swerda-1"), 2));
    let _ = black_box(core.paradigm(black_box("gem-pro/swerda-1")));
    let _ = black_box(core.analyse(black_box(&AnalyseRequest {
        form: "swerdamaz".into(),
        language: Some("gem-pro".into()),
    })));
    let _ = black_box(core.write(black_box(&WriteRequest {
        text_or_id: "hundaz".into(),
        slot: None,
        pairing: None,
        separator: None,
        direction: None,
        max_alternatives: 2,
        trace: true,
        bindrunes: false,
    })));
    let _ = black_box(core.read(black_box(&ReadRequest {
        runes: "ᚺᛁᛚᛞᛁᛉ".into(),
        pairing: Some("gem-pro.elder-futhark".into()),
        max_candidates: 20,
    })));
    let _ = black_box(core.transliterate(black_box(&TranslitRequest {
        text: "ᚺᛁᛚᛞᛁᛉ".into(),
        script: Some("elder-futhark".into()),
        reverse: false,
    })));
    let _ = black_box(core.alliterate(black_box(&AlliterateRequest::new("harjaz"))));
    let _ = black_box(core.rhyme(black_box(&RhymeRequest::new("harjaz"))));
}

fn main() {
    let mut cfg = CoreConfig::new(black_box(Vec::<Arc<[u8]>>::new()));
    cfg.alphabet_rules = black_box(Some(Arc::from(Vec::<u8>::new())));
    cfg.morphology_tables = black_box(Some(Arc::from(Vec::<u8>::new())));
    cfg.prosody_rules = black_box(Some(Arc::from(Vec::<u8>::new())));
    if let Ok(core) = Core::open(cfg) {
        exercise(&core);
    }
}
