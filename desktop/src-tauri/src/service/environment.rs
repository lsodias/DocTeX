//! Assistente de ambiente do DocTeX Desktop (LuaLaTeX/TinyTeX, Pandoc, dvisvgm, fontes CMU).

use serde::Serialize;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tex2docx_cli::fonts::{self, CmuFontsStatus, FontInstallReport};
use tex2docx_frontend_tex::{find_bundled_pandoc, find_pandoc};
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
    pub bundled_pandoc: bool,
    pub bundled_tinytex: Option<String>,
    pub bundled_fonts: bool,
    pub needs_offline_bootstrap: bool,
}

/// Resultado da preparação automática offline do runtime embutido (TinyTeX + fontes CMU).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BootstrapResult {
    pub ok: bool,
    pub tinytex_installed: bool,
    pub fonts_installed_count: usize,
    pub messages: Vec<String>,
    pub environment: EnvironmentStatus,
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
    let bundled_pandoc = find_bundled_pandoc().is_some();
    let bundled_tinytex = locate_bundled_tinytex().map(|p| p.to_string_lossy().into_owned());
    let bundled_fonts = fonts::find_bundled_fonts_dir().is_some();
    let missing_tex = !tools.iter().any(|t| t.name == "lualatex" && t.found);
    let needs_offline_bootstrap =
        (bundled_tinytex.is_some() && missing_tex) || (bundled_fonts && !cmu_fonts.ready);

    EnvironmentStatus {
        os: env::consts::OS.to_string(),
        ready,
        distribution: dist,
        tools,
        cmu_fonts,
        tinytex_script,
        bundled_pandoc,
        bundled_tinytex,
        bundled_fonts,
        needs_offline_bootstrap,
    }
}

/// Caminhos candidatos onde o arquivo empacotado do TinyTeX (`tinytex.tar.xz` ou `tinytex.exe`)
/// pode residir relativamente ao diretório do executável do DocTeX Desktop.
pub fn bundled_tinytex_candidates(exe_dir: &Path, archive_name: &str) -> Vec<PathBuf> {
    vec![
        exe_dir.join("bundled").join(archive_name),
        exe_dir.join("resources").join("bundled").join(archive_name),
        exe_dir
            .join("..")
            .join("Resources")
            .join("bundled")
            .join(archive_name),
        exe_dir
            .join("..")
            .join("Resources")
            .join("resources")
            .join("bundled")
            .join(archive_name),
        exe_dir
            .join("..")
            .join("lib")
            .join("DocTeX")
            .join("bundled")
            .join(archive_name),
        exe_dir
            .join("..")
            .join("lib")
            .join("doctex-desktop")
            .join("bundled")
            .join(archive_name),
    ]
}

/// Localiza o pacote TinyTeX embutido no instalador Tudo-em-Um, se presente.
pub fn locate_bundled_tinytex() -> Option<PathBuf> {
    let exe_path = env::current_exe().ok()?;
    let exe_dir = exe_path.parent()?;
    let names: &[&str] = if cfg!(windows) {
        &["tinytex.exe", "tinytex.tar.xz", "tinytex.tar.gz"]
    } else {
        &["tinytex.tar.xz", "tinytex.tar.gz"]
    };
    for &name in names {
        if let Some(found) = bundled_tinytex_candidates(exe_dir, name)
            .into_iter()
            .find(|p| p.is_file())
        {
            return Some(found);
        }
    }
    None
}

/// Resolve o diretório pessoal padrão do TinyTeX para o SO informado (espelha `discovery.rs`).
pub fn resolve_tinytex_destination_for(
    os: &str,
    home: Option<&OsStr>,
    appdata: Option<&OsStr>,
) -> Result<PathBuf, String> {
    let non_empty = |v: Option<&OsStr>| v.filter(|s| !s.is_empty()).map(PathBuf::from);
    match os {
        "macos" => non_empty(home)
            .map(|h| h.join("Library").join("TinyTeX"))
            .ok_or_else(|| "variável HOME ausente para instalar TinyTeX no macOS.".to_string()),
        "windows" => non_empty(appdata)
            .filter(|p| p.is_absolute())
            .map(|a| a.join("TinyTeX"))
            .ok_or_else(|| {
                "variável APPDATA ausente ou inválida para instalar TinyTeX no Windows.".to_string()
            }),
        _ => non_empty(home)
            .map(|h| h.join(".TinyTeX"))
            .ok_or_else(|| "variável HOME ausente para instalar TinyTeX no Linux.".to_string()),
    }
}

pub fn resolve_tinytex_destination() -> Result<PathBuf, String> {
    let home = env::var_os("HOME");
    let appdata = env::var_os("APPDATA");
    resolve_tinytex_destination_for(env::consts::OS, home.as_deref(), appdata.as_deref())
}

fn has_lualatex_binary(tinytex_root: &Path) -> bool {
    let bin_dir = tinytex_root.join("bin");
    let Ok(entries) = fs::read_dir(&bin_dir) else {
        return false;
    };
    let engine = if cfg!(windows) {
        "lualatex.exe"
    } else {
        "lualatex"
    };
    entries
        .flatten()
        .any(|entry| entry.path().join(engine).is_file())
}

/// Extrai o pacote TinyTeX embutido em Rust puro (sem Python e sem rede) para `destination`,
/// preservando instalações existentes e validando a presença de `lualatex` antes do rename atômico.
pub fn extract_bundled_tinytex_to(archive: &Path, destination: &Path) -> Result<String, String> {
    if !archive.is_file() {
        return Err(format!(
            "pacote TinyTeX embutido não encontrado em '{}'.",
            archive.display()
        ));
    }
    if destination.exists() {
        return Ok(format!(
            "TinyTeX já existente em '{}' (preservado sem sobrescrever).",
            destination.display()
        ));
    }
    let parent = destination.parent().ok_or_else(|| {
        format!(
            "destino inválido para TinyTeX (sem diretório pai): '{}'",
            destination.display()
        )
    })?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("falha ao criar diretório pai '{}': {e}", parent.display()))?;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let stage = parent.join(format!(".doctex-tinytex-stage-{stamp}"));
    fs::create_dir_all(&stage).map_err(|e| {
        format!(
            "falha ao criar diretório temporário '{}': {e}",
            stage.display()
        )
    })?;

    let ext = archive
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let extract_res = if ext == "exe" {
        Command::new(archive)
            .arg("-y")
            .current_dir(&stage)
            .output()
            .map_err(|e| format!("falha ao executar auto-extrator TinyTeX: {e}"))
    } else {
        Command::new("tar")
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(&stage)
            .output()
            .map_err(|e| format!("falha ao executar 'tar' para extrair TinyTeX: {e}"))
    };

    let output = match extract_res {
        Ok(o) => o,
        Err(e) => {
            let _ = fs::remove_dir_all(&stage);
            return Err(e);
        }
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let _ = fs::remove_dir_all(&stage);
        return Err(format!(
            "falha na extração offline do TinyTeX (status {:?}): {}",
            output.status.code(),
            stderr
        ));
    }

    let roots: Vec<PathBuf> = [".TinyTeX", "TinyTeX", "texlive"]
        .iter()
        .map(|name| stage.join(name))
        .filter(|p| p.join("bin").is_dir())
        .collect();

    if roots.len() != 1 {
        let _ = fs::remove_dir_all(&stage);
        return Err(
            "estrutura inesperada dentro do pacote TinyTeX embutido (diretório bin/ não localizado)."
                .to_string(),
        );
    }

    let extracted_root = &roots[0];
    if !has_lualatex_binary(extracted_root) {
        let _ = fs::remove_dir_all(&stage);
        return Err("binário LuaLaTeX ausente no pacote TinyTeX extraído.".to_string());
    }

    if let Err(e) = fs::rename(extracted_root, destination) {
        let _ = fs::remove_dir_all(&stage);
        return Err(format!(
            "falha ao mover TinyTeX extraído para '{}': {e}",
            destination.display()
        ));
    }

    let _ = fs::remove_dir_all(&stage);
    Ok(format!(
        "TinyTeX instalado offline em '{}' (sem Python e sem download).",
        destination.display()
    ))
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

/// Executa a instalação assistida do TinyTeX no perfil do usuário (sem sudo).
/// Prioriza o pacote embutido no instalador Tudo-em-Um (100% offline em Rust puro, sem Python)
/// e usa `scripts/setup_tinytex.py` como fallback em ambientes de desenvolvimento.
pub fn run_tinytex_install() -> Result<TinyTexInstallResult, String> {
    if let Some(archive) = locate_bundled_tinytex() {
        let destination = resolve_tinytex_destination()?;
        return match extract_bundled_tinytex_to(&archive, &destination) {
            Ok(msg) => Ok(TinyTexInstallResult {
                ok: true,
                stdout: msg,
                stderr: String::new(),
                environment: inspect_environment(),
            }),
            Err(err) => Ok(TinyTexInstallResult {
                ok: false,
                stdout: String::new(),
                stderr: err,
                environment: inspect_environment(),
            }),
        };
    }

    let script = locate_setup_tinytex_script().ok_or_else(|| {
        "nem pacote TinyTeX embutido nem 'scripts/setup_tinytex.py' foram localizados neste ambiente."
            .to_string()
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

/// Prepara o ambiente completo a partir dos recursos embutidos no instalador Tudo-em-Um
/// (extração offline do TinyTeX + instalação/normalização das 13 fontes CMU).
pub fn prepare_bundled_environment_action() -> Result<BootstrapResult, String> {
    let mut messages = Vec::new();
    let mut tinytex_installed = false;
    let mut fonts_installed_count = 0usize;
    let mut ok = true;

    if find_lualatex(None).is_none()
        && let Some(archive) = locate_bundled_tinytex()
    {
        let destination = resolve_tinytex_destination()?;
        match extract_bundled_tinytex_to(&archive, &destination) {
            Ok(msg) => {
                tinytex_installed = true;
                messages.push(msg);
            }
            Err(err) => {
                ok = false;
                messages.push(format!("TinyTeX: {err}"));
            }
        }
    }

    if !fonts::inspect_cmu_fonts_status().ready
        && (fonts::find_bundled_fonts_dir().is_some() || find_tex_binary("kpsewhich").is_some())
    {
        match fonts::install_cmu_fonts() {
            Ok(report) => {
                fonts_installed_count = report.installed.len();
                messages.push(format!(
                    "Fontes CMU: {} instaladas em '{}'.",
                    report.installed.len(),
                    report.fonts_dir
                ));
            }
            Err(err) => {
                ok = false;
                messages.push(format!("Fontes CMU: {err}"));
            }
        }
    }

    if messages.is_empty() {
        messages.push("Ambiente já estava pronto — nenhuma ação necessária.".to_string());
    }

    let environment = inspect_environment();
    Ok(BootstrapResult {
        ok,
        tinytex_installed,
        fonts_installed_count,
        messages,
        environment,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_tinytex_destination_for_all_three_platforms() {
        assert_eq!(
            resolve_tinytex_destination_for("macos", Some(OsStr::new("/Users/ana")), None).unwrap(),
            PathBuf::from("/Users/ana/Library/TinyTeX")
        );
        assert_eq!(
            resolve_tinytex_destination_for("linux", Some(OsStr::new("/home/ana")), None).unwrap(),
            PathBuf::from("/home/ana/.TinyTeX")
        );
        if cfg!(windows) {
            assert_eq!(
                resolve_tinytex_destination_for(
                    "windows",
                    None,
                    Some(OsStr::new(r"C:\Users\ana\AppData\Roaming"))
                )
                .unwrap(),
                PathBuf::from(r"C:\Users\ana\AppData\Roaming\TinyTeX")
            );
        }
    }

    #[test]
    fn extracts_synthetic_bundled_tinytex_tarball_offline() {
        let base = env::temp_dir().join(format!(
            "doctex-tinytex-extract-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let src_parent = base.join("src");
        let bin_dir = src_parent.join(".TinyTeX").join("bin").join("x86_64-linux");
        fs::create_dir_all(&bin_dir).unwrap();
        let engine_name = if cfg!(windows) {
            "lualatex.exe"
        } else {
            "lualatex"
        };
        fs::write(bin_dir.join(engine_name), b"fake-lualatex").unwrap();

        let archive = base.join("tinytex.tar.gz");
        let tar_out = Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&src_parent)
            .arg(".TinyTeX")
            .output()
            .expect("tar deve estar disponível no SO para o teste");
        assert!(
            tar_out.status.success(),
            "falha ao montar tarball sintético: {}",
            String::from_utf8_lossy(&tar_out.stderr)
        );

        let dest = base.join("installed").join("TinyTeX");
        let msg = extract_bundled_tinytex_to(&archive, &dest).unwrap();
        assert!(msg.contains("offline"));
        assert!(
            dest.join("bin")
                .join("x86_64-linux")
                .join(engine_name)
                .is_file()
        );

        // Segunda chamada não sobrescreve instalação existente
        let msg2 = extract_bundled_tinytex_to(&archive, &dest).unwrap();
        assert!(msg2.contains("preservado"));

        let _ = fs::remove_dir_all(&base);
    }
}
