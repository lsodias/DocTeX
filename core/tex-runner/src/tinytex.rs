//! Recuperação opt-in de dependências por meio do tlmgr da distribuição ativa.
//! O bootstrap da distribuição é separado (scripts/setup_tinytex.py).
use crate::discovery::{Distribution, bundled_perl, distribution, find_tlmgr};
use crate::log_parser::{package_stem, valid_package};
use std::collections::BTreeSet;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const REPOSITORY: &str = "https://mirror.ctan.org/systems/texlive/tlnet";
const MAX_INSTALLS: usize = 5;

enum Action<'a> {
    Search(&'a str),
    Install(&'a str),
}

fn command(manager: &Path, action: Action<'_>) -> Result<Command, String> {
    let mut cmd = if manager.ends_with("tlmgr.pl") {
        let perl = bundled_perl(manager).ok_or("Perl do TeX Live indisponível")?;
        let mut cmd = Command::new(perl);
        cmd.arg(manager);
        cmd
    } else if manager.ends_with("tlmgr") || manager.ends_with("tlmgr.exe") {
        Command::new(manager)
    } else {
        return Err("executável tlmgr inválido".into());
    };
    cmd.args(["--repository", REPOSITORY]);
    match action {
        Action::Search(file) if package_stem(file).is_some() => {
            let pattern = format!("/{}$", file.replace('.', r"\."));
            cmd.args(["search", "--global", "--file", &pattern]);
        }
        Action::Install(package) if valid_package(package) => {
            cmd.args(["install", package]);
        }
        _ => return Err("nome de dependência TeX inválido".into()),
    }
    Ok(cmd)
}

// A busca pode listar vários pacotes ou documentação com o mesmo nome.
// Aceitar apenas um provedor de arquivo instalável em tex/.
fn provider(output: &str, file: &str) -> Result<String, String> {
    let mut candidates = BTreeSet::new();
    let mut current = None;
    for line in output.lines() {
        if !line.starts_with(char::is_whitespace) {
            current = line.strip_suffix(':').filter(|s| valid_package(s));
        } else if let Some(package) = current {
            let path = line.trim();
            if (path.starts_with("tex/") || path.starts_with("texmf-dist/tex/"))
                && path.rsplit('/').next() == Some(file)
            {
                candidates.insert(package);
            }
        }
    }
    if candidates.len() != 1 {
        return Err(format!("tlmgr não encontrou um provedor único para {file}"));
    }
    Ok(candidates.pop_first().unwrap().to_owned())
}

fn execute(mut cmd: Command, engine: &Path) -> Result<String, String> {
    let dir = engine.parent().ok_or("diretório TeX inválido")?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let paths = std::iter::once(dir.to_path_buf())
        .chain(std::env::split_paths(&path).filter(|p| p.is_absolute()));
    cmd.current_dir(dir)
        .env(
            "PATH",
            std::env::join_paths(paths).map_err(|e| e.to_string())?,
        )
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("não foi possível executar tlmgr: {e}"))?;
    let stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut data = Vec::new();
        let mut stream = stdout.take(1024 * 1024);
        stream.read_to_end(&mut data)?;
        io::copy(&mut stream.into_inner(), &mut io::sink())?;
        Ok::<_, io::Error>(data)
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return Err(format!(
                        "tlmgr falhou ({status}). Confira a rede, a versão e as permissões da distribuição ou use TinyTeX pessoal."
                    ));
                }
                break;
            }
            Ok(None) if start.elapsed() < Duration::from_secs(120) => {
                thread::sleep(Duration::from_millis(50))
            }
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(result.err().map_or_else(
                    || "tempo limite do tlmgr excedido".into(),
                    |e| e.to_string(),
                ));
            }
        }
    }
    let bytes = reader
        .join()
        .map_err(|_| "falha na leitura do tlmgr")?
        .map_err(|e| e.to_string())?;
    if bytes.len() >= 1024 * 1024 {
        return Err("saída do tlmgr excede o limite".into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[derive(Default)]
pub(crate) struct Recovery {
    files: BTreeSet<String>,
    packages: BTreeSet<String>,
}

impl Recovery {
    pub fn install(&mut self, engine: &Path, file: &str) -> Result<(), String> {
        if distribution(engine) == Distribution::MiKTeX {
            return Err("MiKTeX não usa tlmgr. Use o MiKTeX Console.".into());
        }
        let manager = find_tlmgr(engine)
            .ok_or("tlmgr indisponível para o LuaLaTeX ativo. Confira tex2docx doctor.")?;
        self.with_manager(file, &manager, |cmd| execute(cmd, engine))
    }

    fn with_manager(
        &mut self,
        file: &str,
        manager: &Path,
        mut run: impl FnMut(Command) -> Result<String, String>,
    ) -> Result<(), String> {
        if self.files.len() >= MAX_INSTALLS || !self.files.insert(file.to_owned()) {
            return Err(format!(
                "limite de tentativas ou dependência repetida: {file}"
            ));
        }
        let output = run(command(manager, Action::Search(file))?)?;
        let package = provider(&output, file)?;
        if !self.packages.insert(package.clone()) {
            return Err(format!("pacote já solicitado: {package}"));
        }
        eprintln!("Instalando {package} para fornecer {file} via tlmgr.");
        run(command(manager, Action::Install(&package))?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_commands_reject_flags_paths_and_shell_syntax() {
        let path = Path::new("bin/tlmgr");
        for bad in [
            "",
            "--all",
            "../x",
            "a;id",
            "a|b",
            "x y",
            "a&b",
            "-repository",
            "https://example.org",
            "x\n",
            "a%v%",
        ] {
            assert!(command(path, Action::Install(bad)).is_err());
            assert!(command(path, Action::Search(&format!("{bad}.sty"))).is_err());
        }
        assert!(command(Path::new("tlmgr.bat"), Action::Install("pgf")).is_err());
        let cmd = command(
            Path::new("TinyTeX/texmf-dist/scripts/texlive/tlmgr.pl"),
            Action::Install("pgf"),
        )
        .unwrap();
        assert_eq!(
            Path::new(cmd.get_program()),
            Path::new("TinyTeX/tlpkg/tlperl/bin/perl.exe")
        );
        assert_eq!(
            cmd.get_args().next().unwrap(),
            "TinyTeX/texmf-dist/scripts/texlive/tlmgr.pl"
        );
    }

    #[test]
    fn resolves_provider_without_network_and_stops_on_repeat() {
        let mut state = Recovery::default();
        let manager = Path::new("dir with spaces/tlmgr");
        let mut args = Vec::new();
        state
            .with_manager("tikz.sty", manager, |cmd| {
                assert_eq!(cmd.get_program(), manager);
                args.push(
                    cmd.get_args()
                        .map(|a| a.to_str().unwrap().to_owned())
                        .collect::<Vec<_>>(),
                );
                Ok("pgf:\n\ttexmf-dist/tex/latex/pgf/tikz.sty\n".into())
            })
            .unwrap();
        assert_eq!(
            args[0],
            [
                "--repository",
                REPOSITORY,
                "search",
                "--global",
                "--file",
                r"/tikz\.sty$"
            ]
        );
        assert_eq!(args[1], ["--repository", REPOSITORY, "install", "pgf"]);
        assert!(
            state
                .with_manager("tikz.sty", manager, |_| panic!())
                .is_err()
        );
    }

    #[test]
    fn ambiguous_or_untrusted_search_results_never_install() {
        for output in [
            "--all:\n tex/x.sty",
            "a:\n tex/x.sty\nb:\n tex/x.sty",
            "a:\n doc/x.sty",
            "a:\n tex/xx.sty",
            "",
        ] {
            let mut calls = 0;
            assert!(
                Recovery::default()
                    .with_manager("x.sty", Path::new("tlmgr"), |_| {
                        calls += 1;
                        Ok(output.into())
                    })
                    .is_err()
            );
            assert_eq!(calls, 1);
        }
    }
}
