//! Conformance vector generation and verification: `vectors generate` and `vectors check`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wurda::{
    AnalyseRequest, Core, EntryRequest, ErrorCode, ReadRequest, SearchRequest, TranslitRequest,
    WriteRequest, WurdaError,
};
use wurda_morphology::{
    AnalyseRequest as MorphAnalyseRequest, GenerateRequest as MorphGenerateRequest, Morphology,
    tags,
};

use super::dict::resolve_forms_paradigm;
use super::loader::load_core;
use super::output::print_json_ok;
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
struct MorphGenArgs {
    language: String,
    lemma: String,
    class: String,
    #[serde(default)]
    gender: Option<tags::Gender>,
}

#[derive(Deserialize)]
struct MorphAnalyseArgs {
    language: String,
    form: String,
    #[serde(default)]
    max: u8,
}

#[derive(Deserialize)]
struct LangArg {
    language: String,
}

#[derive(Deserialize)]
struct CliFormsArgs {
    id_or_lemma: String,
    #[serde(default)]
    language: Option<String>,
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

fn run_generate(
    cli: &Cli,
    core: &Core,
    packless: &Core,
    morph: &Morphology,
    args: &VectorsGenerateArgs,
) -> Result<(), CliError> {
    let files = collect_json_files(&args.cases)?;
    fs::create_dir_all(&args.out).map_err(|err| {
        CliError::data(format!("failed creating '{}': {err}", args.out.display()))
    })?;

    let mut generated = Vec::with_capacity(files.len());
    let mut total_cases = 0usize;
    for path in files {
        let raw = fs::read_to_string(&path)
            .map_err(|err| CliError::data(format!("missing file '{}': {err}", path.display())))?;
        let cf: CasesFile = serde_json::from_str(&raw).map_err(|err| {
            CliError::with_id(
                5,
                ErrorCode::ValidationFailed,
                format!("invalid cases JSON '{}': {err}", path.display()),
                path.display().to_string(),
            )
        })?;
        if suite_requires_pack(&cf.suite) && core.info().packs.is_empty() {
            return Err(CliError::data(format!(
                "suite '{}' requires a lexicon pack; pass --pack FILE or --data DIR",
                cf.suite
            )));
        }
        let inputs = build_inputs(core, &cf.suite);
        let cases = cf
            .cases
            .into_iter()
            .map(|c| {
                let response = execute_case(core, packless, morph, &c.op, &c.request)?;
                Ok(VectorCase {
                    id: c.id,
                    op: c.op,
                    request: c.request,
                    response,
                })
            })
            .collect::<Result<Vec<_>, CliError>>()?;
        total_cases += cases.len();
        let doc = VectorFile {
            vector_format: 1,
            suite: cf.suite.clone(),
            wurda: wurda::version().to_owned(),
            inputs,
            cases,
        };
        let encoded = encode_pretty(&doc)?;
        let out_file = args.out.join(format!("{}.json", cf.suite));
        write_atomic_str(&out_file, &encoded)?;
        generated.push(out_file.display().to_string());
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
    let files = collect_json_files(&args.dir)?;
    let mut checked_files = Vec::with_capacity(files.len());
    let mut total_cases = 0usize;
    for path in files {
        let expected_text = fs::read_to_string(&path)
            .map_err(|err| CliError::data(format!("missing file '{}': {err}", path.display())))?;
        let expected: VectorFile = serde_json::from_str(&expected_text).map_err(|err| {
            CliError::with_id(
                5,
                ErrorCode::ValidationFailed,
                format!("invalid vector JSON '{}': {err}", path.display()),
                path.display().to_string(),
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

        let actual_inputs = build_inputs(core, &expected.suite);
        let mut actual_cases = Vec::with_capacity(expected.cases.len());
        for c in &expected.cases {
            let response = execute_case(core, packless, morph, &c.op, &c.request)?;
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
        checked_files.push(path.display().to_string());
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
        "write" => sdk_resp(core.write(&parse_req::<WriteRequest>(op, request)?)),
        "read" => sdk_resp(core.read(&parse_req::<ReadRequest>(op, request)?)),
        "transliterate" => {
            sdk_resp(core.transliterate(&parse_req::<TranslitRequest>(op, request)?))
        }
        "scripts" => sdk_resp(Ok(core.scripts())),
        "profiles" => sdk_resp(Ok(core.profiles())),
        "info" => sdk_resp(Ok(core.info())),
        "cli.search" => cli_env(
            "search",
            core.search(&parse_req::<SearchRequest>(op, request)?),
        ),
        "cli.entry" => cli_env(
            "entry",
            core.entry(&parse_req::<EntryRequest>(op, request)?),
        ),
        "cli.forms" => {
            let r: CliFormsArgs = parse_req(op, request)?;
            Ok(cli_env_from_cli_result(
                "forms",
                resolve_forms_paradigm(core, &r.id_or_lemma, r.language.as_deref()),
            ))
        }
        "cli.analyse" => cli_env(
            "analyse",
            core.analyse(&parse_req::<AnalyseRequest>(op, request)?),
        ),
        "cli.write" => cli_env(
            "write",
            core.write(&parse_req::<WriteRequest>(op, request)?),
        ),
        "cli.read" => cli_env("read", core.read(&parse_req::<ReadRequest>(op, request)?)),
        "cli.translit" => cli_env(
            "translit",
            core.transliterate(&parse_req::<TranslitRequest>(op, request)?),
        ),
        "cli.scripts" => cli_env("scripts", Ok(core.scripts())),
        "cli.profiles" => cli_env("profiles", Ok(core.profiles())),
        "cli.info" => cli_env("info", Ok(core.info())),
        "alphabet.write" => sdk_resp(packless.write(&parse_req::<WriteRequest>(op, request)?)),
        "alphabet.read" => sdk_resp(packless.read(&parse_req::<ReadRequest>(op, request)?)),
        "alphabet.transliterate" => {
            sdk_resp(packless.transliterate(&parse_req::<TranslitRequest>(op, request)?))
        }
        "morphology.generate" => {
            let r: MorphGenArgs = parse_req(op, request)?;
            Ok(
                match morph.generate(&MorphGenerateRequest {
                    language: &r.language,
                    lemma: &r.lemma,
                    class: &r.class,
                    gender: r.gender,
                    stems: None,
                    overrides: &[],
                }) {
                    Ok(p) => {
                        let rows: Vec<_> = p
                            .rows
                            .into_iter()
                            .map(|row| {
                                let forms: Vec<_> = row.forms.into_iter().map(|f| f.text).collect();
                                json!({ "slot": row.slot.to_string(), "forms": forms })
                            })
                            .collect();
                        json!({ "ok": true, "result": { "lemma": p.lemma, "class": p.class, "rows": rows } })
                    }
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
                Ok(classes) => {
                    let ids: Vec<_> = classes.iter().map(|c| &c.id).collect();
                    json!({ "ok": true, "result": { "classes": ids } })
                }
                Err(e) => sdk_err_json(WurdaError::from(e)),
            })
        }
        other => Err(CliError::with_id(
            5,
            ErrorCode::ValidationFailed,
            format!("unknown vector operation '{other}'"),
            other.to_owned(),
        )),
    }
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

fn cli_env<T: Serialize>(command: &str, res: Result<T, WurdaError>) -> Result<Value, CliError> {
    Ok(match res {
        Ok(v) => json!({
            "format": 1,
            "wurda": wurda::version(),
            "command": command,
            "ok": true,
            "result": v,
            "error": null,
        }),
        Err(err) => json!({
            "format": 1,
            "wurda": wurda::version(),
            "command": command,
            "ok": false,
            "result": null,
            "error": err,
        }),
    })
}

fn cli_env_from_cli_result<T: Serialize>(command: &str, res: Result<T, CliError>) -> Value {
    match res {
        Ok(v) => json!({
            "format": 1,
            "wurda": wurda::version(),
            "command": command,
            "ok": true,
            "result": v,
            "error": null,
        }),
        Err(CliError::Sdk { err, .. }) => json!({
            "format": 1,
            "wurda": wurda::version(),
            "command": command,
            "ok": false,
            "result": null,
            "error": err,
        }),
        Err(CliError::BrokenPipe) => Value::Null,
    }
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
