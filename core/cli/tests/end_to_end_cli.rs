use std::fs::{self, File};
use std::io::Read;
use std::path::PathBuf;
use std::process::Command;
use zip::ZipArchive;

fn cli_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_tex2docx"))
}

fn fixture_minimal() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/01-minimal/main.tex")
}

fn fixture_tikz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/02-graphics-tikz/main.tex")
}

fn fixture_academic() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/03-academic-full/main.tex")
}

fn fixture_advanced() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/04-advanced-templates/main.tex")
}

fn fixture_corporate_report() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/05-corporate-report/main.tex")
}

fn assert_xml_valid(name: &str, bytes: &[u8]) {
    tex2docx_ooxml_emitter::validator::validate_xml(name, bytes).unwrap();
}

#[test]
fn cli_doctor_passes_in_current_environment() {
    let out = Command::new(cli_bin()).arg("doctor").output().unwrap();
    assert!(
        out.status.success(),
        "tex2docx doctor falhou: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("lualatex"));
    assert!(stdout.contains("pandoc"));
}

#[test]
fn cli_inspect_emits_valid_ir_json_for_minimal_fixture() {
    let out = Command::new(cli_bin())
        .arg("inspect")
        .arg(fixture_minimal())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "tex2docx inspect falhou: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let json: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("stdout de inspect deve ser JSON válido");
    assert_eq!(json["schema_version"], "1.0");
    assert_eq!(json["labels"].as_object().unwrap().len(), 4);
}

#[test]
fn cli_compile_builds_valid_docx_end_to_end_from_minimal_fixture() {
    let tmp_dir = std::env::temp_dir().join(format!("tex2docx-cli-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let docx_out = tmp_dir.join("01-minimal.docx");
    let report_out = tmp_dir.join("report.json");

    let out = Command::new(cli_bin())
        .arg("compile")
        .arg(fixture_minimal())
        .arg("-o")
        .arg(&docx_out)
        .arg("--report")
        .arg(&report_out)
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "tex2docx compile falhou!\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(docx_out.is_file());
    assert!(report_out.is_file());

    // Valida integridade ZIP + Tier 0 em TODOS os arquivos internos do .docx
    let file = File::open(&docx_out).unwrap();
    let mut archive = ZipArchive::new(file).expect(".docx gerado deve ser um ZIP íntegro");
    tex2docx_ooxml_emitter::validator::validate_archive(&mut archive).unwrap();
    let mut doc_xml = String::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry
            .name()
            .expect("nome inválido no pacote DOCX")
            .into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        assert_xml_valid(&name, &buf);
        if name == "word/document.xml" {
            doc_xml = String::from_utf8(buf).unwrap();
        }
    }

    // Verifica conteúdo real da fixture 01-minimal no XML do Word
    assert!(doc_xml.contains("<m:oMath>"));
    assert!(doc_xml.contains("<m:oMathPara>"));
    assert!(doc_xml.contains('∫'));
    assert!(doc_xml.contains('π'));
    assert!(doc_xml.contains('α'));
    assert!(doc_xml.contains("SEQ Equation \\* ARABIC"));
    assert!(doc_xml.contains("SEQ Table \\* ARABIC"));
    assert!(doc_xml.contains("REF "));
    assert!(doc_xml.contains("Equações OMML"));

    // Relatório JSON válido e sem erros
    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report_out).unwrap()).unwrap();
    assert!(report.is_array());
    assert!(
        !report
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["severity"] == "error")
    );

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn cli_compile_embeds_tikz_as_svg_blip_plus_png_fallback_with_valid_xml() {
    let tmp_dir =
        std::env::temp_dir().join(format!("tex2docx-cli-tikz-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let docx_out = tmp_dir.join("02-graphics-tikz.docx");
    let report_out = tmp_dir.join("report.json");

    let out = Command::new(cli_bin())
        .arg("compile")
        .arg(fixture_tikz())
        .arg("-o")
        .arg(&docx_out)
        .arg("--report")
        .arg(&report_out)
        .args(["--report-schema", "v2", "--json"])
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "tex2docx compile falhou na fixture TikZ!\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(&report_out).unwrap()).unwrap();
    assert_eq!(
        report,
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    );
    assert_eq!(report["schema_version"], "v2");
    assert_eq!(report["ok"], true);
    assert_eq!(report["opc"]["valid"], true);
    assert_eq!(report["metrics"]["figures"], 2);
    assert_eq!(report["metrics"]["labels"], 4);
    assert!(report["metrics"]["blocks"].as_u64().unwrap() >= 2);
    assert!(report["diagnostics"].is_array());
    for stage in ["frontend", "emission", "validation"] {
        assert!(report["timings_ms"][stage].is_u64());
    }
    let file = File::open(&docx_out).unwrap();
    let mut archive = ZipArchive::new(file).expect(".docx TikZ deve ser um ZIP íntegro");
    tex2docx_ooxml_emitter::validator::validate_archive(&mut archive).unwrap();
    let mut doc_xml = String::new();
    let mut svg_count = 0usize;
    let mut png_count = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry
            .name()
            .expect("nome inválido no pacote DOCX")
            .into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();

        if name.ends_with(".xml") || name.ends_with(".rels") || name.ends_with(".svg") {
            assert_xml_valid(&name, &buf);
        }
        if name.starts_with("word/media/") && name.ends_with(".svg") {
            svg_count += 1;
        } else if name.starts_with("word/media/") && name.ends_with(".png") {
            assert!(buf.starts_with(b"\x89PNG\r\n\x1a\n"));
            png_count += 1;
        } else if name == "word/document.xml" {
            doc_xml = String::from_utf8(buf).unwrap();
        }
    }

    assert_eq!(svg_count, 2, "esperados 2 SVGs embutidos em word/media/");
    assert_eq!(
        png_count, 2,
        "esperados 2 PNGs fallback embutidos em word/media/"
    );
    assert_eq!(
        doc_xml.matches("<asvg:svgBlip").count(),
        2,
        "ambas as figuras devem usar asvg:svgBlip"
    );
    assert_eq!(
        doc_xml.matches("SEQ Figure \\* ARABIC").count(),
        2,
        "ambas as figuras devem possuir campo SEQ Figure"
    );
    assert!(doc_xml.contains("REF "));

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn cli_compile_academic_full_fixture_validates_all_counters_theorems_and_bibtex() {
    let tmp_dir =
        std::env::temp_dir().join(format!("tex2docx-cli-acad-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let docx_out = tmp_dir.join("03-academic-full.docx");
    let report_out = tmp_dir.join("report.json");

    let out = Command::new(cli_bin())
        .arg("compile")
        .arg(fixture_academic())
        .arg("-o")
        .arg(&docx_out)
        .arg("--report")
        .arg(&report_out)
        .args(["--json"])
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "tex2docx compile falhou na fixture acadêmica!\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let summary: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(summary["schema_version"], "v2");
    assert!(summary["metrics"]["equations"].as_u64().unwrap() > 0);
    assert_eq!(
        summary["diagnostics"],
        serde_json::from_slice::<serde_json::Value>(&fs::read(&report_out).unwrap()).unwrap()
    );
    let file = File::open(&docx_out).unwrap();
    let mut archive = ZipArchive::new(file).expect(".docx acadêmico deve ser ZIP íntegro");
    tex2docx_ooxml_emitter::validator::validate_archive(&mut archive).unwrap();
    let mut doc_xml = String::new();
    let mut svg_count = 0usize;
    let mut png_count = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry
            .name()
            .expect("nome inválido no pacote DOCX")
            .into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();

        if name.ends_with(".xml") || name.ends_with(".rels") || name.ends_with(".svg") {
            assert_xml_valid(&name, &buf);
        }
        if name.starts_with("word/media/") && name.ends_with(".svg") {
            svg_count += 1;
        } else if name.starts_with("word/media/") && name.ends_with(".png") {
            png_count += 1;
        } else if name == "word/document.xml" {
            doc_xml = String::from_utf8(buf).unwrap();
        }
    }

    assert_eq!(svg_count, 1);
    assert_eq!(png_count, 1);
    assert_eq!(doc_xml.matches("SEQ Equation \\* ARABIC").count(), 3);
    assert_eq!(doc_xml.matches("SEQ Theorem \\* ARABIC").count(), 2);
    assert_eq!(doc_xml.matches("SEQ Figure \\* ARABIC").count(), 1);
    assert_eq!(doc_xml.matches("SEQ Table \\* ARABIC").count(), 1);
    assert!(doc_xml.contains("Teorema"));
    assert!(doc_xml.contains("Identidade Pitagórica"));
    assert!(doc_xml.contains("Demonstração"));
    assert!(doc_xml.contains("Donald E. Knuth"));
    assert!(doc_xml.contains("Leslie Lamport"));
    assert!(doc_xml.contains("Ulrike Fischer"));
    assert!(
        !doc_xml.contains("\\cite{"),
        "nenhum comando \\cite bruto deve vazar no document.xml"
    );
    assert!(
        !doc_xml.contains('\u{25FB}'),
        "U+25FB (emoji cinza no macOS) deve ser normalizado para □ (U+25A1) em Cambria Math"
    );
    assert!(doc_xml.contains('\u{25A1}'));

    // Valida fidelidade 1:1 com o PDF compilado pelo LuaLaTeX (sem tradução indevida!)
    assert!(
        doc_xml.contains(">Abstract<"),
        "sem babel, deve emitir 'Abstract' fiel ao .tex"
    );
    assert!(
        doc_xml.contains(">Figure <"),
        "sem babel, deve emitir 'Figure' fiel ao .tex"
    );
    assert!(
        doc_xml.contains(">Table <"),
        "sem babel, deve emitir 'Table' fiel ao .tex"
    );
    assert!(
        doc_xml.contains(">References<"),
        "sem babel, deve emitir 'References' fiel ao .tex"
    );
    assert!(
        doc_xml.contains(r#"<w:tblLayout w:type="autofit"/>"#),
        "tabela booktabs deve usar autofit como no LaTeX"
    );
    assert!(
        doc_xml.contains(r#"w:left="2058""#),
        "margem esquerda deve espelhar a geometria real do LuaLaTeX (103.27pt)"
    );
    assert!(doc_xml.contains(r#"<w:footerReference w:type="default" r:id="rId5"/>"#));

    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report_out).unwrap()).unwrap();
    assert!(
        !report
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["severity"] == "error")
    );

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn cli_templates_abnt_and_ieee_compile_advanced_align_and_vmerge_tables() {
    let tmp_dir = std::env::temp_dir().join(format!("tex2docx-cli-tpl-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    let tpl_dir = tmp_dir.join("templates");
    fs::create_dir_all(&tpl_dir).unwrap();

    // 1. Gera os 4 templates de referência (.docx) e valida todos com Tier 0
    let gen_out = Command::new(cli_bin())
        .arg("generate-templates")
        .arg(&tpl_dir)
        .output()
        .unwrap();
    assert!(
        gen_out.status.success(),
        "generate-templates falhou: {}",
        String::from_utf8_lossy(&gen_out.stderr)
    );
    for name in ["default-academic", "abnt", "ieee", "corporate-report"] {
        let bytes = fs::read(tpl_dir.join(format!("{name}.docx"))).unwrap();
        tex2docx_ooxml_emitter::validator::validate_docx(&bytes).unwrap();
    }
    let abnt_tpl = tpl_dir.join("abnt.docx");
    let ieee_tpl = tpl_dir.join("ieee.docx");
    assert!(abnt_tpl.is_file());
    assert!(ieee_tpl.is_file());

    // 2. Compila a mesma fixture avançada com ABNT e IEEE via --template
    let abnt_docx = tmp_dir.join("out-abnt.docx");
    let ieee_docx = tmp_dir.join("out-ieee.docx");

    for (tpl, out_path) in [(&abnt_tpl, &abnt_docx), (&ieee_tpl, &ieee_docx)] {
        let out = Command::new(cli_bin())
            .arg("compile")
            .arg(fixture_advanced())
            .arg("--template")
            .arg(tpl)
            .arg("-o")
            .arg(out_path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "compile com template {:?} falhou!\nstdout: {}\nstderr: {}",
            tpl,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // 3. Inspeciona ambos os .docx com Tier 0 e asserções de layout + align + vMerge
    let read_parts = |path: &PathBuf| -> (String, String) {
        let mut archive = ZipArchive::new(File::open(path).unwrap()).unwrap();
        tex2docx_ooxml_emitter::validator::validate_archive(&mut archive).unwrap();
        let mut doc_xml = String::new();
        let mut styles_xml = String::new();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).unwrap();
            let name = entry
                .name()
                .expect("nome inválido no pacote DOCX")
                .into_owned();
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).unwrap();
            if name.ends_with(".xml") || name.ends_with(".rels") {
                assert_xml_valid(&name, &buf);
            }
            if name == "word/document.xml" {
                doc_xml = String::from_utf8(buf).unwrap();
            } else if name == "word/styles.xml" {
                styles_xml = String::from_utf8(buf).unwrap();
            }
        }
        (doc_xml, styles_xml)
    };

    let (abnt_doc, abnt_styles) = read_parts(&abnt_docx);
    let (ieee_doc, ieee_styles) = read_parts(&ieee_docx);

    // Verifica diferenças reais dos templates aplicados
    assert!(
        abnt_doc.contains(r#"w:left="1701""#),
        "ABNT deve ter margem esquerda 3cm (1701 twips)"
    );
    assert!(
        abnt_styles.contains(r#"w:line="360""#),
        "ABNT deve ter espaçamento 1,5 (360)"
    );
    assert!(
        ieee_doc.contains(r#"<w:cols w:num="2""#),
        "IEEE deve ter layout de 2 colunas"
    );
    assert!(
        ieee_styles.contains(r#"<w:smallCaps/>"#),
        "IEEE deve ter Heading1 em Versalete"
    );

    // Verifica align multi-label (2 numeradas + 1 \nonumber) e operadores avançados OMML
    assert_eq!(
        abnt_doc.matches("SEQ Equation \\* ARABIC").count(),
        2,
        "align com 2 \\label e 1 \\nonumber deve gerar exatamente 2 campos SEQ Equation"
    );
    assert!(abnt_doc.contains("<m:groupChr>"));
    assert!(abnt_doc.contains("<m:limUpp>"));
    assert!(abnt_doc.contains(r#"<m:strikeBLTR m:val="1"/>"#));
    assert!(abnt_doc.contains(r#"\* CHARFORMAT"#));

    // Verifica mesclagem horizontal (gridSpan) E vertical completa (vMerge restart + continuação)
    assert!(abnt_doc.contains(r#"<w:gridSpan w:val="2"/>"#));
    assert!(abnt_doc.contains(r#"<w:vMerge w:val="restart"/>"#));
    assert!(abnt_doc.contains("<w:vMerge/>"));

    // Regressões dos ajustes visuais do Word (IEEE título 1 col, zero indent em célula, espaços em \text{})
    assert!(
        ieee_doc.contains(r#"<w:cols w:num="1"/>"#),
        "IEEE deve colocar Título/Autores em seção de 1 coluna antes das 2 colunas"
    );
    assert!(abnt_doc.contains(r#"w:firstLine="0""#));
    assert!(abnt_doc.contains(" termos"));
    assert!(abnt_doc.contains("parte fixa"));
    assert!(ieee_styles.contains(r#"w:val="pt-BR""#));

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn cli_compile_expands_custom_macros_and_emits_valid_omml_docx() {
    let tmp_dir =
        std::env::temp_dir().join(format!("tex2docx-cli-macros-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let tex_path = tmp_dir.join("main.tex");
    let out_docx = tmp_dir.join("out.docx");
    let report_json = tmp_dir.join("report.json");

    fs::write(
        &tex_path,
        r#"\documentclass{article}
\usepackage{amsmath,amssymb}
\newcommand{\R}{\mathbb{R}}
\newcommand{\norm}[1]{\left\|#1\right\|}
\renewcommand{\vec}[1]{\mathbf{#1}}
\DeclareMathOperator*{\argmax}{arg\,max}
\title{Teste de Macros em DOCX}
\author{Equipe DocTeX}
\begin{document}
\maketitle
\section{Otimização}\label{sec:opt}
Dado $\vec{x} \in \R^n$ com norma $\norm{\vec{x}}$, resolvemos:
\begin{equation}\label{eq:argmax}
\hat{x} = \argmax_{x \in \R^n} f(x)
\end{equation}
\end{document}
"#,
    )
    .unwrap();

    let output = Command::new(cli_bin())
        .arg("compile")
        .arg(&tex_path)
        .arg("-o")
        .arg(&out_docx)
        .arg("--report")
        .arg(&report_json)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "tex2docx compile falhou para documento com macros!\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let mut archive = ZipArchive::new(File::open(&out_docx).unwrap()).unwrap();
    tex2docx_ooxml_emitter::validator::validate_archive(&mut archive).unwrap();
    let mut doc_xml = String::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry
            .name()
            .expect("nome inválido no pacote DOCX")
            .into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            assert_xml_valid(&name, &buf);
        }
        if name == "word/document.xml" {
            doc_xml = String::from_utf8(buf).unwrap();
        }
    }

    assert!(doc_xml.contains("<m:limLow>"));
    assert!(doc_xml.contains("arg\u{2009}max"));
    assert!(doc_xml.contains('ℝ'));
    assert!(doc_xml.contains('‖'));
    assert!(doc_xml.contains("SEQ Equation \\* ARABIC"));

    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report_json).unwrap()).unwrap();
    assert_eq!(
        report.as_array().unwrap().len(),
        0,
        "não deveria haver avisos/erros no relatório: {report}"
    );

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn cli_compile_report_class_with_chapters_toc_pagebreak_and_fancyhdr() {
    let tmp_dir =
        std::env::temp_dir().join(format!("tex2docx-cli-report-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let tex_path = tmp_dir.join("main.tex");
    let out_docx = tmp_dir.join("report.docx");
    let report_json = tmp_dir.join("report.json");

    fs::write(
        &tex_path,
        r#"\documentclass[12pt,a4paper]{report}
\usepackage{booktabs}
\usepackage{fancyhdr}
\pagestyle{fancy}
\fancyhf{}
\lhead{Relatório Técnico DocTeX}
\rhead{\nouppercase{\leftmark}}
\lfoot{Confidencial}
\rfoot{Página \thepage}
\renewcommand{\headrulewidth}{0.4pt}
\title{Relatório Corporativo de Engenharia}
\author{Equipe DocTeX}
\date{2026}
\begin{document}
\maketitle
\tableofcontents
\listoffigures
\listoftables
\newpage
\chapter{Visão Geral}\label{ch:visao}
\section{Contexto}\label{sec:contexto}
Este relatório valida recursos corporativos da classe \texttt{report}.
\begin{table}[ht]
\centering
\caption{Métricas de referência.}\label{tab:metricas}
\begin{tabular}{lr}
\toprule
Indicador & Valor \\
\midrule
Fidelidade & 100\% \\
\bottomrule
\end{tabular}
\end{table}
\clearpage
\chapter{Resultados}\label{ch:resultados}
Conforme o Capítulo~\ref{ch:visao} e a Tabela~\ref{tab:metricas}.
\end{document}
"#,
    )
    .unwrap();

    let output = Command::new(cli_bin())
        .arg("compile")
        .arg(&tex_path)
        .arg("-o")
        .arg(&out_docx)
        .arg("--report")
        .arg(&report_json)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "tex2docx compile falhou para classe report!\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let mut archive = ZipArchive::new(File::open(&out_docx).unwrap()).unwrap();
    tex2docx_ooxml_emitter::validator::validate_archive(&mut archive).unwrap();
    let mut doc_xml = String::new();
    let mut header_xml = String::new();
    let mut footer_xml = String::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry
            .name()
            .expect("nome inválido no pacote DOCX")
            .into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            assert_xml_valid(&name, &buf);
        }
        match name.as_str() {
            "word/document.xml" => doc_xml = String::from_utf8(buf).unwrap(),
            "word/header1.xml" => header_xml = String::from_utf8(buf).unwrap(),
            "word/footer1.xml" => footer_xml = String::from_utf8(buf).unwrap(),
            _ => {}
        }
    }

    assert!(!header_xml.is_empty(), "header1.xml deve existir no DOCX");
    assert!(header_xml.contains("Relatório Técnico DocTeX"));
    assert!(header_xml.contains("STYLEREF 1"));
    assert!(footer_xml.contains("Confidencial"));
    assert!(footer_xml.contains(" PAGE "));

    assert!(doc_xml.contains(r#"TOC \o &quot;1-3&quot; \h \z \u"#));
    assert!(doc_xml.contains(r#"TOC \h \z \c &quot;Figure&quot;"#));
    assert!(doc_xml.contains(r#"TOC \h \z \c &quot;Table&quot;"#));
    assert!(doc_xml.contains(r#"<w:type w:val="nextPage"/>"#));
    assert!(doc_xml.contains("<w:titlePg/>"));
    assert!(doc_xml.contains(r#"<w:pStyle w:val="TOCHeading"/>"#));
    assert!(doc_xml.contains(r"SEQ Table \* ARABIC \s 1"));
    assert!(doc_xml.contains("Chapter "));
    assert!(doc_xml.contains("Visão Geral"));
    assert!(doc_xml.contains("Resultados"));

    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report_json).unwrap()).unwrap();
    assert!(
        !report
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["severity"] == "error"),
        "não deveria haver erros no relatório: {report}"
    );

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn cli_compile_corporate_report_fixture_with_xcolor_longtable_and_profile() {
    let tmp_dir = std::env::temp_dir().join(format!(
        "tex2docx-cli-corp-fixture-e2e-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let out_docx = tmp_dir.join("corporate.docx");
    let report_json = tmp_dir.join("corporate-report.json");

    let output = Command::new(cli_bin())
        .arg("compile")
        .arg(fixture_corporate_report())
        .arg("--profile")
        .arg("corporate")
        .arg("-o")
        .arg(&out_docx)
        .arg("--report")
        .arg(&report_json)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "tex2docx compile falhou na fixture 05-corporate-report!\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let mut archive = ZipArchive::new(File::open(&out_docx).unwrap()).unwrap();
    tex2docx_ooxml_emitter::validator::validate_archive(&mut archive).unwrap();
    let mut doc_xml = String::new();
    let mut styles_xml = String::new();
    let mut header_xml = String::new();
    let mut footer_xml = String::new();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry
            .name()
            .expect("nome inválido no pacote DOCX")
            .into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            assert_xml_valid(&name, &buf);
        }
        match name.as_str() {
            "word/document.xml" => doc_xml = String::from_utf8(buf).unwrap(),
            "word/styles.xml" => styles_xml = String::from_utf8(buf).unwrap(),
            "word/header1.xml" => header_xml = String::from_utf8(buf).unwrap(),
            "word/footer1.xml" => footer_xml = String::from_utf8(buf).unwrap(),
            _ => {}
        }
    }

    // Perfil CorporateReport (Calibri + azul institucional #1F4E79)
    assert!(styles_xml.contains(r#"w:ascii="Calibri""#));
    assert!(styles_xml.contains(r#"w:color w:val="1F4E79""#));

    // Cores xcolor (\textcolor) e sombreamento colortbl (\rowcolor / \cellcolor)
    assert!(doc_xml.contains(r#"<w:color w:val="1F4E79"/>"#));
    assert!(doc_xml.contains(r#"<w:color w:val="B02A37"/>"#));
    assert!(doc_xml.contains(r#"<w:shd w:val="clear" w:color="auto" w:fill="D7DFE7"/>"#));
    assert!(doc_xml.contains(r#"<w:shd w:val="clear" w:color="auto" w:fill="FFFCBF"/>"#));

    // longtable com cabeçalho repetido, proteção contra quebra de linha e sem duplicação de cabeçalho
    assert!(doc_xml.contains("<w:tblHeader/>"));
    assert!(doc_xml.contains("<w:cantSplit/>"));
    assert_eq!(
        doc_xml.matches("Disponibilidade SLA").count(),
        1,
        "linha de dados da longtable deve aparecer uma única vez"
    );
    assert_eq!(
        doc_xml.matches("Indicador</w:t>").count(),
        1,
        "cabeçalho entre \\endfirsthead e \\endhead não deve ser duplicado no corpo"
    );

    // tabularx preservado integralmente
    assert!(doc_xml.contains("Validação XML/OPC nativa multiplataforma"));

    // Estrutura de relatório (TOC, LOT, capítulos localizados e fancyhdr)
    assert!(doc_xml.contains(r#"TOC \o &quot;1-3&quot; \h \z \u"#));
    assert!(doc_xml.contains(r#"TOC \h \z \c &quot;Table&quot;"#));
    assert!(doc_xml.contains(r#"<w:pStyle w:val="TOCHeading"/>"#));
    assert!(doc_xml.contains(r"SEQ Equation \* ARABIC \s 1"));
    assert!(doc_xml.contains(r"SEQ Table \* ARABIC \s 1"));
    assert!(header_xml.contains("Relatório Técnico Corporativo"));
    assert!(header_xml.contains("STYLEREF 1"));
    assert!(footer_xml.contains("Uso Interno"));
    assert!(footer_xml.contains(" PAGE "));

    // Valida também o modo padrão 1:1 fiel ao LaTeX (sem --profile) na fixture 05
    let out_faithful = tmp_dir.join("corporate-faithful.docx");
    let faithful_out = Command::new(cli_bin())
        .arg("compile")
        .arg(fixture_corporate_report())
        .arg("-o")
        .arg(&out_faithful)
        .output()
        .unwrap();
    assert!(
        faithful_out.status.success(),
        "tex2docx compile (modo fiel 1:1) falhou na fixture 05!\nstderr: {}",
        String::from_utf8_lossy(&faithful_out.stderr)
    );
    let mut f_archive = ZipArchive::new(File::open(&out_faithful).unwrap()).unwrap();
    tex2docx_ooxml_emitter::validator::validate_archive(&mut f_archive).unwrap();
    let mut f_doc_xml = String::new();
    let mut f_styles_xml = String::new();
    for i in 0..f_archive.len() {
        let mut entry = f_archive.by_index(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            assert_xml_valid(&name, &buf);
        }
        match name.as_str() {
            "word/document.xml" => f_doc_xml = String::from_utf8(buf).unwrap(),
            "word/styles.xml" => f_styles_xml = String::from_utf8(buf).unwrap(),
            _ => {}
        }
    }
    assert!(
        f_styles_xml.contains("CMU Serif") || f_styles_xml.contains("Times New Roman"),
        "modo fiel 1:1 deve usar fonte serifada do LaTeX"
    );
    assert!(f_doc_xml.contains(r#"<w:vAlign w:val="center"/>"#));
    assert!(f_doc_xml.contains(r#"<w:pgNumType w:start="1"/>"#));
    assert!(f_doc_xml.contains("<w:titlePg/>"));
    assert!(
        f_doc_xml.contains(r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="autofit"/>"#),
        "longtable em modo fiel 1:1 deve usar autofit centralizado"
    );
    assert!(
        f_doc_xml.contains(r#"<w:tblLayout w:type="fixed"/>"#),
        "tabularx em modo fiel 1:1 deve usar largura total com colunas proporcionais"
    );

    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report_json).unwrap()).unwrap();
    assert!(
        !report
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["severity"] == "error"),
        "não deveria haver erros no relatório: {report}"
    );

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn cli_compile_pgfplots_and_external_pdf_vector_as_svg_blip_plus_png() {
    let tmp_dir =
        std::env::temp_dir().join(format!("tex2docx-cli-pgfplots-pdf-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    let figs_dir = tmp_dir.join("figs");
    fs::create_dir_all(&figs_dir).unwrap();

    let sample_pdf =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/01-minimal/main.pdf");
    fs::copy(&sample_pdf, figs_dir.join("chart.pdf")).unwrap();

    let tex_path = tmp_dir.join("main.tex");
    let docx_out = tmp_dir.join("out.docx");
    let report_out = tmp_dir.join("report.json");

    fs::write(
        &tex_path,
        r#"\documentclass[11pt,a4paper]{article}
\usepackage{graphicx}
\usepackage{xcolor}
\usepackage{pgfplots}
\definecolor{brandblue}{HTML}{1F4E79}
\pgfplotsset{
  compat=1.18,
  every axis/.append style={
    grid=major,
  },
}
\graphicspath{{figs/}}
\title{Validação PGFPlots e Vetor PDF}
\author{Equipe DocTeX}
\date{2026}
\begin{document}
\maketitle
\section{Gráficos Vetoriais}
A Figura~\ref{fig:pgf} usa \texttt{pgfplots} e a Figura~\ref{fig:pdf} importa um PDF vetorial.
\begin{figure}[ht]
\centering
\begin{tikzpicture}
\begin{axis}[width=0.8\textwidth,height=4.8cm,xlabel={X},ylabel={Y}]
\addplot[color=brandblue,mark=*] coordinates {(1,2) (2,4) (3,5)};
\end{axis}
\end{tikzpicture}
\caption{Curva em \texttt{pgfplots}.}\label{fig:pgf}
\end{figure}
\begin{figure}[ht]
\centering
\includegraphics[width=0.75\textwidth]{chart}
\caption{Figura externa vetorial PDF.}\label{fig:pdf}
\end{figure}
\end{document}
"#,
    )
    .unwrap();

    let out = Command::new(cli_bin())
        .arg("compile")
        .arg(&tex_path)
        .arg("-o")
        .arg(&docx_out)
        .arg("--report")
        .arg(&report_out)
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "tex2docx compile falhou para pgfplots + PDF!\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let mut archive = ZipArchive::new(File::open(&docx_out).unwrap()).unwrap();
    let mut doc_xml = String::new();
    let mut svg_count = 0usize;
    let mut png_count = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            assert_xml_valid(&name, &buf);
        }
        if name == "word/document.xml" {
            doc_xml = String::from_utf8(buf).unwrap();
        } else if name.starts_with("word/media/") && name.ends_with(".svg") {
            svg_count += 1;
        } else if name.starts_with("word/media/") && name.ends_with(".png") {
            png_count += 1;
        }
    }

    assert_eq!(
        svg_count, 2,
        "ambas as figuras (pgfplots + PDF) devem embutir SVG vetorial"
    );
    assert_eq!(
        png_count, 2,
        "ambas as figuras (pgfplots + PDF) devem embutir PNG fallback"
    );
    assert_eq!(
        doc_xml.matches("<asvg:svgBlip ").count(),
        2,
        "document.xml deve referenciar 2 asvg:svgBlip"
    );

    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report_out).unwrap()).unwrap();
    assert!(
        !report
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["severity"] == "error"),
        "não deveria haver erros no relatório: {report}"
    );

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn report_write_failure_warns_for_legacy_and_fails_for_v2() {
    let dir = std::env::temp_dir().join(format!("tex2docx-report-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for v2 in [false, true] {
        let mut cmd = Command::new(cli_bin());
        cmd.arg("compile")
            .arg(fixture_minimal())
            .args(["--no-tex", "--json", "-o"])
            .arg(dir.join("output.docx"))
            .arg("--report")
            .arg(&dir);
        if v2 {
            cmd.args(["--report-schema", "v2"]);
        }
        let out = cmd.output().unwrap();
        let result: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.success(), !v2);
        assert_eq!(result["ok"], !v2);
        let key = if v2 { "error" } else { "report_warning" };
        assert!(result[key].as_str().unwrap().contains("gravar relatório"));
    }
    fs::remove_file(dir.join("output.docx")).unwrap();
    fs::remove_dir(dir).unwrap();
}
