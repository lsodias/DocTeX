//! CLI oficial `tex2docx` — compilador open-source LaTeX → DOCX.

mod font_fix;
mod report;

use serde_json::json;
use std::time::Instant;
use tex2docx_ooxml_emitter::validator;

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use tex2docx_frontend_tex::{FrontendConfig, compile_tex_to_ir, find_pandoc};
use tex2docx_ir::DiagnosticSeverity;
use tex2docx_ooxml_emitter::{
    EmitConfig, StyleProfile, emit_docx_to_file_with_config, write_reference_template_docx,
};
use tex2docx_tex_runner::{RunnerConfig, distribution, find_lualatex, find_tex_binary, find_tlmgr};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "compile" => cmd_compile(&args[1..]),
        "inspect" => cmd_inspect(&args[1..]),
        "doctor" => cmd_doctor(&args[1..]),
        "validate" => cmd_validate(&args[1..]),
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
  tex2docx compile <arquivo.tex> -o <saida.docx> [--template <ref.docx> | --profile default|abnt|ieee|corporate] [--report <diag.json>] [--report-schema v1|v2] [--no-tex | --install-missing-packages] [--json]\n\
  tex2docx inspect <arquivo.tex> [--no-tex]\n\
  tex2docx generate-templates [diretorio]\n\
  tex2docx install-fonts\n\
  tex2docx validate <arquivo.docx> [--json]\n  tex2docx doctor [--json]\n",
        env!("CARGO_PKG_VERSION")
    );
}

fn failure(command: &str, machine: bool, code: u8, message: impl std::fmt::Display) -> ExitCode {
    if machine {
        println!(
            "{}",
            json!({"command":command,"ok":false,"error":message.to_string()})
        );
    } else {
        eprintln!("Erro: {message}");
    }
    ExitCode::from(code)
}

fn cmd_validate(args: &[String]) -> ExitCode {
    let machine = args.iter().any(|a| a == "--json");
    let mut positional = args.iter().filter(|a| *a != "--json");
    let Some(path) = positional
        .next()
        .filter(|p| !p.starts_with('-') && positional.next().is_none())
    else {
        return failure(
            "validate",
            machine,
            2,
            "use tex2docx validate <arquivo.docx> [--json]",
        );
    };
    let result = fs::File::open(path)
        .map_err(|e| format!("falha ao ler '{path}': {e}"))
        .and_then(validator::validate_reader);
    if machine {
        println!(
            "{}",
            json!({"command":"validate","file":path,"ok":result.is_ok(),"valid":result.is_ok(),"error":result.as_ref().err()})
        );
    } else if let Err(error) = &result {
        eprintln!("Falha na validação de '{path}': {error}");
    } else {
        println!("OK: '{path}' válido (OPC Tier 0).");
    }
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

struct CompileOptions {
    tex_path: PathBuf,
    docx_path: PathBuf,
    report: Option<PathBuf>,
    v2: bool,
    run_tex_engine: bool,
    install_missing_packages: bool,
    emit_cfg: EmitConfig,
}

impl CompileOptions {
    fn parse(args: &[String], machine: bool) -> Result<Self, String> {
        let mut input = None;
        let mut output = None;
        let mut report = None;
        let mut template_path = None;
        let mut profile = None;
        let mut run_tex_engine = true;
        let mut install_missing_packages = false;
        let mut schema = None;
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            let mut value = || {
                iter.next()
                    .filter(|s| !s.is_empty() && !s.starts_with("--") && *s != "-o")
                    .ok_or_else(|| format!("faltou valor após {arg}."))
            };
            match arg.as_str() {
                "--json" => {}
                "--install-missing-packages" => install_missing_packages = true,
                "--no-tex" => run_tex_engine = false,
                "-o" | "--output" => output = Some(PathBuf::from(value()?)),
                "--template" => template_path = Some(PathBuf::from(value()?)),
                "--report" => report = Some(PathBuf::from(value()?)),
                "--profile" => {
                    let val = value()?;
                    profile = Some(StyleProfile::parse(val).ok_or_else(|| {
                        format!("perfil inválido '{val}'. Use default, abnt, ieee ou corporate.")
                    })?);
                }
                "--report-schema" => {
                    let val = value()?;
                    if schema.is_some() || !matches!(val.as_str(), "v1" | "v2") {
                        return Err("informe --report-schema uma vez, com v1 ou v2.".into());
                    }
                    schema = Some(val.as_str());
                }
                flag if flag.starts_with('-') => {
                    return Err(format!("flag desconhecida '{flag}'."));
                }
                path if input.is_none() => input = Some(PathBuf::from(path)),
                path => return Err(format!("argumento posicional inesperado '{path}'.")),
            }
        }
        let Some(tex_path) = input else {
            return Err("informe o arquivo .tex de entrada.".into());
        };
        if install_missing_packages && !run_tex_engine {
            return Err("--install-missing-packages é incompatível com --no-tex.".into());
        }
        if schema.is_some() && report.is_none() && !machine {
            return Err("--report-schema requer --report ou --json.".into());
        }
        let docx_path = output.unwrap_or_else(|| tex_path.with_extension("docx"));
        if report.as_ref() == Some(&docx_path) || report.as_ref() == Some(&tex_path) {
            return Err(
                "o relatório precisa de um caminho diferente da entrada e da saída.".into(),
            );
        }
        Ok(Self {
            tex_path,
            docx_path,
            report,
            v2: schema == Some("v2"),
            run_tex_engine,
            install_missing_packages,
            emit_cfg: EmitConfig {
                profile,
                template_path,
            },
        })
    }
}

fn cmd_compile(args: &[String]) -> ExitCode {
    let machine = args.iter().any(|a| a == "--json");
    let usage = |message: String| failure("compile", machine, 2, message);
    let failed = |message: String| failure("compile", machine, 1, message);
    let CompileOptions {
        tex_path,
        docx_path,
        report,
        v2,
        run_tex_engine,
        install_missing_packages,
        emit_cfg,
    } = match CompileOptions::parse(args, machine) {
        Ok(opts) => opts,
        Err(message) => return usage(message),
    };
    let started = Instant::now();
    let config = FrontendConfig {
        runner: RunnerConfig {
            install_missing_packages,
            ..RunnerConfig::default()
        },
        run_tex_engine,
        ..FrontendConfig::default()
    };
    let mut doc = match compile_tex_to_ir(&tex_path, &config) {
        Ok(doc) => doc,
        Err(e) => return failed(format!("falha na compilação LaTeX → IR: {e}")),
    };
    let frontend = started.elapsed();
    let started = Instant::now();
    let emitted = match emit_docx_to_file_with_config(&doc, &docx_path, &emit_cfg) {
        Ok(result) => result,
        Err(e) => return failed(format!("falha ao emitir .docx: {e}")),
    };
    let emission = started.elapsed();
    doc.diagnostics.extend(emitted.diagnostics);
    let mut summary = serde_json::Value::Null;
    let mut opc = Ok(());
    if machine || v2 {
        let started = Instant::now();
        opc = validator::validate_docx(&emitted.bytes);
        let times = report::Timings {
            frontend,
            emission,
            validation: started.elapsed(),
        };
        summary = report::envelope(&doc, times, &opc);
        summary["output"] = json!(docx_path.to_string_lossy());
        summary["bytes"] = json!(emitted.bytes.len());
    }
    if let Some(path) = report {
        let serialized = if v2 {
            serde_json::to_string_pretty(&summary)
        } else {
            serde_json::to_string_pretty(&doc.diagnostics)
        };
        let saved = serialized
            .map_err(std::io::Error::other)
            .and_then(|data| fs::write(&path, data));
        if let Err(e) = saved {
            let message = format!("falha ao gravar relatório '{}': {e}", path.display());
            if v2 {
                return failed(message);
            }
            eprintln!("Aviso: {message}");
            if machine {
                summary["report_warning"] = json!(message);
            }
        }
    }
    if machine {
        println!("{summary}");
    }
    if let Err(e) = opc {
        if !machine {
            eprintln!("Erro de validação OPC: {e}");
        }
        return ExitCode::FAILURE;
    }
    if machine {
        return ExitCode::SUCCESS;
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
        emitted.bytes.len(),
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
        StyleProfile::CorporateReport,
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

fn cmd_doctor(args: &[String]) -> ExitCode {
    let machine = args.iter().any(|a| a == "--json");
    if args.iter().any(|a| a != "--json") {
        return failure("doctor", machine, 2, "use tex2docx doctor [--json]");
    }
    let engine = find_lualatex(None);
    let dist = engine.as_deref().map(|p| distribution(p).label());
    let tlmgr = engine.as_deref().and_then(find_tlmgr);
    let mut tools = json!({});
    let mut ok = true;
    for (label, found) in [
        ("lualatex", engine),
        ("dvisvgm", find_tex_binary("dvisvgm")),
        ("pandoc", find_pandoc(None)),
    ] {
        ok &= found.is_some();
        if machine {
            tools[label] =
                json!({"found":found.is_some(),"path":found.as_ref().map(|p|p.to_string_lossy())});
        } else if let Some(path) = found {
            println!("[OK]   {label:<10} -> {}", path.display());
        } else {
            println!("[FAIL] {label:<10} -> NÃO ENCONTRADO");
        }
    }
    if !machine {
        println!("Distribuição TeX: {}", dist.unwrap_or("não encontrada"));
        match &tlmgr {
            Some(path) => println!("[OK]   tlmgr      -> {}", path.display()),
            None => println!("[INFO] tlmgr      -> indisponível para o motor ativo (opcional)"),
        }
    }
    if machine {
        tools["tlmgr"] =
            json!({"found":tlmgr.is_some(),"path":tlmgr.as_ref().map(|p|p.to_string_lossy())});
        println!(
            "{}",
            json!({"command":"doctor","distribution":dist,"ok":ok,"tools":tools,"error":(!ok).then_some("ferramentas ausentes")})
        );
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn resolve_user_fonts_dir() -> Option<PathBuf> {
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

fn resolve_user_fonts_dir_for(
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

fn post_install_fonts_hint(os: &str) -> &'static str {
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

/// Instala as fontes OpenType abertas Computer Modern Unicode (`CMU Serif`, `CMU Typewriter Text`,
/// `CMU Sans Serif`) e `Latin Modern Math` (do TeX Live local) no diretório de fontes do usuário
/// para que o Microsoft Word renderize exatamente a mesma fonte dos PDFs LaTeX com suporte nativo
/// a Regular/Bold/Italic/BoldItalic no macOS, Windows e Linux.
fn cmd_install_fonts() -> ExitCode {
    let Some(dest_dir) = resolve_user_fonts_dir() else {
        eprintln!(
            "Erro: não foi possível localizar o diretório de fontes do usuário (verifique HOME, LOCALAPPDATA ou USERPROFILE)."
        );
        return ExitCode::FAILURE;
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
        "\nInstaladas {installed} fontes Computer Modern Unicode + Latin Modern Math em '{}'.\n{}",
        dest_dir.display(),
        post_install_fonts_hint(env::consts::OS)
    );
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_user_fonts_dir_across_operating_systems() {
        let mac =
            resolve_user_fonts_dir_for("macos", Some(OsStr::new("/Users/ana")), None, None, None);
        assert_eq!(
            mac,
            Some(PathBuf::from("/Users/ana").join("Library").join("Fonts"))
        );

        let win_local = resolve_user_fonts_dir_for(
            "windows",
            None,
            Some(OsStr::new(r"C:\Users\ana\AppData\Local")),
            Some(OsStr::new(r"C:\Users\ana")),
            None,
        );
        assert_eq!(
            win_local,
            Some(
                PathBuf::from(r"C:\Users\ana\AppData\Local")
                    .join("Microsoft")
                    .join("Windows")
                    .join("Fonts")
            )
        );

        let win_fallback = resolve_user_fonts_dir_for(
            "windows",
            None,
            None,
            Some(OsStr::new(r"C:\Users\ana")),
            None,
        );
        assert_eq!(
            win_fallback,
            Some(
                PathBuf::from(r"C:\Users\ana")
                    .join("AppData")
                    .join("Local")
                    .join("Microsoft")
                    .join("Windows")
                    .join("Fonts")
            )
        );

        let linux_xdg = resolve_user_fonts_dir_for(
            "linux",
            Some(OsStr::new("/home/ana")),
            None,
            None,
            Some(OsStr::new("/home/ana/.data")),
        );
        assert_eq!(
            linux_xdg,
            Some(PathBuf::from("/home/ana/.data").join("fonts"))
        );

        let linux_home = resolve_user_fonts_dir_for(
            "linux",
            Some(OsStr::new("/home/ana")),
            None,
            None,
            Some(OsStr::new("")),
        );
        assert_eq!(
            linux_home,
            Some(
                PathBuf::from("/home/ana")
                    .join(".local")
                    .join("share")
                    .join("fonts")
            )
        );

        assert_eq!(
            resolve_user_fonts_dir_for("windows", None, None, None, None),
            None
        );
    }

    #[test]
    fn post_install_hint_matches_target_os() {
        assert!(post_install_fonts_hint("macos").contains("Cmd+Q"));
        assert!(!post_install_fonts_hint("windows").contains("Cmd+Q"));
        assert!(post_install_fonts_hint("windows").contains("Windows"));
        assert!(post_install_fonts_hint("linux").contains("fc-cache"));
    }
}
