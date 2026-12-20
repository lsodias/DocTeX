use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tex2docx_ir::{DiagnosticSeverity, LabelKind, is_valid_word_bookmark_id};
use tex2docx_tex_runner::{
    RunnerConfig, RunnerError, find_lualatex, parse_aux, parse_bbl, parse_layout_from_log,
    parse_tex_log, run_tex_ground_truth,
};

fn fixture_minimal_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/01-minimal/main.tex")
}

fn fixture_academic_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/03-academic-full/main.tex")
}

fn make_temp_case_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tex2docx-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("deve criar diretório temporário de teste");
    dir
}

#[test]
fn discovers_lualatex_automatically_on_system() {
    let found = find_lualatex(None);
    assert!(
        found.is_some(),
        "find_lualatex(None) deveria encontrar o LuaLaTeX no sistema"
    );
}

#[test]
fn compiles_minimal_fixture_and_extracts_exact_aux_labels_without_polluting_source() {
    let tex_path = fixture_minimal_path();
    let fixture_dir = tex_path.parent().unwrap();
    let before_entries: std::collections::BTreeSet<_> = fs::read_dir(fixture_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();

    let result = run_tex_ground_truth(&tex_path, &RunnerConfig::default())
        .expect("compilação real da fixture 01-minimal deve passar");

    assert_eq!(result.passes_executed, 2);
    assert!(!result.raw_aux.is_empty());

    // Garante que o diretório-fonte NÃO foi sujado com novos arquivos (.aux/.log/.pdf)
    let after_entries: std::collections::BTreeSet<_> = fs::read_dir(fixture_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(before_entries, after_entries);
    assert!(!fixture_dir.join("main.aux").exists());
    assert!(!fixture_dir.join("main.log").exists());

    // Verifica os 4 rótulos exatos da fixture
    assert_eq!(result.labels.len(), 4);

    let sec_intro = result.labels.get("sec:intro").expect("sec:intro ausente");
    assert_eq!(sec_intro.resolved_number, "1");
    assert_eq!(sec_intro.kind, LabelKind::Section);
    assert!(is_valid_word_bookmark_id(&sec_intro.bookmark_id));

    let sec_math = result.labels.get("sec:math").expect("sec:math ausente");
    assert_eq!(sec_math.resolved_number, "2");
    assert_eq!(sec_math.kind, LabelKind::Section);

    let eq_gauss = result.labels.get("eq:gauss").expect("eq:gauss ausente");
    assert_eq!(eq_gauss.resolved_number, "1");
    assert_eq!(eq_gauss.kind, LabelKind::Equation);
    assert_eq!(eq_gauss.counter_name.as_deref(), Some("Equation"));

    let tab_resumo = result.labels.get("tab:resumo").expect("tab:resumo ausente");
    assert_eq!(tab_resumo.resolved_number, "1");
    assert_eq!(tab_resumo.kind, LabelKind::Table);
    assert_eq!(tab_resumo.counter_name.as_deref(), Some("Table"));
}

#[test]
fn aux_parser_handles_hyperref_nested_braces_and_cleveref() {
    let sample_aux = r#"
\relax
\newlabel{eq:energy}{{2.1}{4}{}{equation.2.1}{}}
\newlabel{app:proof}{{A.2}{12}{Demonstração {Completa}}{section.A.2}{}}
\newlabel{my_unprefixed_result}{{3}{5}}
\newlabel{my_unprefixed_result@cref}{{[theorem][3][]3}{[1][5][]5}}
\newlabel{fig:arch}{{4}{6}{Arquitetura do Sistema\relax }{figure.4}{}}
"#;

    let labels = parse_aux(sample_aux);
    assert_eq!(labels.len(), 4);

    let eq = &labels["eq:energy"];
    assert_eq!(eq.resolved_number, "2.1");
    assert_eq!(eq.kind, LabelKind::Equation);
    assert_eq!(eq.counter_name.as_deref(), Some("Equation"));

    let app = &labels["app:proof"];
    assert_eq!(app.resolved_number, "A.2");
    assert_eq!(app.kind, LabelKind::Section);
    assert_eq!(app.title.as_deref(), Some("Demonstração {Completa}"));

    // Sem prefixo na chave e sem hyperref, mas classificado via cleveref!
    let thm = &labels["my_unprefixed_result"];
    assert_eq!(thm.resolved_number, "3");
    assert_eq!(thm.kind, LabelKind::Theorem);
    assert_eq!(thm.counter_name.as_deref(), Some("Theorem"));

    let fig = &labels["fig:arch"];
    assert_eq!(fig.resolved_number, "4");
    assert_eq!(fig.kind, LabelKind::Figure);
    assert_eq!(fig.title.as_deref(), Some("Arquitetura do Sistema"));
}

#[test]
fn bbl_parser_extracts_standard_and_optional_label_bibitems() {
    let sample_bbl = r#"
\begin{thebibliography}{10}
\bibitem{knuth1984}
Donald~E. Knuth.
\newblock The {\TeX}book, 1984.

\bibitem[Lamport(1994)]{lamport94}
Leslie Lamport.
\newblock \LaTeX: A Document Preparation System.
\end{thebibliography}
"#;

    let entries = parse_bbl(sample_bbl);
    assert_eq!(entries.len(), 2);

    assert_eq!(entries[0].key, "knuth1984");
    assert_eq!(entries[0].label, None);

    assert_eq!(entries[1].key, "lamport94");
    assert_eq!(entries[1].label.as_deref(), Some("Lamport(1994)"));
}

#[test]
fn log_parser_detects_missing_packages_fatal_errors_and_warnings() {
    let sample_log = r#"
! LaTeX Error: File `pacote_inexistente.sty' not found.
l.4 \usepackage{pacote_inexistente}
! Undefined control sequence.
l.19 \comandoquebrado
LaTeX Warning: Reference `eq:faltante' on page 1 undefined on input line 25.
"#;

    let diags = parse_tex_log(sample_log, "main.tex");
    assert_eq!(diags.len(), 3);

    assert_eq!(diags[0].code, "TEX002");
    assert_eq!(diags[0].severity, DiagnosticSeverity::Error);
    assert_eq!(diags[0].span.as_ref().and_then(|s| s.line), Some(4));

    assert_eq!(diags[1].code, "TEX001");
    assert_eq!(diags[1].severity, DiagnosticSeverity::Error);
    assert_eq!(diags[1].span.as_ref().and_then(|s| s.line), Some(19));

    assert_eq!(diags[2].code, "TEX003");
    assert_eq!(diags[2].severity, DiagnosticSeverity::Warning);
}

#[test]
fn security_blocks_write18_and_lua_os_execute() {
    let dir = make_temp_case_dir("sec-write18");
    let marker_w18 = dir.join("pwned_write18.txt");
    let marker_lua = dir.join("pwned_lua.txt");
    let tex_file = dir.join("evil.tex");

    let tex_src = format!(
        r#"\documentclass{{article}}
\begin{{document}}
Teste de segurança.
\immediate\write18{{touch "{}"}}
\directlua{{os.execute('touch "{}"')}}
\end{{document}}
"#,
        marker_w18.display(),
        marker_lua.display()
    );
    fs::write(&tex_file, tex_src).unwrap();

    let config = RunnerConfig {
        passes: 1,
        ..RunnerConfig::default()
    };
    let _ = run_tex_ground_truth(&tex_file, &config);

    assert!(
        !marker_w18.exists(),
        "VULNERABILIDADE: \\write18 conseguiu executar comando no SO!"
    );
    assert!(
        !marker_lua.exists(),
        "VULNERABILIDADE: \\directlua{{os.execute(...)}} conseguiu executar comando no SO!"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn security_enforces_timeout_on_infinite_tex_loop() {
    let dir = make_temp_case_dir("sec-timeout");
    let tex_file = dir.join("infinite.tex");
    fs::write(
        &tex_file,
        r#"\documentclass{article}
\begin{document}
\def\infiniteloop{\infiniteloop}
\infiniteloop
\end{document}
"#,
    )
    .unwrap();

    let config = RunnerConfig {
        passes: 1,
        timeout_per_pass: Duration::from_secs(2),
        ..RunnerConfig::default()
    };

    let started = Instant::now();
    let err = run_tex_ground_truth(&tex_file, &config)
        .expect_err("loop infinito deve ser interrompido por timeout");
    let elapsed = started.elapsed();

    match err {
        RunnerError::Timeout { pass, .. } => assert_eq!(pass, 1),
        other => panic!("esperado RunnerError::Timeout, obtido: {other:?}"),
    }
    assert!(
        elapsed < Duration::from_secs(10),
        "timeout demorou demais para matar o processo: {elapsed:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reports_structured_diagnostics_on_real_latex_syntax_error() {
    let dir = make_temp_case_dir("syntax-error");
    let tex_file = dir.join("broken.tex");
    fs::write(
        &tex_file,
        r#"\documentclass{article}
\begin{document}
Linha válida.
\comandoTotalmenteInexistenteXYZ
\end{document}
"#,
    )
    .unwrap();

    let config = RunnerConfig {
        passes: 1,
        ..RunnerConfig::default()
    };
    let err = run_tex_ground_truth(&tex_file, &config)
        .expect_err("documento com comando inválido deve falhar");

    match err {
        RunnerError::CompilationFailed { diagnostics, .. } => {
            assert!(
                diagnostics.iter().any(|d| d.code == "TEX001"),
                "esperado diagnóstico TEX001, obtido: {diagnostics:?}"
            );
            assert!(
                diagnostics
                    .iter()
                    .any(|d| d.span.as_ref().and_then(|s| s.line) == Some(4)),
                "esperada linha 4 no diagnóstico, obtido: {diagnostics:?}"
            );
        }
        other => panic!("esperado RunnerError::CompilationFailed, obtido: {other:?}"),
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compiles_academic_fixture_with_bibtex_resolving_bibcites_and_rich_bbl() {
    let result = run_tex_ground_truth(&fixture_academic_path(), &RunnerConfig::default())
        .expect("compilação real com BibTeX deve passar");

    assert_eq!(result.bib_engine_used.as_deref(), Some("bibtex"));
    assert_eq!(result.passes_executed, 3);
    assert_eq!(result.bibliography.len(), 3);
    assert_eq!(result.citations.len(), 3);

    assert!(result.citations.contains_key("knuth1984"));
    assert!(result.citations.contains_key("lamport1994"));
    assert!(result.citations.contains_key("fischer2025"));

    // Garante que títulos em itálico no .bbl foram convertidos em TextMark::Italic
    let has_italic_in_bib = result.bibliography.iter().any(|entry| {
        entry.content.iter().any(|inl| {
            matches!(
                inl,
                tex2docx_ir::Inline::Text { marks, .. }
                    if marks.contains(&tex2docx_ir::TextMark::Italic)
            )
        })
    });
    assert!(
        has_italic_in_bib,
        "parser de .bbl deveria preservar itálico dos títulos: {:?}",
        result.bibliography
    );

    // Confere todos os 10 rótulos .aux (3 seções + 2 teoremas + 3 equações + 1 figura + 1 tabela)
    assert_eq!(result.labels["thm:pitagoras"].resolved_number, "1");
    assert_eq!(result.labels["thm:cauchy"].resolved_number, "2");
    assert_eq!(result.labels["eq:pyth"].resolved_number, "1");
    assert_eq!(result.labels["eq:euler"].resolved_number, "2");
    assert_eq!(result.labels["eq:fourier"].resolved_number, "3");
    assert_eq!(result.labels["fig:triangulo"].resolved_number, "1");
    assert_eq!(result.labels["tab:contadores"].resolved_number, "1");
}

#[test]
fn parser_layout_probe_extracts_report_labels() {
    let sample_log = r#"
TEX2DOCX_LAYOUT:paper_w=597.50787pt
TEX2DOCX_LAYOUT:paper_h=845.04684pt
TEX2DOCX_LAYOUT:text_w=390.0pt
TEX2DOCX_LAYOUT:text_h=592.0pt
TEX2DOCX_LAYOUT:margin_l=103.27pt
TEX2DOCX_LAYOUT:margin_t=129.27pt
TEX2DOCX_LAYOUT:twocolumn=0
TEX2DOCX_LAYOUT:chaptername=Capítulo
TEX2DOCX_LAYOUT:contentsname=Sumário
TEX2DOCX_LAYOUT:listfigurename=Lista de Figuras
TEX2DOCX_LAYOUT:listtablename=Lista de Tabelas
"#;

    let layout = parse_layout_from_log(sample_log).expect("layout deve ser extraído do log");
    assert_eq!(layout.chapter_name.as_deref(), Some("Capítulo"));
    assert_eq!(layout.contents_name.as_deref(), Some("Sumário"));
    assert_eq!(
        layout.list_figures_name.as_deref(),
        Some("Lista de Figuras")
    );
    assert_eq!(layout.list_tables_name.as_deref(), Some("Lista de Tabelas"));
}
