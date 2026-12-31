//! Measures and enforces Wurda size and latency budgets in release mode.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::hint::black_box;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wurda::{
    AnalyseRequest, Core, CoreConfig, EntryRequest, EntryResponse, ReadRequest, SearchMode,
    SearchRequest, WriteRequest,
};
use wurda_alphabet::{
    Alphabet, ReadRequest as AlphaReadRequest, WriteRequest as AlphaWriteRequest,
};
use wurda_lexicon::{Pack, SearchMode as LexSearchMode, SearchQuery};
use wurda_lexicon_builder::{
    BuildMode, BuildRequest, DataRepoLayout, EntryInput, EtymologyInput, FactInput, FormInput,
    GlossInput, PackInput, PackMetaInput, PackWriter, ReviewInput, SenseInput, SourceInput,
    extract_gz_to_zst, run_build,
};
use wurda_morphology::{AnalyseRequest as MorphAnalyseRequest, MAX_ANALYSES, Morphology};

// Spec and architecture budgets (decimal units: 585 KB = 585,000 B, 5 MB = 5,000,000 B).
const MAX_WASM_GZIP_BYTES: usize = 585_000;
const FULL_PACK_TARGET_BYTES: u64 = 5_000_000;
// Regression cap for the 29-entry / 644-form fixture pack (binary 8 MiB = 8,388,608 B).
const MAX_FIXTURE_PACK_BYTES: usize = 8_388_608;

const WARMUP_ITERS: usize = 20;
const TIMED_ITERS: usize = 200;
const SCALE_ENTRIES: usize = 4_000;
const CLI_WARMUP_ITERS: usize = 3;
const CLI_TIMED_ITERS: usize = 20;

#[derive(Clone, Copy)]
struct OpBudget {
    max_mean_us: f64,
    max_p95_us: f64,
}

impl OpBudget {
    const fn new(max_mean_us: f64, max_p95_us: f64) -> Self {
        Self {
            max_mean_us,
            max_p95_us,
        }
    }
}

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

fn build_fixture_pack_file(tmp_root: &Path) -> Result<PathBuf, String> {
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

    Ok(built.pack_path)
}

fn alpha_tag(mut n: usize) -> String {
    let mut chars = ['a'; 4];
    for i in (0..4).rev() {
        chars[i] = char::from(b'a' + (n % 26) as u8);
        n /= 26;
    }
    chars.into_iter().collect()
}

fn build_synthetic_scale_pack(count: usize) -> Result<Vec<u8>, String> {
    let src = SourceInput::Wiktionary {
        page: "Synthetic".to_owned(),
        url: "https://example.org/synthetic".to_owned(),
        dump_date: "2026-10-01".to_owned(),
    };
    let rev = ReviewInput {
        status: wurda_lexicon::ReviewStatus::Reviewed,
        by: Some("bench".to_owned()),
        date: Some("2026-12-18".to_owned()),
    };

    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let tag = alpha_tag(i);
        let (id, lemma, gloss) = if i == 0 {
            (
                "gem-pro/swerda-1".to_owned(),
                "swerdą".to_owned(),
                "sword".to_owned(),
            )
        } else {
            let g = if i % 400 == 0 {
                format!("sword variant {tag}")
            } else {
                format!("blade item {tag}")
            };
            (format!("gem-pro/kalb{tag}-1"), format!("kalb{tag}ą"), g)
        };
        let stem = lemma.trim_end_matches('ą');
        let forms = vec![
            FormInput {
                slot: "Case=Nom|Number=Sing".to_owned(),
                form: lemma.clone(),
                origin: wurda_lexicon::FormOrigin::Generated,
                rune_keys: vec![],
            },
            FormInput {
                slot: "Case=Gen|Number=Sing".to_owned(),
                form: format!("{stem}as"),
                origin: wurda_lexicon::FormOrigin::Generated,
                rune_keys: vec![],
            },
            FormInput {
                slot: "Case=Dat|Number=Plur".to_owned(),
                form: format!("{stem}amaz"),
                origin: wurda_lexicon::FormOrigin::Generated,
                rune_keys: vec![],
            },
            FormInput {
                slot: "Case=Ins|Number=Plur".to_owned(),
                form: format!("{stem}amiz"),
                origin: wurda_lexicon::FormOrigin::Generated,
                rune_keys: vec![],
            },
        ];
        entries.push(EntryInput {
            id,
            lang: "gem-pro".to_owned(),
            lemma,
            pos: wurda_lexicon::Pos::Noun,
            affix: None,
            gender: Some(FactInput {
                value: wurda_lexicon::Gender::Neut,
                source: src.clone(),
                review: rev.clone(),
            }),
            class: Some(FactInput {
                value: "noun.a.n".to_owned(),
                source: src.clone(),
                review: rev.clone(),
            }),
            stems: None,
            overrides: vec![],
            senses: vec![SenseInput {
                id: "s1".to_owned(),
                glosses: vec![GlossInput {
                    lang: "en".to_owned(),
                    text: gloss,
                    source: src.clone(),
                    review: rev.clone(),
                }],
                tags: vec![],
            }],
            name: None,
            wiktionary_forms: vec![],
            rune_keys: vec![],
            sources: vec![src.clone()],
            review: rev.clone(),
            forms,
            etymology: EtymologyInput::default(),
        });
    }

    PackWriter::write(&PackInput {
        meta: PackMetaInput {
            data_version: "2026.10.01-1".to_owned(),
            languages: vec!["gem-pro".to_owned()],
            sources: vec![],
            licence: "CC BY-SA 4.0".to_owned(),
            attribution: "Synthetic scale pack".to_owned(),
            builder_version: "0.1.0".to_owned(),
            alphabet_rule_pack: Some(Alphabet::builtin().rule_pack_version().to_owned()),
            morphology_table_pack: Some(Morphology::builtin().table_pack_version().to_owned()),
            orthography_majors: BTreeMap::from([("gem-pro.elder-futhark".to_owned(), 1)]),
        },
        entries,
        redirects: vec![],
    })
    .map_err(|e| format!("write synthetic scale pack: {e}"))
}

#[derive(Clone, Copy)]
struct Stats {
    mean_us: f64,
    p95_us: f64,
    max_us: f64,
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
    let mean_us = (total.as_nanos() as f64) / ((iters as f64) * 1_000.0);
    let p95_idx = ((iters * 95) / 100).min(iters - 1);
    Stats {
        mean_us,
        p95_us: (samples[p95_idx] as f64) / 1_000.0,
        max_us: (samples[iters - 1] as f64) / 1_000.0,
    }
}

fn check_op<T, F, V>(
    name: &str,
    warmup: usize,
    iters: usize,
    budget: OpBudget,
    engine_mean_us: Option<f64>,
    mut op: F,
    mut verify: V,
) -> Result<Stats, String>
where
    F: FnMut() -> T,
    V: FnMut(T) -> Result<(), String>,
{
    verify(op()).map_err(|e| format!("pre-check failed for '{name}': {e}"))?;
    let stats = measure(op, warmup, iters);
    match engine_mean_us {
        Some(eng_us) => {
            let delta_us = stats.mean_us - eng_us;
            println!(
                "  {name:<36} mean={:>8.2} us  p95={:>8.2} us  max={:>8.2} us  (gate <={:.0}/{:.0} us; engine={eng_us:>6.2} us, delta={delta_us:>+7.2} us)",
                stats.mean_us, stats.p95_us, stats.max_us, budget.max_mean_us, budget.max_p95_us
            );
        }
        None => {
            println!(
                "  {name:<36} mean={:>8.2} us  p95={:>8.2} us  max={:>8.2} us  (gate <={:.0}/{:.0} us)",
                stats.mean_us, stats.p95_us, stats.max_us, budget.max_mean_us, budget.max_p95_us
            );
        }
    }
    let _ = std::io::stdout().flush();
    if cfg!(not(debug_assertions))
        && (stats.mean_us > budget.max_mean_us || stats.p95_us > budget.max_p95_us)
    {
        return Err(format!(
            "latency budget exceeded for '{name}': mean={:.2} us (max {:.2}), p95={:.2} us (max {:.2})",
            stats.mean_us, budget.max_mean_us, stats.p95_us, budget.max_p95_us
        ));
    }
    Ok(stats)
}

struct CliArgs {
    wasm_path: Option<PathBuf>,
    require_wasm: bool,
    cli_path: Option<PathBuf>,
    require_cli: bool,
}

fn parse_args() -> Result<CliArgs, String> {
    let mut wasm_path = None;
    let mut require_wasm = false;
    let mut cli_path = None;
    let mut require_cli = false;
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
            "--cli" => {
                let p = args
                    .next()
                    .ok_or_else(|| "--cli requires a file path".to_owned())?;
                cli_path = Some(PathBuf::from(p));
            }
            "--require-cli" => require_cli = true,
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if wasm_path.is_none() {
        let default =
            manifest_dir.join("target/wasm32-unknown-unknown/release/wurda-wasm-probe.wasm");
        if default.is_file() {
            wasm_path = Some(default);
        } else if require_wasm {
            return Err(format!(
                "missing wasm artifact '{}'; run cargo build --manifest-path benches/wasm-probe/Cargo.toml --target-dir target --locked --release --target wasm32-unknown-unknown",
                default.display()
            ));
        }
    }
    if cli_path.is_none() {
        let bin_name = format!("wurda{}", env::consts::EXE_SUFFIX);
        let default = manifest_dir.join("target/release").join(bin_name);
        if default.is_file() {
            cli_path = Some(default);
        } else if require_cli {
            return Err(format!(
                "missing release CLI binary '{}'; run cargo build --locked --release --features cli --bin wurda",
                default.display()
            ));
        }
    }
    Ok(CliArgs {
        wasm_path,
        require_wasm,
        cli_path,
        require_cli,
    })
}

fn run() -> Result<(), String> {
    let args = parse_args()?;
    println!("Wurda budget verification");
    println!(
        "Build mode: {}",
        if cfg!(debug_assertions) {
            "debug (thresholds advisory)"
        } else {
            "release (thresholds enforced)"
        }
    );

    if let Some(wasm) = &args.wasm_path {
        let raw_len = fs::metadata(wasm)
            .map_err(|e| format!("stat wasm '{}': {e}", wasm.display()))?
            .len() as usize;
        let gz_len = gzip9_file_size(wasm)?;
        println!(
            "[1/4] Wasm32 linked size ({}): raw={} B, gzip -9={} B (budget < {} B / 585 KB)",
            wasm.display(),
            raw_len,
            gz_len,
            MAX_WASM_GZIP_BYTES
        );
        if gz_len >= MAX_WASM_GZIP_BYTES {
            return Err(format!(
                "wasm32 gzipped size {gz_len} B exceeds budget {MAX_WASM_GZIP_BYTES} B (585 KB)"
            ));
        }
    } else if args.require_wasm {
        return Err("wasm artifact required".to_owned());
    } else {
        println!("[1/4] Wasm32 linked size: skipped (pass --wasm <PATH>)");
    }

    let tmp = TempDir::new("budget-bench")?;
    let wpk_path = build_fixture_pack_file(tmp.path())?;
    let wpk_bytes = fs::read(&wpk_path).map_err(|e| format!("read fixture wpk: {e}"))?;
    let wpk_len = wpk_bytes.len();
    println!(
        "[2/4] Fixture pack size (29 entries, 644 forms): {} B (CI regression cap <= {} B / 8 MiB)",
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
        let size = meta.len();
        println!(
            "      Full PGmc pack ({full_path}): {} B ({:.2} MB) vs {} B (5 MB) target",
            size,
            (size as f64) / 1_000_000.0,
            FULL_PACK_TARGET_BYTES
        );
        if size > FULL_PACK_TARGET_BYTES {
            return Err(format!(
                "full PGmc pack '{full_path}' is {size} B ({:.2} MB), exceeding the {FULL_PACK_TARGET_BYTES} B (5 MB) target",
                (size as f64) / 1_000_000.0
            ));
        }
    }

    let wpk_arc: Arc<[u8]> = Arc::from(wpk_bytes);
    let alpha = Alphabet::builtin();
    let morph = Morphology::builtin();
    let core = Core::open_builtin(vec![Arc::clone(&wpk_arc)], true)
        .map_err(|e| format!("Core::open_builtin failed: {e}"))?;
    let pack = Pack::open(Arc::clone(&wpk_arc)).map_err(|e| format!("Pack::open failed: {e}"))?;

    println!("[3/4] Startup, pack open, and fixture-pack per-operation latencies");
    check_op(
        "Pack::open (fixture)",
        5,
        30,
        OpBudget::new(5_000.0, 10_000.0),
        None,
        || Pack::open(Arc::clone(&wpk_arc)),
        |res| res.map(|_| ()).map_err(|e| e.to_string()),
    )?;
    check_op(
        "Core::open_builtin(verify=true)",
        5,
        30,
        OpBudget::new(15_000.0, 25_000.0),
        None,
        || Core::open_builtin(vec![Arc::clone(&wpk_arc)], true),
        |res| res.map(|_| ()).map_err(|e| e.to_string()),
    )?;
    check_op(
        "Core::open_builtin(verify=false)",
        5,
        30,
        OpBudget::new(6_000.0, 10_000.0),
        None,
        || Core::open_builtin(vec![Arc::clone(&wpk_arc)], false),
        |res| res.map(|_| ()).map_err(|e| e.to_string()),
    )?;

    if let Some(cli) = &args.cli_path {
        check_op(
            "CLI wurda --version",
            CLI_WARMUP_ITERS,
            CLI_TIMED_ITERS,
            OpBudget::new(100_000.0, 100_000.0),
            None,
            || Command::new(cli).arg("--version").output(),
            |res| {
                let out = res.map_err(|e| e.to_string())?;
                if !out.status.success() {
                    return Err(format!("exit {:?}", out.status.code()));
                }
                let s = String::from_utf8_lossy(&out.stdout);
                if !s.contains("wurda") {
                    return Err(format!("unexpected stdout '{s}'"));
                }
                Ok(())
            },
        )?;
        check_op(
            "CLI wurda --pack fixture info",
            CLI_WARMUP_ITERS,
            CLI_TIMED_ITERS,
            OpBudget::new(100_000.0, 100_000.0),
            None,
            || {
                Command::new(cli)
                    .arg("--pack")
                    .arg(&wpk_path)
                    .arg("info")
                    .output()
            },
            |res| {
                let out = res.map_err(|e| e.to_string())?;
                if !out.status.success() {
                    return Err(format!("exit {:?}", out.status.code()));
                }
                let s = String::from_utf8_lossy(&out.stdout);
                if !s.contains("2026.10.01-1") {
                    return Err(format!("unexpected stdout '{s}'"));
                }
                Ok(())
            },
        )?;
    } else if args.require_cli {
        return Err("release CLI binary required".to_owned());
    } else {
        println!("  CLI startup benchmark skipped (pass --cli <PATH>)");
    }

    let eng_paradigm = measure(|| pack.forms("gem-pro/swerda-1"), WARMUP_ITERS, TIMED_ITERS);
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
    let eng_write_untraced = measure(
        || {
            alpha.write(&AlphaWriteRequest {
                text: "hundaz",
                pairing: "gem-pro.elder-futhark",
                separator: None,
                direction: None,
                max_alternatives: 0,
                trace: false,
            })
        },
        WARMUP_ITERS,
        TIMED_ITERS,
    );
    let eng_write_traced = measure(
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
    let eng_read_8 = measure(
        || {
            alpha.read(
                &AlphaReadRequest {
                    runes: "ᚠᛟᚱᛁᛃᚨᚾᚨ",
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
        attested_only: false,
    };
    let req_search_head = SearchRequest {
        query: "swerda".into(),
        language: Some("gem-pro".into()),
        mode: SearchMode::Auto,
        limit: 20,
        typos: false,
        attested_only: false,
    };
    let req_search_typo = SearchRequest {
        query: "swerdx".into(),
        language: Some("gem-pro".into()),
        mode: SearchMode::Auto,
        limit: 20,
        typos: true,
        attested_only: false,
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
    let req_write_untraced = WriteRequest {
        text_or_id: "hundaz".into(),
        slot: None,
        pairing: Some("gem-pro.elder-futhark".into()),
        separator: None,
        direction: None,
        max_alternatives: 0,
        trace: false,
        bindrunes: false,
    };
    let req_write_traced = WriteRequest {
        text_or_id: "hundaz".into(),
        slot: None,
        pairing: Some("gem-pro.elder-futhark".into()),
        separator: None,
        direction: None,
        max_alternatives: 4,
        trace: true,
        bindrunes: false,
    };
    let req_read_8 = ReadRequest {
        runes: "ᚠᛟᚱᛁᛃᚨᚾᚨ".into(),
        pairing: Some("gem-pro.elder-futhark".into()),
        max_candidates: 20,
    };

    check_op(
        "Core::paradigm (fixture)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(200.0, 300.0),
        Some(eng_paradigm.mean_us),
        || core.paradigm("gem-pro/swerda-1"),
        |res| {
            let p = res.map_err(|e| e.to_string())?;
            if p.rows.is_empty() {
                return Err("empty paradigm rows".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::analyse (pack)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(1_000.0, 1_500.0),
        Some(eng_by_form.mean_us),
        || core.analyse(&req_analyse_pack),
        |res| {
            let a = res.map_err(|e| e.to_string())?;
            if !a.analyses.iter().any(|h| h.lemma == "swerdą") {
                return Err("expected swerdą analysis".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::analyse (morphology)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(1_000.0, 1_500.0),
        Some(eng_morph_analyse.mean_us),
        || core.analyse(&req_analyse_morph),
        |res| {
            let a = res.map_err(|e| e.to_string())?;
            if a.analyses.is_empty() {
                return Err("expected non-empty morphology analyses for wulfōz".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::write (untraced, 50us spec)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(150.0, 250.0),
        Some(eng_write_untraced.mean_us),
        || core.write(&req_write_untraced),
        |res| {
            let w = res.map_err(|e| e.to_string())?;
            if w.text != "ᚺᚢᛞᚨᛉ" {
                return Err(format!("unexpected runes '{}'", w.text));
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::write (traced, 4 alts)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(300.0, 500.0),
        Some(eng_write_traced.mean_us),
        || core.write(&req_write_traced),
        |res| {
            let w = res.map_err(|e| e.to_string())?;
            if w.text != "ᚺᚢᛞᚨᛉ" || w.trace.is_empty() {
                return Err("expected traced write output".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::read (8 runes + lexicon)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(4_000.0, 6_000.0),
        Some(eng_read_8.mean_us),
        || core.read(&req_read_8),
        |res| {
            let r = res.map_err(|e| e.to_string())?;
            let found = r
                .words
                .first()
                .is_some_and(|w| w.candidates.iter().any(|c| c.text == "fōrijaną"));
            if !found {
                return Err("expected fōrijaną candidate for ᚠᛟᚱᛁᛃᚨᚾᚨ".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::search (fixture gloss)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(500.0, 1_000.0),
        None,
        || core.search(&req_search_gloss),
        |res| {
            let s = res.map_err(|e| e.to_string())?;
            if s.hits.is_empty() {
                return Err("empty search hits".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::search (fixture headword)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(500.0, 1_000.0),
        None,
        || core.search(&req_search_head),
        |res| {
            let s = res.map_err(|e| e.to_string())?;
            if s.hits.is_empty() {
                return Err("empty headword search hits".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::search (fixture typo)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(500.0, 1_000.0),
        None,
        || core.search(&req_search_typo),
        |res| {
            let s = res.map_err(|e| e.to_string())?;
            if s.hits.is_empty() {
                return Err("empty typo search hits".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::entry (fixture id)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(500.0, 1_000.0),
        None,
        || core.entry(&req_entry_id),
        |res| match res.map_err(|e| e.to_string())? {
            EntryResponse::Found(d) if d.id == "gem-pro/swerda-1" => Ok(()),
            _ => Err("expected Found(gem-pro/swerda-1)".into()),
        },
    )?;
    check_op(
        "Core::entry (fixture lemma)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(500.0, 1_000.0),
        None,
        || core.entry(&req_entry_lemma),
        |res| match res.map_err(|e| e.to_string())? {
            EntryResponse::Found(d) if d.lemma == "hildiz" => Ok(()),
            _ => Err("expected Found(hildiz)".into()),
        },
    )?;

    let scale_bytes = build_synthetic_scale_pack(SCALE_ENTRIES)?;
    let scale_len = scale_bytes.len();
    let scale_arc: Arc<[u8]> = Arc::from(scale_bytes);
    let scale_core = Core::open_builtin(vec![Arc::clone(&scale_arc)], true)
        .map_err(|e| format!("open synthetic scale pack: {e}"))?;
    let scale_pack = Pack::open(scale_arc).map_err(|e| format!("open scale Pack: {e}"))?;

    println!(
        "[4/4] Synthetic scale pack ({SCALE_ENTRIES} entries, {} forms, {scale_len} B) search/entry (< 10 ms gate)",
        SCALE_ENTRIES * 4
    );

    let eng_scale_gloss = measure(
        || {
            scale_pack.search(&SearchQuery {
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
    let eng_scale_head = measure(
        || {
            scale_pack.search(&SearchQuery {
                text: "kalbaaab",
                language: Some("gem-pro"),
                mode: LexSearchMode::Auto,
                limit: 20,
                typos: false,
            })
        },
        WARMUP_ITERS,
        TIMED_ITERS,
    );
    let eng_scale_typo = measure(
        || {
            scale_pack.search(&SearchQuery {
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

    let req_scale_head = SearchRequest {
        query: "kalbaaab".into(),
        language: Some("gem-pro".into()),
        mode: SearchMode::Auto,
        limit: 20,
        typos: false,
        attested_only: false,
    };
    let req_scale_entry_lemma = EntryRequest {
        id_or_lemma: "kalbaaabą".into(),
        language: Some("gem-pro".into()),
        with_runes: true,
    };

    check_op(
        "Core::search (scale gloss)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(10_000.0, 10_000.0),
        Some(eng_scale_gloss.mean_us),
        || scale_core.search(&req_search_gloss),
        |res| {
            let s = res.map_err(|e| e.to_string())?;
            if s.hits.is_empty() {
                return Err("empty scale gloss hits".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::search (scale headword)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(10_000.0, 10_000.0),
        Some(eng_scale_head.mean_us),
        || scale_core.search(&req_scale_head),
        |res| {
            let s = res.map_err(|e| e.to_string())?;
            if s.hits.is_empty() {
                return Err("empty scale headword hits".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::search (scale typo)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(10_000.0, 10_000.0),
        Some(eng_scale_typo.mean_us),
        || scale_core.search(&req_search_typo),
        |res| {
            let s = res.map_err(|e| e.to_string())?;
            if s.hits.is_empty() {
                return Err("empty scale typo hits".into());
            }
            Ok(())
        },
    )?;
    check_op(
        "Core::entry (scale id)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(10_000.0, 10_000.0),
        None,
        || scale_core.entry(&req_entry_id),
        |res| match res.map_err(|e| e.to_string())? {
            EntryResponse::Found(d) if d.id == "gem-pro/swerda-1" => Ok(()),
            _ => Err("expected Found(gem-pro/swerda-1)".into()),
        },
    )?;
    check_op(
        "Core::entry (scale lemma)",
        WARMUP_ITERS,
        TIMED_ITERS,
        OpBudget::new(10_000.0, 10_000.0),
        None,
        || scale_core.entry(&req_scale_entry_lemma),
        |res| match res.map_err(|e| e.to_string())? {
            EntryResponse::Found(d) if d.id == "gem-pro/kalbaaab-1" => Ok(()),
            _ => Err("expected Found(gem-pro/kalbaaab-1)".into()),
        },
    )?;

    let _ = Core::open(CoreConfig::new(vec![wpk_arc])).map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("budget check failed: {err}");
        std::process::exit(1);
    }
}
