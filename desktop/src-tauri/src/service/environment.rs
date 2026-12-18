//! Assistente de ambiente do DocTeX Desktop (LuaLaTeX/TinyTeX, Pandoc, dvisvgm, fontes CMU).

use serde::Serialize;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use tex2docx_cli::fonts::{self, CmuFontsStatus, FontInstallReport};
use tex2docx_frontend_tex::find_pandoc;
use tex2docx_tex_runner::{distribution, find_lualatex, find_tex_binary, find_tlmgr};

/// Status de uma ferramenta externa detectada no ambiente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolStatus {
    pub name: String,
    pub found: bool,
    pub required: bool,
    pub path: Option<String>,
}

/// DTO serializável para o status das fontes CMU.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CmuFontsDto {
    pub fonts_dir: Option<String>,
    pub installed_count: usize,
    pub total_count: usize,
    pub missing_files: Vec<String>,
    pub ready: bool,
}

impl From<CmuFontsStatus> for CmuFontsDto {
    fn from(value: CmuFontsStatus) -> Self {
        Self {
            fonts_dir: value.fonts_dir,
            installed_count: value.installed_count,
            total_count: value.total_count,
            missing_files: value.missing_files,
            ready: value.ready,
        }
    }
}

/// DTO serializável para o resultado da instalação 1-clique de fontes CMU.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FontInstallDto {
    pub fonts_dir: String,
    pub installed: Vec<String>,
    pub missing: Vec<String>,
    pub failed: Vec<String>,
    pub hint: String,
}

impl From<FontInstallReport> for FontInstallDto {
    fn from(value: FontInstallReport) -> Self {
        Self {
            fonts_dir: value.fonts_dir,
            installed: value.installed,
            missing: value.missing,
            failed: value.failed,
            hint: value.hint,
        }
    }
}

/// Diagnóstico completo do ambiente exibido no Assistente de Ambiente do app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnvironmentStatus {
    pub os: String,
    pub ready: bool,
    pub distribution: Option<String>,
    pub tools: Vec<ToolStatus>,
    pub cmu_fonts: CmuFontsDto,
    pub tinytex_script: Option<String>,
}

/// Plano verificado (sem rede) do bootstrap TinyTeX-1 retornado por `scripts/setup_tinytex.py --dry-run`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TinyTexPlan {
    pub script_path: String,
    pub python_binary: String,
    pub download_url: String,
    pub sha256: String,
    pub destination: String,
}

/// Resultado da execução assistida do bootstrap TinyTeX.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TinyTexInstallResult {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
    pub environment: EnvironmentStatus,
}

/// Inspeciona o ambiente local reaproveitando diretamente os detectores do `core/`.
pub fn inspect_environment() -> EnvironmentStatus {
    let engine = find_lualatex(None);
    let dist = engine
        .as_deref()
        .map(|p| distribution(p).label().to_string());
    let tlmgr = engine.as_deref().and_then(find_tlmgr);
    let dvisvgm = find_tex_binary("dvisvgm");
    let kpsewhich = find_tex_binary("kpsewhich");
    let pandoc = find_pandoc(None);

    let to_tool = |name: &str, path: Option<PathBuf>, required: bool| ToolStatus {
        name: name.to_string(),
        found: path.is_some(),
        required,
        path: path.map(|p| p.to_string_lossy().into_owned()),
    };

    let tools = vec![
        to_tool("lualatex", engine, true),
        to_tool("dvisvgm", dvisvgm, true),
        to_tool("pandoc", pandoc, true),
        to_tool("tlmgr", tlmgr, false),
        to_tool("kpsewhich", kpsewhich, false),
    ];

    let ready = tools.iter().filter(|t| t.required).all(|t| t.found);
    let cmu_fonts = CmuFontsDto::from(fonts::inspect_cmu_fonts_status());
    let tinytex_script = locate_setup_tinytex_script().map(|p| p.to_string_lossy().into_owned());

    EnvironmentStatus {
        os: env::consts::OS.to_string(),
        ready,
        distribution: dist,
        tools,
        cmu_fonts,
        tinytex_script,
    }
}

/// Executa a instalação 1-clique das fontes Computer Modern Unicode + Latin Modern Math.
pub fn install_cmu_fonts_action() -> Result<FontInstallDto, String> {
    fonts::install_cmu_fonts().map(FontInstallDto::from)
}

/// Localiza o script `scripts/setup_tinytex.py` a partir do executável, diretório atual ou raiz do crate.
pub fn locate_setup_tinytex_script() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(cwd) = env::current_dir() {
        candidates.push(cwd.join("scripts").join("setup_tinytex.py"));
        candidates.push(cwd.join("..").join("scripts").join("setup_tinytex.py"));
        candidates.push(
            cwd.join("..")
                .join("..")
                .join("scripts")
                .join("setup_tinytex.py"),
        );
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("scripts").join("setup_tinytex.py"));
        candidates.push(dir.join("..").join("scripts").join("setup_tinytex.py"));
        // Caminho de recursos dentro de bundles .app no macOS (`Contents/Resources/scripts/...`)
        candidates.push(
            dir.join("..")
                .join("Resources")
                .join("scripts")
                .join("setup_tinytex.py"),
        );
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("scripts")
            .join("setup_tinytex.py"),
    );

    candidates.into_iter().find(|p| p.is_file())
}

fn find_python_binary() -> Option<String> {
    let names: &[&str] = if cfg!(windows) {
        &["python", "python3"]
    } else {
        &["python3", "python"]
    };
    for &bin in names {
        if Command::new(bin)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return Some(bin.to_string());
        }
    }
    None
}

/// Consulta `scripts/setup_tinytex.py --dry-run` (sem rede e sem gravação) para exibir o plano verificado.
pub fn get_tinytex_plan() -> Result<TinyTexPlan, String> {
    let script = locate_setup_tinytex_script().ok_or_else(|| {
        "script 'scripts/setup_tinytex.py' não localizado neste ambiente.".to_string()
    })?;
    get_tinytex_plan_from_script(&script)
}

pub fn get_tinytex_plan_from_script(script: &Path) -> Result<TinyTexPlan, String> {
    let python = find_python_binary()
        .ok_or_else(|| "Python 3.12+ não encontrado no PATH para consultar TinyTeX.".to_string())?;
    let output = Command::new(&python)
        .arg("-B")
        .arg(script)
        .arg("--dry-run")
        .output()
        .map_err(|e| format!("falha ao executar '{python}': {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "não foi possível gerar o plano de instalação do TinyTeX.".to_string()
        } else {
            stderr
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines().map(str::trim).filter(|l| !l.is_empty());
    let download_url = lines
        .next()
        .ok_or_else(|| "saída inesperada do plano TinyTeX (URL ausente).".to_string())?
        .to_string();
    let sha256 = lines
        .next()
        .ok_or_else(|| "saída inesperada do plano TinyTeX (SHA-256 ausente).".to_string())?
        .to_string();
    let destination = lines
        .next()
        .ok_or_else(|| "saída inesperada do plano TinyTeX (destino ausente).".to_string())?
        .to_string();

    Ok(TinyTexPlan {
        script_path: script.to_string_lossy().into_owned(),
        python_binary: python,
        download_url,
        sha256,
        destination,
    })
}

/// Executa a instalação assistida do TinyTeX-1 no perfil do usuário (sem sudo).
pub fn run_tinytex_install() -> Result<TinyTexInstallResult, String> {
    let script = locate_setup_tinytex_script().ok_or_else(|| {
        "script 'scripts/setup_tinytex.py' não localizado neste ambiente.".to_string()
    })?;
    let python = find_python_binary()
        .ok_or_else(|| "Python 3.12+ não encontrado no PATH para instalar TinyTeX.".to_string())?;

    let output = Command::new(&python)
        .arg("-B")
        .arg(&script)
        .output()
        .map_err(|e| format!("falha ao iniciar instalador TinyTeX: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let environment = inspect_environment();

    Ok(TinyTexInstallResult {
        ok: output.status.success(),
        stdout,
        stderr,
        environment,
    })
}
