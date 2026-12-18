//! Compilação paralela de blocos TikZ/PGFPlots/tikz-cd e figuras vetoriais externas (`.pdf`/`.eps`)
//! para SVG vetorial (`dvisvgm --no-fonts` / `pdftocairo -svg`) + fallback PNG (`resvg`).

use crate::extractor::{
    ExtractedGraphic, IncludeGraphicsRef, extract_includegraphics_refs,
    extract_programmatic_graphics, graphic_placeholder,
};
use crate::rasterizer::rasterize_svg_to_png;
use std::collections::BTreeMap;
use std::env;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tex2docx_ir::{Diagnostic, DiagnosticSeverity};
use tex2docx_tex_runner::{find_lualatex, find_tex_binary};

static GFX_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Configuração do compilador de gráficos vetoriais.
#[derive(Debug, Clone)]
pub struct GraphicsConfig {
    pub timeout_per_graphic: Duration,
    pub png_scale: f32,
    pub cache_dir: PathBuf,
    /// Largura real da mancha de texto (`\textwidth` em `pt`) herdada do documento principal
    /// para escalar fielmente gráficos `pgfplots`/`TikZ` que usam `width=0.8\textwidth`.
    pub text_width_pt: Option<f64>,
    pub lualatex_override: Option<PathBuf>,
    pub dvisvgm_override: Option<PathBuf>,
    pub pdftocairo_override: Option<PathBuf>,
}

impl Default for GraphicsConfig {
    fn default() -> Self {
        Self {
            timeout_per_graphic: Duration::from_secs(45),
            png_scale: 4.0,
            cache_dir: std::env::temp_dir().join("tex2docx-texmf-cache"),
            text_width_pt: None,
            lualatex_override: None,
            dvisvgm_override: None,
            pdftocairo_override: None,
        }
    }
}

/// Asset gráfico compilado pronto para embutimento no `.docx` (`asvg:svgBlip` + fallback PNG).
#[derive(Debug, Clone)]
pub struct CompiledGraphic {
    pub id: String,
    pub environment: String,
    pub svg_path: PathBuf,
    pub fallback_png_path: PathBuf,
    pub width_pt: f64,
    pub height_pt: f64,
}

/// Resultado da externalização de gráficos programáticos e figuras vetoriais `.pdf`/`.eps`.
#[derive(Debug, Clone)]
pub struct ExternalizedTex {
    /// Código LaTeX com blocos/vetores substituídos por `\includegraphics[...]{<fallback_png_path>}`.
    pub rewritten_tex: String,
    /// Mapa `fallback_png_path_str -> CompiledGraphic` para enriquecer os nós `Block::Figure` na IR.
    pub assets_by_png_path: BTreeMap<String, CompiledGraphic>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
pub enum GraphicsError {
    Io(io::Error),
    MissingTool(&'static str),
    CompilationFailed { id: String, reason: String },
}

impl fmt::Display for GraphicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "erro de E/S em core/graphics: {e}"),
            Self::MissingTool(t) => write!(f, "ferramenta obrigatória ausente para gráficos: {t}"),
            Self::CompilationFailed { id, reason } => {
                write!(f, "falha ao compilar gráfico '{id}': {reason}")
            }
        }
    }
}

impl std::error::Error for GraphicsError {}

impl From<io::Error> for GraphicsError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VectorFormat {
    Pdf,
    Eps,
}

impl VectorFormat {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Eps => "eps",
        }
    }
}

/// Localiza o binário `pdftocairo` (Poppler) no PATH ou em caminhos padrão (fallback sem Ghostscript para `.pdf`).
pub fn find_pdftocairo(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = override_path {
        return p.is_file().then(|| p.to_path_buf());
    }

    let exe = if cfg!(windows) {
        "pdftocairo.exe"
    } else {
        "pdftocairo"
    };

    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let mut dirs = Vec::new();
    if cfg!(target_os = "macos") {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    } else if !cfg!(windows) {
        dirs.push(PathBuf::from("/usr/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    }

    dirs.into_iter().map(|d| d.join(exe)).find(|p| p.is_file())
}

/// Extrai e compila todos os gráficos programáticos (`tikzpicture`, `tikzcd`, `pgfpicture`,
/// incluindo `pgfplots`) gravando os pares `SVG + PNG` em `asset_output_dir` e reescrevendo o `.tex`.
///
/// Para incluir também a conversão de figuras externas `.pdf`/`.eps` relativas ao diretório
/// do projeto, utilize [`externalize_graphics_in_dir`].
pub fn externalize_programmatic_graphics(
    tex_content: &str,
    asset_output_dir: &Path,
    config: &GraphicsConfig,
) -> Result<ExternalizedTex, GraphicsError> {
    externalize_graphics_impl(tex_content, None, asset_output_dir, config)
}

/// Externaliza gráficos programáticos (`TikZ`/`PGFPlots`/`tikz-cd`) **e** figuras vetoriais
/// externas `\includegraphics{*.pdf|*.eps}` (inclusive via `\graphicspath` e extensão implícita),
/// gravando os pares `SVG + PNG` em `asset_output_dir`.
pub fn externalize_graphics_in_dir(
    tex_content: &str,
    working_dir: &Path,
    asset_output_dir: &Path,
    config: &GraphicsConfig,
) -> Result<ExternalizedTex, GraphicsError> {
    externalize_graphics_impl(tex_content, Some(working_dir), asset_output_dir, config)
}

fn externalize_graphics_impl(
    tex_content: &str,
    working_dir: Option<&Path>,
    asset_output_dir: &Path,
    config: &GraphicsConfig,
) -> Result<ExternalizedTex, GraphicsError> {
    let extracted = extract_programmatic_graphics(tex_content);
    let mut rewritten = extracted.templated_tex;
    let mut assets_by_png_path = BTreeMap::new();
    let mut diagnostics = Vec::new();

    let dvisvgm_opt = config
        .dvisvgm_override
        .clone()
        .filter(|p| p.is_file())
        .or_else(|| find_tex_binary("dvisvgm"));

    // 1. Gráficos programáticos (TikZ / PGFPlots / tikz-cd)
    if !extracted.graphics.is_empty() {
        let lualatex = find_lualatex(config.lualatex_override.as_deref())
            .ok_or(GraphicsError::MissingTool("lualatex"))?;
        let dvisvgm = dvisvgm_opt
            .as_deref()
            .ok_or(GraphicsError::MissingTool("dvisvgm"))?;

        fs::create_dir_all(asset_output_dir)?;
        fs::create_dir_all(&config.cache_dir)?;

        let compiled_results: Vec<Result<CompiledGraphic, (String, String)>> = thread::scope(|s| {
            let handles: Vec<_> = extracted
                .graphics
                .iter()
                .map(|g| {
                    let preamble = extracted.graphic_preamble.as_str();
                    let font_size_opt = extracted.doc_font_size_opt.as_deref();
                    let lualatex = &lualatex;
                    s.spawn(move || {
                        compile_single_graphic(
                            g,
                            preamble,
                            font_size_opt,
                            asset_output_dir,
                            lualatex,
                            dvisvgm,
                            config,
                        )
                        .map_err(|reason| (g.id.clone(), reason))
                    })
                })
                .collect();

            handles
                .into_iter()
                .map(|h| {
                    h.join().unwrap_or_else(|_| {
                        Err(("unknown".to_string(), "panic na thread".to_string()))
                    })
                })
                .collect()
        });

        for (orig, res) in extracted.graphics.iter().zip(compiled_results) {
            let placeholder = graphic_placeholder(&orig.id);
            match res {
                Ok(compiled) => {
                    // Normaliza barras para `/` para o Pandoc/LaTeX em todas as plataformas
                    let png_key = compiled
                        .fallback_png_path
                        .to_string_lossy()
                        .replace('\\', "/");
                    let include_cmd = format!("\\includegraphics{{{png_key}}}");
                    rewritten = rewritten.replace(&placeholder, &include_cmd);
                    assets_by_png_path.insert(png_key, compiled);
                }
                Err((id, reason)) => {
                    diagnostics.push(Diagnostic {
                        severity: DiagnosticSeverity::Warning,
                        code: "GFX001".to_string(),
                        message: format!(
                            "Falha ao vetorizar gráfico '{id}' ({}): {reason}",
                            orig.environment
                        ),
                        suggestion: Some(
                            "Verifique se todas as bibliotecas TikZ/PGFPlots usadas estão declaradas no preâmbulo."
                                .to_string(),
                        ),
                        span: None,
                    });
                    // Mantém o bloco original caso falhe
                    rewritten = rewritten.replace(&placeholder, &orig.raw_block);
                }
            }
        }
    }

    // 2. Figuras vetoriais externas (\includegraphics apontando para .pdf ou .eps)
    if let Some(work_dir) = working_dir {
        convert_external_vector_includes(
            &mut rewritten,
            work_dir,
            &extracted.graphics_paths,
            asset_output_dir,
            dvisvgm_opt.as_deref(),
            config,
            &mut assets_by_png_path,
            &mut diagnostics,
        )?;
    }

    Ok(ExternalizedTex {
        rewritten_tex: rewritten,
        assets_by_png_path,
        diagnostics,
    })
}

/// Resolve um caminho de `\includegraphics{raw_path}` considerando `working_dir`, `\graphicspath`
/// e extensões implícitas do LaTeX, identificando se o arquivo resolvido é `.pdf` ou `.eps`.
fn resolve_external_vector_path(
    raw_path: &str,
    working_dir: &Path,
    graphics_paths: &[String],
) -> Option<(PathBuf, VectorFormat)> {
    let candidate = Path::new(raw_path);
    let mut search_bases: Vec<PathBuf> = Vec::new();
    if candidate.is_absolute() {
        search_bases.push(candidate.to_path_buf());
    } else {
        search_bases.push(working_dir.join(candidate));
        for gp in graphics_paths {
            let gp_path = Path::new(gp);
            let dir = if gp_path.is_absolute() {
                gp_path.to_path_buf()
            } else {
                working_dir.join(gp_path)
            };
            search_bases.push(dir.join(candidate));
        }
    }

    // 1. Se o caminho já traz extensão explícita
    if let Some(ext) = candidate.extension().and_then(|e| e.to_str()) {
        let lower = ext.to_ascii_lowercase();
        let fmt = match lower.as_str() {
            "pdf" => VectorFormat::Pdf,
            "eps" => VectorFormat::Eps,
            _ => return None,
        };
        for base in search_bases {
            if base.is_file() {
                return Some((base, fmt));
            }
        }
        return None;
    }

    // 2. Extensão implícita: segue prioridade do LuaLaTeX (.pdf > .png/.jpg/.jpeg > .eps)
    for base in search_bases {
        let pdf = with_appended_extension(&base, "pdf");
        if pdf.is_file() {
            return Some((pdf, VectorFormat::Pdf));
        }
        for raster_ext in ["png", "jpg", "jpeg"] {
            if with_appended_extension(&base, raster_ext).is_file() {
                return None;
            }
        }
        let eps = with_appended_extension(&base, "eps");
        if eps.is_file() {
            return Some((eps, VectorFormat::Eps));
        }
    }

    None
}

fn with_appended_extension(path: &Path, ext: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(".");
    s.push(ext);
    PathBuf::from(s)
}

#[allow(clippy::too_many_arguments)]
fn convert_external_vector_includes(
    rewritten: &mut String,
    working_dir: &Path,
    graphics_paths: &[String],
    asset_output_dir: &Path,
    dvisvgm: Option<&Path>,
    config: &GraphicsConfig,
    assets_by_png_path: &mut BTreeMap<String, CompiledGraphic>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(), GraphicsError> {
    let refs = extract_includegraphics_refs(rewritten);
    if refs.is_empty() {
        return Ok(());
    }

    // Coleta apenas referências que resolvem para arquivos .pdf ou .eps reais
    let mut matched: Vec<(IncludeGraphicsRef, PathBuf, VectorFormat)> = Vec::new();
    let mut unique_sources: Vec<(String, PathBuf, VectorFormat)> = Vec::new();
    let mut source_to_id: BTreeMap<PathBuf, String> = BTreeMap::new();

    for r in refs {
        if let Some((resolved, fmt)) =
            resolve_external_vector_path(&r.raw_path, working_dir, graphics_paths)
        {
            let canonical = fs::canonicalize(&resolved).unwrap_or_else(|_| resolved.clone());
            if !source_to_id.contains_key(&canonical) {
                let id = format!("ext_{:03}", unique_sources.len() + 1);
                source_to_id.insert(canonical.clone(), id.clone());
                unique_sources.push((id, canonical.clone(), fmt));
            }
            matched.push((r, canonical, fmt));
        }
    }

    if unique_sources.is_empty() {
        return Ok(());
    }

    fs::create_dir_all(asset_output_dir)?;
    let pdftocairo = find_pdftocairo(config.pdftocairo_override.as_deref());
    let epstopdf = find_tex_binary("epstopdf");

    type VectorConvertResult = (
        PathBuf,
        Result<CompiledGraphic, (String, VectorFormat, String)>,
    );
    let converted_results: Vec<VectorConvertResult> = thread::scope(|s| {
        let handles: Vec<_> = unique_sources
            .iter()
            .map(|(id, src_path, fmt)| {
                let pdftocairo = pdftocairo.as_deref();
                let epstopdf = epstopdf.as_deref();
                s.spawn(move || {
                    let res = convert_single_vector_file(
                        id,
                        src_path,
                        *fmt,
                        asset_output_dir,
                        dvisvgm,
                        pdftocairo,
                        epstopdf,
                        config,
                    )
                    .map_err(|reason| (id.clone(), *fmt, reason));
                    (src_path.clone(), res)
                })
            })
            .collect();

        handles
            .into_iter()
            .map(|h| {
                h.join().unwrap_or_else(|_| {
                    (
                        PathBuf::new(),
                        Err((
                            "unknown".to_string(),
                            VectorFormat::Pdf,
                            "panic na thread".to_string(),
                        )),
                    )
                })
            })
            .collect()
    });

    let mut converted_by_src: BTreeMap<PathBuf, String> = BTreeMap::new();
    for (src_path, res) in converted_results {
        match res {
            Ok(compiled) => {
                let png_key = compiled
                    .fallback_png_path
                    .to_string_lossy()
                    .replace('\\', "/");
                assets_by_png_path.insert(png_key.clone(), compiled);
                converted_by_src.insert(src_path, png_key);
            }
            Err((id, fmt, reason)) => {
                diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "GFX002".to_string(),
                    message: format!(
                        "Falha ao converter figura vetorial '{}' ({}, id '{id}'): {reason}",
                        src_path.display(),
                        fmt.as_str()
                    ),
                    suggestion: Some(
                        "Instale Ghostscript (para dvisvgm --pdf/--eps) ou Poppler (pdftocairo) para vetorizar figuras PDF/EPS."
                            .to_string(),
                    ),
                    span: None,
                });
            }
        }
    }

    // Reescreve do fim para o início para preservar todos os offsets de byte
    matched.sort_by_key(|a| std::cmp::Reverse(a.0.byte_start));
    for (inc_ref, canonical, _) in matched {
        if let Some(png_key) = converted_by_src.get(&canonical) {
            let replacement = match inc_ref.options {
                Some(opts) => format!("\\includegraphics{opts}{{{png_key}}}"),
                None => format!("\\includegraphics{{{png_key}}}"),
            };
            rewritten.replace_range(inc_ref.byte_start..inc_ref.byte_end, &replacement);
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn convert_single_vector_file(
    id: &str,
    src_path: &Path,
    fmt: VectorFormat,
    asset_output_dir: &Path,
    dvisvgm: Option<&Path>,
    pdftocairo: Option<&Path>,
    epstopdf: Option<&Path>,
    config: &GraphicsConfig,
) -> Result<CompiledGraphic, String> {
    let seq = GFX_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let workdir =
        std::env::temp_dir().join(format!("tex2docx-vec-{}-{seq}-{nanos}", std::process::id()));
    fs::create_dir_all(&workdir).map_err(|e| format!("falha ao criar workdir: {e}"))?;

    let result = (|| {
        let svg_tmp = workdir.join("vector.svg");
        let mut errors: Vec<String> = Vec::new();

        match fmt {
            VectorFormat::Pdf => {
                // 1ª opção: `dvisvgm --pdf --no-fonts --exact-bbox` (ótimo em Linux/Windows com libgs)
                let mut ok = false;
                if let Some(dvisvgm_bin) = dvisvgm {
                    match run_cmd_with_timeout(
                        Command::new(dvisvgm_bin)
                            .current_dir(&workdir)
                            .args(["--pdf", "--no-fonts", "--exact-bbox", "-o"])
                            .arg(&svg_tmp)
                            .arg(src_path),
                        config.timeout_per_graphic,
                        "dvisvgm --pdf",
                    ) {
                        Ok(()) if svg_tmp.is_file() => ok = true,
                        Ok(()) => errors.push("dvisvgm --pdf não gerou vector.svg".to_string()),
                        Err(e) => errors.push(e),
                    }
                }

                // 2ª opção (sem Ghostscript): `pdftocairo -svg -f 1 -l 1` (Poppler)
                if !ok {
                    if let Some(cairo_bin) = pdftocairo {
                        match run_cmd_with_timeout(
                            Command::new(cairo_bin)
                                .current_dir(&workdir)
                                .args(["-svg", "-f", "1", "-l", "1"])
                                .arg(src_path)
                                .arg(&svg_tmp),
                            config.timeout_per_graphic,
                            "pdftocairo -svg",
                        ) {
                            Ok(()) if svg_tmp.is_file() => ok = true,
                            Ok(()) => {
                                errors.push("pdftocairo -svg não gerou vector.svg".to_string())
                            }
                            Err(e) => errors.push(e),
                        }
                    } else {
                        errors.push("pdftocairo não encontrado no sistema".to_string());
                    }
                }

                if !ok {
                    return Err(errors.join(" | "));
                }
            }
            VectorFormat::Eps => {
                // 1ª opção: `dvisvgm --eps --no-fonts --exact-bbox`
                let mut ok = false;
                if let Some(dvisvgm_bin) = dvisvgm {
                    match run_cmd_with_timeout(
                        Command::new(dvisvgm_bin)
                            .current_dir(&workdir)
                            .args(["--eps", "--no-fonts", "--exact-bbox", "-o"])
                            .arg(&svg_tmp)
                            .arg(src_path),
                        config.timeout_per_graphic,
                        "dvisvgm --eps",
                    ) {
                        Ok(()) if svg_tmp.is_file() => ok = true,
                        Ok(()) => errors.push("dvisvgm --eps não gerou vector.svg".to_string()),
                        Err(e) => errors.push(e),
                    }
                }

                // 2ª opção: `epstopdf` -> `pdftocairo -svg`
                if !ok && let (Some(eps2pdf_bin), Some(cairo_bin)) = (epstopdf, pdftocairo) {
                    let pdf_tmp = workdir.join("converted.pdf");
                    let outfile_arg = format!("--outfile={}", pdf_tmp.display());
                    match run_cmd_with_timeout(
                        Command::new(eps2pdf_bin)
                            .current_dir(&workdir)
                            .arg(outfile_arg)
                            .arg(src_path),
                        config.timeout_per_graphic,
                        "epstopdf",
                    ) {
                        Ok(()) if pdf_tmp.is_file() => {
                            match run_cmd_with_timeout(
                                Command::new(cairo_bin)
                                    .current_dir(&workdir)
                                    .args(["-svg", "-f", "1", "-l", "1"])
                                    .arg(&pdf_tmp)
                                    .arg(&svg_tmp),
                                config.timeout_per_graphic,
                                "pdftocairo -svg",
                            ) {
                                Ok(()) if svg_tmp.is_file() => ok = true,
                                Ok(()) => {
                                    errors.push("pdftocairo não gerou vector.svg".to_string())
                                }
                                Err(e) => errors.push(e),
                            }
                        }
                        Ok(()) => errors.push("epstopdf não gerou PDF intermediário".to_string()),
                        Err(e) => errors.push(e),
                    }
                }

                if !ok {
                    if errors.is_empty() {
                        errors.push(
                            "nenhuma ferramenta (dvisvgm --eps / epstopdf+pdftocairo) disponível"
                                .to_string(),
                        );
                    }
                    return Err(errors.join(" | "));
                }
            }
        }

        let svg_bytes =
            fs::read(&svg_tmp).map_err(|e| format!("falha ao ler vector.svg gerado: {e}"))?;
        let raster = rasterize_svg_to_png(&svg_bytes, config.png_scale)?;

        let final_svg = asset_output_dir.join(format!("{id}.svg"));
        let final_png = asset_output_dir.join(format!("{id}.png"));
        fs::write(&final_svg, &svg_bytes).map_err(|e| format!("falha ao salvar SVG: {e}"))?;
        fs::write(&final_png, &raster.png_bytes)
            .map_err(|e| format!("falha ao salvar PNG: {e}"))?;

        Ok(CompiledGraphic {
            id: id.to_string(),
            environment: fmt.as_str().to_string(),
            svg_path: final_svg,
            fallback_png_path: final_png,
            width_pt: raster.width_pt,
            height_pt: raster.height_pt,
        })
    })();

    let _ = fs::remove_dir_all(&workdir);
    result
}

fn compile_single_graphic(
    graphic: &ExtractedGraphic,
    graphic_preamble: &str,
    font_size_opt: Option<&str>,
    asset_output_dir: &Path,
    lualatex: &Path,
    dvisvgm: &Path,
    config: &GraphicsConfig,
) -> Result<CompiledGraphic, String> {
    let seq = GFX_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let workdir =
        std::env::temp_dir().join(format!("tex2docx-gfx-{}-{seq}-{nanos}", std::process::id()));
    fs::create_dir_all(&workdir).map_err(|e| format!("falha ao criar workdir: {e}"))?;

    let result = (|| {
        let mut extra_pkgs = String::new();
        if graphic.environment == "tikzcd" && !graphic_preamble.contains("tikz-cd") {
            extra_pkgs.push_str("\\usepackage{tikz-cd}\n");
        }
        if graphic.uses_pgfplots && !graphic_preamble.contains("pgfplots") {
            extra_pkgs.push_str("\\usepackage{pgfplots}\n");
        }

        let compat_fallback = if (graphic.uses_pgfplots || graphic_preamble.contains("pgfplots"))
            && !graphic_preamble.contains("compat=")
        {
            "\\pgfplotsset{compat=1.18}\n"
        } else {
            ""
        };

        // Propaga `\textwidth` real do documento para que gráficos `pgfplots` com
        // `width=0.8\textwidth` renderizem na escala 1:1 exata do PDF original.
        let textwidth_stmt = config
            .text_width_pt
            .filter(|w| *w >= 72.0 && *w <= 1200.0)
            .map(|w| format!("\\setlength{{\\textwidth}}{{{w:.2}pt}}\n"))
            .unwrap_or_default();

        // `dvisvgm` na classe standalone garante driver SVG nativo do PGF (zero Ghostscript!)
        // e herda o tamanho de fonte do documento (`12pt`, `11pt`, `10pt`) para escalar nós TikZ 1:1.
        let font_opt_prefix = font_size_opt.map_or(String::new(), |s| format!("{s},"));
        let standalone_src = format!(
            "\\documentclass[{font_opt_prefix}dvisvgm,tikz,border=2pt]{{standalone}}\n\
             {extra_pkgs}{graphic_preamble}\n\
             {compat_fallback}{textwidth_stmt}\
             \\begin{{document}}\n\
             {}\n\
             \\end{{document}}\n",
            graphic.raw_block
        );

        let tex_path = workdir.join("graphic.tex");
        fs::write(&tex_path, standalone_src).map_err(|e| format!("falha ao gravar tex: {e}"))?;

        // 1. Compila para DVI via LuaLaTeX isolado
        run_cmd_with_timeout(
            Command::new(lualatex)
                .current_dir(&workdir)
                .args([
                    "--no-shell-escape",
                    "-interaction=nonstopmode",
                    "-halt-on-error",
                    "-output-format=dvi",
                    "graphic.tex",
                ])
                .env("TEXMFVAR", &config.cache_dir)
                .env("TEXMFCACHE", &config.cache_dir)
                .env("openout_any", "p")
                .env("shell_escape", "f"),
            config.timeout_per_graphic,
            "lualatex (standalone)",
        )?;

        let dvi_path = workdir.join("graphic.dvi");
        if !dvi_path.is_file() {
            return Err("LuaLaTeX não gerou graphic.dvi".to_string());
        }

        // 2. Converte DVI -> SVG vetorial puro (fontes convertidas em caminhos com --no-fonts)
        let svg_tmp = workdir.join("graphic.svg");
        run_cmd_with_timeout(
            Command::new(dvisvgm).current_dir(&workdir).args([
                "--no-fonts",
                "--exact-bbox",
                "-o",
                "graphic.svg",
                "graphic.dvi",
            ]),
            config.timeout_per_graphic,
            "dvisvgm",
        )?;

        let svg_bytes =
            fs::read(&svg_tmp).map_err(|e| format!("falha ao ler graphic.svg gerado: {e}"))?;

        // 3. Rasteriza SVG -> PNG de reserva via resvg (puro Rust, multiplataforma)
        let raster = rasterize_svg_to_png(&svg_bytes, config.png_scale)?;

        let final_svg = asset_output_dir.join(format!("{}.svg", graphic.id));
        let final_png = asset_output_dir.join(format!("{}.png", graphic.id));
        fs::write(&final_svg, &svg_bytes).map_err(|e| format!("falha ao salvar SVG: {e}"))?;
        fs::write(&final_png, &raster.png_bytes)
            .map_err(|e| format!("falha ao salvar PNG: {e}"))?;

        Ok(CompiledGraphic {
            id: graphic.id.clone(),
            environment: graphic.environment.clone(),
            svg_path: final_svg,
            fallback_png_path: final_png,
            width_pt: raster.width_pt,
            height_pt: raster.height_pt,
        })
    })();

    let _ = fs::remove_dir_all(&workdir);
    result
}

fn run_cmd_with_timeout(cmd: &mut Command, timeout: Duration, label: &str) -> Result<(), String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("falha ao iniciar {label}: {e}"))?;

    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(st) = child
            .try_wait()
            .map_err(|e| format!("erro aguardando {label}: {e}"))?
        {
            break st;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "timeout em {label} após {:.1}s",
                timeout.as_secs_f64()
            ));
        }
        thread::sleep(Duration::from_millis(20));
    };

    if !status.success() {
        let mut stderr_msg = String::new();
        if let Some(mut err) = child.stderr.take() {
            let _ = io::Read::read_to_string(&mut err, &mut stderr_msg);
        }
        let trimmed = stderr_msg.trim();
        if trimmed.is_empty() {
            return Err(format!(
                "{label} retornou erro (status {:?})",
                status.code()
            ));
        }
        let first_line = trimmed.lines().next().unwrap_or(trimmed);
        return Err(format!(
            "{label} retornou erro (status {:?}): {first_line}",
            status.code()
        ));
    }
    Ok(())
}
