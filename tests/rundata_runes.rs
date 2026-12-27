//! Tests for unified line-based Rundata inscription rune rendering.

use std::sync::Arc;

use wurda::inscriptions::{
    InscriptionsCounts, InscriptionsPack, InscriptionsPackMeta, InscriptionsPackPayload,
    InscriptionsSourceMeta, PackedDating, PackedFindPlace, PackedInscription, PackedLine,
    PackedObject, PackedSection, PackedToken,
};
use wurda::{Core, CoreConfig};

fn empty_source() -> InscriptionsSourceMeta {
    InscriptionsSourceMeta {
        database: "Samnordisk runtextdatabas (test fixture)".to_owned(),
        version: "2014".to_owned(),
        archive: "srd2014.zip".to_owned(),
        sha256: "0".repeat(64),
        downloaded: "2026-12-27".to_owned(),
        url: "https://example.org/srd2014.zip".to_owned(),
        licence: "test".to_owned(),
        attribution: "Test attribution.".to_owned(),
    }
}

fn mk_ins(
    corpus: &str,
    id: &str,
    signum: &str,
    rune_variant: &[&str],
    sections: Vec<(&str, Option<&str>, &str, Vec<&str>)>,
) -> PackedInscription {
    let translit = sections
        .iter()
        .map(|(_, _, _, lines)| lines.join(" "))
        .collect::<Vec<_>>()
        .join(" ");
    let packed_sections = sections
        .into_iter()
        .map(|(label, vg, period, lines)| PackedSection {
            label: label.to_owned(),
            variant_group: vg.map(str::to_owned),
            period: period.to_owned(),
            lines: lines
                .into_iter()
                .enumerate()
                .map(|(idx, text)| PackedLine {
                    index: idx as u32,
                    text: text.to_owned(),
                    cleaned: None,
                    runes: None,
                    runes_basis: None,
                    runes_reason: None,
                    damage: Vec::new(),
                })
                .collect(),
        })
        .collect();
    PackedInscription {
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
        transliteration: translit,
        sections: packed_sections,
        readings: Vec::new(),
        tokens: Vec::new(),
    }
}

fn open_corpus(corpus: &str, items: Vec<PackedInscription>) -> Core {
    let count = items.len() as u32;
    let bytes = InscriptionsPack::encode_zstd(&InscriptionsPackPayload {
        meta: InscriptionsPackMeta {
            corpus_id: corpus.to_owned(),
            corpus_label: corpus.to_owned(),
            data_version: "test-1".to_owned(),
            builder_version: "test".to_owned(),
            alphabet_rule_pack: "test".to_owned(),
            lexicon_version: "test".to_owned(),
            source: empty_source(),
            counts: InscriptionsCounts {
                inscriptions: count,
                tokens: 0,
                accepted_direct: 0,
                accepted_compound: 0,
                attested_entries: 0,
            },
        },
        inscriptions: items,
    })
    .expect("encode pack");
    Core::open(CoreConfig::new(Vec::new()).with_inscriptions_packs(vec![Arc::from(bytes)]))
        .expect("open core")
}

#[test]
fn golden_viking_age_u19_ir1_u11() {
    let u19 = mk_ins(
        "viking-age",
        "u-19",
        "U 19",
        &[],
        vec![(
            "A",
            None,
            "viking",
            vec![": freystin : reisti : stein : þensa : eftiR : haþska : faþur sin :"],
        )],
    );
    let ir1 = mk_ins(
        "viking-age",
        "ir-1",
        "IR 1",
        &[],
        vec![("A", None, "viking", vec!["tomnal selshofoþ a soerþ| |þeta"])],
    );
    let u11 = mk_ins(
        "viking-age",
        "u-11",
        "U 11",
        &[],
        vec![(
            "A",
            None,
            "viking",
            vec![
                "raþ| |þu : runaR : ret : lit : rista : toliR : bry[t]i : i roþ : kunuki : toliR : a(u)k : gyla : litu : ris... ...- : þaun : hion : eftiR ...k : merki srni... haku(n) · (b)aþ : rista",
            ],
        )],
    );
    let core = open_corpus("viking-age", vec![u19, ir1, u11]);

    let r_u19 = core.inscription("u-19").expect("u-19");
    assert_eq!(
        r_u19.runes.as_deref(),
        Some("᛬ ᚠᚱᛂᚤᛋᛏᛁᚾ ᛬ ᚱᛂᛁᛋᛏᛁ ᛬ ᛋᛏᛂᛁᚾ ᛬ ᚦᛂᚾᛋᛅ ᛬ ᛂᚠᛏᛁᛦ ᛬ ᚼᛅᚦᛋᚴᛅ ᛬ ᚠᛅᚦᚢᚱ ᛋᛁᚾ ᛬")
    );
    assert!(r_u19.runes_reason.is_none());
    let note19 = r_u19.runes_note.as_deref().expect("u-19 note");
    assert!(note19.contains("not a drawing of the stone"), "{note19}");
    assert!(note19.contains("dotted runes"), "{note19}");

    let r_ir1 = core.inscription("ir-1").expect("ir-1");
    assert_eq!(
        r_ir1.runes.as_deref(),
        Some("ᛏᚬᛘᚾᛅᛚ ᛋᛂᛚᛋᚼᚬᚠᚬᚦ ᛅ ᛋᚬᛂᚱᚦ ᚦᛂᛏᛅ")
    );

    let r_u11 = core.inscription("u-11").expect("u-11");
    let runes_u11 = r_u11.runes.as_deref().expect("u-11 runes");
    assert!(
        runes_u11.contains("ᛚᛁᛏᚢ ᛬ ᚱᛁᛋ… …- ᛬ ᚦᛅᚢᚾ ᛬ ᚼᛁᚬᚾ ᛬ ᛂᚠᛏᛁᛦ …ᚴ ᛬ ᛘᛂᚱᚴᛁ"),
        "u-11: {runes_u11}"
    );
    let note11 = r_u11.runes_note.as_deref().expect("u-11 note");
    assert!(note11.contains("…") && note11.contains("-"), "{note11}");
    assert!(note11.contains("Parentheses ()"), "{note11}");
    assert!(!note11.contains("Latin capitals"), "{note11}");
    assert!(!note11.contains("first reading"), "{note11}");

    // List and full agree with detail.
    let list = core.inscriptions().expect("inscriptions");
    let u19_sum = list
        .inscriptions
        .iter()
        .find(|x| x.id == "u-19")
        .expect("u-19 summary");
    assert_eq!(u19_sum.runes, r_u19.runes);
    let u19_full = core.inscription_full("u-19").expect("u-19 full");
    assert_eq!(u19_full.runes, r_u19.runes);
    assert_eq!(u19_full.runes_note, r_u19.runes_note);
}

#[test]
fn special_signs_damage_cipher_latin_variants_and_rows() {
    let items = vec![
        // Damage & unreadable & pilcrow & dividers & extra capital A/E/G/H/M/O/D.
        mk_ins(
            "viking-age",
            "damage",
            "U 1",
            &[],
            vec![(
                "A",
                None,
                "viking",
                vec!["moþ¶u¶r : ¶ × ris... -- ? A E G H M O D ÷"],
            )],
        ),
        // Cipher `< >`.
        mk_ins(
            "viking-age",
            "cipher",
            "DR 1",
            &[],
            vec![("A", None, "viking", vec!["<runaR>"])],
        ),
        // Multi-line Latin capitals `{ }`.
        mk_ins(
            "viking-age",
            "latin-multi",
            "Öl 1",
            &[],
            vec![("A", None, "viking", vec!["þur {IHSVS", "REX} auk"])],
        ),
        // Inline `/` word variants including parenthesised and bracketed forms.
        mk_ins(
            "viking-age",
            "slash",
            "Bo 1",
            &[],
            vec![(
                "A",
                None,
                "viking",
                vec!["won/þon -ir(þ/b) [...i(k)ay/...i(þ)ay]"],
            )],
        ),
        // §P / §Q / §R / §S variant groups (including §S with missing variant_group).
        mk_ins(
            "viking-age",
            "pqr",
            "N 602",
            &[],
            vec![
                ("§P", Some("P"), "viking", vec!["kunar · a · mot þita"]),
                ("§Q", Some("Q"), "viking", vec!["kunar a mot þisa"]),
                ("§R", Some("R"), "viking", vec!["kunar : a : mot þisk"]),
                ("§S", None, "viking", vec!["kunar : mot þisa"]),
            ],
        ),
        // Short-twig row.
        mk_ins(
            "viking-age",
            "short-twig",
            "Ög 136",
            &["short-twig"],
            vec![("A", None, "viking", vec!["hanstR"])],
        ),
        // Staveless with dotted letter `y`.
        mk_ins(
            "viking-age",
            "staveless-dotted",
            "Sö 154",
            &["long-branch", "staveless"],
            vec![("A", None, "viking", vec!["lyþbiurn"])],
        ),
        // Borrowed Viking Age letters p, æ, c, w.
        mk_ins(
            "viking-age",
            "borrowed",
            "DR M1",
            &[],
            vec![("A", None, "viking", vec!["pæcw"])],
        ),
        // Ornamental-only §G skipped, leaving no dangling " / ".
        mk_ins(
            "viking-age",
            "ornamental",
            "U 9",
            &[],
            vec![
                ("§A", None, "viking", vec!["stain"]),
                ("§G", None, "viking", vec!["°"]),
            ],
        ),
        // Empty line: unreadable only -> no_certain_runes.
        mk_ins(
            "viking-age",
            "empty",
            "DR 112",
            &[],
            vec![("A", None, "viking", vec!["[...] ---"])],
        ),
    ];
    let core = open_corpus("viking-age", items);

    let dmg = core.inscription("damage").expect("damage");
    assert_eq!(
        dmg.runes.as_deref(),
        Some("ᛘᚬᚦᚢᚱ ᛬ × ᚱᛁᛋ… -- ? ᛡ ᛖ ᚷ ᚺ ᛗ ᛟ ᛞ ÷")
    );
    let dmg_note = dmg.runes_note.as_deref().expect("damage note");
    assert!(dmg_note.contains("÷"), "{dmg_note}");

    let cipher = core.inscription("cipher").expect("cipher");
    assert_eq!(cipher.runes.as_deref(), Some("ᚱᚢᚾᛅᛦ"));

    let latin = core.inscription("latin-multi").expect("latin-multi");
    assert_eq!(latin.runes.as_deref(), Some("ᚦᚢᚱ IHSVS REX ᛅᚢᚴ"));
    assert!(
        latin
            .runes_note
            .as_deref()
            .unwrap()
            .contains("Latin capitals")
    );

    let slash = core.inscription("slash").expect("slash");
    assert_eq!(slash.runes.as_deref(), Some("ᚹᚬᚾ -ᛁᚱ(ᚦ) […ᛁ(ᚴ)ᛅᚤ]"));
    let slash_note = slash.runes_note.as_deref().unwrap();
    assert!(slash_note.contains("Only the first reading is shown"));
    assert!(slash_note.contains("w; the early shape ᚹ"));

    let pqr = core.inscription("pqr").expect("pqr");
    assert_eq!(pqr.runes.as_deref(), Some("ᚴᚢᚾᛅᚱ ᛫ ᛅ ᛫ ᛘᚬᛏ ᚦᛁᛏᛅ"));
    assert!(
        pqr.runes_note
            .as_deref()
            .unwrap()
            .contains("Only the first reading")
    );

    let st = core.inscription("short-twig").expect("short-twig");
    assert_eq!(st.runes.as_deref(), Some("ᚽᛆᚿᛌᛐᛧ"));
    assert!(
        st.runes_note
            .as_deref()
            .unwrap()
            .contains("short-twig Younger Futhark")
    );

    let sl = core
        .inscription("staveless-dotted")
        .expect("staveless-dotted");
    assert_eq!(sl.runes.as_deref(), Some("ᛚᚤᚦᛓᛁᚢᚱᚿ"));
    assert!(
        sl.runes_note
            .as_deref()
            .unwrap()
            .contains("staveless font has only the 16 base runes")
    );

    let br = core.inscription("borrowed").expect("borrowed");
    assert_eq!(br.runes.as_deref(), Some("ᛔᛅᛌᚹ"));
    let br_note = br.runes_note.as_deref().unwrap();
    assert!(
        br_note.contains("p, c, æ")
            || (br_note.contains('p') && br_note.contains('c') && br_note.contains('æ')),
        "{br_note}"
    );
    assert!(br_note.contains("w; the early shape ᚹ"), "{br_note}");

    let orn = core.inscription("ornamental").expect("ornamental");
    assert_eq!(orn.runes.as_deref(), Some("ᛋᛏᛅᛁᚾ"));

    let empty = core.inscription("empty").expect("empty");
    assert!(empty.runes.is_none());
    assert!(empty.runes_note.is_none());
    assert_eq!(empty.runes_reason.as_deref(), Some("no_certain_runes"));
    let sum = core
        .inscriptions()
        .expect("list")
        .inscriptions
        .into_iter()
        .find(|x| x.id == "empty")
        .expect("empty summary");
    assert_eq!(sum.runes_reason.as_deref(), Some("no_certain_runes"));
}

#[test]
fn medieval_norwegian_maeshowe_gotland_and_unmapped() {
    let items = vec![
        mk_ins(
            "medieval",
            "n-1",
            "N 1",
            &[],
            vec![("§A", None, "medieval", vec!["scyY"])],
        ),
        mk_ins(
            "medieval",
            "or-20",
            "Or Barnes20",
            &[],
            vec![("§A", None, "medieval", vec!["oôø"])],
        ),
        mk_ins(
            "gotland-medieval",
            "g-99",
            "G 99",
            &[],
            vec![("A", None, "medieval", vec!["guz · {V}·tihi"])],
        ),
        mk_ins(
            "medieval",
            "latin-only",
            "N B459",
            &[],
            vec![("§A", None, "medieval", vec!["{BIOM^N}"])],
        ),
        mk_ins(
            "medieval",
            "qxz",
            "DR 204",
            &[],
            vec![("§A", None, "medieval", vec!["qxz"])],
        ),
    ];
    let core = open_corpus("medieval", items);

    assert_eq!(
        core.inscription("n-1").unwrap().runes.as_deref(),
        Some("ᛌᛋᛦᚤ")
    );
    let or20 = core.inscription("or-20").unwrap();
    assert_eq!(or20.runes.as_deref(), Some("ᚮᚯᚯ"));
    assert!(
        or20.runes_note
            .as_deref()
            .unwrap()
            .contains("three strokes")
    );

    let g99 = core.inscription("g-99").unwrap();
    assert_eq!(g99.runes.as_deref(), Some("ᚵᚢ… ᛫ V᛫ᛏᛁᚼᛁ"));
    let g_note = g99.runes_note.as_deref().unwrap();
    assert!(
        g_note.contains("No rune in the source's key for z"),
        "{g_note}"
    );
    assert!(g_note.contains("Latin capitals"), "{g_note}");

    let latin_only = core.inscription("latin-only").unwrap();
    assert!(latin_only.runes.is_none());
    assert_eq!(
        latin_only.runes_reason.as_deref(),
        Some("contains_latin_letters")
    );

    let qxz = core.inscription("qxz").unwrap();
    assert!(qxz.runes.is_none());
    assert_eq!(qxz.runes_reason.as_deref(), Some("no_certain_runes"));
}

#[test]
fn early_capital_a_ng_and_highlight_spans() {
    let mut ins = mk_ins(
        "scandinavia",
        "kj-test",
        "N KJ101",
        &[],
        vec![("A", None, "proto_norse", vec!["ek hra(z)az/hra(þ)az ñA"])],
    );
    let line = &ins.sections[0].lines[0].text;
    let tok_start = line.find("ñA").unwrap() as u32;
    let tok_end = tok_start + "ñA".len() as u32;
    ins.tokens.push(PackedToken {
        index: 0,
        section: "A".to_owned(),
        raw: "ñA".to_owned(),
        span_start: tok_start,
        span_end: tok_end,
        normalised: Some("ŋa".to_owned()),
        rune_key: None,
        fvn: None,
        is_name: false,
        links: Vec::new(),
    });
    let core = open_corpus("scandinavia", vec![ins]);
    let full = core.inscription_full("kj-test").unwrap();
    assert_eq!(full.runes.as_deref(), Some("ᛖᚲ ᚺᚱᚨ(ᛉ)ᚨᛉ ᛜᛡ"));
    let note = full.runes_note.as_deref().unwrap();
    assert!(note.contains("Capital A is drawn as ᛡ"), "{note}");
    assert!(note.contains("Only the first reading is shown"), "{note}");
    let sp = full.tokens[0].runes_span.expect("span");
    let runes = full.runes.as_deref().unwrap();
    assert_eq!(&runes[sp.start..sp.end], "ᛜᛡ");
    assert_eq!(full.tokens[0].token.runes.as_deref(), Some("ᛜᛡ"));
}

/// Full-pack audit invoked manually when local released packs are available.
/// Prints per-collection counts and verifies every character is accounted for.
#[test]
#[ignore]
fn audit_full_released_packs() {
    use std::collections::BTreeMap;
    use std::fs;

    let env_or = |key: &str| std::env::var(key).expect(key);
    let packs = [
        ("viking-age", env_or("WURDA_VIKING_PACK")),
        ("medieval", env_or("WURDA_MEDIEVAL_PACK")),
        ("gotland-medieval", env_or("WURDA_GOTLAND_PACK")),
        ("scandinavia", env_or("WURDA_EARLY_PACK")),
    ];

    for (corpus, path) in packs {
        let bytes = fs::read(&path).expect("read pack");
        let core =
            Core::open(CoreConfig::new(Vec::new()).with_inscriptions_packs(vec![Arc::from(bytes)]))
                .expect("open pack");
        let list = core.inscriptions().expect("list");
        let total = list.inscriptions.len();
        let mut with_runes = 0usize;
        let mut with_unmapped_letter = 0usize;
        let mut empty_reasons: BTreeMap<String, usize> = BTreeMap::new();
        let mut missing_note = Vec::new();
        let mut bad_chars = Vec::new();

        for row in &list.inscriptions {
            let d = core.inscription(&row.id).expect("detail");
            assert_eq!(row.runes, d.runes, "list/detail mismatch for {}", row.id);
            assert_eq!(
                row.runes_reason, d.runes_reason,
                "reason mismatch for {}",
                row.id
            );
            if let Some(ref runes) = d.runes {
                with_runes += 1;
                let note = match d.runes_note.as_deref() {
                    Some(n) => n,
                    None => {
                        missing_note.push(row.id.clone());
                        ""
                    }
                };
                if note.contains("No rune in the source's key for") {
                    with_unmapped_letter += 1;
                }
                for ch in runes.chars() {
                    if ch.is_alphabetic()
                        && !(('\u{16A0}'..='\u{16F8}').contains(&ch))
                        && !note.contains("Latin capitals")
                    {
                        bad_chars.push((row.id.clone(), ch, runes.clone()));
                        break;
                    }
                }
            } else {
                let reason = d.runes_reason.clone().unwrap_or_else(|| "NONE".to_owned());
                *empty_reasons.entry(reason).or_default() += 1;
            }
        }
        let empty_total: usize = empty_reasons.values().sum();
        println!(
            "{corpus}: total={total}, with_runes={with_runes} (all_letters_drawn={}, unmapped_letter_ellipsis={with_unmapped_letter}), empty={empty_total} ({empty_reasons:?})",
            with_runes - with_unmapped_letter
        );
        assert!(
            missing_note.is_empty(),
            "{corpus} missing note: {missing_note:?}"
        );
        assert!(
            bad_chars.is_empty(),
            "{corpus} unexpected alpha outside runes/braces: {bad_chars:?}"
        );
    }
}
