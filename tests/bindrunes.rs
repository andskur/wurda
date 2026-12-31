//! Integration tests for bindrunes: finds, spans, ZWJ-insensitive input, writing, and list API.

use std::sync::Arc;

use wurda::inscriptions::{
    InscriptionsCounts, InscriptionsPack, InscriptionsPackMeta, InscriptionsPackPayload,
    InscriptionsSourceMeta, PackedDating, PackedFindPlace, PackedInscription, PackedLine,
    PackedObject, PackedSection, PackedToken,
};
use wurda::{Core, CoreConfig, ErrorCode, LabelKind, ReadRequest, TranslitRequest, WriteRequest};

fn empty_core() -> Core {
    Core::open(CoreConfig::new(Vec::new())).expect("open packless core")
}

fn open_single_ins(
    corpus: &str,
    id: &str,
    signum: &str,
    rune_variant: &[&str],
    line: &str,
    tokens: Vec<PackedToken>,
) -> Core {
    let ins = PackedInscription {
        id: id.to_owned(),
        corpus: corpus.to_owned(),
        corpus_label: corpus.to_owned(),
        region_label: None,
        signum: signum.to_owned(),
        rundata_signum: signum.to_owned(),
        source_id: None,
        source_url: None,
        title_en: None,
        title_de: None,
        certainty_note: None,
        rune_variant: rune_variant.iter().map(|v| (*v).to_owned()).collect(),
        rune_types_raw: None,
        other_signa: Vec::new(),
        object: PackedObject {
            object_type: None,
            object_type_en: None,
            material_type: None,
            material_type_en: None,
            material: None,
            material_en: None,
            find_place: PackedFindPlace {
                place: None,
                parish: None,
                district: None,
                municipality: None,
                country: Some("SE".to_owned()),
                coordinates: None,
                unknown_provenance: false,
            },
            current_location: None,
            lost: false,
        },
        dating: PackedDating {
            text: "V".to_owned(),
            period: "viking".to_owned(),
            year_from: None,
            year_to: None,
        },
        transliteration: line.to_owned(),
        sections: vec![PackedSection {
            label: "A".to_owned(),
            variant_group: None,
            period: if corpus == "scandinavia" {
                "proto_norse"
            } else {
                "viking"
            }
            .to_owned(),
            lines: vec![PackedLine {
                index: 0,
                text: line.to_owned(),
                cleaned: None,
                runes: None,
                runes_basis: None,
                runes_reason: None,
                damage: Vec::new(),
            }],
        }],
        readings: Vec::new(),
        tokens,
    };
    let bytes = InscriptionsPack::encode_zstd(&InscriptionsPackPayload {
        meta: InscriptionsPackMeta {
            corpus_id: corpus.to_owned(),
            corpus_label: corpus.to_owned(),
            data_version: "test-1".to_owned(),
            builder_version: "test".to_owned(),
            alphabet_rule_pack: "test".to_owned(),
            lexicon_version: "test".to_owned(),
            source: InscriptionsSourceMeta {
                database: "test".to_owned(),
                version: "2014".to_owned(),
                archive: "test.zip".to_owned(),
                sha256: "0".repeat(64),
                downloaded: "2026-12-31".to_owned(),
                url: "https://example.org".to_owned(),
                licence: "test".to_owned(),
                attribution: "test".to_owned(),
            },
            counts: InscriptionsCounts {
                inscriptions: 1,
                tokens: 0,
                accepted_direct: 0,
                accepted_compound: 0,
                attested_entries: 0,
            },
        },
        inscriptions: vec![ins],
    })
    .expect("encode pack");
    Core::open(CoreConfig::new(Vec::new()).with_inscriptions_packs(vec![Arc::from(bytes)]))
        .expect("open core")
}

#[test]
fn finds_emit_zwj_only_between_runes_and_never_in_staveless() {
    // Vr 1 pattern: h^arabana^z
    let early = open_single_ins("scandinavia", "vr-1", "Vr 1", &[], "h^arabana^z", vec![]);
    assert_eq!(
        early.inscription("vr-1").unwrap().runes.as_deref(),
        Some("ᚺ\u{200D}ᚨᚱᚨᛒᚨᚾᚨ\u{200D}ᛉ")
    );

    // Adjacent to space, divider, bracket, gap, Latin, start/end: no ZWJ.
    let edges = open_single_ins(
        "viking-age",
        "edge-1",
        "U 1",
        &[],
        "^a^ : ^b^ (^c^) ...^d^ {A^B} e^f",
        vec![],
    );
    let r = edges.inscription("edge-1").unwrap().runes.unwrap();
    assert_eq!(r, "ᛅ ᛬ ᛒ (ᛌ) …ᛑ AB ᛂ\u{200D}ᚠ");

    // Staveless: no ZWJ.
    let sl = open_single_ins("viking-age", "sl-1", "Sö 1", &["staveless"], "a^r", vec![]);
    assert_eq!(sl.inscription("sl-1").unwrap().runes.as_deref(), Some("ᛆᚱ"));
}

#[test]
fn token_spans_never_split_a_bindrune() {
    let line = "a^r^n";
    let tok = PackedToken {
        index: 0,
        section: "A".to_owned(),
        raw: "r".to_owned(),
        span_start: 2,
        span_end: 3,
        normalised: Some("r".to_owned()),
        rune_key: None,
        fvn: None,
        is_name: false,
        links: Vec::new(),
    };
    let core = open_single_ins("scandinavia", "m-1", "Vr 1", &[], line, vec![tok]);
    let full = core.inscription_full("m-1").unwrap();
    let runes = full.runes.as_deref().unwrap();
    assert_eq!(runes, "ᚨ\u{200D}ᚱ\u{200D}ᚾ");
    let sp = full.tokens[0].runes_span.expect("span");
    assert_eq!(&runes[sp.start..sp.end], "ᚨ\u{200D}ᚱ\u{200D}ᚾ");
}

#[test]
fn write_medieval_sigurdr_ok_arnar_with_bindrunes() {
    let core = empty_core();
    let off = core
        .write(&WriteRequest {
            text_or_id: "Sigurðr ok Arnar".to_owned(),
            slot: None,
            pairing: Some("non.medieval-runes".to_owned()),
            separator: Some(wurda::Separator::Space),
            direction: None,
            max_alternatives: 0,
            trace: false,
            bindrunes: false,
        })
        .expect("write off");
    assert!(!off.text.contains('\u{200D}'));

    let on = core
        .write(&WriteRequest {
            text_or_id: "Sigurðr ok Arnar".to_owned(),
            slot: None,
            pairing: Some("non.medieval-runes".to_owned()),
            separator: Some(wurda::Separator::Space),
            direction: None,
            max_alternatives: 0,
            trace: false,
            bindrunes: true,
        })
        .expect("write on");
    assert_eq!(on.text, "ᛌᛁᚵᚢᚱᚦᚱ ᚮ\u{200D}ᚴ ᛆ\u{200D}ᚱᚿᛆ\u{200D}ᚱ");
    assert_eq!(on.label.kind, LabelKind::Reconstructed);
    assert_eq!(on.text.replace('\u{200D}', ""), off.text);

    // Even with Separator::None, cross-word pairs must never join (main text or alternatives).
    let no_sep = core
        .write(&WriteRequest {
            text_or_id: "fara rað".to_owned(),
            slot: None,
            pairing: Some("non.medieval-runes".to_owned()),
            separator: None,
            direction: None,
            max_alternatives: 4,
            trace: false,
            bindrunes: true,
        })
        .expect("write no sep");
    assert_eq!(no_sep.text, "ᚠᛆ\u{200D}ᚱᛆᚱᛆ\u{200D}ᚦ");

    let ef_no_sep = core
        .write(&WriteRequest {
            text_or_id: "hunda az".to_owned(),
            slot: None,
            pairing: Some("gem-pro.elder-futhark".to_owned()),
            separator: None,
            direction: None,
            max_alternatives: 4,
            trace: false,
            bindrunes: true,
        })
        .expect("write ef no sep");
    // Word 1 ends in `a`, word 2 starts with `a` (not auto); test `hunda z` where `az` is auto!
    assert!(!ef_no_sep.text.contains("ᚨ\u{200D}ᚨ"));
    let ef_boundary = core
        .write(&WriteRequest {
            text_or_id: "hunda z".to_owned(),
            slot: None,
            pairing: Some("gem-pro.elder-futhark".to_owned()),
            separator: None,
            direction: None,
            max_alternatives: 4,
            trace: false,
            bindrunes: true,
        })
        .expect("write ef boundary");
    assert!(!ef_boundary.text.contains("ᚨ\u{200D}ᛉ"));
    assert!(!ef_boundary.alternatives.is_empty());
    for alt in &ef_boundary.alternatives {
        assert!(
            !alt.text.contains("ᚨ\u{200D}ᛉ"),
            "alternative joined across word boundary: {:?}",
            alt.text
        );
    }
}

#[test]
fn write_bindrunes_refuses_unsupported_scripts() {
    let core = empty_core();
    for pairing in [
        "non.younger-futhark.staveless",
        "ang.futhorc",
        "ofs.anglo-frisian-futhorc",
        "got.gothic",
    ] {
        let err = core
            .write(&WriteRequest {
                text_or_id: "hund".to_owned(),
                slot: None,
                pairing: Some(pairing.to_owned()),
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
                bindrunes: true,
            })
            .expect_err("expected unsupported script error");
        assert_eq!(err.code, ErrorCode::InvalidInput, "pairing {pairing}");
    }
}

#[test]
fn read_and_translit_ignore_zwj() {
    let core = empty_core();
    let r_plain = core
        .read(&ReadRequest {
            runes: "ᛆᚱ".to_owned(),
            pairing: Some("non.medieval-runes".to_owned()),
            max_candidates: 5,
        })
        .unwrap();
    let r_zwj = core
        .read(&ReadRequest {
            runes: "ᛆ\u{200D}ᚱ".to_owned(),
            pairing: Some("non.medieval-runes".to_owned()),
            max_candidates: 5,
        })
        .unwrap();
    assert_eq!(r_plain, r_zwj);

    let t_plain = core
        .transliterate(&TranslitRequest {
            text: "ᛆᚱ".to_owned(),
            script: Some("medieval-runes".to_owned()),
            reverse: false,
        })
        .unwrap();
    let t_zwj = core
        .transliterate(&TranslitRequest {
            text: "ᛆ\u{200D}ᚱ".to_owned(),
            script: Some("medieval-runes".to_owned()),
            reverse: false,
        })
        .unwrap();
    assert_eq!(t_plain, t_zwj);
}

#[test]
fn bindrunes_list_matches_scripts_and_attribution() {
    let core = empty_core();
    let ef = core.bindrunes("elder-futhark").unwrap();
    assert_eq!(ef.script, "elder-futhark");
    assert_eq!(ef.combinations.len(), 29);
    assert_eq!(ef.source.licence, "ODbL 1.0");
    assert!(ef.source.database.contains("Rundata"));
    assert!(ef.source.institution.contains("Uppsala University"));

    let yf = core.bindrunes("younger-futhark.short-twig").unwrap();
    assert_eq!(yf.script, "younger-futhark");
    assert_eq!(yf.combinations.len(), 129);

    let med = core.bindrunes("medieval-runes").unwrap();
    assert_eq!(med.combinations.len(), 295);

    let sl = core.bindrunes("younger-futhark.staveless").unwrap();
    assert!(sl.combinations.is_empty());

    let err = core.bindrunes("no-such-script").unwrap_err();
    assert_eq!(err.code, ErrorCode::UnknownScript);
}

#[test]
fn bindrunes_binary_round_trips_tsv_exactly() {
    let core = empty_core();
    let tsv = std::fs::read_to_string("data/bindrunes.tsv").expect("read data/bindrunes.tsv");
    let mut cur: Option<&str> = None;
    let mut expected: std::collections::BTreeMap<&str, Vec<(String, String, u32, bool)>> =
        std::collections::BTreeMap::new();
    for line in tsv.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(s) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            cur = Some(s);
            continue;
        }
        let mut parts = line.split('\t');
        let (runes, letters, finds, flag) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap().parse::<u32>().unwrap(),
            parts.next().unwrap(),
        );
        expected.entry(cur.unwrap()).or_default().push((
            runes.to_owned(),
            letters.to_owned(),
            finds,
            flag == "a" || flag == "d",
        ));
    }
    for (script, rows) in expected {
        let got = core.bindrunes(script).expect("bindrunes");
        let got_rows: Vec<(String, String, u32, bool)> = got
            .combinations
            .into_iter()
            .map(|c| (c.runes, c.letters, c.finds, c.drawn))
            .collect();
        assert_eq!(got_rows, rows, "mismatch for {script}");
    }
}

/// Full-corpus audit invoked manually against local released `.wpk` packs.
#[test]
#[ignore]
fn audit_bindrunes_full_corpus() {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;

    let is_rune = |ch: char| {
        ('\u{16A0}'..='\u{16EA}').contains(&ch) || ('\u{16EE}'..='\u{16F8}').contains(&ch)
    };
    let zwj = '\u{200D}';
    let env_or = |key: &str| std::env::var(key).expect(key);
    let packs = [
        ("scandinavia", env_or("WURDA_EARLY_PACK")),
        ("viking-age", env_or("WURDA_VIKING_PACK")),
        ("medieval", env_or("WURDA_MEDIEVAL_PACK")),
        ("gotland-medieval", env_or("WURDA_GOTLAND_PACK")),
        ("continental", env_or("WURDA_CONTINENTAL_PACK")),
    ];
    let spot_signums = ["Vr 1", "G 100", "G 99", "G 70", "U 592", "Sm 50"];
    let empty = empty_core();
    let mut drawn_sets: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for s in ["elder-futhark", "younger-futhark", "medieval-runes"] {
        let set: BTreeSet<String> = empty
            .bindrunes(s)
            .unwrap()
            .combinations
            .into_iter()
            .filter(|c| c.drawn)
            .map(|c| c.runes)
            .collect();
        drawn_sets.insert(s, set);
    }

    let mut dump_lines: Vec<String> = Vec::new();
    let mut total_finds = 0usize;
    let mut finds_with_br = 0usize;
    let mut total_br = 0usize;
    let mut bad_zwj: Vec<String> = Vec::new();
    let mut bad_spans: Vec<String> = Vec::new();
    let mut combos_by_script: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut staveless_sample: Option<(String, String, String)> = None;

    for (corpus, path) in packs {
        let bytes = fs::read(path).expect("read pack");
        let core =
            Core::open(CoreConfig::new(Vec::new()).with_inscriptions_packs(vec![Arc::from(bytes)]))
                .expect("open pack");
        let list = core.inscriptions().expect("list");
        let script_key = match corpus {
            "scandinavia" => Some("elder-futhark"),
            "viking-age" => Some("younger-futhark"),
            "medieval" | "gotland-medieval" => Some("medieval-runes"),
            _ => None,
        };
        let mut c_finds = 0usize;
        let mut c_with_br = 0usize;
        let mut c_br = 0usize;

        for row in &list.inscriptions {
            total_finds += 1;
            c_finds += 1;
            let full = core.inscription_full(&row.id).expect("inscription_full");
            let is_staveless = full.rune_variant.iter().any(|v| v == "staveless");
            let runes_opt = full.runes.as_deref();
            if is_staveless && staveless_sample.is_none() && full.transliteration.contains('^') {
                staveless_sample = Some((
                    full.signum.clone(),
                    full.transliteration.clone(),
                    runes_opt.unwrap_or("").to_owned(),
                ));
            }
            if let Some(runes) = runes_opt {
                let stripped = runes.replace(zwj, "");
                dump_lines.push(format!("{}\t{}\t{}", corpus, row.id, stripped));

                let chars: Vec<char> = runes.chars().collect();
                for (i, &ch) in chars.iter().enumerate() {
                    if ch == zwj {
                        if is_staveless {
                            bad_zwj.push(format!("{corpus} {}: zwj in staveless", full.signum));
                        }
                        let prev_ok = i > 0 && is_rune(chars[i - 1]);
                        let next_ok = i + 1 < chars.len() && is_rune(chars[i + 1]);
                        if !prev_ok || !next_ok {
                            bad_zwj.push(format!("{corpus} {}: bad zwj neighbor", full.signum));
                        }
                    }
                }
                let mut i = 0usize;
                let mut found_here = 0usize;
                while i < chars.len() {
                    if i + 2 < chars.len() && is_rune(chars[i]) && chars[i + 1] == zwj {
                        let mut seq = String::new();
                        seq.push(chars[i]);
                        let mut j = i;
                        while j + 2 < chars.len() && chars[j + 1] == zwj && is_rune(chars[j + 2]) {
                            seq.push(chars[j + 2]);
                            j += 2;
                        }
                        if seq.chars().count() >= 2 {
                            found_here += 1;
                            if let Some(sk) = script_key {
                                combos_by_script.entry(sk).or_default().insert(seq);
                            }
                            i = j + 1;
                            continue;
                        }
                    }
                    i += 1;
                }
                if found_here > 0 {
                    finds_with_br += 1;
                    c_with_br += 1;
                    total_br += found_here;
                    c_br += found_here;
                }
                for tok in &full.tokens {
                    if let Some(sp) = tok.runes_span {
                        let before = &runes[..sp.start];
                        let mid = &runes[sp.start..sp.end];
                        let after = &runes[sp.end..];
                        if before.ends_with(zwj)
                            || mid.starts_with(zwj)
                            || mid.ends_with(zwj)
                            || after.starts_with(zwj)
                        {
                            bad_spans.push(format!(
                                "{corpus} {} tok {}: split bindrune {:?}",
                                full.signum, tok.token.index, mid
                            ));
                        }
                    }
                }
            } else {
                dump_lines.push(format!("{}\t{}\t<NONE>", corpus, row.id));
            }
            if spot_signums.contains(&full.signum.as_str()) {
                println!(
                    "SPOT [{}] ({corpus}, variant={:?}):\n  translit: {}\n  runes:    {}",
                    full.signum,
                    full.rune_variant,
                    full.transliteration,
                    full.runes.as_deref().unwrap_or("<NONE>")
                );
                if let Some(r) = full.runes.as_deref() {
                    let esc: String = r
                        .chars()
                        .map(|c| {
                            if c == zwj {
                                "<ZWJ>".to_owned()
                            } else {
                                c.to_string()
                            }
                        })
                        .collect();
                    println!("  visible:  {esc}");
                }
            }
        }
        println!(
            "CORPUS {corpus}: finds={c_finds}, with_bindrunes={c_with_br}, total_bindrunes={c_br}"
        );
    }
    if let Some((sig, tr, rn)) = staveless_sample {
        println!(
            "SPOT STAVELESS [{sig}]:\n  translit: {tr}\n  runes:    {rn}\n  has_zwj:  {}",
            rn.contains(zwj)
        );
    } else {
        println!("SPOT STAVELESS: none found with '^' in transliteration");
    }

    let mut total_distinct = 0usize;
    let mut total_undrawn = 0usize;
    for (sk, set) in &combos_by_script {
        let drawn = &drawn_sets[sk];
        let undrawn: Vec<&String> = set.iter().filter(|s| !drawn.contains(*s)).collect();
        println!(
            "SCRIPT {sk}: distinct_in_finds={}, drawn={}, undrawn={}",
            set.len(),
            set.len() - undrawn.len(),
            undrawn.len()
        );
        total_distinct += set.len();
        total_undrawn += undrawn.len();
    }
    println!(
        "TOTAL: finds={total_finds}, with_bindrunes={finds_with_br}, total_bindrunes={total_br}, distinct={total_distinct}, undrawn={total_undrawn}"
    );
    if let Ok(dump_path) = std::env::var("WURDA_AUDIT_DUMP") {
        fs::write(dump_path, dump_lines.join("\n") + "\n").expect("write dump");
    }
    assert!(bad_zwj.is_empty(), "bad_zwj: {bad_zwj:?}");
    assert!(bad_spans.is_empty(), "bad_spans: {bad_spans:?}");
}
