//! Compiles `data/bindrunes.tsv` into a compact columnar binary embedded in `$OUT_DIR/bindrunes.bin`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

const SCRIPTS: [&str; 3] = ["elder-futhark", "younger-futhark", "medieval-runes"];
const RUNE_BASE: u32 = 0x16A0;
const RUNE_MAX: u32 = 0x16F8;

struct Row {
    runes: Vec<u8>,
    flag: u8,
    finds: u32,
}

fn push_varint(out: &mut Vec<u8>, mut n: u32) {
    while n >= 0x80 {
        out.push(((n & 0x7F) as u8) | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn main() {
    println!("cargo:rerun-if-changed=data/bindrunes.tsv");
    let tsv = fs::read_to_string("data/bindrunes.tsv").expect("read data/bindrunes.tsv");

    let mut sections: [Vec<Row>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut maps: [BTreeMap<u8, String>; 3] = [BTreeMap::new(), BTreeMap::new(), BTreeMap::new()];
    let mut current: Option<usize> = None;

    for (line_no, raw) in tsv.lines().enumerate() {
        let line = raw.trim_end_matches(['\r', '\n']);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let idx = SCRIPTS
                .iter()
                .position(|&s| s == name)
                .unwrap_or_else(|| panic!("unknown script '{name}' at line {}", line_no + 1));
            current = Some(idx);
            continue;
        }
        let idx = current.unwrap_or_else(|| panic!("row before section at line {}", line_no + 1));
        let mut parts = line.split('\t');
        let (Some(runes_s), Some(letters_s), Some(finds_s), Some(flag_s), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            panic!("invalid TSV row at line {}: {line}", line_no + 1);
        };
        let r_chars: Vec<char> = runes_s.chars().collect();
        let l_chars: Vec<char> = letters_s.chars().collect();
        assert!(
            r_chars.len() == l_chars.len() && r_chars.len() < 16,
            "runes/letters length mismatch or >= 16 at line {}: {line}",
            line_no + 1
        );
        let mut runes = Vec::with_capacity(r_chars.len());
        for (&rc, &lc) in r_chars.iter().zip(l_chars.iter()) {
            let cp = rc as u32;
            assert!(
                (RUNE_BASE..=RUNE_MAX).contains(&cp),
                "rune out of range U+{cp:04X} at line {}",
                line_no + 1
            );
            let rb = (cp - RUNE_BASE) as u8;
            let ls = lc.to_string();
            if let Some(prev) = maps[idx].get(&rb) {
                assert_eq!(
                    prev,
                    &ls,
                    "inconsistent rune->letter mapping for {rc} in {} at line {}",
                    SCRIPTS[idx],
                    line_no + 1
                );
            } else {
                maps[idx].insert(rb, ls);
            }
            runes.push(rb);
        }
        let flag = match flag_s {
            "a" => 2u8,
            "d" => 1u8,
            "" => 0u8,
            other => panic!("invalid flag '{other}' at line {}", line_no + 1),
        };
        let finds: u32 = finds_s
            .parse()
            .unwrap_or_else(|_| panic!("invalid finds '{finds_s}' at line {}", line_no + 1));
        sections[idx].push(Row { runes, flag, finds });
    }

    let mut out = Vec::new();
    for idx in 0..SCRIPTS.len() {
        let map = &maps[idx];
        assert!(
            map.len() <= 32,
            "rune map for {} exceeds 32 entries",
            SCRIPTS[idx]
        );
        let map_len = u8::try_from(map.len()).expect("rune map fits in u8");
        out.push(map_len);
        for (&rb, ls) in map {
            let lb = ls.as_bytes();
            let lb_len = u8::try_from(lb.len()).expect("letter UTF-8 fits in u8");
            out.push(rb);
            out.push(lb_len);
            out.extend_from_slice(lb);
        }

        let rows = &sections[idx];
        let count = u16::try_from(rows.len()).expect("row count fits in u16");
        out.extend_from_slice(&count.to_le_bytes());

        // Column 1: (rune_len & 0x0F) | (flag << 4)
        for row in rows {
            out.push((row.runes.len() as u8) | (row.flag << 4));
        }
        // Column 2: concatenated rune bytes (cp - 0x16A0)
        for row in rows {
            out.extend_from_slice(&row.runes);
        }
        // Column 3: finds LEB128 varints
        for row in rows {
            push_varint(&mut out, row.finds);
        }
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    fs::write(out_dir.join("bindrunes.bin"), &out).expect("write bindrunes.bin");
}
