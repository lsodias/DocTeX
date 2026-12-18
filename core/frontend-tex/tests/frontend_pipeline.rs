use serde_json::Value;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use tex2docx_frontend_tex::{
    FrontendConfig, FrontendError, FrontendInput, TexFrontend, compile_tex_to_ir,
    compile_tex_to_ir_with_frontend, preprocess_tex,
};
use tex2docx_ir::{
    Block, DiagnosticSeverity, Document, Inline, RefKind, TextAlign, validate_document,
};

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

#[test]
fn pluggable_tex_frontend_receives_expanded_macros_and_validates_ir() {
    struct MockFrontend {
        captured_tex: RefCell<String>,
        captured_class: RefCell<Option<String>>,
    }

    impl TexFrontend for MockFrontend {
        fn name(&self) -> &'static str {
            "mock"
        }

        fn check_available(&self) -> Result<(), FrontendError> {
            Ok(())
        }

        fn parse_to_ir(&self, input: &FrontendInput<'_>) -> Result<Document, FrontendError> {
            *self.captured_tex.borrow_mut() = input.tex_content.to_string();
            *self.captured_class.borrow_mut() = input.document_class.map(ToString::to_string);

            let mut doc = Document::new();
            doc.metadata.document_class = input.document_class.map(ToString::to_string);
            doc.blocks.push(Block::Paragraph {
                style: None,
                content: vec![Inline::plain("Conteúdo processado via frontend plugável.")],
                span: None,
            });
            Ok(doc)
        }
    }

    let dir = make_temp_project("pluggable-frontend");
    let macros_tex = dir.join("macros.tex");
    let main_tex = dir.join("main.tex");

    fs::write(
        &macros_tex,
        r#"\newcommand{\R}{\mathbb{R}}
\newcommand{\norm}[1]{\left\|#1\right\|}
\DeclareMathOperator*{\argmax}{arg\,max}
"#,
    )
    .unwrap();

    fs::write(
        &main_tex,
        r#"\documentclass{report}
\input{macros}
\begin{document}
Espaço $\R^n$, norma $\norm{x}$ e $\argmax_{x} f(x)$.
\end{document}
"#,
    )
    .unwrap();

    let mock = MockFrontend {
        captured_tex: RefCell::new(String::new()),
        captured_class: RefCell::new(None),
    };
    let cfg = FrontendConfig {
        run_tex_engine: false,
        externalize_graphics: false,
        ..FrontendConfig::default()
    };

    let doc = compile_tex_to_ir_with_frontend(&main_tex, &cfg, &mock)
        .expect("frontend plugável deve compilar sem depender de Pandoc nem LuaLaTeX");

    assert_eq!(mock.name(), "mock");
    assert_eq!(mock.captured_class.borrow().as_deref(), Some("report"));
    let seen = mock.captured_tex.borrow();
    assert!(seen.contains(r"$\mathbb{R}^n$"));
    assert!(seen.contains(r"$\left\|x\right\|$"));
    assert!(seen.contains(r"$\operatorname*{arg\,max}_{x} f(x)$"));
    assert!(!seen.contains("\\newcommand"));
    assert!(!seen.contains("\\DeclareMathOperator"));
    assert_eq!(doc.metadata.document_class.as_deref(), Some("report"));
    assert!(doc.diagnostics.is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compiles_custom_macros_and_math_operators_end_to_end() {
    let dir = make_temp_project("custom-macros-e2e");
    let main_tex = dir.join("main.tex");

    fs::write(
        &main_tex,
        r#"\documentclass{article}
\usepackage{amsmath,amssymb}
\newcommand{\R}{\mathbb{R}}
\newcommand{\norm}[1]{\left\|#1\right\|}
\newcommand{\deriv}[2][x]{\frac{d#2}{d#1}}
\renewcommand{\vec}[1]{\mathbf{#1}}
\DeclareMathOperator{\tr}{tr}
\DeclareMathOperator*{\argmax}{arg\,max}
\title{Macros e Operadores}
\author{Equipe DocTeX}
\begin{document}
\maketitle
\section{Formulação}\label{sec:form}
Seja $\vec{v} \in \R^n$ com norma $\norm{\vec{v}}$ e derivada $\deriv[t]{f}$.
\begin{equation}\label{eq:opt}
\hat{x} = \argmax_{x \in \R^n} \tr(A) - \deriv{f}
\end{equation}
Conforme a Equação~\eqref{eq:opt}.
\end{document}
"#,
    )
    .unwrap();

    let doc = compile_tex_to_ir(&main_tex, &FrontendConfig::default())
        .expect("pipeline completo com macros personalizadas deve compilar");

    validate_document(&doc).expect("IR deve satisfazer todas as invariantes");
    let json_val = serde_json::to_value(&doc).unwrap();
    let schema = load_ir_schema();
    let validator = jsonschema::validator_for(&schema).unwrap();
    assert!(
        validator.validate(&json_val).is_ok(),
        "IR violou ir-v1.schema.json"
    );
    assert!(
        doc.diagnostics.is_empty(),
        "não deveria haver diagnósticos: {:?}",
        doc.diagnostics
    );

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
    assert!(
        inline_maths
            .iter()
            .any(|m| m.contains(r"\mathbf{v}") && m.contains(r"\mathbb{R}^n"))
    );
    assert!(
        inline_maths
            .iter()
            .any(|m| m.contains(r"\left\|\mathbf{v}\right\|"))
    );
    assert!(inline_maths.iter().any(|m| m.contains(r"\frac{df}{dt}")));

    let display_math = doc
        .blocks
        .iter()
        .find_map(|b| match b {
            Block::MathBlock { latex, label, .. } if label.as_deref() == Some("eq:opt") => {
                Some(latex.as_str())
            }
            _ => None,
        })
        .expect("equação eq:opt deve existir");
    assert!(display_math.contains(r"\operatorname*{arg\,max}_{x \in \mathbb{R}^n}"));
    assert!(display_math.contains(r"\operatorname{tr}(A)"));
    assert!(display_math.contains(r"\frac{df}{dx}"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compiles_m13_callouts_tcolorbox_and_fbox_to_valid_ir() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/elements/m13_callouts_tcolorbox/main.tex");
    let doc = compile_tex_to_ir(&fixture, &FrontendConfig::default())
        .expect("micro-fixture M13 (tcolorbox + fbox) deve compilar até IR válida");

    let callouts: Vec<&Block> = doc
        .blocks
        .iter()
        .filter(|b| matches!(b, Block::Callout { .. }))
        .collect();
    assert_eq!(
        callouts.len(),
        3,
        "esperadas 3 caixas (2 tcolorbox + 1 fbox), encontradas: {callouts:#?}"
    );

    match callouts[0] {
        Block::Callout {
            title,
            frame_color,
            bg_color,
            body,
            ..
        } => {
            assert!(title.is_some(), "primeira tcolorbox deve preservar título");
            assert_eq!(frame_color.as_deref(), Some("1F4E79"));
            assert_eq!(bg_color.as_deref(), Some("EBF3FA"));
            assert!(
                body.iter().any(|b| matches!(b, Block::List { .. })),
                "primeira tcolorbox deve preservar lista aninhada"
            );
        }
        _ => unreachable!(),
    }

    match callouts[1] {
        Block::Callout {
            title,
            frame_color,
            bg_color,
            body,
            ..
        } => {
            assert!(title.is_none());
            assert!(frame_color.is_some());
            assert!(bg_color.is_some());
            assert!(
                body.iter().any(|b| matches!(b, Block::MathBlock { .. })),
                "segunda tcolorbox deve preservar MathBlock aninhado"
            );
        }
        _ => unreachable!(),
    }
}
