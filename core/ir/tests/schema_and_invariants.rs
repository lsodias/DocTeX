use serde_json::Value;
use std::path::PathBuf;
use tex2docx_ir::{
    Author, BibliographyEntry, Block, Diagnostic, DiagnosticSeverity, Document, FigureAssets,
    GeneratedListKind, HeaderFooterConfig, Inline, LabelEntry, LabelKind, LayoutMetadata, Metadata,
    RefKind, SCHEMA_VERSION_V1, SourceSpan, TableCell, TableRow, TextAlign, TextMark,
    is_valid_word_bookmark_id, make_bookmark_id, validate_document,
};

fn load_ir_schema() -> Value {
    let schema_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schemas/ir-v1.schema.json");
    let raw = std::fs::read_to_string(&schema_path)
        .unwrap_or_else(|e| panic!("falha ao ler schema {:?}: {e}", schema_path));
    serde_json::from_str(&raw).expect("ir-v1.schema.json deve ser JSON válido")
}

fn build_full_sample_document() -> Document {
    let mut doc = Document::new();
    doc.metadata = Metadata {
        title: vec![Inline::plain("Documento de Teste Completo")],
        subtitle: vec![Inline::plain("Validação da IR Canônica v1")],
        authors: vec![Author {
            name: "Equipe tex2docx".to_string(),
            affiliation: Some("Projeto Open-Source".to_string()),
            email: Some("dev@tex2docx.local".to_string()),
        }],
        date: Some("2026".to_string()),
        language: Some("pt-BR".to_string()),
        abstract_blocks: vec![Block::Paragraph {
            style: None,
            content: vec![
                Inline::plain("Resumo com matemática inline "),
                Inline::MathInline {
                    latex: "E = mc^2".to_string(),
                    mathml: None,
                },
                Inline::plain("."),
            ],
            span: Some(SourceSpan {
                file: Some("main.tex".to_string()),
                line: Some(12),
                column: Some(1),
            }),
        }],
        keywords: vec!["LaTeX".to_string(), "DOCX".to_string(), "OMML".to_string()],
        document_class: Some("article".to_string()),
        layout: Some(LayoutMetadata {
            paper_width_pt: Some(597.5),
            paper_height_pt: Some(845.05),
            text_width_pt: Some(390.0),
            text_height_pt: Some(592.0),
            margin_left_pt: Some(103.27),
            margin_right_pt: Some(104.23),
            margin_top_pt: Some(129.27),
            margin_bottom_pt: Some(123.78),
            parindent_pt: Some(18.0),
            font_size_pt: Some(12.0),
            font_family: Some("lmr".to_string()),
            two_column: false,
            abstract_name: Some("Abstract".to_string()),
            figure_name: Some("Figure".to_string()),
            table_name: Some("Table".to_string()),
            references_name: Some("References".to_string()),
            chapter_name: Some("Capítulo".to_string()),
            contents_name: Some("Sumário".to_string()),
            list_figures_name: Some("Lista de Figuras".to_string()),
            list_tables_name: Some("Lista de Tabelas".to_string()),
            header_footer: Some(HeaderFooterConfig {
                header_left: Some("Relatório Técnico".to_string()),
                header_center: None,
                header_right: Some(r"\leftmark".to_string()),
                footer_left: Some("DocTeX".to_string()),
                footer_center: None,
                footer_right: Some(r"Página \thepage".to_string()),
                header_rule: true,
                footer_rule: false,
                suppress_footer: false,
            }),
        }),
    };

    // Tabela de símbolos (.aux ground truth)
    for (key, kind, number, title) in [
        ("sec:intro", LabelKind::Section, "1", Some("Introdução")),
        ("eq:gauss", LabelKind::Equation, "1", None),
        ("tab:resumo", LabelKind::Table, "1", Some("Resumo")),
        (
            "fig:diagrama",
            LabelKind::Figure,
            "1",
            Some("Diagrama TikZ"),
        ),
        (
            "thm:principal",
            LabelKind::Theorem,
            "1",
            Some("Convergência"),
        ),
    ] {
        doc.labels.insert(
            key.to_string(),
            LabelEntry {
                bookmark_id: make_bookmark_id(key),
                kind,
                counter_name: kind.default_word_seq_name().map(str::to_string),
                resolved_number: number.to_string(),
                resolved_page: Some(1),
                title: title.map(str::to_string),
            },
        );
    }

    doc.blocks = vec![
        Block::Heading {
            level: 1,
            numbered: true,
            label: Some("sec:intro".to_string()),
            content: vec![Inline::plain("Introdução")],
            span: Some(SourceSpan {
                file: Some("main.tex".to_string()),
                line: Some(18),
                column: Some(1),
            }),
        },
        Block::Paragraph {
            style: Some("Normal".to_string()),
            content: vec![
                Inline::Text {
                    text: "Veja a Equação ".to_string(),
                    marks: vec![TextMark::Bold],
                    color: Some("1F4E79".to_string()),
                },
                Inline::CrossRef {
                    target_label: "eq:gauss".to_string(),
                    ref_kind: RefKind::Eqref,
                    fallback_text: Some("(1)".to_string()),
                },
                Inline::plain(", a citação "),
                Inline::Citation {
                    keys: vec!["knuth1984".to_string()],
                    rendered_text: Some("[1]".to_string()),
                },
                Inline::plain(", o link "),
                Inline::Link {
                    url: "https://example.org".to_string(),
                    content: vec![Inline::Text {
                        text: "documentação".to_string(),
                        marks: vec![TextMark::Italic, TextMark::Underline],
                        color: None,
                    }],
                },
                Inline::Footnote {
                    blocks: vec![Block::Paragraph {
                        style: None,
                        content: vec![Inline::plain("Nota de rodapé de teste.")],
                        span: None,
                    }],
                },
            ],
            span: None,
        },
        Block::MathBlock {
            environment: Some("equation".to_string()),
            latex: r"\int_{-\infty}^{+\infty} e^{-x^2}\,dx = \sqrt{\pi}".to_string(),
            mathml: Some("<math><mi>x</mi></math>".to_string()),
            numbered: true,
            label: Some("eq:gauss".to_string()),
            resolved_number: Some("1".to_string()),
            span: Some(SourceSpan {
                file: Some("main.tex".to_string()),
                line: Some(26),
                column: Some(1),
            }),
        },
        Block::List {
            ordered: true,
            items: vec![
                vec![Block::Paragraph {
                    style: None,
                    content: vec![Inline::plain("Primeiro item")],
                    span: None,
                }],
                vec![Block::Paragraph {
                    style: None,
                    content: vec![Inline::plain("Segundo item")],
                    span: None,
                }],
            ],
            span: None,
        },
        Block::Table {
            label: Some("tab:resumo".to_string()),
            caption: Some(vec![Inline::plain("Tabela com células mescladas")]),
            booktabs: true,
            long_table: true,
            full_width: false,
            rows: vec![
                TableRow {
                    is_header: true,
                    shading_hex: Some("E9EFF7".to_string()),
                    cells: vec![TableCell {
                        colspan: 2,
                        rowspan: 1,
                        align: TextAlign::Center,
                        shading_hex: None,
                        blocks: vec![Block::Paragraph {
                            style: None,
                            content: vec![Inline::plain("Cabeçalho Mesclado")],
                            span: None,
                        }],
                    }],
                },
                TableRow {
                    is_header: false,
                    shading_hex: None,
                    cells: vec![
                        TableCell {
                            colspan: 1,
                            rowspan: 1,
                            align: TextAlign::Left,
                            shading_hex: Some("FFF2CC".to_string()),
                            blocks: vec![Block::Paragraph {
                                style: None,
                                content: vec![Inline::plain("OMML")],
                                span: None,
                            }],
                        },
                        TableCell {
                            colspan: 1,
                            rowspan: 1,
                            align: TextAlign::Right,
                            shading_hex: None,
                            blocks: vec![Block::Paragraph {
                                style: None,
                                content: vec![Inline::plain("OK")],
                                span: None,
                            }],
                        },
                    ],
                },
            ],
            span: None,
        },
        Block::Figure {
            label: Some("fig:diagrama".to_string()),
            caption: Some(vec![Inline::plain("Diagrama vetorial TikZ")]),
            width_fraction: Some(0.85),
            assets: FigureAssets {
                svg_path: Some("build/fig1.svg".to_string()),
                fallback_png_path: "build/fig1.png".to_string(),
                width_pt: Some(320.0),
                height_pt: Some(180.0),
            },
            span: None,
        },
        Block::Theorem {
            kind: "Theorem".to_string(),
            title: Some(vec![Inline::plain("Convergência")]),
            numbered: true,
            label: Some("thm:principal".to_string()),
            body: vec![Block::Paragraph {
                style: None,
                content: vec![Inline::plain("Toda sequência convergente é limitada.")],
                span: None,
            }],
            span: None,
        },
        Block::CodeBlock {
            language: Some("rust".to_string()),
            code: "fn main() {}".to_string(),
            caption: Some(vec![Inline::plain("Exemplo de código")]),
            label: None,
            span: None,
        },
        Block::GeneratedList {
            kind: GeneratedListKind::TableOfContents,
            title: Some("Sumário".to_string()),
            span: None,
        },
        Block::GeneratedList {
            kind: GeneratedListKind::ListOfFigures,
            title: None,
            span: None,
        },
        Block::GeneratedList {
            kind: GeneratedListKind::ListOfTables,
            title: None,
            span: None,
        },
        Block::Callout {
            title: Some(vec![Inline::plain("Resumo Técnico")]),
            frame_color: Some("1F4E79".to_string()),
            bg_color: Some("EBF3FA".to_string()),
            label: Some("box:resumo".to_string()),
            compact: false,
            body: vec![Block::Paragraph {
                style: None,
                content: vec![Inline::plain("Conteúdo destacado na caixa.")],
                span: None,
            }],
            span: None,
        },
        Block::PageBreak { span: None },
    ];

    doc.bibliography = vec![BibliographyEntry {
        key: "knuth1984".to_string(),
        label: Some("1".to_string()),
        content: vec![Inline::plain("Donald E. Knuth. The TeXbook, 1984.")],
    }];

    doc.diagnostics = vec![Diagnostic {
        severity: DiagnosticSeverity::Warning,
        code: "W001".to_string(),
        message: "Macro personalizada expandida com fallback".to_string(),
        suggestion: Some("Revise a equação (1) no Word".to_string()),
        span: Some(SourceSpan {
            file: Some("main.tex".to_string()),
            line: Some(26),
            column: Some(3),
        }),
    }];

    doc
}

#[test]
fn full_document_matches_json_schema_and_roundtrips_losslessly() {
    let doc = build_full_sample_document();
    validate_document(&doc).expect("documento completo deve respeitar todas as invariantes");

    let json_text = doc
        .to_json_pretty()
        .expect("serialização JSON deve funcionar");
    let json_value: Value = serde_json::from_str(&json_text).expect("JSON gerado deve ser válido");

    let schema = load_ir_schema();
    let validator = jsonschema::validator_for(&schema).expect("schema IR v1 deve compilar");
    if let Err(err) = validator.validate(&json_value) {
        panic!("JSON emitido não atende schemas/ir-v1.schema.json: {err}\nJSON:\n{json_text}");
    }

    let restored =
        Document::from_json(&json_text).expect("desserialização round-trip deve funcionar");
    assert_eq!(doc, restored);
}

#[test]
fn schema_and_validator_reject_invalid_documents() {
    let schema = load_ir_schema();
    let validator = jsonschema::validator_for(&schema).expect("schema IR v1 deve compilar");

    // 1. Versão de schema incorreta
    let mut bad_version = build_full_sample_document();
    bad_version.schema_version = "2.0".to_string();
    assert!(validate_document(&bad_version).is_err());
    let bad_version_val = serde_json::to_value(&bad_version).unwrap();
    assert!(!validator.is_valid(&bad_version_val));

    // 2. Campo obrigatório ausente (`labels`)
    let mut missing_labels = serde_json::to_value(build_full_sample_document()).unwrap();
    missing_labels.as_object_mut().unwrap().remove("labels");
    assert!(!validator.is_valid(&missing_labels));
    assert!(serde_json::from_value::<Document>(missing_labels).is_err());

    // 3. Campo extra desconhecido (additionalProperties: false / deny_unknown_fields)
    let mut extra_field = serde_json::to_value(build_full_sample_document()).unwrap();
    extra_field
        .as_object_mut()
        .unwrap()
        .insert("campo_inesperado".to_string(), Value::Bool(true));
    assert!(!validator.is_valid(&extra_field));
    assert!(serde_json::from_value::<Document>(extra_field).is_err());

    // 4. Heading level fora de 1..=6
    let mut bad_heading = Document::new();
    bad_heading.blocks.push(Block::Heading {
        level: 7,
        numbered: true,
        label: None,
        content: vec![Inline::plain("Inválido")],
        span: None,
    });
    assert!(validate_document(&bad_heading).is_err());
    assert!(!validator.is_valid(&serde_json::to_value(&bad_heading).unwrap()));

    // 5. TableCell com colspan = 0
    let mut bad_table = Document::new();
    bad_table.blocks.push(Block::Table {
        label: None,
        caption: None,
        booktabs: false,
        long_table: false,
        full_width: false,
        rows: vec![TableRow {
            is_header: false,
            shading_hex: None,
            cells: vec![TableCell {
                colspan: 0,
                rowspan: 1,
                align: TextAlign::Left,
                shading_hex: None,
                blocks: vec![],
            }],
        }],
        span: None,
    });
    assert!(validate_document(&bad_table).is_err());
    assert!(!validator.is_valid(&serde_json::to_value(&bad_table).unwrap()));

    // 5b. Cor hexadecimal inválida em Inline::Text
    let mut bad_color = Document::new();
    bad_color.blocks.push(Block::Paragraph {
        style: None,
        content: vec![Inline::Text {
            text: "Erro".to_string(),
            marks: vec![],
            color: Some("#1F4E79".to_string()), // '#' não permitido; apenas 6 dígitos hex
        }],
        span: None,
    });
    assert!(validate_document(&bad_color).is_err());
    assert!(!validator.is_valid(&serde_json::to_value(&bad_color).unwrap()));

    // 6. Figure com width_fraction fora de 0.05..=1.0 e fallback_png_path vazio
    let mut bad_fig = Document::new();
    bad_fig.blocks.push(Block::Figure {
        label: None,
        caption: None,
        width_fraction: Some(1.5),
        assets: FigureAssets {
            svg_path: None,
            fallback_png_path: "   ".to_string(),
            width_pt: None,
            height_pt: None,
        },
        span: None,
    });
    let fig_errors = validate_document(&bad_fig).unwrap_err();
    assert_eq!(fig_errors.len(), 2);
    assert!(!validator.is_valid(&serde_json::to_value(&bad_fig).unwrap()));

    // 7. SourceSpan com line = 0
    let mut bad_span = Document::new();
    bad_span.blocks.push(Block::Paragraph {
        style: None,
        content: vec![Inline::plain("x")],
        span: Some(SourceSpan {
            file: Some("main.tex".to_string()),
            line: Some(0),
            column: Some(1),
        }),
    });
    assert!(validate_document(&bad_span).is_err());
    assert!(!validator.is_valid(&serde_json::to_value(&bad_span).unwrap()));
}

#[test]
fn bookmark_id_generation_is_deterministic_word_safe_and_collision_resistant() {
    let cases = [
        "eq_gauss",
        "eq:gauss",
        "sec:introdução-geral",
        "fig:gráfico 1 (2026)",
        "123_inicio_numerico",
        "",
        "---:::",
        "sec:um_rotulo_extremamente_longo_que_ultrapassa_facilmente_quarenta_caracteres_no_word_a",
        "sec:um_rotulo_extremamente_longo_que_ultrapassa_facilmente_quarenta_caracteres_no_word_b",
    ];

    for raw in cases {
        let id = make_bookmark_id(raw);
        assert!(
            is_valid_word_bookmark_id(&id),
            "bookmark inválido gerado para '{raw}': '{id}'"
        );
        // Determinismo absoluto
        assert_eq!(id, make_bookmark_id(raw));
    }

    // Evita colisão entre caracteres distintos que normalizam para `_`
    assert_ne!(make_bookmark_id("eq:a-b"), make_bookmark_id("eq:a_b"));
    assert_ne!(make_bookmark_id("eq:a:b"), make_bookmark_id("eq:a-b"));

    // Evita colisão em rótulos longos com o mesmo prefixo
    assert_ne!(
        make_bookmark_id(
            "sec:um_rotulo_extremamente_longo_que_ultrapassa_facilmente_quarenta_caracteres_no_word_a"
        ),
        make_bookmark_id(
            "sec:um_rotulo_extremamente_longo_que_ultrapassa_facilmente_quarenta_caracteres_no_word_b"
        )
    );
}

#[test]
fn validator_detects_duplicate_and_invalid_bookmark_ids() {
    let mut doc = Document::new();
    doc.labels.insert(
        "eq:1".to_string(),
        LabelEntry {
            bookmark_id: "dup_id".to_string(),
            kind: LabelKind::Equation,
            counter_name: Some("Equation".to_string()),
            resolved_number: "1".to_string(),
            resolved_page: None,
            title: None,
        },
    );
    doc.labels.insert(
        "eq:2".to_string(),
        LabelEntry {
            bookmark_id: "dup_id".to_string(),
            kind: LabelKind::Equation,
            counter_name: Some("Equation".to_string()),
            resolved_number: "2".to_string(),
            resolved_page: None,
            title: None,
        },
    );
    let errs = validate_document(&doc).unwrap_err();
    assert!(errs.iter().any(|e| e.message.contains("duplicado")));

    let mut invalid_doc = Document::new();
    invalid_doc.labels.insert(
        "eq:bad".to_string(),
        LabelEntry {
            bookmark_id: "1-invalido-com-hifen".to_string(),
            kind: LabelKind::Equation,
            counter_name: None,
            resolved_number: "1".to_string(),
            resolved_page: None,
            title: None,
        },
    );
    assert!(validate_document(&invalid_doc).is_err());
}

#[test]
fn label_map_serialization_is_deterministic() {
    let mut doc_a = Document::new();
    let mut doc_b = Document::new();
    assert_eq!(doc_a.schema_version, SCHEMA_VERSION_V1);

    let entry = |n: &str| LabelEntry {
        bookmark_id: make_bookmark_id(n),
        kind: LabelKind::Equation,
        counter_name: Some("Equation".to_string()),
        resolved_number: n.to_string(),
        resolved_page: None,
        title: None,
    };

    doc_a.labels.insert("z:last".to_string(), entry("2"));
    doc_a.labels.insert("a:first".to_string(), entry("1"));

    doc_b.labels.insert("a:first".to_string(), entry("1"));
    doc_b.labels.insert("z:last".to_string(), entry("2"));

    assert_eq!(
        doc_a.to_json_pretty().unwrap(),
        doc_b.to_json_pretty().unwrap()
    );
}

#[test]
fn label_kind_maps_default_word_seq_names() {
    assert_eq!(
        LabelKind::Equation.default_word_seq_name(),
        Some("Equation")
    );
    assert_eq!(LabelKind::Figure.default_word_seq_name(), Some("Figure"));
    assert_eq!(LabelKind::Table.default_word_seq_name(), Some("Table"));
    assert_eq!(LabelKind::Theorem.default_word_seq_name(), Some("Theorem"));
    assert_eq!(LabelKind::Listing.default_word_seq_name(), Some("Listing"));
    assert_eq!(LabelKind::Section.default_word_seq_name(), None);
}
