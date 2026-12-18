//! Alvo de integração da CLI. Apenas o teste marcado como ignorado executa TeX.
mod audit;

use audit::{Expected, compare};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use tex2docx_ooxml_emitter::validator::validate_docx;
use tex2docx_tex_runner::{RunnerConfig, find_lualatex, run_tex_ground_truth};
use zip::ZipArchive;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn copy_sources(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_sources(&path, &target)?;
        } else if entry.file_type()?.is_file()
            && matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("tex" | "bib")
            )
        {
            fs::copy(path, target)?;
        }
    }
    Ok(())
}

fn run(command: &mut Command) -> Result<()> {
    let output = command.output()?;
    if !output.status.success() {
        return Err(format!(
            "{} falhou ({}): {} {}",
            command.get_program().to_string_lossy(),
            output.status,
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        )
        .into());
    }
    Ok(())
}

fn prepare_figures(dir: &Path, cache: &Path) -> Result<()> {
    let figures = dir.join("figuras");
    if !figures.is_dir() {
        return Ok(());
    }
    for file in fs::read_dir(&figures)? {
        let file = file?;
        if file.path().extension().is_some_and(|e| e == "tex") {
            run(Command::new(find_lualatex(None).ok_or("LuaLaTeX ausente")?)
                .current_dir(&figures)
                .env("TEXMFVAR", cache)
                .env("TEXMFCACHE", cache)
                .env("openout_any", "p")
                .args([
                    "--no-shell-escape",
                    "-halt-on-error",
                    "-interaction=nonstopmode",
                ])
                .arg(Path::new(".").join(file.file_name())))?;
        }
    }
    Ok(())
}

fn rate(matched: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        matched as f64 / total as f64
    }
}

fn audit_case(src: &Path, dir: &Path, expected: &Expected, row: &mut Value) -> Result<()> {
    copy_sources(src, dir)?;
    let main = dir.join("main.tex");
    let config = RunnerConfig::default();
    fs::create_dir_all(&config.cache_dir)?;
    prepare_figures(dir, &config.cache_dir)?;
    // O .aux vem de uma execução do motor independente da CLI.
    let oracle = run_tex_ground_truth(&main, &config)?;
    fs::write(dir.join("official.aux"), &oracle.raw_aux)?;
    if oracle.raw_aux.contains(r"\bibdata{")
        && (oracle.raw_bbl.is_none() || oracle.citations.is_empty())
    {
        return Err("BibTeX não produziu bibliografia e citações".into());
    }
    let output = dir.join("result.docx");
    let report = dir.join("v2.json");
    let compiled = run(Command::new(env!("CARGO_BIN_EXE_tex2docx"))
        .current_dir(dir)
        .arg("compile")
        .arg(&main)
        .arg("-o")
        .arg(&output)
        .arg("--report")
        .arg(&report)
        .args(["--report-schema", "v2"]));
    // A CLI grava o v2 e o DOCX mesmo quando a validação OPC falha.
    row["compile_ok"] = json!(compiled.is_ok());
    if !report.is_file() || !output.is_file() {
        compiled?;
        return Err("DOCX ou relatório v2 ausente".into());
    }
    let v2: Value = serde_json::from_slice(&fs::read(report)?)?;
    if v2["schema_version"] != "v2" {
        return Err("schema v2 ausente".into());
    }
    let mut counts = json!({"info":0,"warning":0,"error":0});
    for diagnostic in v2["diagnostics"]
        .as_array()
        .ok_or("diagnósticos ausentes")?
    {
        let level = diagnostic["severity"]
            .as_str()
            .ok_or("severidade ausente")?;
        counts[level] = json!(counts[level].as_u64().ok_or("severidade desconhecida")? + 1);
    }
    row["diagnostics_by_severity"] = counts;
    row["timings_ms"] = v2["timings_ms"].clone();
    row["metrics"] = v2["metrics"].clone();
    let bytes = fs::read(output)?;
    let validation = validate_docx(&bytes);
    row["opc"] = json!({"valid":validation.is_ok(),"error":validation.as_ref().err()});
    validation?;
    let mut zip = ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")?.read_to_string(&mut xml)?;
    let mut audit = compare(&oracle.raw_aux, &xml, expected)?;
    if let Err(err) = compiled {
        audit.gaps.push(err.to_string());
    }
    if v2["opc"]["valid"] != true || v2["ok"] != true {
        audit.gaps.push("v2 indica falha OPC".into());
    }
    if row["diagnostics_by_severity"]["error"] != 0 {
        audit.gaps.push("diagnósticos de erro no v2".into());
    }
    if v2["metrics"]["labels"] != oracle.labels.len() {
        audit
            .gaps
            .push("contagem de rótulos divergente no v2".into());
    }
    for key in ["frontend", "emission", "validation"] {
        if !v2["timings_ms"][key].is_u64() {
            audit.gaps.push(format!("tempo ausente: {key}"));
        }
    }
    let figures = audit
        .labels
        .iter()
        .filter(|l| l["kind"] == "figure")
        .count();
    for ext in ["svg", "png"] {
        let count = zip
            .file_names()
            .filter_map(|n| n.ok())
            .filter(|n| n.starts_with("word/media/") && n.ends_with(&format!(".{ext}")))
            .count();
        if count < figures {
            audit
                .gaps
                .push(format!("mídia {ext}: {count} para {figures} figuras"));
        }
    }
    row["matched"] = json!(audit.matched);
    row["total"] = json!(audit.labels.len());
    row["labels"] = json!(audit.labels);
    row["gaps"] = json!(audit.gaps);
    Ok(())
}

#[test]
#[ignore = "executa o corpus completo com LuaLaTeX, BibTeX, Pandoc e gráficos"]
fn corpus_regression() -> Result<()> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus");
    let cases: BTreeMap<String, Expected> =
        serde_json::from_slice(&fs::read(corpus.join("expected.json"))?)?;
    let mut names: BTreeSet<String> = cases.keys().cloned().collect();
    for entry in fs::read_dir(&corpus)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            names.insert(
                entry
                    .file_name()
                    .into_string()
                    .map_err(|_| "nome inválido")?,
            );
        }
    }
    if names.is_empty() {
        return Err("corpus vazio".into());
    }
    let root = std::env::temp_dir().join(format!(
        "doctex-corpus-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir(&root)?;
    let mut rows = Vec::new();
    let mut matched = 0;
    let mut total = 0;
    let mut errors = 0;
    let mut valid = 0;
    let mut opc_errors = 0;
    let mut counts = BTreeMap::from([("info", 0u64), ("warning", 0), ("error", 0)]);
    let mut timings = BTreeMap::from([("frontend", 0u64), ("emission", 0), ("validation", 0)]);
    for name in names {
        let mut row = json!({"document":name,"matched":0,"total":cases.get(&name).map_or(0,Expected::len),"gaps":[],"opc":null});
        let outcome = if !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            || name.is_empty()
        {
            Err("nome de caso inválido".into())
        } else if let Some(expected) = cases.get(&name) {
            audit_case(&corpus.join(&name), &root.join(&name), expected, &mut row)
        } else {
            Err("documento sem entrada em expected.json".into())
        };
        if let Err(e) = outcome {
            row["gaps"] = json!([e.to_string()]);
        }
        let n = row["total"].as_u64().unwrap() as usize;
        let m = row["matched"].as_u64().unwrap() as usize;
        matched += m;
        total += n;
        row["aux_label_match_rate"] = json!(rate(m, n));
        for (key, sum) in &mut counts {
            *sum += row["diagnostics_by_severity"][*key].as_u64().unwrap_or(0);
        }
        for (key, sum) in &mut timings {
            *sum += row["timings_ms"][*key].as_u64().unwrap_or(0);
        }
        let opc = if row["opc"]["valid"] == true {
            valid += 1;
            "OK"
        } else if row["opc"].is_null() {
            "não avaliado"
        } else {
            opc_errors += 1;
            "falha"
        };
        println!(
            "{name}: {m}/{n} ({:.2}%) | OPC {opc} | diagnósticos {} | ms {}",
            rate(m, n) * 100.0,
            row["diagnostics_by_severity"],
            row["timings_ms"]
        );
        for gap in row["gaps"].as_array().unwrap() {
            errors += 1;
            eprintln!("  - {}", gap.as_str().unwrap());
        }
        rows.push(row);
    }
    let ok = errors == 0 && matched == total && total > 0 && valid == rows.len();
    let summary = json!({"schema_version":1,"ok":ok,"aux_label_match_rate":rate(matched,total),"matched":matched,"total":total,
        "opc_valid":valid,"opc_errors":opc_errors,"opc_not_checked":rows.len()-valid-opc_errors,
        "diagnostics_by_severity":counts,"timings_ms":timings,"gap_count":errors,"documents":rows});
    let path = std::env::var_os("DOCTEX_CORPUS_REPORT")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("audit.json"));
    fs::write(&path, serde_json::to_vec_pretty(&summary)?)?;
    println!(
        "aux_label_match_rate = {:.2}% ({matched}/{total}) | OPC {valid}/{} | lacunas {errors}\nJSON: {}",
        100.0 * rate(matched, total),
        rows.len(),
        path.display()
    );
    if !ok {
        return Err("regressão no corpus".into());
    }
    Ok(())
}
