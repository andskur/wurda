//! Measures and enforces Wurda size and latency budgets in release mode.

use std::env;
use std::fs;
use std::hint::black_box;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wurda::{
    AnalyseRequest, Core, CoreConfig, EntryRequest, ReadRequest, SearchMode, SearchRequest,
    WriteRequest,
};
use wurda_alphabet::{
    Alphabet, ReadRequest as AlphaReadRequest, WriteRequest as AlphaWriteRequest,
};
use wurda_lexicon::{Pack, SearchMode as LexSearchMode, SearchQuery};
use wurda_lexicon_builder::{
    BuildMode, BuildRequest, DataRepoLayout, extract_gz_to_zst, run_build,
};
use wurda_morphology::{AnalyseRequest as MorphAnalyseRequest, MAX_ANALYSES, Morphology};

const MAX_WASM_GZIP_BYTES: usize = 512_000;
const MAX_FIXTURE_PACK_BYTES: usize = 8_388_608;
const WARMUP_ITERS: usize = 20;
const TIMED_ITERS: usize = 200;
const MAX_MEAN_NS: u128 = 5_000_000;
const MAX_P95_NS: u128 = 10_000_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Result<Self, String> {
        let dir = env::temp_dir().join(format!("wurda-{prefix}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).map_err(|e| format!("create temp dir: {e}"))?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_gzip_bytes(path: &Path, data: &[u8]) -> Result<(), String> {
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
    fs::write(path, out).map_err(|e| format!("write gzip: {e}"))
}

fn gzip9_file_size(path: &Path) -> Result<usize, String> {
    let out = Command::new("gzip")
        .args(["-9", "-c"])
        .arg(path)
        .output()
        .map_err(|e| format!("run gzip: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "gzip failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(out.stdout.len())
}

fn build_fixture_pack_bytes(tmp_root: &Path) -> Result<Vec<u8>, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fix = root.join("tests/fixture");
    let raw_jsonl =
        fs::read(fix.join("gem-pro-subset.jsonl")).map_err(|e| format!("read fixture: {e}"))?;
    let raw_gz = tmp_root.join("gem-pro-subset.jsonl.gz");
    write_gzip_bytes(&raw_gz, &raw_jsonl)?;

    let repo_dir = tmp_root.join("repo");
    fs::create_dir_all(repo_dir.join("config")).map_err(|e| e.to_string())?;
    fs::create_dir_all(repo_dir.join("ids")).map_err(|e| e.to_string())?;
    fs::copy(
        fix.join("ids/gem-pro.tsv"),
        repo_dir.join("ids/gem-pro.tsv"),
    )
    .map_err(|e| e.to_string())?;

    let zst_path = repo_dir.join("gem-pro-subset.jsonl.zst");
    let extracted = extract_gz_to_zst(&raw_gz, &zst_path, "gem-pro")
        .map_err(|e| format!("extract fixture: {e}"))?;

    let cfg_raw = fs::read_to_string(fix.join("config/build.toml")).map_err(|e| e.to_string())?;
    let cfg_patched = cfg_raw.replacen(
        &format!("extract_sha256 = \"{}\"", extracted.extract.sha256_hex),
        &format!("extract_sha256 = \"{}\"", extracted.compressed_sha256_hex),
        1,
    );
    let cfg_path = repo_dir.join("config/build.toml");
    fs::write(&cfg_path, cfg_patched).map_err(|e| e.to_string())?;

    let out_dir = tmp_root.join("dist");
    let mut repo = DataRepoLayout::from_root(&repo_dir, "gem-pro");
    repo.config_path = cfg_path;
    let built = run_build(&BuildRequest {
        language: "gem-pro",
        data_version: "2026.10.01-1",
        build_date: "2026-10-30",
        mode: BuildMode::Preview,
        repo: &repo,
        extract_path: &zst_path,
        output_dir: &out_dir,
        previous_pack_bytes: None,
        download_base_url: None,
        alphabet: None,
        morphology: None,
    })
    .map_err(|e| format!("build fixture pack: {e}"))?;

    fs::read(&built.pack_path).map_err(|e| format!("read built wpk: {e}"))
}

#[derive(Clone, Copy)]
struct Stats {
    mean_ns: u128,
    p95_ns: u128,
    max_ns: u128,
}

fn measure<T, F>(mut op: F, warmup: usize, iters: usize) -> Stats
where
    F: FnMut() -> T,
{
    for _ in 0..warmup {
        black_box(op());
    }
    let mut samples = Vec::with_capacity(iters);
    let mut total = Duration::ZERO;
    for _ in 0..iters {
        let start = Instant::now();
        black_box(op());
        let elapsed = start.elapsed();
        total += elapsed;
        samples.push(elapsed.as_nanos());
    }
    samples.sort_unstable();
    let mean_ns = total.as_nanos() / (iters as u128);
    let p95_idx = ((iters * 95) / 100).min(iters - 1);
    Stats {
        mean_ns,
        p95_ns: samples[p95_idx],
        max_ns: samples[iters - 1],
    }
}

fn check_op<T, F>(name: &str, op: F, engine_mean_ns: Option<u128>) -> Result<(), String>
where
    F: FnMut() -> T,
{
    let stats = measure(op, WARMUP_ITERS, TIMED_ITERS);
    let mean_us = (stats.mean_ns as f64) / 1_000.0;
    let p95_us = (stats.p95_ns as f64) / 1_000.0;
    let max_us = (stats.max_ns as f64) / 1_000.0;
    match engine_mean_ns {
        Some(eng_ns) => {
            let eng_us = (eng_ns as f64) / 1_000.0;
            let delta_us = ((stats.mean_ns as f64) - (eng_ns as f64)) / 1_000.0;
            println!(
                "  {name:<30} mean={mean_us:>7.2} us  p95={p95_us:>7.2} us  max={max_us:>7.2} us  (engine={eng_us:>6.2} us, delta={delta_us:>+6.2} us)"
            );
        }
        None => {
            println!(
                "  {name:<30} mean={mean_us:>7.2} us  p95={p95_us:>7.2} us  max={max_us:>7.2} us"
            );
        }
    }
    if cfg!(not(debug_assertions)) && (stats.mean_ns > MAX_MEAN_NS || stats.p95_ns > MAX_P95_NS) {
        return Err(format!(
            "latency budget exceeded for '{name}': mean={mean_us:.2} us (max {:.2}), p95={p95_us:.2} us (max {:.2})",
            (MAX_MEAN_NS as f64) / 1_000.0,
            (MAX_P95_NS as f64) / 1_000.0,
        ));
    }
    let _ = std::io::stdout().flush();
    Ok(())
}

fn parse_args() -> Result<(Option<PathBuf>, bool), String> {
    let mut wasm_path = None;
    let mut require_wasm = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--wasm" => {
                let p = args
                    .next()
                    .ok_or_else(|| "--wasm requires a file path".to_owned())?;
                wasm_path = Some(PathBuf::from(p));
            }
            "--require-wasm" => require_wasm = true,
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    if wasm_path.is_none() {
        let default = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/wasm32-unknown-unknown/release/wurda-wasm-probe.wasm");
        if default.is_file() {
            wasm_path = Some(default);
        } else if require_wasm {
            return Err(format!(
                "missing wasm artifact '{}'; run cargo build --manifest-path benches/wasm-probe/Cargo.toml --target-dir target --release --target wasm32-unknown-unknown",
                default.display()
            ));
        }
    }
    Ok((wasm_path, require_wasm))
}

fn run() -> Result<(), String> {
    let (wasm_path, require_wasm) = parse_args()?;
    println!("Wurda budget verification");
    println!(
        "Build mode: {}",
        if cfg!(debug_assertions) {
            "debug (thresholds advisory)"
        } else {
            "release (thresholds enforced)"
        }
    );

    if let Some(wasm) = wasm_path {
        let raw_len = fs::metadata(&wasm)
            .map_err(|e| format!("stat wasm '{}': {e}", wasm.display()))?
            .len() as usize;
        let gz_len = gzip9_file_size(&wasm)?;
        println!(
            "[1/3] Wasm32 linked size ({}): raw={} B, gzip -9={} B (budget < {} B)",
            wasm.display(),
            raw_len,
            gz_len,
            MAX_WASM_GZIP_BYTES
        );
        let _ = std::io::stdout().flush();
        if gz_len >= MAX_WASM_GZIP_BYTES {
            return Err(format!(
                "wasm32 gzipped size {gz_len} B exceeds budget {MAX_WASM_GZIP_BYTES} B"
            ));
        }
    } else if require_wasm {
        return Err("wasm artifact required".to_owned());
    } else {
        println!(
            "[1/3] Wasm32 linked size: skipped (pass --wasm <PATH> after building wasm-size profile)"
        );
    }

    let tmp = TempDir::new("budget-bench")?;
    let wpk_bytes = build_fixture_pack_bytes(tmp.path())?;
    let wpk_len = wpk_bytes.len();
    println!(
        "[2/3] Fixture pack size (29 entries, 644 forms): {} B (CI regression cap <= {} B)",
        wpk_len, MAX_FIXTURE_PACK_BYTES
    );
    if wpk_len > MAX_FIXTURE_PACK_BYTES {
        return Err(format!(
            "fixture .wpk size {wpk_len} B exceeds CI regression cap {MAX_FIXTURE_PACK_BYTES} B"
        ));
    }

    if let Ok(full_path) = env::var("WURDA_FULL_PGMC_PACK") {
        let meta = fs::metadata(&full_path)
            .map_err(|e| format!("stat WURDA_FULL_PGMC_PACK '{full_path}': {e}"))?;
        println!(
            "      Full PGmc pack ({full_path}): {} B ({:.2} MB) vs 5.00 MB proposed target (format v2 gap)",
            meta.len(),
            (meta.len() as f64) / 1_000_000.0
        );
    }

    let wpk_arc: Arc<[u8]> = Arc::from(wpk_bytes);
    let open_verified = measure(
        || Core::open_builtin(vec![Arc::clone(&wpk_arc)], true),
        5,
        30,
    );
    let open_unverified = measure(
        || Core::open_builtin(vec![Arc::clone(&wpk_arc)], false),
        5,
        30,
    );
    println!(
        "[3/3] Core open & warm lookup latencies ({TIMED_ITERS} iters after {WARMUP_ITERS} warmup)"
    );
    println!(
        "  Core::open_builtin(verify=true)   mean={:.2} us  p95={:.2} us  (fixture pack)",
        (open_verified.mean_ns as f64) / 1_000.0,
        (open_verified.p95_ns as f64) / 1_000.0
    );
    println!(
        "  Core::open_builtin(verify=false)  mean={:.2} us  p95={:.2} us  (fixture pack)",
        (open_unverified.mean_ns as f64) / 1_000.0,
        (open_unverified.p95_ns as f64) / 1_000.0
    );

    let core = Core::open_builtin(vec![Arc::clone(&wpk_arc)], true)
        .map_err(|e| format!("Core::open_builtin failed: {e}"))?;
    let pack = Pack::open(Arc::clone(&wpk_arc)).map_err(|e| format!("Pack::open failed: {e}"))?;
    let alpha = Alphabet::builtin();
    let morph = Morphology::builtin();

    let eng_search_gloss = measure(
        || {
            pack.search(&SearchQuery {
                text: "sword",
                language: Some("gem-pro"),
                mode: LexSearchMode::Auto,
                limit: 20,
                typos: true,
            })
        },
        WARMUP_ITERS,
        TIMED_ITERS,
    );
    let eng_search_headword = measure(
        || {
            pack.search(&SearchQuery {
                text: "swerda",
                language: Some("gem-pro"),
                mode: LexSearchMode::Auto,
                limit: 20,
                typos: false,
            })
        },
        WARMUP_ITERS,
        TIMED_ITERS,
    );
    let eng_search_typo = measure(
        || {
            pack.search(&SearchQuery {
                text: "swerdx",
                language: Some("gem-pro"),
                mode: LexSearchMode::Auto,
                limit: 20,
                typos: true,
            })
        },
        WARMUP_ITERS,
        TIMED_ITERS,
    );
    let eng_entry_id = measure(|| pack.entry("gem-pro/swerda-1"), WARMUP_ITERS, TIMED_ITERS);
    let eng_forms = measure(|| pack.forms("gem-pro/swerda-1"), WARMUP_ITERS, TIMED_ITERS);
    let eng_by_form = measure(|| pack.by_form("swerdamaz"), WARMUP_ITERS, TIMED_ITERS);
    let eng_morph_analyse = measure(
        || {
            morph.analyse(&MorphAnalyseRequest {
                language: "gem-pro",
                form: "wulfōz",
                max: MAX_ANALYSES,
            })
        },
        WARMUP_ITERS,
        TIMED_ITERS,
    );
    let eng_alpha_write = measure(
        || {
            alpha.write(&AlphaWriteRequest {
                text: "hundaz",
                pairing: "gem-pro.elder-futhark",
                separator: None,
                direction: None,
                max_alternatives: 4,
                trace: true,
            })
        },
        WARMUP_ITERS,
        TIMED_ITERS,
    );
    let eng_alpha_read = measure(
        || {
            alpha.read(
                &AlphaReadRequest {
                    runes: "ᚺᛁᛚᛞᛁᛉ",
                    pairing: Some("gem-pro.elder-futhark"),
                    max_candidates: 20,
                },
                None,
            )
        },
        WARMUP_ITERS,
        TIMED_ITERS,
    );

    let req_search_gloss = SearchRequest {
        query: "sword".into(),
        language: Some("gem-pro".into()),
        mode: SearchMode::Auto,
        limit: 20,
        typos: true,
    };
    let req_search_head = SearchRequest {
        query: "swerda".into(),
        language: Some("gem-pro".into()),
        mode: SearchMode::Auto,
        limit: 20,
        typos: false,
    };
    let req_search_typo = SearchRequest {
        query: "swerdx".into(),
        language: Some("gem-pro".into()),
        mode: SearchMode::Auto,
        limit: 20,
        typos: true,
    };
    let req_entry_id = EntryRequest {
        id_or_lemma: "gem-pro/swerda-1".into(),
        language: Some("gem-pro".into()),
        with_runes: true,
    };
    let req_entry_lemma = EntryRequest {
        id_or_lemma: "hildiz".into(),
        language: Some("gem-pro".into()),
        with_runes: true,
    };
    let req_analyse_pack = AnalyseRequest {
        form: "swerdamaz".into(),
        language: Some("gem-pro".into()),
    };
    let req_analyse_morph = AnalyseRequest {
        form: "wulfōz".into(),
        language: Some("gem-pro".into()),
    };
    let req_write = WriteRequest {
        text_or_id: "hundaz".into(),
        pairing: Some("gem-pro.elder-futhark".into()),
        separator: None,
        direction: None,
        max_alternatives: 4,
        trace: true,
    };
    let req_read = ReadRequest {
        runes: "ᚺᛁᛚᛞᛁᛉ".into(),
        pairing: Some("gem-pro.elder-futhark".into()),
        max_candidates: 20,
    };

    check_op(
        "Core::search (gloss)",
        || core.search(&req_search_gloss),
        Some(eng_search_gloss.mean_ns),
    )?;
    check_op(
        "Core::search (headword)",
        || core.search(&req_search_head),
        Some(eng_search_headword.mean_ns),
    )?;
    check_op(
        "Core::search (typo)",
        || core.search(&req_search_typo),
        Some(eng_search_typo.mean_ns),
    )?;
    check_op(
        "Core::entry (id)",
        || core.entry(&req_entry_id),
        Some(eng_entry_id.mean_ns),
    )?;
    check_op("Core::entry (lemma)", || core.entry(&req_entry_lemma), None)?;
    check_op(
        "Core::paradigm",
        || core.paradigm("gem-pro/swerda-1"),
        Some(eng_forms.mean_ns),
    )?;
    check_op(
        "Core::analyse (pack)",
        || core.analyse(&req_analyse_pack),
        Some(eng_by_form.mean_ns),
    )?;
    check_op(
        "Core::analyse (morphology)",
        || core.analyse(&req_analyse_morph),
        Some(eng_morph_analyse.mean_ns),
    )?;
    check_op(
        "Core::write",
        || core.write(&req_write),
        Some(eng_alpha_write.mean_ns),
    )?;
    check_op(
        "Core::read (with lexicon)",
        || core.read(&req_read),
        Some(eng_alpha_read.mean_ns),
    )?;

    // Confirm Core::open with explicit runtime config works too.
    let _ = Core::open(CoreConfig::new(vec![wpk_arc])).map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("budget check failed: {err}");
        std::process::exit(1);
    }
}
