//! Descoberta multiplataforma de binários do ecossistema TeX (macOS, Windows, Linux).

use std::env;
use std::path::{Path, PathBuf};

/// Localiza o executável `lualatex` (ou `override_path` se informado).
pub fn find_lualatex(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = override_path {
        return p.is_file().then(|| p.to_path_buf());
    }
    find_tex_binary("lualatex")
}

/// Localiza um binário TeX (`lualatex`, `dvisvgm`, `bibtex`, `biber`) no `PATH`
/// e nos diretórios padrão de cada sistema operacional (TeX Live, MacTeX, MiKTeX, TinyTeX).
pub fn find_tex_binary(name: &str) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };

    // 1. Procura no PATH atual
    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    // 2. Procura em diretórios padrão do sistema operacional
    for dir in standard_tex_bin_dirs() {
        let candidate = dir.join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

fn standard_tex_bin_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from);

    if cfg!(target_os = "macos") {
        dirs.push(PathBuf::from("/Library/TeX/texbin"));
        if let Some(ref h) = home {
            dirs.push(h.join("Library/TinyTeX/bin/universal-darwin"));
        }
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    } else if cfg!(windows) {
        if let Some(appdata) = env::var_os("APPDATA").map(PathBuf::from) {
            dirs.push(appdata.join("TinyTeX").join("bin").join("windows"));
            dirs.push(appdata.join("TinyTeX").join("bin").join("win32"));
        }
        if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            dirs.push(
                local
                    .join("Programs")
                    .join("MiKTeX")
                    .join("miktex")
                    .join("bin")
                    .join("x64"),
            );
        }
        for year in (2022..=2028).rev() {
            dirs.push(PathBuf::from(format!(r"C:\texlive\{year}\bin\windows")));
            dirs.push(PathBuf::from(format!(r"C:\texlive\{year}\bin\win32")));
        }
    } else {
        // Linux / Unix
        if let Some(ref h) = home {
            dirs.push(h.join(".TinyTeX/bin/x86_64-linux"));
            dirs.push(h.join(".TinyTeX/bin/aarch64-linux"));
        }
        for year in (2022..=2028).rev() {
            dirs.push(PathBuf::from(format!(
                "/usr/local/texlive/{year}/bin/x86_64-linux"
            )));
            dirs.push(PathBuf::from(format!(
                "/usr/local/texlive/{year}/bin/aarch64-linux"
            )));
        }
        dirs.push(PathBuf::from("/usr/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    }

    dirs
}
