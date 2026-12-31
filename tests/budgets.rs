mod common;

use std::fs;
use std::sync::Arc;

use wurda::{
    AnalyseRequest, Core, EntryRequest, ReadRequest, SearchMode, SearchRequest, WriteRequest,
};

use self::common::{TempDir, parse_json, run_cli};

const MAX_FIXTURE_PACK_BYTES: usize = 8_388_608;

fn write_gzip(path: &std::path::Path, data: &[u8]) {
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

#[test]
fn fixture_pack_size_and_core_ops_smoke() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let fix = root.join("tests/fixture");
    let tmp = TempDir::new("budget-smoke");
    let raw = fs::read(fix.join("gem-pro-subset.jsonl")).expect("read fixture jsonl");
    let raw_gz = tmp.path().join("gem-pro-subset.jsonl.gz");
    write_gzip(&raw_gz, &raw);

    let repo = tmp.path().join("repo");
    fs::create_dir_all(repo.join("config")).expect("mkdir config");
    fs::create_dir_all(repo.join("ids")).expect("mkdir ids");
    fs::copy(fix.join("ids/gem-pro.tsv"), repo.join("ids/gem-pro.tsv")).expect("copy ids");

    let zst = repo.join("gem-pro-subset.jsonl.zst");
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
    let cfg = repo.join("config/build.toml");
    fs::write(
        &cfg,
        cfg_raw.replacen(
            &format!("extract_sha256 = \"{content_sha}\""),
            &format!("extract_sha256 = \"{zst_sha}\""),
            1,
        ),
    )
    .expect("write build.toml");

    let out = tmp.path().join("dist");
    let build = parse_json(&run_cli(
        &[
            "--json",
            "build",
            "lexicon",
            "--config",
            cfg.to_str().expect("utf8"),
            "--preview",
            "--data-version",
            "2026.10.01-1",
            "--build-date",
            "2026-10-30",
            "--out",
            out.to_str().expect("utf8"),
        ],
        &[],
    ));
    let wpk_path = std::path::PathBuf::from(build["result"]["pack_path"].as_str().expect("pack"));
    let wpk_bytes = fs::read(&wpk_path).expect("read fixture wpk");
    assert!(
        wpk_bytes.len() <= MAX_FIXTURE_PACK_BYTES,
        "fixture .wpk size {} B exceeded regression cap {} B",
        wpk_bytes.len(),
        MAX_FIXTURE_PACK_BYTES
    );

    let core = Core::open_builtin(vec![Arc::from(wpk_bytes)], true).expect("open Core");
    assert!(
        !core
            .search(&SearchRequest {
                query: "sword".into(),
                language: Some("gem-pro".into()),
                mode: SearchMode::Auto,
                limit: 10,
                typos: true,
                attested_only: false,
            })
            .expect("search")
            .hits
            .is_empty()
    );
    assert!(
        core.entry(&EntryRequest {
            id_or_lemma: "gem-pro/swerda-1".into(),
            language: Some("gem-pro".into()),
            with_runes: true,
        })
        .is_ok()
    );
    assert!(matches!(
        core.entry(&EntryRequest {
            id_or_lemma: "hildiz".into(),
            language: Some("gem-pro".into()),
            with_runes: true,
        })
        .expect("entry hildiz"),
        wurda::EntryResponse::Found(d) if d.lemma == "hildiz"
    ));
    assert!(core.paradigm("gem-pro/swerda-1").is_ok());
    assert!(
        !core
            .analyse(&AnalyseRequest {
                form: "swerdamaz".into(),
                language: Some("gem-pro".into()),
            })
            .expect("analyse")
            .analyses
            .is_empty()
    );
    assert!(
        !core
            .analyse(&AnalyseRequest {
                form: "wulfōz".into(),
                language: Some("gem-pro".into()),
            })
            .expect("analyse morphology")
            .analyses
            .is_empty()
    );
    assert_eq!(
        core.write(&WriteRequest {
            text_or_id: "hundaz".into(),
            slot: None,
            pairing: Some("gem-pro.elder-futhark".into()),
            separator: None,
            direction: None,
            max_alternatives: 0,
            trace: false,
            bindrunes: false,
        })
        .expect("untraced write")
        .text,
        "ᚺᚢᛞᚨᛉ"
    );
    assert!(
        core.read(&ReadRequest {
            runes: "ᚠᛟᚱᛁᛃᚨᚾᚨ".into(),
            pairing: Some("gem-pro.elder-futhark".into()),
            max_candidates: 20,
        })
        .expect("read 8 runes")
        .words[0]
            .candidates
            .iter()
            .any(|c| c.text == "fōrijaną")
    );
}
