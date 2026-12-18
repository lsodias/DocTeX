//! Execução isolada e segura do motor TeX (`LuaLaTeX`) com controle de timeout e cache.

use crate::aux_parser::{parse_aux, parse_bibcites};
use crate::bbl_parser::parse_bbl;
use crate::discovery::{find_lualatex, find_tex_binary};
use crate::layout_probe::{inject_layout_probe, parse_layout_from_log};
use crate::log_parser::parse_tex_log;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tex2docx_ir::{BibliographyEntry, Diagnostic, LabelEntry, LayoutMetadata};

static WORKDIR_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Configuração da execução do `LuaLaTeX`.
#[derive(Debug, Clone)]
pub struct RunnerConfig {
    /// Número de passagens do `LuaLaTeX` (padrão: 2, necessário para estabilizar `.aux`).
    pub passes: u8,
    /// Instala dependências ausentes apenas quando autorizado pelo chamador.
    pub install_missing_packages: bool,
    /// Timeout máximo por passagem (protege contra loops infinitos no TeX).
    pub timeout_per_pass: Duration,
    /// Diretório gravável persistente para `TEXMFVAR`/`TEXMFCACHE` (cache do `luaotfload`).
    pub cache_dir: PathBuf,
    /// Caminho explícito opcional para `lualatex`.
    pub lualatex_override: Option<PathBuf>,
}

impl Default for RunnerConfig {
    fn default() -> Self {
        Self {
            passes: 2,
            install_missing_packages: false,
            timeout_per_pass: Duration::from_secs(60),
            cache_dir: std::env::temp_dir().join("tex2docx-texmf-cache"),
            lualatex_override: None,
        }
    }
}

/// Resultado da passagem real pelo motor TeX.
#[derive(Debug, Clone)]
pub struct TexRunResult {
    pub labels: BTreeMap<String, LabelEntry>,
    /// Mapa determinístico `chave_bib -> rótulo_resolvido` (extraído de `\bibcite` no `.aux`).
    pub citations: BTreeMap<String, String>,
    pub bibliography: Vec<BibliographyEntry>,
    /// Metadados reais de página, margens, fonte e rótulos extraídos dos registradores do TeX.
    pub layout: Option<LayoutMetadata>,
    pub diagnostics: Vec<Diagnostic>,
    pub raw_aux: String,
    pub raw_bbl: Option<String>,
    pub raw_log: String,
    pub passes_executed: u8,
    pub bib_engine_used: Option<String>,
}

/// Erros operacionais do `TexRunner`.
#[derive(Debug)]
pub enum RunnerError {
    EngineNotFound,
    SourceNotFound(PathBuf),
    Io(io::Error),
    Timeout {
        pass: u8,
        timeout: Duration,
    },
    CompilationFailed {
        pass: u8,
        exit_code: Option<i32>,
        diagnostics: Vec<Diagnostic>,
        log_excerpt: String,
        missing_files: Vec<String>,
    },
}

impl fmt::Display for RunnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EngineNotFound => write!(
                f,
                "motor LuaLaTeX não encontrado. Confira tex2docx doctor ou execute scripts/setup_tinytex.py"
            ),
            Self::SourceNotFound(p) => {
                write!(f, "arquivo-fonte LaTeX não encontrado: {}", p.display())
            }
            Self::Io(e) => write!(f, "erro de E/S no tex-runner: {e}"),
            Self::Timeout { pass, timeout } => write!(
                f,
                "timeout na passagem {pass} do LuaLaTeX após {:.2}s (possível loop infinito no TeX)",
                timeout.as_secs_f64()
            ),
            Self::CompilationFailed {
                pass,
                exit_code,
                log_excerpt,
                ..
            } => write!(
                f,
                "LuaLaTeX falhou na passagem {pass} (exit_code={exit_code:?}): {log_excerpt}"
            ),
        }
    }
}

impl std::error::Error for RunnerError {}

impl From<io::Error> for RunnerError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

/// Guarda RAII que remove o diretório temporário de build ao sair do escopo.
struct TempBuildDir {
    path: PathBuf,
}

impl TempBuildDir {
    fn create() -> io::Result<Self> {
        let pid = std::process::id();
        let seq = WORKDIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = std::env::temp_dir().join(format!("tex2docx-build-{pid}-{seq}-{nanos}"));
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }
}

impl Drop for TempBuildDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Compila um arquivo `.tex` em diretório temporário isolado e extrai `.aux`, `.bbl` e `.log`.
pub fn run_tex_ground_truth(
    tex_file: &Path,
    config: &RunnerConfig,
) -> Result<TexRunResult, RunnerError> {
    if !tex_file.is_file() {
        return Err(RunnerError::SourceNotFound(tex_file.to_path_buf()));
    }
    let engine =
        find_lualatex(config.lualatex_override.as_deref()).ok_or(RunnerError::EngineNotFound)?;

    let mut recovery = crate::tinytex::Recovery::default();
    loop {
        let mut result = run_attempt(tex_file, config, &engine);
        if let Err(RunnerError::CompilationFailed {
            missing_files,
            log_excerpt,
            ..
        }) = &mut result
            && let Some(file) = missing_files.first()
        {
            if !config.install_missing_packages {
                log_excerpt.push_str(" | Instale a dependência ou use --install-missing-packages com um projeto confiável.");
            } else {
                match recovery.install(&engine, file) {
                    Ok(()) => continue,
                    Err(e) => log_excerpt.push_str(&format!(" | {file}: {e}")),
                }
            }
        }
        return result;
    }
}

// Cada nova tentativa começa com cópia limpa, sem .aux ou .log da falha anterior.
fn run_attempt(
    tex_file: &Path,
    config: &RunnerConfig,
    engine: &Path,
) -> Result<TexRunResult, RunnerError> {
    fs::create_dir_all(&config.cache_dir)?;
    let build_dir = TempBuildDir::create()?;

    let source_dir = tex_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let main_file_name = tex_file
        .file_name()
        .ok_or_else(|| RunnerError::SourceNotFound(tex_file.to_path_buf()))?
        .to_os_string();
    let main_stem = tex_file
        .file_stem()
        .ok_or_else(|| RunnerError::SourceNotFound(tex_file.to_path_buf()))?
        .to_string_lossy()
        .to_string();

    copy_project_inputs(source_dir, &build_dir.path)?;

    // Injeta a sonda de layout apenas na cópia temporária (nunca modifica o .tex original!)
    let temp_main_tex = build_dir.path.join(&main_file_name);
    if let Ok(orig_tex) = fs::read_to_string(&temp_main_tex) {
        let probed = inject_layout_probe(&orig_tex);
        let _ = fs::write(&temp_main_tex, probed);
    }

    let aux_path = build_dir.path.join(format!("{main_stem}.aux"));
    let bcf_path = build_dir.path.join(format!("{main_stem}.bcf"));
    let bbl_path = build_dir.path.join(format!("{main_stem}.bbl"));
    let log_path = build_dir.path.join(format!("{main_stem}.log"));

    // Passagem 1 do LuaLaTeX
    run_single_pass(
        engine,
        &build_dir.path,
        &main_file_name,
        &main_stem,
        &config.cache_dir,
        1,
        config.timeout_per_pass,
    )?;
    let mut passes_executed: u8 = 1;

    // Detecta e executa Biber (BibLaTeX) ou BibTeX automaticamente quando há bibliografia
    let mut bib_engine_used = None;
    let first_aux = fs::read_to_string(&aux_path).unwrap_or_default();
    if bcf_path.is_file() {
        if let Some(biber_bin) = find_tex_binary("biber")
            && run_bib_tool(
                &biber_bin,
                &build_dir.path,
                &main_stem,
                config.timeout_per_pass,
            )
            .is_ok()
        {
            bib_engine_used = Some("biber".to_string());
        }
    } else if first_aux.contains("\\bibdata{")
        && let Some(bibtex_bin) = find_tex_binary("bibtex")
        && run_bib_tool(
            &bibtex_bin,
            &build_dir.path,
            &main_stem,
            config.timeout_per_pass,
        )
        .is_ok()
    {
        bib_engine_used = Some("bibtex".to_string());
    }

    // Se rodou BibTeX/Biber, precisamos de pelo menos 2 passagens adicionais para estabilizar \bibcite
    let target_passes = if bib_engine_used.is_some() {
        config.passes.max(3)
    } else {
        config.passes.max(1)
    };

    for pass in 2..=target_passes {
        run_single_pass(
            engine,
            &build_dir.path,
            &main_file_name,
            &main_stem,
            &config.cache_dir,
            pass,
            config.timeout_per_pass,
        )?;
        passes_executed = pass;
    }

    let raw_aux = fs::read_to_string(&aux_path).unwrap_or_default();
    let raw_bbl = fs::read_to_string(&bbl_path).ok();
    let raw_log = fs::read_to_string(&log_path).unwrap_or_default();

    let labels = parse_aux(&raw_aux);
    let mut citations = parse_bibcites(&raw_aux);
    let mut bibliography = raw_bbl.as_deref().map(parse_bbl).unwrap_or_default();

    // Sincroniza rótulos numéricos/autor-ano entre `.aux` (\bibcite) e `.bbl` (\bibitem)
    for (idx, entry) in bibliography.iter_mut().enumerate() {
        if let Some(aux_label) = citations.get(&entry.key) {
            if entry.label.is_none() {
                entry.label = Some(aux_label.clone());
            }
        } else {
            let fallback = entry.label.clone().unwrap_or_else(|| (idx + 1).to_string());
            citations.insert(entry.key.clone(), fallback.clone());
            if entry.label.is_none() {
                entry.label = Some(fallback);
            }
        }
    }

    let diagnostics = parse_tex_log(&raw_log, &main_file_name.to_string_lossy());
    let layout = parse_layout_from_log(&raw_log);

    Ok(TexRunResult {
        labels,
        citations,
        bibliography,
        layout,
        diagnostics,
        raw_aux,
        raw_bbl,
        raw_log,
        passes_executed,
        bib_engine_used,
    })
}

fn run_bib_tool(
    tool: &Path,
    workdir: &Path,
    main_stem: &str,
    timeout: Duration,
) -> Result<(), RunnerError> {
    let mut child = Command::new(tool)
        .current_dir(workdir)
        .arg(main_stem)
        .env("openout_any", "p")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;

    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RunnerError::Timeout { pass: 1, timeout });
        }
        thread::sleep(Duration::from_millis(25));
    };

    if status.success() {
        Ok(())
    } else {
        Err(RunnerError::CompilationFailed {
            pass: 1,
            exit_code: status.code(),
            diagnostics: Vec::new(),
            missing_files: Vec::new(),
            log_excerpt: format!(
                "ferramenta bibliográfica '{}' retornou erro",
                tool.display()
            ),
        })
    }
}

fn run_single_pass(
    engine: &Path,
    workdir: &Path,
    main_file_name: &std::ffi::OsStr,
    main_stem: &str,
    cache_dir: &Path,
    pass: u8,
    timeout: Duration,
) -> Result<(), RunnerError> {
    let mut cmd = Command::new(engine);
    cmd.current_dir(workdir)
        .arg("--no-shell-escape")
        .arg("-interaction=nonstopmode")
        .arg("-halt-on-error")
        .arg(main_file_name)
        .env("TEXMFVAR", cache_dir)
        .env("TEXMFCACHE", cache_dir)
        .env("openout_any", "p")
        .env("shell_escape", "f")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let mut child = cmd.spawn()?;
    let deadline = Instant::now() + timeout;

    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RunnerError::Timeout { pass, timeout });
        }
        thread::sleep(Duration::from_millis(25));
    };

    if !status.success() {
        let log_path = workdir.join(format!("{main_stem}.log"));
        let raw_log = fs::read_to_string(&log_path).unwrap_or_default();
        let diagnostics = parse_tex_log(&raw_log, &main_file_name.to_string_lossy());
        let log_excerpt = raw_log
            .lines()
            .filter(|l| l.starts_with("! ") || l.starts_with("l."))
            .take(6)
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(RunnerError::CompilationFailed {
            pass,
            exit_code: status.code(),
            diagnostics,
            missing_files: crate::log_parser::missing_package_files(&raw_log),
            log_excerpt,
        });
    }

    Ok(())
}

/// Copia arquivos relevantes do diretório do projeto para o build isolado,
/// ignorando diretórios pesados/ocultos (ex.: `.git`, `target`, `node_modules`).
fn copy_project_inputs(src: &Path, dst: &Path) -> io::Result<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') || matches!(name_str.as_ref(), "target" | "node_modules") {
            continue;
        }

        let src_path = entry.path();
        let dst_path = dst.join(&name);
        let file_type = entry.file_type()?;

        if file_type.is_dir() {
            fs::create_dir_all(&dst_path)?;
            copy_project_inputs(&src_path, &dst_path)?;
        } else if file_type.is_file() {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}
