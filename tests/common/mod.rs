#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use wurda_alphabet::Alphabet;
use wurda_lexicon_builder::{
    EntryInput, EtymologyInput, FactInput, FormInput, GlossInput, PackInput, PackMetaInput,
    PackWriter, ReviewInput, SenseInput, SourceInput,
};
use wurda_morphology::{GenerateRequest, Morphology, tags};

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(prefix: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "wurda-cli-test-{prefix}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn wiktionary_source(page: &str) -> SourceInput {
    SourceInput::Wiktionary {
        page: page.to_owned(),
        url: format!("https://en.wiktionary.org/wiki/{page}"),
        dump_date: "2026-10-01".to_owned(),
    }
}

pub fn reviewed() -> ReviewInput {
    ReviewInput {
        status: wurda_lexicon::ReviewStatus::Reviewed,
        by: Some("test-reviewer".to_owned()),
        date: Some("2026-12-17".to_owned()),
    }
}

fn generate_forms_and_keys(
    alphabet: &Alphabet,
    morphology: &Morphology,
    lemma: &str,
    class: &str,
    gender: Option<tags::Gender>,
) -> (Vec<FormInput>, Vec<String>) {
    let paradigm = morphology
        .generate(&GenerateRequest {
            language: "gem-pro",
            lemma,
            class,
            gender,
            stems: None,
            overrides: &[],
        })
        .expect("generate forms");
    let forms = paradigm
        .rows
        .into_iter()
        .flat_map(|row| {
            let slot = row.slot.to_string();
            row.forms.into_iter().map(move |f| {
                let rune_keys = alphabet
                    .rune_keys("gem-pro.elder-futhark", &f.text)
                    .unwrap_or_default()
                    .into_iter()
                    .map(String::from)
                    .collect();
                FormInput {
                    slot: slot.clone(),
                    form: f.text,
                    origin: wurda_lexicon::FormOrigin::Generated,
                    rune_keys,
                }
            })
        })
        .collect();
    let lemma_keys = alphabet
        .rune_keys("gem-pro.elder-futhark", lemma)
        .expect("rune_keys")
        .into_iter()
        .map(String::from)
        .collect();
    (forms, lemma_keys)
}

pub fn build_cli_fixture_pack() -> Vec<u8> {
    let alphabet = Alphabet::builtin();
    let morphology = Morphology::builtin();

    let (swerda_forms, swerda_keys) = generate_forms_and_keys(
        alphabet,
        morphology,
        "swerdą",
        "noun.a.n",
        Some(tags::Gender::Neut),
    );
    let (hildiz_forms, hildiz_keys) = generate_forms_and_keys(
        alphabet,
        morphology,
        "hildiz",
        "noun.i.f",
        Some(tags::Gender::Fem),
    );
    let (hundaz_forms, hundaz_keys) = generate_forms_and_keys(
        alphabet,
        morphology,
        "hundaz",
        "noun.a.m",
        Some(tags::Gender::Masc),
    );

    PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.17-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![wurda_lexicon::PackSource {
                id: "wiktionary".to_owned(),
                name: "English Wiktionary".to_owned(),
                licence: "CC BY-SA 4.0".to_owned(),
                url: "https://kaikki.org".to_owned(),
                attribution: "Wiktionary via kaikki.org, CC BY-SA 4.0".to_owned(),
            }],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Wiktionary via kaikki.org, CC BY-SA 4.0".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: Some(alphabet.rule_pack_version().to_owned()),
            morphology_table_pack: Some(morphology.table_pack_version().to_owned()),
            orthography_majors: BTreeMap::from([("gem-pro.elder-futhark".to_owned(), 1)]),
        },
        entries: vec![
            EntryInput {
                id: "gem-pro/hildiz-1".to_owned(),
                lang: "gem-pro".to_owned(),
                lemma: "hildiz".to_owned(),
                pos: wurda_lexicon::Pos::Noun,
                affix: None,
                gender: Some(FactInput {
                    value: wurda_lexicon::Gender::Fem,
                    source: wiktionary_source("hildiz"),
                    review: reviewed(),
                }),
                class: Some(FactInput {
                    value: "noun.i.f".to_owned(),
                    source: wiktionary_source("hildiz"),
                    review: reviewed(),
                }),
                stems: None,
                overrides: vec![],
                senses: vec![SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "battle".to_owned(),
                        source: wiktionary_source("hildiz"),
                        review: reviewed(),
                    }],
                    tags: vec![],
                }],
                name: None,
                wiktionary_forms: vec![],
                rune_keys: hildiz_keys,
                sources: vec![wiktionary_source("hildiz")],
                review: reviewed(),
                forms: hildiz_forms,
                etymology: EtymologyInput::default(),
            },
            EntryInput {
                id: "gem-pro/hundaz-1".to_owned(),
                lang: "gem-pro".to_owned(),
                lemma: "hundaz".to_owned(),
                pos: wurda_lexicon::Pos::Noun,
                affix: None,
                gender: Some(FactInput {
                    value: wurda_lexicon::Gender::Masc,
                    source: wiktionary_source("hundaz"),
                    review: reviewed(),
                }),
                class: Some(FactInput {
                    value: "noun.a.m".to_owned(),
                    source: wiktionary_source("hundaz"),
                    review: reviewed(),
                }),
                stems: None,
                overrides: vec![],
                senses: vec![SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "dog".to_owned(),
                        source: wiktionary_source("hundaz"),
                        review: reviewed(),
                    }],
                    tags: vec![],
                }],
                name: None,
                wiktionary_forms: vec![],
                rune_keys: hundaz_keys,
                sources: vec![wiktionary_source("hundaz")],
                review: reviewed(),
                forms: hundaz_forms,
                etymology: EtymologyInput::default(),
            },
            EntryInput {
                id: "gem-pro/stainaz-1".to_owned(),
                lang: "gem-pro".to_owned(),
                lemma: "stainaz".to_owned(),
                pos: wurda_lexicon::Pos::Noun,
                affix: None,
                gender: Some(FactInput {
                    value: wurda_lexicon::Gender::Masc,
                    source: wiktionary_source("stainaz"),
                    review: reviewed(),
                }),
                class: Some(FactInput {
                    value: "noun.a.m".to_owned(),
                    source: wiktionary_source("stainaz"),
                    review: reviewed(),
                }),
                stems: None,
                overrides: vec![],
                senses: vec![SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "stone".to_owned(),
                        source: wiktionary_source("stainaz"),
                        review: reviewed(),
                    }],
                    tags: vec![],
                }],
                name: None,
                wiktionary_forms: vec![],
                rune_keys: vec![],
                sources: vec![wiktionary_source("stainaz")],
                review: reviewed(),
                forms: vec![],
                etymology: EtymologyInput::default(),
            },
            EntryInput {
                id: "gem-pro/stainaz-2".to_owned(),
                lang: "gem-pro".to_owned(),
                lemma: "stainaz".to_owned(),
                pos: wurda_lexicon::Pos::Adj,
                affix: None,
                gender: None,
                class: None,
                stems: None,
                overrides: vec![],
                senses: vec![SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "stony".to_owned(),
                        source: wiktionary_source("stainaz"),
                        review: reviewed(),
                    }],
                    tags: vec![],
                }],
                name: None,
                wiktionary_forms: vec![],
                rune_keys: vec![],
                sources: vec![wiktionary_source("stainaz")],
                review: reviewed(),
                forms: vec![],
                etymology: EtymologyInput::default(),
            },
            EntryInput {
                id: "gem-pro/swerda-1".to_owned(),
                lang: "gem-pro".to_owned(),
                lemma: "swerdą".to_owned(),
                pos: wurda_lexicon::Pos::Noun,
                affix: None,
                gender: Some(FactInput {
                    value: wurda_lexicon::Gender::Neut,
                    source: wiktionary_source("swerdą"),
                    review: reviewed(),
                }),
                class: Some(FactInput {
                    value: "noun.a.n".to_owned(),
                    source: wiktionary_source("swerdą"),
                    review: reviewed(),
                }),
                stems: None,
                overrides: vec![],
                senses: vec![SenseInput {
                    id: "s1".to_owned(),
                    glosses: vec![GlossInput {
                        lang: "en".to_owned(),
                        text: "sword".to_owned(),
                        source: wiktionary_source("swerdą"),
                        review: reviewed(),
                    }],
                    tags: vec![],
                }],
                name: None,
                wiktionary_forms: vec![],
                rune_keys: swerda_keys,
                sources: vec![wiktionary_source("swerdą")],
                review: reviewed(),
                forms: swerda_forms,
                etymology: EtymologyInput::default(),
            },
        ],
        redirects: vec![],
    })
    .expect("pack build")
}

pub fn build_secondary_pack(lang: &str) -> Vec<u8> {
    PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.12.17-2".to_owned(),
            languages: vec![lang.to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Secondary fixture".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: None,
            morphology_table_pack: None,
            orthography_majors: BTreeMap::new(),
        },
        entries: vec![EntryInput {
            id: format!("{lang}/sverd-1"),
            lang: lang.to_owned(),
            lemma: "sverð".to_owned(),
            pos: wurda_lexicon::Pos::Noun,
            affix: None,
            gender: Some(FactInput {
                value: wurda_lexicon::Gender::Neut,
                source: wiktionary_source("sverð"),
                review: reviewed(),
            }),
            class: None,
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: "sword".to_owned(),
                    source: wiktionary_source("sverð"),
                    review: reviewed(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![wiktionary_source("sverð")],
            review: reviewed(),
            forms: vec![],
            etymology: EtymologyInput::default(),
        }],
        redirects: vec![],
    })
    .expect("secondary pack")
}

pub fn run_cli(args: &[&str], env_vars: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wurda"));
    cmd.args(args);
    cmd.env_remove("WURDA_DATA");
    for &(k, v) in env_vars {
        cmd.env(k, v);
    }
    cmd.output().expect("run wurda binary")
}

pub fn parse_json(out: &Output) -> Value {
    let stdout = String::from_utf8(out.stdout.clone()).expect("utf8 stdout");
    serde_json::from_str(&stdout).expect("valid JSON envelope")
}
