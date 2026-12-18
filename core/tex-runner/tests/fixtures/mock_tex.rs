// Executável de teste local. Não delega a nenhum programa externo.
use std::{env, fs, process};

fn main() {
    let exe = env::current_exe().unwrap();
    let root = exe.parent().unwrap();
    let installed = root.join("installed");
    let args: Vec<_> = env::args().skip(1).collect();
    if exe.file_stem().unwrap() == "lualatex" {
        assert!(args.iter().any(|a| a == "--no-shell-escape"));
        if !installed.exists() {
            fs::write("main.log", "! LaTeX Error: File `tikz.sty' not found.\n").unwrap();
            fs::write("stale.aux", "partial").unwrap();
            process::exit(1);
        }
        assert!(!std::path::Path::new("stale.aux").exists());
        fs::write("main.log", "retry succeeded").unwrap();
    } else {
        assert_eq!(args[0], "--repository");
        assert_eq!(args[1], "https://mirror.ctan.org/systems/texlive/tlnet");
        match args[2].as_str() {
            "search" => {
                assert_eq!(args[3..], ["--global", "--file", r"/tikz\.sty$"]);
                fs::write(root.join("queried"), "").unwrap();
                println!("pgf:\n\ttexmf-dist/tex/latex/pgf/tikz.sty");
            }
            "install" => {
                assert_eq!(args[3..], ["pgf"]);
                fs::write(installed, "").unwrap();
            }
            _ => panic!("ação não autorizada"),
        }
    }
}
