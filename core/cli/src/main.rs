//! CLI oficial `tex2docx` — compilador open-source LaTeX → DOCX.

mod font_fix;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use tex2docx_frontend_tex::{FrontendConfig, compile_tex_to_ir, find_pandoc};
use tex2docx_ir::DiagnosticSeverity;
use tex2docx_ooxml_emitter::{
    EmitConfig, StyleProfile, emit_docx_to_file_with_config, write_reference_template_docx,
};
use tex2docx_tex_runner::{find_lualatex, find_tex_binary};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "compile" => cmd_compile(&args[1..]),
        "inspect" => cmd_inspect(&args[1..]),
        "doctor" => cmd_doctor(),
        "generate-templates" => cmd_generate_templates(&args[1..]),
        "install-fonts" => cmd_install_fonts(),
        other => {
            eprintln!("Erro: subcomando desconhecido '{other}'.\n");
            print_usage();
            ExitCode::from(2)
        }
    }
}

fn print_usage() {
    println!(
        "tex2docx v{} — Compilador LaTeX (.tex) para Word (.docx)\n\
\n\
USO:\n\
  tex2docx compile <arquivo.tex> -o <saida.docx> [--template <ref.docx> | --profile default|abnt|ieee] [--report <diag.json>] [--no-tex]\n\
  tex2docx inspect <arquivo.tex> [--no-tex]\n\
  tex2docx generate-templates [diretorio]\n\
  tex2docx install-fonts\n\
  tex2docx doctor\n",
        env!("CARGO_PKG_VERSION")
    );
}

fn cmd_compile(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut report: Option<PathBuf> = None;
    let mut template_path: Option<PathBuf> = None;
    let mut profile: Option<StyleProfile> = None;
    let mut run_tex_engine = true;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                if let Some(val) = args.get(i) {
                    output = Some(PathBuf::from(val));
                } else {
                    eprintln!("Erro: faltou valor após -o/--output.");
                    return ExitCode::from(2);
                }
            }
            "--template" => {
                i += 1;
                if let Some(val) = args.get(i) {
                    template_path = Some(PathBuf::from(val));
                } else {
                    eprintln!("Erro: faltou valor após --template.");
                    return ExitCode::from(2);
                }
            }
            "--profile" => {
                i += 1;
                if let Some(val) = args.get(i) {
                    match StyleProfile::parse(val) {
                        Some(p) => profile = Some(p),
                        None => {
                            eprintln!("Erro: perfil inválido '{val}'. Use: default, abnt ou ieee.");
                            return ExitCode::from(2);
                        }
                    }
                } else {
                    eprintln!("Erro: faltou valor após --profile.");
                    return ExitCode::from(2);
                }
            }
            "--report" => {
                i += 1;
                if let Some(val) = args.get(i) {
                    report = Some(PathBuf::from(val));
                } else {
                    eprintln!("Erro: faltou valor após --report.");
                    return ExitCode::from(2);
                }
            }
            "--no-tex" => {
                run_tex_engine = false;
            }
            arg if arg.starts_with('-') => {
                eprintln!("Erro: flag desconhecida '{arg}'.");
                return ExitCode::from(2);
            }
            arg => {
                if input.is_none() {
                    input = Some(PathBuf::from(arg));
                } else {
                    eprintln!("Erro: argumento posicional inesperado '{arg}'.");
                    return ExitCode::from(2);
                }
            }
        }
        i += 1;
    }

    let Some(tex_path) = input else {
        eprintln!("Erro: informe o arquivo .tex de entrada.");
        return ExitCode::from(2);
    };
    let docx_path = output.unwrap_or_else(|| tex_path.with_extension("docx"));

    let config = FrontendConfig {
        run_tex_engine,
        ..FrontendConfig::default()
    };

    let mut doc = match compile_tex_to_ir(&tex_path, &config) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Erro na compilação LaTeX → IR: {e}");
            return ExitCode::FAILURE;
        }
    };

    let emit_cfg = EmitConfig {
        profile,
        template_path,
    };

    let emit_res = match emit_docx_to_file_with_config(&doc, &docx_path, &emit_cfg) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Erro ao emitir .docx: {e}");
            return ExitCode::FAILURE;
        }
    };

    doc.diagnostics.extend(emit_res.diagnostics);

    if let Some(report_path) = report {
        match serde_json::to_string_pretty(&doc.diagnostics) {
            Ok(json) => {
                if let Err(e) = fs::write(&report_path, json) {
                    eprintln!(
                        "Aviso: falha ao gravar relatório '{}': {e}",
                        report_path.display()
                    );
                }
            }
            Err(e) => eprintln!("Aviso: falha ao serializar relatório: {e}"),
        }
    }

    let warnings = doc
        .diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Warning)
        .count();
    let errors = doc
        .diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Error)
        .count();

    println!(
        "OK: '{}' -> '{}' ({} bytes | {} rótulos .aux | {} avisos | {} erros)",
        tex_path.display(),
        docx_path.display(),
        emit_res.bytes.len(),
        doc.labels.len(),
        warnings,
        errors
    );
    ExitCode::SUCCESS
}

fn cmd_inspect(args: &[String]) -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut run_tex_engine = true;

    for arg in args {
        if arg == "--no-tex" {
            run_tex_engine = false;
        } else if !arg.starts_with('-') && input.is_none() {
            input = Some(PathBuf::from(arg));
        }
    }

    let Some(tex_path) = input else {
        eprintln!("Erro: informe o arquivo .tex para inspeção.");
        return ExitCode::from(2);
    };

    let config = FrontendConfig {
        run_tex_engine,
        ..FrontendConfig::default()
    };

    match compile_tex_to_ir(&tex_path, &config) {
        Ok(doc) => match doc.to_json_pretty() {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("Erro ao serializar IR: {e}");
                ExitCode::FAILURE
            }
        },
        Err(e) => {
            eprintln!("Erro ao inspecionar '{}': {e}", tex_path.display());
            ExitCode::FAILURE
        }
    }
}

fn cmd_generate_templates(args: &[String]) -> ExitCode {
    let target_dir = args
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("templates"));

    for profile in [
        StyleProfile::DefaultAcademic,
        StyleProfile::Abnt,
        StyleProfile::Ieee,
    ] {
        let out_path = target_dir.join(profile.filename());
        if let Err(e) = write_reference_template_docx(profile, &out_path) {
            eprintln!("Erro ao gerar template '{}': {e}", out_path.display());
            return ExitCode::FAILURE;
        }
        println!("Gerado: {}", out_path.display());
    }
    ExitCode::SUCCESS
}

fn cmd_doctor() -> ExitCode {
    let mut ok = true;

    for (label, found) in [
        ("lualatex", find_lualatex(None)),
        ("dvisvgm", find_tex_binary("dvisvgm")),
        ("pandoc", find_pandoc(None)),
    ] {
        match found {
            Some(path) => println!("[OK]   {label:<10} -> {}", path.display()),
            None => {
                println!("[FAIL] {label:<10} -> NÃO ENCONTRADO");
                ok = false;
            }
        }
    }

    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Instala as fontes OpenType abertas Computer Modern Unicode (`CMU Serif`, `CMU Typewriter Text`,
/// `CMU Sans Serif`) e `Latin Modern Math` (do TeX Live local) no diretório de fontes do usuário
/// para que o Microsoft Word renderize exatamente a mesma fonte dos PDFs LaTeX com suporte nativo
/// a Regular/Bold/Italic/BoldItalic no macOS, Windows e Linux.
fn cmd_install_fonts() -> ExitCode {
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        eprintln!("Erro: variável HOME não definida.");
        return ExitCode::FAILURE;
    };

    let dest_dir = if cfg!(target_os = "macos") {
        home.join("Library/Fonts")
    } else {
        home.join(".local/share/fonts")
    };

    if let Err(e) = fs::create_dir_all(&dest_dir) {
        eprintln!(
            "Erro ao criar diretório de fontes '{}': {e}",
            dest_dir.display()
        );
        return ExitCode::FAILURE;
    }

    let font_names = [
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

    let kpsewhich = find_tex_binary("kpsewhich");
    let mut installed = 0usize;

    // Remove eventuais cópias antigas de `lmroman*`/`lmmono*` (cujo `nameID 17` não-padrão confunde o Word)
    if let Ok(entries) = fs::read_dir(&dest_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.starts_with("lmroman") || name.starts_with("lmmono") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    for fname in font_names {
        let found = kpsewhich.as_ref().and_then(|kpse| {
            std::process::Command::new(kpse)
                .arg(fname)
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
                .filter(|p| p.is_file())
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
                Ok(_) => {
                    println!("[OK]   {fname} -> {}", dst.display());
                    installed += 1;
                }
                Err(e) => eprintln!("[FAIL] {fname}: {e}"),
            }
        } else {
            eprintln!("[WARN] {fname} não localizada no TeX Live.");
        }
    }

    if installed == 0 {
        eprintln!("Nenhuma fonte Computer Modern Unicode / Latin Modern Math foi instalada.");
        return ExitCode::FAILURE;
    }

    println!(
        "\nInstaladas {installed} fontes Computer Modern Unicode + Latin Modern Math em '{}'.\nFeche (Cmd+Q) e reabra o Microsoft Word para ativar as novas fontes.",
        dest_dir.display()
    );
    ExitCode::SUCCESS
}
