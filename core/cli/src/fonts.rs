//! Detecção e instalação multiplataforma das fontes Computer Modern Unicode (CMU)
//! e Latin Modern Math a partir do TeX Live local, com normalização OpenType para o Word.

use crate::font_fix;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use tex2docx_tex_runner::find_tex_binary;

/// Conjunto canônico de fontes OpenType usadas pelo perfil fiel 1:1 do DocTeX.
pub const CMU_FONT_FILES: &[&str] = &[
    // Computer Modern Unicode Serif (`CMU Serif`: Roman, Bold, Italic, BoldItalic)
    "cmunrm.otf",
    "cmunbx.otf",
    "cmunti.otf",
    "cmunbi.otf",
    // Computer Modern Unicode Typewriter (`CMU Typewriter Text`: Regular, Bold, Italic, BoldItalic)
    "cmuntt.otf",
    "cmuntb.otf",
    "cmunit.otf",
    "cmuntx.otf",
    // Computer Modern Unicode Sans Serif (`CMU Sans Serif`)
    "cmunss.otf",
    "cmunsx.otf",
    "cmunsi.otf",
    "cmunso.otf",
    // OpenType MATH (`Latin Modern Math`)
    "latinmodern-math.otf",
];

/// Estado de instalação das fontes CMU no diretório pessoal do usuário.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmuFontsStatus {
    pub fonts_dir: Option<String>,
    pub installed_count: usize,
    pub total_count: usize,
    pub missing_files: Vec<String>,
    pub ready: bool,
}

/// Resultado da instalação assistida de fontes CMU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontInstallReport {
    pub fonts_dir: String,
    pub installed: Vec<String>,
    pub missing: Vec<String>,
    pub failed: Vec<String>,
    pub hint: String,
}

pub fn resolve_user_fonts_dir() -> Option<PathBuf> {
    let home = env::var_os("HOME");
    let local_appdata = env::var_os("LOCALAPPDATA");
    let userprofile = env::var_os("USERPROFILE");
    let xdg_data_home = env::var_os("XDG_DATA_HOME");

    resolve_user_fonts_dir_for(
        env::consts::OS,
        home.as_deref(),
        local_appdata.as_deref(),
        userprofile.as_deref(),
        xdg_data_home.as_deref(),
    )
}

pub fn resolve_user_fonts_dir_for(
    os: &str,
    home: Option<&OsStr>,
    local_appdata: Option<&OsStr>,
    userprofile: Option<&OsStr>,
    xdg_data_home: Option<&OsStr>,
) -> Option<PathBuf> {
    let non_empty = |v: Option<&OsStr>| v.filter(|s| !s.is_empty()).map(PathBuf::from);

    match os {
        "macos" => non_empty(home).map(|h| h.join("Library").join("Fonts")),
        "windows" => non_empty(local_appdata)
            .map(|local| local.join("Microsoft").join("Windows").join("Fonts"))
            .or_else(|| {
                non_empty(userprofile).map(|profile| {
                    profile
                        .join("AppData")
                        .join("Local")
                        .join("Microsoft")
                        .join("Windows")
                        .join("Fonts")
                })
            }),
        _ => non_empty(xdg_data_home)
            .map(|xdg| xdg.join("fonts"))
            .or_else(|| non_empty(home).map(|h| h.join(".local").join("share").join("fonts"))),
    }
}

pub fn post_install_fonts_hint(os: &str) -> &'static str {
    match os {
        "macos" => "Feche (Cmd+Q) e reabra o Microsoft Word para ativar as novas fontes.",
        "windows" => {
            "Feche e reabra o Microsoft Word. Se as fontes não aparecerem imediatamente, selecione os arquivos .otf nessa pasta e use 'Instalar' no menu de contexto do Windows."
        }
        _ => {
            "Feche e reabra o LibreOffice ou seu editor de texto (se necessário, execute 'fc-cache -f')."
        }
    }
}

/// Verifica quais fontes CMU já estão presentes no diretório pessoal do usuário.
pub fn inspect_cmu_fonts_status() -> CmuFontsStatus {
    match resolve_user_fonts_dir() {
        Some(dir) => inspect_cmu_fonts_in_dir(&dir),
        None => CmuFontsStatus {
            fonts_dir: None,
            installed_count: 0,
            total_count: CMU_FONT_FILES.len(),
            missing_files: CMU_FONT_FILES.iter().map(|s| (*s).to_string()).collect(),
            ready: false,
        },
    }
}

/// Verifica as fontes CMU dentro de um diretório específico (facilita testes determinísticos).
pub fn inspect_cmu_fonts_in_dir(dir: &Path) -> CmuFontsStatus {
    let mut missing_files = Vec::new();
    let mut installed_count = 0usize;
    for &fname in CMU_FONT_FILES {
        if dir.join(fname).is_file() {
            installed_count += 1;
        } else {
            missing_files.push(fname.to_string());
        }
    }
    CmuFontsStatus {
        fonts_dir: Some(dir.to_string_lossy().into_owned()),
        installed_count,
        total_count: CMU_FONT_FILES.len(),
        ready: missing_files.is_empty(),
        missing_files,
    }
}

/// Diretórios candidatos onde as fontes CMU embutidas pelo instalador do DocTeX podem residir.
pub fn bundled_fonts_dir_candidates(exe_dir: &Path) -> Vec<PathBuf> {
    vec![
        exe_dir.join("bundled").join("fonts"),
        exe_dir.join("resources").join("bundled").join("fonts"),
        exe_dir
            .join("..")
            .join("Resources")
            .join("bundled")
            .join("fonts"),
        exe_dir
            .join("..")
            .join("Resources")
            .join("resources")
            .join("bundled")
            .join("fonts"),
        exe_dir
            .join("..")
            .join("lib")
            .join("DocTeX")
            .join("bundled")
            .join("fonts"),
        exe_dir
            .join("..")
            .join("lib")
            .join("doctex-desktop")
            .join("bundled")
            .join("fonts"),
    ]
}

/// Localiza o diretório de fontes CMU embutidas no pacote do DocTeX, se presente e não vazio.
pub fn find_bundled_fonts_dir() -> Option<PathBuf> {
    let exe_path = env::current_exe().ok()?;
    let exe_dir = exe_path.parent()?;
    bundled_fonts_dir_candidates(exe_dir)
        .into_iter()
        .find(|dir| dir.is_dir() && CMU_FONT_FILES.iter().any(|f| dir.join(f).is_file()))
}

/// Instala as fontes OpenType abertas Computer Modern Unicode (`CMU Serif`, `CMU Typewriter Text`,
/// `CMU Sans Serif`) e `Latin Modern Math` no diretório de fontes do usuário, priorizando fontes
/// embutidas no instalador (100% offline) e usando `kpsewhich` do TeX Live como fallback.
pub fn install_cmu_fonts() -> Result<FontInstallReport, String> {
    let Some(dest_dir) = resolve_user_fonts_dir() else {
        return Err(
            "não foi possível localizar o diretório de fontes do usuário (verifique HOME, LOCALAPPDATA ou USERPROFILE)."
                .to_string(),
        );
    };

    install_cmu_fonts_with_sources(
        &dest_dir,
        find_tex_binary("kpsewhich").as_deref(),
        find_bundled_fonts_dir().as_deref(),
    )
}

pub fn install_cmu_fonts_into(
    dest_dir: &Path,
    kpsewhich: Option<&Path>,
) -> Result<FontInstallReport, String> {
    install_cmu_fonts_with_sources(dest_dir, kpsewhich, None)
}

pub fn install_cmu_fonts_with_sources(
    dest_dir: &Path,
    kpsewhich: Option<&Path>,
    bundled_fonts_dir: Option<&Path>,
) -> Result<FontInstallReport, String> {
    fs::create_dir_all(dest_dir).map_err(|e| {
        format!(
            "erro ao criar diretório de fontes '{}': {e}",
            dest_dir.display()
        )
    })?;

    // Remove eventuais cópias antigas de `lmroman*`/`lmmono*` (cujo `nameID 17` não-padrão confunde o Word)
    if let Ok(entries) = fs::read_dir(dest_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.starts_with("lmroman") || name.starts_with("lmmono") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    let mut installed = Vec::new();
    let mut missing = Vec::new();
    let mut failed = Vec::new();

    for &fname in CMU_FONT_FILES {
        let from_bundle = bundled_fonts_dir
            .map(|dir| dir.join(fname))
            .filter(|p| p.is_file());
        let found = from_bundle.or_else(|| {
            kpsewhich.and_then(|kpse| {
                std::process::Command::new(kpse)
                    .arg(fname)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
                    .filter(|p| p.is_file())
            })
        });

        if let Some(src) = found {
            let dst = dest_dir.join(fname);
            let write_res = fs::read(&src).and_then(|raw| {
                let out_bytes = if fname.starts_with("cmun") {
                    font_fix::normalize_font_for_word(&raw)
                } else {
                    raw
                };
                fs::write(&dst, out_bytes)
            });
            match write_res {
                Ok(_) => installed.push(fname.to_string()),
                Err(e) => failed.push(format!("{fname}: {e}")),
            }
        } else {
            missing.push(fname.to_string());
        }
    }

    if installed.is_empty() {
        return Err(
            "nenhuma fonte Computer Modern Unicode / Latin Modern Math foi localizada no pacote embutido nem no TeX Live."
                .to_string(),
        );
    }

    Ok(FontInstallReport {
        fonts_dir: dest_dir.to_string_lossy().into_owned(),
        installed,
        missing,
        failed,
        hint: post_install_fonts_hint(env::consts::OS).to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspects_missing_and_ready_fonts_in_directory() {
        let dir = env::temp_dir().join(format!(
            "doctex-fonts-status-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();

        let empty = inspect_cmu_fonts_in_dir(&dir);
        assert!(!empty.ready);
        assert_eq!(empty.installed_count, 0);
        assert_eq!(empty.total_count, CMU_FONT_FILES.len());

        for &fname in CMU_FONT_FILES {
            fs::write(dir.join(fname), b"dummy").unwrap();
        }
        let full = inspect_cmu_fonts_in_dir(&dir);
        assert!(full.ready);
        assert_eq!(full.installed_count, CMU_FONT_FILES.len());
        assert!(full.missing_files.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn installs_cmu_fonts_from_bundled_dir_without_kpsewhich() {
        let base = env::temp_dir().join(format!(
            "doctex-bundled-fonts-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let bundled = base.join("bundled_fonts");
        let dest = base.join("user_fonts");
        fs::create_dir_all(&bundled).unwrap();

        for &fname in CMU_FONT_FILES {
            fs::write(bundled.join(fname), b"OTTO-dummy-font").unwrap();
        }

        let report = install_cmu_fonts_with_sources(&dest, None, Some(&bundled)).unwrap();
        assert_eq!(report.installed.len(), CMU_FONT_FILES.len());
        assert!(report.missing.is_empty());
        assert!(report.failed.is_empty());
        assert!(inspect_cmu_fonts_in_dir(&dest).ready);

        let _ = fs::remove_dir_all(&base);
    }
}
