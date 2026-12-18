//! Descoberta multiplataforma de binários TeX. O gerenciador deve pertencer ao motor ativo.
use std::env;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribution {
    TinyTeX,
    MacTeX,
    MiKTeX,
    TeXLive,
    Unknown,
}

impl Distribution {
    pub fn label(self) -> &'static str {
        match self {
            Self::TinyTeX => "TinyTeX",
            Self::MacTeX => "MacTeX",
            Self::MiKTeX => "MiKTeX",
            Self::TeXLive => "TeX Live",
            Self::Unknown => "Desconhecida",
        }
    }
}

fn classify(path: &Path) -> Distribution {
    let path = path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let parts: Vec<_> = path.split('/').collect();
    if parts.iter().any(|p| matches!(*p, "tinytex" | ".tinytex")) {
        Distribution::TinyTeX
    } else if parts.contains(&"miktex") {
        Distribution::MiKTeX
    } else if path.starts_with("/library/tex/") || parts.contains(&"mactex") {
        Distribution::MacTeX
    } else if parts.contains(&"texlive") || path == "/usr/bin/lualatex" {
        Distribution::TeXLive
    } else {
        Distribution::Unknown
    }
}

/// Reconhece também links em ~/.local/bin ou /usr/local/bin.
pub fn distribution(engine: &Path) -> Distribution {
    let direct = classify(engine);
    if direct != Distribution::Unknown {
        return direct;
    }
    engine
        .canonicalize()
        .map(|p| classify(&p))
        .unwrap_or(Distribution::Unknown)
}

pub fn find_lualatex(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = override_path {
        return p.is_file().then(|| p.to_path_buf());
    }
    find_tex_binary("lualatex")
}

pub fn find_tex_binary(name: &str) -> Option<PathBuf> {
    if name == "tlmgr" {
        return find_tlmgr(&find_lualatex(None)?);
    }
    let exe = if cfg!(windows) && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .chain(standard_tex_bin_dirs())
        .map(|dir| dir.join(&exe))
        .find(|file| file.is_file())
}

fn tiny_dirs(os: &str, home: &Path, arch: &str) -> Vec<PathBuf> {
    match os {
        "macos" => vec![home.join("Library/TinyTeX/bin/universal-darwin")],
        "windows" => vec![
            home.join("TinyTeX/bin/windows"),
            home.join("TinyTeX/bin/win32"),
        ],
        _ => vec![
            home.join(format!(".TinyTeX/bin/{arch}-linux")),
            home.join(format!(".TinyTeX/bin/{arch}-linuxmusl")),
        ],
    }
}

fn standard_tex_bin_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let os = env::consts::OS;
    let arch = env::consts::ARCH;
    if os == "macos" {
        dirs.push("/Library/TeX/texbin".into());
    }
    if let Some(home) = env::var_os(if os == "windows" { "APPDATA" } else { "HOME" }) {
        dirs.extend(tiny_dirs(os, Path::new(&home), arch));
    }
    if os == "windows" {
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            dirs.push(Path::new(&local).join("Programs/MiKTeX/miktex/bin/x64"));
        }
        if let Some(base) = env::var_os("ProgramFiles") {
            dirs.push(Path::new(&base).join("MiKTeX/miktex/bin/x64"));
        }
    }
    for year in (2022..=2028).rev() {
        match os {
            "windows" => {
                for bin in ["windows", "win32"] {
                    dirs.push(format!("C:/texlive/{year}/bin/{bin}").into());
                }
            }
            "macos" => dirs.push(format!("/usr/local/texlive/{year}/bin/universal-darwin").into()),
            _ => dirs.push(format!("/usr/local/texlive/{year}/bin/{arch}-linux").into()),
        }
    }
    if os == "macos" {
        dirs.push("/opt/homebrew/bin".into());
    }
    if os != "windows" {
        dirs.extend([PathBuf::from("/usr/bin"), PathBuf::from("/usr/local/bin")]);
    }
    dirs
}

// tlmgr.bat exigiria cmd.exe. Usamos o mesmo script Perl com o interpretador
// privado do TeX Live, sem passar argumentos através do shell.
pub(crate) fn bundled_perl(script: &Path) -> Option<PathBuf> {
    Some(script.ancestors().nth(4)?.join("tlpkg/tlperl/bin/perl.exe"))
}

fn manager_in(dir: &Path, windows: bool, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let exe = dir.join(if windows { "tlmgr.exe" } else { "tlmgr" });
    if exists(&exe) {
        return Some(exe);
    }
    if windows {
        let script = dir
            .parent()?
            .parent()?
            .join("texmf-dist/scripts/texlive/tlmgr.pl");
        if exists(&script) && exists(&bundled_perl(&script)?) {
            return Some(script);
        }
    }
    None
}

pub fn find_tlmgr(engine: &Path) -> Option<PathBuf> {
    if !engine.is_absolute() || distribution(engine) == Distribution::MiKTeX {
        return None;
    }
    let resolved = engine.canonicalize().ok();
    let actual = resolved.as_deref().unwrap_or(engine);
    // Uma fachada no PATH pode conter links para distribuições diferentes.
    let manager = manager_in(actual.parent()?, cfg!(windows), Path::is_file)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if manager.metadata().ok()?.permissions().mode() & 0o111 == 0 {
            return None;
        }
    }
    Some(manager)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_active_paths_across_hosts() {
        for (path, expected) in [
            ("/Library/TeX/texbin/lualatex", Distribution::MacTeX),
            (
                "/usr/local/texlive/2026/bin/x86_64-linux/lualatex",
                Distribution::TeXLive,
            ),
            (
                r"C:\texlive\2026\bin\windows\lualatex.exe",
                Distribution::TeXLive,
            ),
            (
                r"C:\Program Files\MiKTeX\miktex\bin\x64\lualatex.exe",
                Distribution::MiKTeX,
            ),
            ("/opt/miktex/bin/lualatex", Distribution::MiKTeX),
            ("/opt/not-tinytex/bin/lualatex", Distribution::Unknown),
        ] {
            assert_eq!(classify(Path::new(path)), expected);
        }
    }

    #[test]
    fn portable_paths_and_managers_are_platform_specific() {
        for (os, arch, suffix) in [
            ("macos", "aarch64", "Library/TinyTeX/bin/universal-darwin"),
            ("linux", "x86_64", ".TinyTeX/bin/x86_64-linux"),
            ("linux", "aarch64", ".TinyTeX/bin/aarch64-linux"),
            ("windows", "x86_64", "TinyTeX/bin/windows"),
        ] {
            let home = Path::new("user space");
            let dir = &tiny_dirs(os, home, arch)[0];
            assert_eq!(dir, &home.join(suffix));
            assert_eq!(classify(dir), Distribution::TinyTeX);
            assert_eq!(
                manager_in(dir, false, |p| p.ends_with("tlmgr")),
                Some(dir.join("tlmgr"))
            );
        }
        let dir = Path::new("TinyTeX/bin/windows");
        assert!(manager_in(dir, true, |p| p.ends_with("tlmgr.bat")).is_none());
        let script = manager_in(dir, true, |p| {
            p.ends_with("tlmgr.pl") || p.ends_with("perl.exe")
        })
        .unwrap();
        assert_eq!(
            bundled_perl(&script).unwrap(),
            Path::new("TinyTeX/tlpkg/tlperl/bin/perl.exe")
        );
    }
}
