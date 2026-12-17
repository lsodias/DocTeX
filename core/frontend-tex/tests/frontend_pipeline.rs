use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use tex2docx_frontend_tex::{FrontendConfig, compile_tex_to_ir, preprocess_tex};
use tex2docx_ir::{Block, DiagnosticSeverity, Inline, RefKind, TextAlign, validate_document};

fn fixture_minimal_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/01-minimal/main.tex")
}

fn load_ir_schema() -> Value {
    let schema_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schemas/ir-v1.schema.json");
    let raw = fs::read_to_string(&schema_path).expect("schema IR v1 deve existir");
    serde_json::from_str(&raw).expect("schema IR v1 deve ser JSON válido")
}

fn make_temp_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tex2docx-fe-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("deve criar pasta temporária");
    dir
}

#[test]
fn minimal_fixture_compiles_to_valid_schema_compliant_canonical_ir() {
    let doc = compile_tex_to_ir(&fixture_minimal_path(), &FrontendConfig::default())
        .expect("pipeline tex-runner + frontend-tex deve compilar 01-minimal");

    // 1. Validação interna + validação formal contra schemas/ir-v1.schema.json
    validate_document(&doc).expect("IR gerada deve respeitar todas as invariantes internas");
    let json_val = serde_json::to_value(&doc).expect("IR deve serializar em JSON");
    let schema = load_ir_schema();
    let validator = jsonschema::validator_for(&schema).expect("schema deve compilar");
    if let Err(err) = validator.validate(&json_val) {
        panic!(
            "IR real da fixture violou ir-v1.schema.json: {err}\n{}",
            doc.to_json_pretty().unwrap()
        );
    }

    // 2. Metadados
    assert_eq!(doc.metadata.document_class.as_deref(), Some("article"));
    assert!(!doc.metadata.title.is_empty());
    assert_eq!(doc.metadata.authors.len(), 1);
    assert_eq!(doc.metadata.authors[0].name, "Equipe tex2docx");
    assert_eq!(doc.metadata.date.as_deref(), Some("2026"));
    assert!(!doc.metadata.abstract_blocks.is_empty());

    // 3. Seções com rótulos preservados
    let headings: Vec<_> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Heading {
                level,
                label,
                numbered,
                ..
            } => Some((*level, label.as_deref(), *numbered)),
            _ => None,
        })
        .collect();
    assert_eq!(
        headings,
        vec![(1, Some("sec:intro"), true), (1, Some("sec:math"), true),]
    );

    // 4. Matemática inline (E = mc^2 e \alpha + \beta = \gamma)
    let inline_maths: Vec<&str> = doc
        .blocks
        .iter()
        .flat_map(|b| match b {
            Block::Paragraph { content, .. } => content.iter().collect::<Vec<_>>(),
            _ => Vec::new(),
        })
        .filter_map(|inl| match inl {
            Inline::MathInline { latex, .. } => Some(latex.as_str()),
            _ => None,
        })
        .collect();
    assert!(inline_maths.contains(&"E = mc^2"));
    assert!(inline_maths.contains(&r"\alpha + \beta = \gamma"));

    // 5. Equação display numerada com ground truth do .aux
    let math_blocks: Vec<_> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::MathBlock {
                environment,
                latex,
                numbered,
                label,
                resolved_number,
                ..
            } => Some((
                environment.as_deref(),
                latex.as_str(),
                *numbered,
                label.as_deref(),
                resolved_number.as_deref(),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(math_blocks.len(), 1);
    let (env, latex, numbered, label, resolved) = math_blocks[0];
    assert_eq!(env, Some("equation"));
    assert!(numbered);
    assert_eq!(label, Some("eq:gauss"));
    assert_eq!(resolved, Some("1"));
    assert!(latex.contains(r"\int_{-\infty}^{+\infty}"));
    assert!(!latex.contains(r"\label{eq:gauss}"));

    // 6. Referências cruzadas enriquecidas pelo .aux (nunca "[eq:gauss]"!)
    let refs: Vec<_> = doc
        .blocks
        .iter()
        .flat_map(|b| match b {
            Block::Paragraph { content, .. } => content.iter().collect::<Vec<_>>(),
            _ => Vec::new(),
        })
        .filter_map(|inl| match inl {
            Inline::CrossRef {
                target_label,
                ref_kind,
                fallback_text,
            } => Some((target_label.as_str(), *ref_kind, fallback_text.as_deref())),
            _ => None,
        })
        .collect();
    assert!(refs.contains(&("eq:gauss", RefKind::Eqref, Some("(1)"))));
    assert!(refs.contains(&("sec:intro", RefKind::Ref, Some("1"))));
    assert!(refs.contains(&("tab:resumo", RefKind::Ref, Some("1"))));

    // 7. Tabela com legenda, booktabs, cabeçalho e alinhamentos
    let table = doc
        .blocks
        .iter()
        .find_map(|b| match b {
            Block::Table {
                label,
                caption,
                booktabs,
                rows,
                ..
            } => Some((label.as_deref(), caption.as_ref(), *booktabs, rows)),
            _ => None,
        })
        .expect("tabela deve estar presente na IR");
    assert_eq!(table.0, Some("tab:resumo"));
    assert!(table.1.is_some());
    assert!(table.2);
    assert_eq!(table.3.len(), 4);
    assert!(table.3[0].is_header);
    assert!(!table.3[1].is_header);
    assert_eq!(table.3[0].cells[0].align, TextAlign::Left);
    assert_eq!(table.3[0].cells[1].align, TextAlign::Center);
    assert_eq!(table.3[0].cells[2].align, TextAlign::Center);

    // 8. Nenhum erro nos diagnósticos
    assert!(
        !doc.diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error),
        "não deveria haver diagnósticos de erro: {:?}",
        doc.diagnostics
    );
}

#[test]
fn expands_multifile_input_and_resolves_aux_labels() {
    let dir = make_temp_project("multifile");
    let sec_dir = dir.join("sections");
    fs::create_dir_all(&sec_dir).unwrap();

    fs::write(
        sec_dir.join("chapter1.tex"),
        r#"\section{Capítulo Incluído}\label{sec:inc}
Texto vindo de outro arquivo com equação~\eqref{eq:inc}.
\begin{equation}\label{eq:inc}
  a^2 + b^2 = c^2
\end{equation}
"#,
    )
    .unwrap();

    let main_tex = dir.join("main.tex");
    fs::write(
        &main_tex,
        r#"\documentclass{article}
\usepackage{amsmath}
\begin{document}
\input{sections/chapter1}
\end{document}
"#,
    )
    .unwrap();

    let doc = compile_tex_to_ir(&main_tex, &FrontendConfig::default())
        .expect("projeto multi-arquivo com \\input deve compilar");

    assert_eq!(
        doc.labels
            .get("sec:inc")
            .map(|l| l.resolved_number.as_str()),
        Some("1")
    );
    assert_eq!(
        doc.labels.get("eq:inc").map(|l| l.resolved_number.as_str()),
        Some("1")
    );
    assert!(doc.blocks.iter().any(|b| matches!(
        b,
        Block::MathBlock {
            label: Some(lbl),
            resolved_number: Some(num),
            ..
        } if lbl == "eq:inc" && num == "1"
    )));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn preprocessor_guards_against_include_cycles() {
    let dir = make_temp_project("cycle");
    let a = dir.join("a.tex");
    let b = dir.join("b.tex");
    fs::write(
        &a,
        "\\documentclass{article}\n\\begin{document}\n\\input{b}\n\\end{document}\n",
    )
    .unwrap();
    fs::write(&b, "Texto em B.\n\\input{a}\n").unwrap();

    let pre = preprocess_tex(&a).expect("ciclo de \\input não deve causar erro fatal");
    assert!(
        pre.diagnostics.iter().any(|d| d.code == "FE010"),
        "esperado diagnóstico FE010 para ciclo de inclusão: {:?}",
        pre.diagnostics
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn emits_explicit_warning_diagnostic_for_unresolved_cross_reference() {
    let dir = make_temp_project("missing-ref");
    let main_tex = dir.join("main.tex");
    fs::write(
        &main_tex,
        r#"\documentclass{article}
\begin{document}
Consulte a Seção~\ref{sec:inexistente}.
\end{document}
"#,
    )
    .unwrap();

    let doc = compile_tex_to_ir(&main_tex, &FrontendConfig::default())
        .expect("referência indefinida não deve travar o frontend");

    assert!(
        doc.diagnostics
            .iter()
            .any(|d| d.code == "FE001" && d.severity == DiagnosticSeverity::Warning),
        "esperado diagnóstico FE001 para referência indefinida: {:?}",
        doc.diagnostics
    );

    let _ = fs::remove_dir_all(&dir);
}
