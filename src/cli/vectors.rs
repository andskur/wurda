//! Conformance vector generation and verification: `vectors generate` and `vectors check`.

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use clap::{Args, Subcommand};
use minisign::KeyPair;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wurda::{
    AlliterateRequest, AnalyseRequest, Core, EntryRequest, ErrorCode, NameRequest, ReadRequest,
    RhymeRequest, SearchRequest, TranslitRequest, WriteRequest, WurdaError,
};
use wurda_lexicon_builder::extract_gz_to_zst;
use wurda_morphology::{
    AnalyseRequest as MorphAnalyseRequest, FirstElement as MorphFirstElement,
    GenerateRequest as MorphGenerateRequest, Morphology, NameRequest as MorphNameRequest, Override,
    PartOfSpeech as MorphPos, PrincipalParts, SecondElement as MorphSecondElement,
    tags::{self, Slot},
};

use super::loader::load_core;
use super::output::{json_path, print_json_ok};
use super::{Cli, CliError, write_stdout_line};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Args)]
pub struct VectorsArgs {
    #[command(subcommand)]
    pub command: VectorsCommands,
}

#[derive(Debug, Subcommand)]
pub enum VectorsCommands {
    /// Generate conformance vector JSON files from cases files.
    Generate(VectorsGenerateArgs),
    /// Check stored conformance vectors byte-for-byte against current output.
    Check(VectorsCheckArgs),
}

#[derive(Debug, Args)]
pub struct VectorsGenerateArgs {
    /// Cases JSON file or directory of cases JSON files.
    #[arg(value_name = "CASES")]
    pub cases: PathBuf,
    /// Output directory for generated vector files.
    #[arg(long, value_name = "DIR")]
    pub out: PathBuf,
}

#[derive(Debug, Args)]
pub struct VectorsCheckArgs {
    /// Directory containing stored vector JSON files (or a single vector JSON file).
    #[arg(value_name = "DIR")]
    pub dir: PathBuf,
    /// Cases file or directory to enforce exact suite and case coverage (defaults to <DIR>/cases).
    #[arg(long, value_name = "CASES")]
    pub cases: Option<PathBuf>,
}

#[derive(Deserialize)]
struct CasesFile {
    suite: String,
    cases: Vec<VectorCaseInput>,
}

#[derive(Deserialize)]
struct VectorCaseInput {
    id: String,
    op: String,
    request: Value,
}

#[derive(Serialize, Deserialize)]
struct VectorFile {
    vector_format: u8,
    suite: String,
    wurda: String,
    inputs: VectorInputs,
    cases: Vec<VectorCase>,
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
struct VectorInputs {
    alphabet_rules: String,
    morphology_tables: String,
    packs: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct VectorCase {
    id: String,
    op: String,
    request: Value,
    response: Value,
}

#[derive(Deserialize)]
struct EtymologyArgs {
    id: String,
    #[serde(default = "default_depth")]
    max_depth: u8,
}

#[derive(Deserialize)]
struct IdArg {
    id: String,
}

#[derive(Deserialize)]
enum MorphOverrideArg {
    Forms { slot: String, forms: Vec<String> },
    Add { slot: String, form: String },
    Defective { slot: String },
}

#[derive(Deserialize)]
struct MorphGenArgs {
    language: String,
    lemma: String,
    class: String,
    #[serde(default)]
    gender: Option<tags::Gender>,
    #[serde(default)]
    stems: Option<PrincipalParts>,
    #[serde(default)]
    overrides: Vec<MorphOverrideArg>,
}

#[derive(Deserialize)]
struct MorphAnalyseArgs {
    language: String,
    form: String,
    #[serde(default)]
    max: u8,
}

#[derive(Deserialize)]
struct MorphNameFirstArg {
    lemma: String,
    pos: MorphPos,
    #[serde(default)]
    class: Option<String>,
    #[serde(default)]
    attested_stem: Option<String>,
}

#[derive(Deserialize)]
struct MorphNameSecondArg {
    lemma: String,
    class: String,
    gender: tags::Gender,
    #[serde(default)]
    attested_female_lemma: Option<String>,
    #[serde(default)]
    attested_female_class: Option<String>,
}

#[derive(Deserialize)]
struct MorphNameArgs {
    language: String,
    first: MorphNameFirstArg,
    second: MorphNameSecondArg,
    #[serde(default)]
    female: bool,
}

#[derive(Deserialize)]
struct LangArg {
    language: String,
}

#[derive(Deserialize)]
struct CliRunArgs {
    argv: Vec<String>,
    #[serde(default)]
    stdin: Option<String>,
}

#[derive(Default, Clone, Copy)]
struct CliStageNeeds {
    pack: bool,
    fixture: bool,
    signed_vec: bool,
    mini_chk: bool,
}

impl CliStageNeeds {
    fn observe(&mut self, op: &str, request: &Value) {
        if op != "cli.run" {
            return;
        }
        let Some(arr) = request.get("argv").and_then(Value::as_array) else {
            return;
        };
        for item in arr {
            let Some(arg) = item.as_str() else { continue };
            if arg == "fixture.wpk" {
                self.pack = true;
            }
            if arg == "fixture" || arg.starts_with("fixture/") {
                self.fixture = true;
            }
            if arg.starts_with("signed_vec/") {
                self.signed_vec = true;
            }
            if arg == "mini_vecs_chk" || arg.starts_with("mini_vecs_chk/") {
                self.mini_chk = true;
            }
        }
    }
}

struct CliWorkdir {
    root: PathBuf,
}

impl CliWorkdir {
    fn prepare(
        cli: &Cli,
        core: &Core,
        packless: &Core,
        morph: &Morphology,
        base_path: &Path,
        needs: CliStageNeeds,
    ) -> Result<Self, CliError> {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("wurda-vec-work-{}-{seq}", std::process::id()));
        fs::create_dir_all(&root).map_err(data_err("creating staging dir"))?;

        if let Err(err) = Self::populate(&root, cli, core, packless, morph, base_path, needs) {
            let _ = fs::remove_dir_all(&root);
            return Err(err);
        }
        Ok(Self { root })
    }

    fn populate(
        root: &Path,
        cli: &Cli,
        core: &Core,
        packless: &Core,
        morph: &Morphology,
        base_path: &Path,
        needs: CliStageNeeds,
    ) -> Result<(), CliError> {
        if needs.pack {
            let wpk = find_cli_pack(cli)?.ok_or_else(|| {
                CliError::data(
                    "cli vector cases require a lexicon pack (--pack or --data) for 'fixture.wpk'",
                )
            })?;
            fs::copy(&wpk, root.join("fixture.wpk")).map_err(data_err("copying fixture pack"))?;
        }
        if needs.fixture {
            let fix_dir = find_fixture_dir(base_path).ok_or_else(|| {
                CliError::data(format!(
                    "missing tests/fixture directory required by cli vector cases near '{}'",
                    base_path.display()
                ))
            })?;
            stage_fixture_dir(root, &fix_dir)?;
        }
        if needs.signed_vec {
            let vec_dir = find_lexicon_vectors_dir(base_path).ok_or_else(|| {
                CliError::data(format!(
                    "missing wurda-lexicon/tests/vectors directory required by cli signed_vec cases near '{}'",
                    base_path.display()
                ))
            })?;
            let dst = root.join("signed_vec");
            fs::create_dir_all(&dst).map_err(data_err("mkdir signed_vec"))?;
            for name in [
                "minisign-test-data.txt",
                "minisign-test-data.txt.minisig",
                "minisign-test.pub",
            ] {
                fs::copy(vec_dir.join(name), dst.join(name))
                    .map_err(data_err("copying signed test vector"))?;
            }
        }

        fs::create_dir_all(root.join("out")).map_err(data_err("mkdir out"))?;
        fs::write(
            root.join("out/artifact.txt"),
            b"wurda conformance payload\n",
        )
        .map_err(data_err("writing artifact.txt"))?;
        fs::create_dir_all(root.join("keys")).map_err(data_err("mkdir keys"))?;
        let pk_file = File::create(root.join("keys/test.pub")).map_err(data_err("create pub"))?;
        let sk_file = File::create(root.join("keys/test.key")).map_err(data_err("create key"))?;
        KeyPair::generate_and_write_encrypted_keypair(
            pk_file,
            sk_file,
            Some("wurda-test-key-do-not-trust"),
            Some("pw".to_owned()),
        )
        .map_err(|e| CliError::signature(format!("keypair generation failed: {e}")))?;

        let mini_cases = r#"{
  "suite": "alphabet",
  "cases": [
    {
      "id": "alphabet.write/hundaz",
      "op": "alphabet.write",
      "request": {
        "text_or_id": "hundaz",
        "pairing": "gem-pro.elder-futhark",
        "separator": null,
        "direction": null,
        "max_alternatives": 4,
        "trace": false
      }
    }
  ]
}
"#;
        fs::write(root.join("mini_cases.json"), mini_cases)
            .map_err(data_err("writing mini_cases.json"))?;

        if needs.mini_chk {
            let chk_dir = root.join("mini_vecs_chk");
            fs::create_dir_all(chk_dir.join("cases")).map_err(data_err("mkdir mini_vecs_chk"))?;
            let mini_cases_path = chk_dir.join("cases/alphabet.json");
            fs::write(&mini_cases_path, mini_cases)
                .map_err(data_err("writing mini_vecs_chk cases"))?;
            let parsed: CasesFile = serde_json::from_str(mini_cases)
                .map_err(|e| CliError::data(format!("mini_cases parse: {e}")))?;
            let doc = build_vector_file(core, packless, morph, None, parsed)?;
            let encoded = encode_pretty(&doc)?;
            write_atomic_str(&chk_dir.join("alphabet.json"), &encoded)?;
        }
        Ok(())
    }
}

impl Drop for CliWorkdir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn stage_fixture_dir(root: &Path, fix_dir: &Path) -> Result<(), CliError> {
    let dst = root.join("fixture");
    fs::create_dir_all(dst.join("config")).map_err(data_err("mkdir fixture/config"))?;
    fs::create_dir_all(dst.join("ids")).map_err(data_err("mkdir fixture/ids"))?;
    let raw_jsonl =
        fs::read(fix_dir.join("gem-pro-subset.jsonl")).map_err(data_err("reading subset"))?;
    fs::write(dst.join("gem-pro-subset.jsonl"), &raw_jsonl).map_err(data_err("writing subset"))?;
    fs::copy(fix_dir.join("ids/gem-pro.tsv"), dst.join("ids/gem-pro.tsv"))
        .map_err(data_err("copying fixture ids"))?;

    let gz_path = dst.join("gem-pro-subset.jsonl.gz");
    write_deterministic_gzip(&gz_path, &raw_jsonl)?;
    let zst_path = dst.join("gem-pro-subset.jsonl.zst");
    let summary = extract_gz_to_zst(&gz_path, &zst_path, "gem-pro")
        .map_err(|e| CliError::data(format!("fixture extract failed: {e}")))?;

    let cfg = fs::read_to_string(fix_dir.join("config/build.toml"))
        .map_err(data_err("reading fixture build.toml"))?;
    let patched = cfg.replacen(
        &format!("extract_sha256 = \"{}\"", summary.extract.sha256_hex),
        &format!("extract_sha256 = \"{}\"", summary.compressed_sha256_hex),
        1,
    );
    fs::write(dst.join("config/build.toml"), patched).map_err(data_err("writing build.toml"))
}

const fn default_depth() -> u8 {
    3
}

pub fn run_vectors(cli: &Cli, args: &VectorsArgs) -> Result<(), CliError> {
    let core = load_core(cli)?;
    let packless = Core::open_builtin(Vec::new(), true).map_err(CliError::from_sdk)?;
    let morph = Morphology::builtin();
    match &args.command {
        VectorsCommands::Generate(gen_args) => run_generate(cli, &core, &packless, morph, gen_args),
        VectorsCommands::Check(chk_args) => run_check(cli, &core, &packless, morph, chk_args),
    }
}

fn build_vector_file(
    core: &Core,
    packless: &Core,
    morph: &Morphology,
    workdir: Option<&Path>,
    cf: CasesFile,
) -> Result<VectorFile, CliError> {
    let inputs = build_inputs(core, &cf.suite);
    let cases = cf
        .cases
        .into_iter()
        .map(|c| {
            let response = execute_case(core, packless, morph, workdir, &c.op, &c.request)?;
            Ok(VectorCase {
                id: c.id,
                op: c.op,
                request: c.request,
                response,
            })
        })
        .collect::<Result<Vec<_>, CliError>>()?;
    Ok(VectorFile {
        vector_format: 1,
        suite: cf.suite,
        wurda: wurda::version().to_owned(),
        inputs,
        cases,
    })
}

fn run_generate(
    cli: &Cli,
    core: &Core,
    packless: &Core,
    morph: &Morphology,
    args: &VectorsGenerateArgs,
) -> Result<(), CliError> {
    let files = collect_json_files(&args.cases)?;
    let mut parsed_suites = Vec::with_capacity(files.len());
    let mut needs = CliStageNeeds::default();
    let mut has_cli = false;

    for path in &files {
        let raw = fs::read_to_string(path)
            .map_err(|err| CliError::data(format!("missing file '{}': {err}", path.display())))?;
        let cf: CasesFile = serde_json::from_str(&raw).map_err(|err| {
            CliError::with_id(
                5,
                ErrorCode::ValidationFailed,
                format!("invalid cases JSON '{}': {err}", path.display()),
                json_path(path),
            )
        })?;
        if suite_requires_pack(&cf.suite) && core.info().packs.is_empty() {
            return Err(CliError::data(format!(
                "suite '{}' requires a lexicon pack; pass --pack FILE or --data DIR",
                cf.suite
            )));
        }
        for c in &cf.cases {
            if c.op == "cli.run" {
                has_cli = true;
                needs.observe(&c.op, &c.request);
            }
        }
        parsed_suites.push(cf);
    }

    let workdir = if has_cli {
        Some(CliWorkdir::prepare(
            cli,
            core,
            packless,
            morph,
            &args.cases,
            needs,
        )?)
    } else {
        None
    };

    fs::create_dir_all(&args.out).map_err(|err| {
        CliError::data(format!("failed creating '{}': {err}", args.out.display()))
    })?;

    let mut generated = Vec::with_capacity(parsed_suites.len());
    let mut total_cases = 0usize;
    for cf in parsed_suites {
        let doc = build_vector_file(
            core,
            packless,
            morph,
            workdir.as_ref().map(|w| w.root.as_path()),
            cf,
        )?;
        total_cases += doc.cases.len();
        let encoded = encode_pretty(&doc)?;
        let out_file = args.out.join(format!("{}.json", doc.suite));
        write_atomic_str(&out_file, &encoded)?;
        generated.push(json_path(&out_file));
    }

    if cli.json {
        return print_json_ok(
            "vectors generate",
            &json!({ "suites": generated.len(), "cases": total_cases, "files": generated }),
        );
    }
    write_stdout_line(&format!(
        "Generated {} vector suite(s), {} case(s) in {}",
        generated.len(),
        total_cases,
        args.out.display()
    ))
}

fn run_check(
    cli: &Cli,
    core: &Core,
    packless: &Core,
    morph: &Morphology,
    args: &VectorsCheckArgs,
) -> Result<(), CliError> {
    let resolved_cases = match &args.cases {
        Some(p) => p.clone(),
        None if args.dir.is_dir() && args.dir.join("cases").is_dir() => args.dir.join("cases"),
        None => {
            return Err(CliError::with_id(
                5,
                ErrorCode::ValidationFailed,
                format!(
                    "missing --cases <CASES> (and no cases/ subdirectory found in '{}')",
                    json_path(&args.dir)
                ),
                json_path(&args.dir),
            ));
        }
    };
    let expected_cases_by_suite = load_cases_index(&resolved_cases)?;
    let files = collect_json_files(&args.dir)?;

    let mut loaded_vectors = Vec::with_capacity(files.len());
    let mut needs = CliStageNeeds::default();
    let mut has_cli = false;
    for path in &files {
        let expected_text = fs::read_to_string(path)
            .map_err(|err| CliError::data(format!("missing file '{}': {err}", path.display())))?;
        let expected: VectorFile = serde_json::from_str(&expected_text).map_err(|err| {
            CliError::with_id(
                5,
                ErrorCode::ValidationFailed,
                format!("invalid vector JSON '{}': {err}", path.display()),
                json_path(path),
            )
        })?;
        if expected.vector_format != 1 {
            return Err(CliError::with_id(
                5,
                ErrorCode::ValidationFailed,
                format!(
                    "unsupported vector_format {} in '{}'",
                    expected.vector_format,
                    path.display()
                ),
                expected.suite,
            ));
        }
        if !expected.inputs.packs.is_empty() && core.info().packs.is_empty() {
            return Err(CliError::data(format!(
                "suite '{}' requires a lexicon pack ({}); pass --pack FILE or --data DIR",
                expected.suite,
                expected.inputs.packs.join(", ")
            )));
        }
        verify_cases_alignment(&expected, &expected_cases_by_suite)?;
        for c in &expected.cases {
            if c.op == "cli.run" {
                has_cli = true;
                needs.observe(&c.op, &c.request);
            }
        }
        loaded_vectors.push((path.clone(), expected_text, expected));
    }

    let workdir = if has_cli {
        Some(CliWorkdir::prepare(
            cli, core, packless, morph, &args.dir, needs,
        )?)
    } else {
        None
    };

    let mut checked_files = Vec::with_capacity(loaded_vectors.len());
    let mut seen_suites = Vec::with_capacity(loaded_vectors.len());
    let mut total_cases = 0usize;
    for (path, expected_text, expected) in loaded_vectors {
        let actual_inputs = build_inputs(core, &expected.suite);
        let mut actual_cases = Vec::with_capacity(expected.cases.len());
        for c in &expected.cases {
            let response = execute_case(
                core,
                packless,
                morph,
                workdir.as_ref().map(|w| w.root.as_path()),
                &c.op,
                &c.request,
            )?;
            actual_cases.push(VectorCase {
                id: c.id.clone(),
                op: c.op.clone(),
                request: c.request.clone(),
                response,
            });
        }
        total_cases += actual_cases.len();
        let actual_doc = VectorFile {
            vector_format: 1,
            suite: expected.suite.clone(),
            wurda: wurda::version().to_owned(),
            inputs: actual_inputs,
            cases: actual_cases,
        };
        let actual_text = encode_pretty(&actual_doc)?;
        if actual_text != expected_text {
            return Err(report_drift(
                &path,
                &expected,
                &actual_doc,
                &expected_text,
                &actual_text,
            ));
        }
        seen_suites.push(expected.suite);
        checked_files.push(json_path(&path));
    }

    for suite in expected_cases_by_suite.keys() {
        if !seen_suites.contains(suite) {
            return Err(CliError::with_id(
                5,
                ErrorCode::ValidationFailed,
                format!("missing vector file for suite '{suite}' declared in cases"),
                suite.clone(),
            ));
        }
    }

    if cli.json {
        return print_json_ok(
            "vectors check",
            &json!({
                "suites": checked_files.len(),
                "cases": total_cases,
                "files": checked_files,
            }),
        );
    }
    write_stdout_line(&format!(
        "Checked {} vector suite(s), {} case(s): 0 diffs",
        checked_files.len(),
        total_cases
    ))
}

fn load_cases_index(path: &Path) -> Result<BTreeMap<String, CasesFile>, CliError> {
    let mut map = BTreeMap::new();
    for file in collect_json_files(path)? {
        let raw = fs::read_to_string(&file)
            .map_err(|err| CliError::data(format!("missing file '{}': {err}", file.display())))?;
        let cf: CasesFile = serde_json::from_str(&raw).map_err(|err| {
            CliError::with_id(
                5,
                ErrorCode::ValidationFailed,
                format!("invalid cases JSON '{}': {err}", file.display()),
                json_path(&file),
            )
        })?;
        map.insert(cf.suite.clone(), cf);
    }
    Ok(map)
}

fn verify_cases_alignment(
    vector: &VectorFile,
    by_suite: &BTreeMap<String, CasesFile>,
) -> Result<(), CliError> {
    let Some(expected) = by_suite.get(&vector.suite) else {
        return Err(CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            format!(
                "unexpected vector suite '{}' absent from cases",
                vector.suite
            ),
            vector.suite.clone(),
        ));
    };
    let lhs: Vec<(&str, &str, &Value)> = vector
        .cases
        .iter()
        .map(|c| (c.id.as_str(), c.op.as_str(), &c.request))
        .collect();
    let rhs: Vec<(&str, &str, &Value)> = expected
        .cases
        .iter()
        .map(|c| (c.id.as_str(), c.op.as_str(), &c.request))
        .collect();
    if lhs != rhs {
        return Err(CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            format!(
                "stored vector suite '{}' does not match cases definitions",
                vector.suite
            ),
            vector.suite.clone(),
        ));
    }
    Ok(())
}

fn report_drift(
    path: &Path,
    expected: &VectorFile,
    actual: &VectorFile,
    expected_text: &str,
    actual_text: &str,
) -> CliError {
    let first_case = expected
        .cases
        .iter()
        .zip(actual.cases.iter())
        .find(|(e, a)| e.response != a.response)
        .map(|(e, _)| e.id.clone());
    let detail_id = first_case.clone().unwrap_or_else(|| expected.suite.clone());
    let line_diff = expected_text
        .lines()
        .zip(actual_text.lines())
        .enumerate()
        .find(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| format!("line {}: expected '{a}', got '{b}'", i + 1))
        .unwrap_or_else(|| {
            format!(
                "length mismatch: expected {} bytes, got {} bytes",
                expected_text.len(),
                actual_text.len()
            )
        });
    let where_str = match first_case {
        Some(id) => format!("suite '{}' case '{id}'", expected.suite),
        None => format!("suite '{}'", expected.suite),
    };
    CliError::with_id(
        5,
        ErrorCode::ValidationFailed,
        format!(
            "conformance vector drift in {where_str} ({}): {line_diff}",
            path.display()
        ),
        detail_id,
    )
}

fn collect_json_files(path: &Path) -> Result<Vec<PathBuf>, CliError> {
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    if !path.is_dir() {
        return Err(CliError::data(format!(
            "missing file or directory '{}'",
            path.display()
        )));
    }
    let entries = fs::read_dir(path)
        .map_err(|err| CliError::data(format!("failed reading '{}': {err}", path.display())))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|err| CliError::data(format!("read_dir error: {err}")))?;
        let p = entry.path();
        if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("json") {
            files.push(p);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(CliError::data(format!(
            "no .json files found in '{}'",
            path.display()
        )));
    }
    Ok(files)
}

fn suite_requires_pack(suite: &str) -> bool {
    matches!(suite, "sdk" | "cli" | "lexicon")
}

fn build_inputs(core: &Core, suite: &str) -> VectorInputs {
    let info = core.info();
    let packs = if suite_requires_pack(suite) {
        info.packs
            .iter()
            .map(|p| format!("{} {}", p.languages.join(","), p.data_version))
            .collect()
    } else {
        Vec::new()
    };
    VectorInputs {
        alphabet_rules: info.alphabet_rule_pack_version,
        morphology_tables: info.morphology_table_pack_version,
        packs,
    }
}

fn execute_case(
    core: &Core,
    packless: &Core,
    morph: &Morphology,
    workdir: Option<&Path>,
    op: &str,
    request: &Value,
) -> Result<Value, CliError> {
    match op {
        "search" => sdk_resp(core.search(&parse_req::<SearchRequest>(op, request)?)),
        "entry" => sdk_resp(core.entry(&parse_req::<EntryRequest>(op, request)?)),
        "etymology" => {
            let r: EtymologyArgs = parse_req(op, request)?;
            sdk_resp(core.etymology(&r.id, r.max_depth))
        }
        "paradigm" => {
            let r: IdArg = parse_req(op, request)?;
            sdk_resp(core.paradigm(&r.id))
        }
        "analyse" => sdk_resp(core.analyse(&parse_req::<AnalyseRequest>(op, request)?)),
        "compare" => sdk_resp(core.compare(&parse_req::<wurda::CompareRequest>(op, request)?)),
        "alliterate" => sdk_resp(core.alliterate(&parse_req::<AlliterateRequest>(op, request)?)),
        "rhyme" => sdk_resp(core.rhyme(&parse_req::<RhymeRequest>(op, request)?)),
        "metre" => sdk_resp(core.metre(&parse_req::<wurda::MetreRequest>(op, request)?)),
        "metres" => sdk_resp(Ok(core.metres())),
        "write" => sdk_resp(core.write(&parse_req::<WriteRequest>(op, request)?)),
        "read" => sdk_resp(core.read(&parse_req::<ReadRequest>(op, request)?)),
        "transliterate" => {
            sdk_resp(core.transliterate(&parse_req::<TranslitRequest>(op, request)?))
        }
        "scripts" => sdk_resp(Ok(core.scripts())),
        "profiles" => sdk_resp(Ok(core.profiles())),
        "info" => sdk_resp(Ok(core.info())),
        "build_name" => sdk_resp(core.build_name(&parse_req::<NameRequest>(op, request)?)),
        "name_elements" => {
            #[derive(Default, Deserialize)]
            struct OptLang {
                #[serde(default)]
                language: Option<String>,
            }
            let r: OptLang = parse_req(op, request)?;
            sdk_resp(core.name_elements(r.language.as_deref()))
        }
        "cli.run" => {
            let r: CliRunArgs = parse_req(op, request)?;
            validate_cli_argv(&r.argv)?;
            let dir = workdir.ok_or_else(|| CliError::data("missing CLI staging directory"))?;
            run_cli_vector(dir, &r)
        }
        "alphabet.write" => sdk_resp(packless.write(&parse_req::<WriteRequest>(op, request)?)),
        "alphabet.read" => sdk_resp(packless.read(&parse_req::<ReadRequest>(op, request)?)),
        "alphabet.transliterate" => {
            sdk_resp(packless.transliterate(&parse_req::<TranslitRequest>(op, request)?))
        }
        "morphology.generate" => {
            let r: MorphGenArgs = parse_req(op, request)?;
            let overrides = parse_morph_overrides(op, r.overrides)?;
            Ok(
                match morph.generate(&MorphGenerateRequest {
                    language: &r.language,
                    lemma: &r.lemma,
                    class: &r.class,
                    gender: r.gender,
                    stems: r.stems.as_ref(),
                    overrides: &overrides,
                }) {
                    Ok(p) => json!({ "ok": true, "result": p }),
                    Err(e) => sdk_err_json(WurdaError::from(e)),
                },
            )
        }
        "morphology.analyse" => {
            let r: MorphAnalyseArgs = parse_req(op, request)?;
            Ok(
                match morph.analyse(&MorphAnalyseRequest {
                    language: &r.language,
                    form: &r.form,
                    max: r.max,
                }) {
                    Ok(hits) => {
                        let items: Vec<_> = hits
                            .into_iter()
                            .map(|h| {
                                json!({
                                    "lemma": h.lemma,
                                    "class": h.class,
                                    "slot": h.slot.to_string(),
                                    "score": h.score,
                                    "undone_rules": h.undone_rules,
                                })
                            })
                            .collect();
                        json!({ "ok": true, "result": { "analyses": items } })
                    }
                    Err(e) => sdk_err_json(WurdaError::from(e)),
                },
            )
        }
        "morphology.classes" => {
            let r: LangArg = parse_req(op, request)?;
            Ok(match morph.classes(&r.language) {
                Ok(classes) => json!({ "ok": true, "result": { "classes": classes } }),
                Err(e) => sdk_err_json(WurdaError::from(e)),
            })
        }
        "morphology.compound_name" => {
            let r: MorphNameArgs = parse_req(op, request)?;
            Ok(
                match morph.compound_name(&MorphNameRequest {
                    language: &r.language,
                    first: MorphFirstElement {
                        lemma: &r.first.lemma,
                        pos: r.first.pos,
                        class: r.first.class.as_deref(),
                        attested_stem: r.first.attested_stem.as_deref(),
                    },
                    second: MorphSecondElement {
                        lemma: &r.second.lemma,
                        class: &r.second.class,
                        gender: r.second.gender,
                        attested_female_lemma: r.second.attested_female_lemma.as_deref(),
                        attested_female_class: r.second.attested_female_class.as_deref(),
                    },
                    female: r.female,
                }) {
                    Ok(res) => json!({ "ok": true, "result": res }),
                    Err(e) => sdk_err_json(WurdaError::from(e)),
                },
            )
        }
        other => Err(CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            format!("unknown vector operation '{other}'"),
            other.to_owned(),
        )),
    }
}

fn reject_unsafe_arg_value(val: &str, full_arg: &str) -> Result<(), CliError> {
    let bytes = val.as_bytes();
    let has_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if val.starts_with('/')
        || val.starts_with('\\')
        || has_drive
        || val.split(['/', '\\']).any(|seg| seg == "..")
    {
        return Err(CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            format!("unsafe path argument '{full_arg}' in cli.run vector"),
            full_arg.to_owned(),
        ));
    }
    Ok(())
}

fn validate_cli_argv(argv: &[String]) -> Result<(), CliError> {
    if argv.is_empty() {
        return Err(CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            "empty argv in cli.run vector",
            "cli.run",
        ));
    }
    for arg in argv {
        reject_unsafe_arg_value(arg, arg)?;
        if let Some((_, rhs)) = arg.split_once('=') {
            reject_unsafe_arg_value(rhs, arg)?;
        }
    }

    let mut idx = 0usize;
    while idx < argv.len() {
        let a = argv[idx].as_str();
        if matches!(a, "--json" | "-q" | "--quiet") {
            idx += 1;
            continue;
        }
        if matches!(a, "--data" | "--pack" | "--lang" | "--pairing" | "--color") {
            idx += 2;
            continue;
        }
        if a.starts_with("--data=")
            || a.starts_with("--pack=")
            || a.starts_with("--lang=")
            || a.starts_with("--pairing=")
            || a.starts_with("--color=")
        {
            idx += 1;
            continue;
        }
        if a.starts_with('-') {
            return Err(CliError::with_id(
                5,
                ErrorCode::ValidationFailed,
                format!("disallowed global flag '{a}' in cli.run vector"),
                a.to_owned(),
            ));
        }
        break;
    }

    let Some(cmd) = argv.get(idx).map(String::as_str) else {
        return Err(CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            "missing subcommand in cli.run vector",
            "cli.run",
        ));
    };
    let sub = argv.get(idx + 1).map(String::as_str);
    let allowed = match cmd {
        "search" | "entry" | "forms" | "analyse" | "name" | "compare" | "alliterate" | "rhyme"
        | "metre" | "write" | "read" | "translit" | "scripts" | "profiles" | "info"
        | "validate" | "diff" | "sign" | "verify" => true,
        "data" => matches!(sub, Some("extract" | "install")),
        "build" => matches!(sub, Some("lexicon")),
        "vectors" => matches!(sub, Some("generate" | "check")),
        _ => false,
    };
    if !allowed {
        return Err(CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            format!("disallowed command '{cmd}' in cli.run vector"),
            cmd.to_owned(),
        ));
    }
    Ok(())
}

fn run_cli_vector(workdir: &Path, args: &CliRunArgs) -> Result<Value, CliError> {
    let exe = env::current_exe().map_err(data_err("locating current wurda binary"))?;
    let mut cmd = Command::new(exe);
    cmd.args(&args.argv)
        .current_dir(workdir)
        .env_remove("WURDA_DATA")
        .env_remove("CI")
        .env("SOURCE_DATE_EPOCH", "1700000000")
        .stdin(if args.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(data_err("spawning CLI vector command"))?;
    if let Some(input) = &args.stdin
        && let Some(mut stdin) = child.stdin.take()
    {
        stdin
            .write_all(input.as_bytes())
            .map_err(data_err("writing CLI stdin"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(data_err("waiting for CLI vector command"))?;
    let exit_code = out.status.code().unwrap_or(-1);
    let envelope: Value = serde_json::from_slice(&out.stdout).map_err(|err| {
        CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            format!(
                "CLI vector {:?} emitted invalid JSON (exit {exit_code}): {err}; stderr: {}",
                args.argv,
                String::from_utf8_lossy(&out.stderr)
            ),
            args.argv.join(" "),
        )
    })?;
    Ok(json!({ "exit_code": exit_code, "envelope": envelope }))
}

fn parse_morph_overrides(op: &str, raw: Vec<MorphOverrideArg>) -> Result<Vec<Override>, CliError> {
    raw.into_iter()
        .map(|item| match item {
            MorphOverrideArg::Forms { slot, forms } => Ok(Override::Forms {
                slot: parse_slot(op, &slot)?,
                forms,
            }),
            MorphOverrideArg::Add { slot, form } => Ok(Override::Add {
                slot: parse_slot(op, &slot)?,
                form,
            }),
            MorphOverrideArg::Defective { slot } => Ok(Override::Defective {
                slot: parse_slot(op, &slot)?,
            }),
        })
        .collect()
}

fn parse_slot(op: &str, raw: &str) -> Result<Slot, CliError> {
    Slot::parse(raw).map_err(|err| {
        CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            format!("invalid slot '{raw}' in '{op}': {err}"),
            op.to_owned(),
        )
    })
}

fn parse_req<T: for<'de> Deserialize<'de>>(op: &str, request: &Value) -> Result<T, CliError> {
    serde_json::from_value(request.clone()).map_err(|err| {
        CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            format!("invalid request for vector op '{op}': {err}"),
            op.to_owned(),
        )
    })
}

fn sdk_resp<T: Serialize>(res: Result<T, WurdaError>) -> Result<Value, CliError> {
    Ok(match res {
        Ok(v) => json!({ "ok": true, "result": v }),
        Err(err) => sdk_err_json(err),
    })
}

fn sdk_err_json(err: WurdaError) -> Value {
    json!({ "ok": false, "error": err })
}

fn find_cli_pack(cli: &Cli) -> Result<Option<PathBuf>, CliError> {
    if let Some(p) = cli.pack.first() {
        return Ok(Some(p.clone()));
    }
    if let Some(dir) = &cli.data
        && dir.is_dir()
    {
        for entry in fs::read_dir(dir).map_err(data_err("reading --data"))? {
            let p = entry.map_err(data_err("reading --data entry"))?.path();
            if p.extension().and_then(|e| e.to_str()) == Some("wpk") {
                return Ok(Some(p));
            }
        }
    }
    Ok(None)
}

fn find_fixture_dir(base_path: &Path) -> Option<PathBuf> {
    let abs = if base_path.is_absolute() {
        base_path.to_path_buf()
    } else {
        env::current_dir().ok()?.join(base_path)
    };
    for anc in abs.ancestors() {
        let candidate = anc.join("fixture");
        if candidate.join("gem-pro-subset.jsonl").is_file() {
            return Some(candidate);
        }
        let nested = anc.join("tests/fixture");
        if nested.join("gem-pro-subset.jsonl").is_file() {
            return Some(nested);
        }
    }
    None
}

fn find_lexicon_vectors_dir(base_path: &Path) -> Option<PathBuf> {
    let abs = if base_path.is_absolute() {
        base_path.to_path_buf()
    } else {
        env::current_dir().ok()?.join(base_path)
    };
    for anc in abs.ancestors() {
        for rel in ["tests/fixture/minisign", "wurda-lexicon/tests/vectors"] {
            let candidate = anc.join(rel);
            if candidate.join("minisign-test-data.txt").is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn write_deterministic_gzip(path: &Path, data: &[u8]) -> Result<(), CliError> {
    let mut out = vec![0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0x00, 0xff];
    let chunks: Vec<&[u8]> = if data.is_empty() {
        vec![&[]]
    } else {
        data.chunks(u16::MAX as usize).collect()
    };
    for (idx, chunk) in chunks.iter().enumerate() {
        out.push(u8::from(idx + 1 == chunks.len()));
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
    fs::write(path, out).map_err(data_err("writing gzip"))
}

fn data_err(ctx: &'static str) -> impl FnOnce(std::io::Error) -> CliError {
    move |err| CliError::data(format!("{ctx}: {err}"))
}

fn encode_pretty<T: Serialize>(doc: &T) -> Result<String, CliError> {
    let mut s = serde_json::to_string_pretty(doc)
        .map_err(|err| CliError::data(format!("JSON serialization failed: {err}")))?;
    s.push('\n');
    Ok(s)
}

fn write_atomic_str(dest: &Path, content: &str) -> Result<(), CliError> {
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("vectors.json");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dest.with_file_name(format!(".{name}.tmp.{}.{seq}", std::process::id()));
    let res = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| {
            f.write_all(content.as_bytes())?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, dest));
    res.map_err(|err| {
        let _ = fs::remove_file(&tmp);
        CliError::data(format!("failed writing '{}': {err}", dest.display()))
    })
}

#[cfg(test)]
mod tests {
    use super::validate_cli_argv;

    #[test]
    fn validate_cli_argv_rejects_unsafe_paths_and_unknown_commands() {
        let s = |xs: &[&str]| xs.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>();
        assert!(validate_cli_argv(&s(&["--json", "search", "sword"])).is_ok());
        assert!(validate_cli_argv(&s(&["--json", "data", "install", "fixture.wpk"])).is_ok());
        assert!(validate_cli_argv(&s(&[])).is_err());
        assert!(validate_cli_argv(&s(&["--json", "entry", "/etc/passwd"])).is_err());
        assert!(
            validate_cli_argv(&s(&["--json", "sign", "a", "--key", r"C:\secret.key"])).is_err()
        );
        assert!(validate_cli_argv(&s(&["--json", "entry", "../secret"])).is_err());
        assert!(validate_cli_argv(&s(&["--json", "sign", "a", "--key=/etc/key"])).is_err());
        assert!(validate_cli_argv(&s(&["--json", "--bogus", "scripts"])).is_err());
        assert!(validate_cli_argv(&s(&["--json", "shell"])).is_err());
        assert!(validate_cli_argv(&s(&["--json", "data", "delete"])).is_err());
    }
}
