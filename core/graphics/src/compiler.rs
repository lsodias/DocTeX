//! Compilação paralela de blocos TikZ/PGFPlots/tikz-cd para SVG vetorial (`dvisvgm --no-fonts`)
//! + fallback PNG 2x (`resvg`).

use crate::extractor::{ExtractedGraphic, extract_programmatic_graphics, graphic_placeholder};
use crate::rasterizer::rasterize_svg_to_png;
use std::collections::BTreeMap;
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
    pub lualatex_override: Option<PathBuf>,
    pub dvisvgm_override: Option<PathBuf>,
}

impl Default for GraphicsConfig {
    fn default() -> Self {
        Self {
            timeout_per_graphic: Duration::from_secs(45),
            png_scale: 4.0,
            cache_dir: std::env::temp_dir().join("tex2docx-texmf-cache"),
            lualatex_override: None,
            dvisvgm_override: None,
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

/// Resultado da externalização de todos os gráficos programáticos de um documento `.tex`.
#[derive(Debug, Clone)]
pub struct ExternalizedTex {
    /// Código LaTeX com blocos TikZ substituídos por `\includegraphics{<fallback_png_path>}`.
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

/// Extrai e compila todos os gráficos programáticos (`tikzpicture`, `tikzcd`, `pgfpicture`)
/// gravando os pares `SVG + PNG` em `asset_output_dir` e reescrevendo o `.tex` com `\includegraphics`.
pub fn externalize_programmatic_graphics(
    tex_content: &str,
    asset_output_dir: &Path,
    config: &GraphicsConfig,
) -> Result<ExternalizedTex, GraphicsError> {
    let extracted = extract_programmatic_graphics(tex_content);
    if extracted.graphics.is_empty() {
        return Ok(ExternalizedTex {
            rewritten_tex: tex_content.to_string(),
            assets_by_png_path: BTreeMap::new(),
            diagnostics: Vec::new(),
        });
    }

    let lualatex = find_lualatex(config.lualatex_override.as_deref())
        .ok_or(GraphicsError::MissingTool("lualatex"))?;
    let dvisvgm = config
        .dvisvgm_override
        .clone()
        .filter(|p| p.is_file())
        .or_else(|| find_tex_binary("dvisvgm"))
        .ok_or(GraphicsError::MissingTool("dvisvgm"))?;

    fs::create_dir_all(asset_output_dir)?;
    fs::create_dir_all(&config.cache_dir)?;

    let mut rewritten = extracted.templated_tex;
    let mut assets_by_png_path = BTreeMap::new();
    let mut diagnostics = Vec::new();

    // Compilação em paralelo de todos os gráficos encontrados no documento
    let compiled_results: Vec<Result<CompiledGraphic, (String, String)>> = thread::scope(|s| {
        let handles: Vec<_> = extracted
            .graphics
            .iter()
            .map(|g| {
                let preamble = extracted.graphic_preamble.as_str();
                let font_size_opt = extracted.doc_font_size_opt.as_deref();
                let lualatex = &lualatex;
                let dvisvgm = &dvisvgm;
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
                h.join()
                    .unwrap_or_else(|_| Err(("unknown".to_string(), "panic na thread".to_string())))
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
                    message: format!("Falha ao vetorizar gráfico '{id}' ({}): {reason}", orig.environment),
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

    Ok(ExternalizedTex {
        rewritten_tex: rewritten,
        assets_by_png_path,
        diagnostics,
    })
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
        let extra_pkg = if graphic.environment == "tikzcd" && !graphic_preamble.contains("tikz-cd")
        {
            "\\usepackage{tikz-cd}\n"
        } else {
            ""
        };

        // `dvisvgm` na classe standalone garante driver SVG nativo do PGF (zero Ghostscript!)
        // e herda o tamanho de fonte do documento (`12pt`, `11pt`, `10pt`) para escalar nós TikZ 1:1.
        let font_opt_prefix = font_size_opt.map_or(String::new(), |s| format!("{s},"));
        let standalone_src = format!(
            "\\documentclass[{font_opt_prefix}dvisvgm,tikz,border=2pt]{{standalone}}\n\
             {extra_pkg}{graphic_preamble}\n\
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

        // 3. Rasteriza SVG -> PNG 2.5x de reserva via resvg (puro Rust, multiplataforma)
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
        return Err(format!(
            "{label} retornou erro (status {:?})",
            status.code()
        ));
    }
    Ok(())
}
