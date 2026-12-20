//! Testes de contrato de aninhamento entre elementos textuais (ADR 0003).
//!
//! Validam interações críticas entre módulos OOXML (M01, M02, M05, M11, M14, M17, M19, M20)
//! garantindo integridade OPC, validade XML nativa e conformidade
//! estrutural ECMA-376 mesmo sob composições aninhadas.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use tex2docx_ir::{
    Block, Document, GeneratedListKind, Inline, LabelEntry, LabelKind, LayoutMetadata, Metadata,
    RefKind, TableCell, TableRow, TextAlign, TextMark, make_bookmark_id,
};
use tex2docx_ooxml_emitter::emit_docx_bytes;
use zip::ZipArchive;

fn emit_and_extract_xml_parts(doc: &Document) -> BTreeMap<String, String> {
    let emitted = emit_docx_bytes(doc).expect("emissão DOCX deve funcionar");
    let mut archive = ZipArchive::new(Cursor::new(emitted.bytes)).expect("ZIP deve ser válido");
    tex2docx_ooxml_emitter::validator::validate_archive(&mut archive).unwrap();
    let mut parts = BTreeMap::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry
            .name()
            .expect("nome inválido no pacote DOCX")
            .into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            parts.insert(name, String::from_utf8(buf).unwrap());
        }
    }
    parts
}

#[test]
fn footnote_with_multiple_blocks_and_list_inside_table_cell() {
    let mut doc = Document::new();
    doc.blocks = vec![Block::Table {
        label: Some("tab:nested".to_string()),
        caption: Some(vec![Inline::plain("Tabela com nota de rodapé rica")]),
        booktabs: true,
        long_table: false,
        full_width: true,
        rows: vec![
            TableRow {
                is_header: true,
                shading_hex: Some("D9E2EC".to_string()),
                cells: vec![TableCell {
                    colspan: 1,
                    rowspan: 1,
                    align: TextAlign::Left,
                    shading_hex: None,
                    blocks: vec![Block::Paragraph {
                        style: None,
                        content: vec![Inline::plain("Indicador")],
                        span: None,
                    }],
                }],
            },
            TableRow {
                is_header: false,
                shading_hex: None,
                cells: vec![TableCell {
                    colspan: 1,
                    rowspan: 1,
                    align: TextAlign::Left,
                    shading_hex: None,
                    blocks: vec![Block::Paragraph {
                        style: None,
                        content: vec![
                            Inline::plain("Taxa "),
                            Inline::MathInline {
                                latex: r"\eta = 99\%".to_string(),
                                mathml: None,
                            },
                            Inline::Footnote {
                                blocks: vec![
                                    Block::Paragraph {
                                        style: None,
                                        content: vec![
                                            Inline::plain("Nota com fórmula "),
                                            Inline::MathInline {
                                                latex: r"x^2 + y^2".to_string(),
                                                mathml: None,
                                            },
                                        ],
                                        span: None,
                                    },
                                    Block::List {
                                        ordered: false,
                                        items: vec![vec![Block::Paragraph {
                                            style: None,
                                            content: vec![Inline::plain("Item dentro da nota")],
                                            span: None,
                                        }]],
                                        span: None,
                                    },
                                ],
                            },
                        ],
                        span: None,
                    }],
                }],
            },
        ],
        span: None,
    }];

    let parts = emit_and_extract_xml_parts(&doc);
    let doc_xml = &parts["word/document.xml"];
    let footnotes_xml = &parts["word/footnotes.xml"];

    assert!(
        doc_xml.contains(r#"<w:footnoteReference w:id="1"/>"#),
        "célula de tabela deve emitir referência para a nota de rodapé 1"
    );
    assert!(
        doc_xml.contains("<m:oMath>"),
        "célula de tabela deve preservar OMML inline"
    );
    assert!(
        footnotes_xml.contains("<m:oMath>"),
        "word/footnotes.xml deve preservar OMML inline dentro da nota"
    );
    assert!(
        footnotes_xml.contains(r#"<w:numId w:val="1"/>"#),
        "word/footnotes.xml deve suportar lista aninhada dentro de nota de rodapé"
    );
    assert!(
        footnotes_xml.contains("Item dentro da nota"),
        "texto do item da lista na nota de rodapé deve estar presente"
    );
}

#[test]
fn inline_math_inside_heading_flattens_cleanly_in_toc_preview() {
    let mut doc = Document::new();
    doc.metadata.document_class = Some("article".to_string());
    doc.labels.insert(
        "sec:euler".to_string(),
        LabelEntry {
            bookmark_id: make_bookmark_id("sec:euler"),
            kind: LabelKind::Section,
            counter_name: None,
            resolved_number: "1".to_string(),
            resolved_page: Some(2),
            title: Some("Identidade de Euler".to_string()),
        },
    );
    doc.blocks = vec![
        Block::GeneratedList {
            kind: GeneratedListKind::TableOfContents,
            title: None,
            span: None,
        },
        Block::Heading {
            level: 1,
            numbered: true,
            label: Some("sec:euler".to_string()),
            content: vec![
                Inline::plain("Identidade "),
                Inline::MathInline {
                    latex: r"e^{i\pi} + 1 = 0".to_string(),
                    mathml: None,
                },
            ],
            span: None,
        },
    ];

    let parts = emit_and_extract_xml_parts(&doc);
    let doc_xml = &parts["word/document.xml"];

    assert!(
        doc_xml.contains(r#"<w:pStyle w:val="TOCHeading"/>"#),
        "título do TOC deve usar TOCHeading isolado"
    );
    assert!(
        doc_xml.contains("Identidade e^{i\\pi} + 1 = 0"),
        "prévia do TOC deve achatar fórmula inline do título sem quebrar o campo"
    );
    assert!(
        doc_xml.contains("<m:oMath>"),
        "heading real deve manter OMML nativo"
    );
}

#[test]
fn report_chapter_scoped_seq_fields_preserve_compound_numbers_and_refs() {
    let mut doc = Document::new();
    doc.metadata = Metadata {
        title: vec![Inline::plain("Relatório Técnico")],
        document_class: Some("report".to_string()),
        layout: Some(LayoutMetadata {
            chapter_name: Some("Chapter".to_string()),
            table_name: Some("Table".to_string()),
            ..LayoutMetadata::default()
        }),
        ..Metadata::default()
    };

    for (key, kind, num) in [
        ("ch:1", LabelKind::Section, "1"),
        ("eq:roi", LabelKind::Equation, "1.1"),
        ("tab:kpi", LabelKind::Table, "1.1"),
    ] {
        doc.labels.insert(
            key.to_string(),
            LabelEntry {
                bookmark_id: make_bookmark_id(key),
                kind,
                counter_name: kind.default_word_seq_name().map(str::to_string),
                resolved_number: num.to_string(),
                resolved_page: Some(2),
                title: None,
            },
        );
    }

    doc.blocks = vec![
        Block::GeneratedList {
            kind: GeneratedListKind::TableOfContents,
            title: None,
            span: None,
        },
        Block::Heading {
            level: 1,
            numbered: true,
            label: Some("ch:1".to_string()),
            content: vec![Inline::plain("Sumário Executivo")],
            span: None,
        },
        Block::Paragraph {
            style: None,
            content: vec![
                Inline::plain("Veja "),
                Inline::CrossRef {
                    target_label: "eq:roi".to_string(),
                    ref_kind: RefKind::Eqref,
                    fallback_text: Some("(1.1)".to_string()),
                },
                Inline::plain(" e Tabela "),
                Inline::CrossRef {
                    target_label: "tab:kpi".to_string(),
                    ref_kind: RefKind::Ref,
                    fallback_text: Some("1.1".to_string()),
                },
            ],
            span: None,
        },
        Block::MathBlock {
            environment: Some("equation".to_string()),
            latex: r"R = \frac{a}{b}".to_string(),
            mathml: None,
            numbered: true,
            label: Some("eq:roi".to_string()),
            resolved_number: Some("1.1".to_string()),
            span: None,
        },
        Block::Table {
            label: Some("tab:kpi".to_string()),
            caption: Some(vec![Inline::plain("KPIs do capítulo")]),
            booktabs: true,
            long_table: true,
            full_width: false,
            rows: vec![TableRow {
                is_header: true,
                shading_hex: None,
                cells: vec![TableCell {
                    colspan: 1,
                    rowspan: 1,
                    align: TextAlign::Left,
                    shading_hex: None,
                    blocks: vec![Block::Paragraph {
                        style: None,
                        content: vec![Inline::plain("Coluna")],
                        span: None,
                    }],
                }],
            }],
            span: None,
        },
    ];

    let parts = emit_and_extract_xml_parts(&doc);
    let doc_xml = &parts["word/document.xml"];
    let styles_xml = &parts["word/styles.xml"];

    assert!(
        doc_xml.contains(r"SEQ Equation \* ARABIC \s 1"),
        "equação em report com número 1.1 deve usar SEQ com \\s 1"
    );
    assert!(
        doc_xml.contains(r"SEQ Table \* ARABIC \s 1"),
        "tabela em report com número 1.1 deve usar SEQ com \\s 1"
    );
    assert!(
        doc_xml.contains(&format!("REF {} \\h", make_bookmark_id("eq:roi"))),
        "referência cruzada deve apontar para o bookmark da equação"
    );
    assert!(
        doc_xml.contains(&format!("REF {} \\h", make_bookmark_id("tab:kpi"))),
        "referência cruzada deve apontar para o bookmark da tabela"
    );
    assert!(
        styles_xml.contains(r#"w:styleId="TOCHeading""#),
        "styles.xml deve definir TOCHeading para isolar Contents/List of Tables do STYLEREF 1"
    );
}

#[test]
fn theorem_with_nested_display_math_and_proof_emits_valid_ooxml() {
    let mut doc = Document::new();
    doc.labels.insert(
        "thm:pyth".to_string(),
        LabelEntry {
            bookmark_id: make_bookmark_id("thm:pyth"),
            kind: LabelKind::Theorem,
            counter_name: Some("Theorem".to_string()),
            resolved_number: "1".to_string(),
            resolved_page: Some(1),
            title: Some("Pitágoras".to_string()),
        },
    );
    doc.blocks = vec![
        Block::Theorem {
            kind: "Teorema".to_string(),
            title: Some(vec![Inline::plain("Pitágoras")]),
            numbered: true,
            label: Some("thm:pyth".to_string()),
            body: vec![
                Block::Paragraph {
                    style: None,
                    content: vec![Inline::plain("Para todo triângulo retângulo:")],
                    span: None,
                },
                Block::MathBlock {
                    environment: Some("equation*".to_string()),
                    latex: "a^2 + b^2 = c^2".to_string(),
                    mathml: None,
                    numbered: false,
                    label: None,
                    resolved_number: None,
                    span: None,
                },
            ],
            span: None,
        },
        Block::Theorem {
            kind: "Demonstração".to_string(),
            title: None,
            numbered: false,
            label: None,
            body: vec![Block::Paragraph {
                style: None,
                content: vec![Inline::plain("Segue por semelhança de triângulos.")],
                span: None,
            }],
            span: None,
        },
    ];

    let parts = emit_and_extract_xml_parts(&doc);
    let doc_xml = &parts["word/document.xml"];

    assert!(doc_xml.contains(r"SEQ Theorem \* ARABIC"));
    assert!(doc_xml.contains("Pitágoras"));
    assert!(doc_xml.contains("<m:oMathPara><m:oMath>"));
    assert!(doc_xml.contains("Demonstração"));
}

#[test]
fn table_cell_with_empty_or_non_paragraph_content_always_closes_with_paragraph() {
    let mut doc = Document::new();
    doc.blocks = vec![Block::Table {
        label: None,
        caption: None,
        booktabs: true,
        long_table: false,
        full_width: false,
        rows: vec![TableRow {
            is_header: false,
            shading_hex: None,
            cells: vec![
                TableCell {
                    colspan: 1,
                    rowspan: 1,
                    align: TextAlign::Left,
                    shading_hex: None,
                    blocks: vec![],
                },
                TableCell {
                    colspan: 1,
                    rowspan: 1,
                    align: TextAlign::Center,
                    shading_hex: None,
                    blocks: vec![Block::MathBlock {
                        environment: Some("equation*".to_string()),
                        latex: "x = 1".to_string(),
                        mathml: None,
                        numbered: false,
                        label: None,
                        resolved_number: None,
                        span: None,
                    }],
                },
            ],
        }],
        span: None,
    }];

    let parts = emit_and_extract_xml_parts(&doc);
    let doc_xml = &parts["word/document.xml"];

    // Todo `</w:tc>` precisa ser precedido por `</w:p>` ou `<w:p/>` no padrão ECMA-376
    assert!(
        doc_xml.contains("<w:p/></w:tc>"),
        "célula vazia deve encerrar com <w:p/> obrigatório antes de </w:tc>"
    );
    assert!(
        doc_xml.contains("</w:p>\n</w:tc>"),
        "célula com MathBlock deve encerrar com </w:p> antes de </w:tc>"
    );
}

#[test]
fn callout_with_title_list_math_and_footnote_passes_opc_validator() {
    let mut doc = Document::new();
    doc.labels.insert(
        "box:nota".to_string(),
        LabelEntry {
            bookmark_id: make_bookmark_id("box:nota"),
            kind: LabelKind::Other,
            counter_name: None,
            resolved_number: "1".to_string(),
            resolved_page: Some(1),
            title: Some("Nota Importante".to_string()),
        },
    );
    doc.blocks = vec![
        Block::Heading {
            level: 1,
            numbered: true,
            label: None,
            content: vec![Inline::plain("Seção Sem Label")],
            span: None,
        },
        Block::Callout {
            title: Some(vec![
                Inline::plain("Resumo "),
                Inline::Text {
                    text: "Executivo".to_string(),
                    marks: vec![TextMark::Bold],
                    color: None,
                },
            ]),
            frame_color: Some("1F4E79".to_string()),
            bg_color: Some("EBF3FA".to_string()),
            label: Some("box:nota".to_string()),
            compact: false,
            body: vec![
                Block::Paragraph {
                    style: None,
                    content: vec![
                        Inline::plain("Fórmula "),
                        Inline::MathInline {
                            latex: r"\alpha + \beta".to_string(),
                            mathml: None,
                        },
                        Inline::Footnote {
                            blocks: vec![Block::Paragraph {
                                style: None,
                                content: vec![Inline::plain("Nota dentro da caixa.")],
                                span: None,
                            }],
                        },
                    ],
                    span: None,
                },
                Block::List {
                    ordered: false,
                    items: vec![vec![Block::Paragraph {
                        style: None,
                        content: vec![Inline::plain("Item listado na caixa")],
                        span: None,
                    }]],
                    span: None,
                },
            ],
            span: None,
        },
        Block::Callout {
            title: None,
            frame_color: Some("333333".to_string()),
            bg_color: Some("FFFFFF".to_string()),
            label: None,
            compact: true,
            body: vec![Block::Paragraph {
                style: None,
                content: vec![Inline::plain("Caixa fbox compacta.")],
                span: None,
            }],
            span: None,
        },
        Block::Callout {
            title: None,
            frame_color: Some("CBD5E0".to_string()),
            bg_color: Some("FFFFFF".to_string()),
            label: None,
            compact: false,
            body: vec![],
            span: None,
        },
    ];

    let parts = emit_and_extract_xml_parts(&doc);
    let doc_xml = &parts["word/document.xml"];

    // Seção numerada sem `\label` recebe contador sequencial "1"
    assert!(doc_xml.contains(">1</w:t>"));
    assert!(doc_xml.contains("Seção Sem Label"));
    assert!(doc_xml.contains(r#"w:color="1F4E79""#));
    assert!(doc_xml.contains(r#"w:fill="1F4E79""#));
    assert!(doc_xml.contains(r#"w:fill="EBF3FA""#));
    assert!(doc_xml.contains(r#"<w:color w:val="FFFFFF"/>"#));
    assert!(doc_xml.contains("Resumo "));
    assert!(doc_xml.contains("Executivo"));
    assert!(doc_xml.contains("<m:oMath>"));
    assert!(doc_xml.contains(r#"<w:numId w:val="1"/>"#));
    // Nota de rodapé dentro da tcolorbox é renderizada no rodapé interno da própria caixa (`a` sobrescrito + FootnoteText)
    assert!(doc_xml.contains("Nota dentro da caixa."));
    assert!(doc_xml.contains(r#"<w:vertAlign w:val="superscript"/>"#));
    // `\fbox` compacto usa largura automática (`autofit`)
    assert!(doc_xml.contains(r#"<w:tblW w:w="0" w:type="auto"/>"#));
    assert!(doc_xml.contains(r#"<w:tblLayout w:type="autofit"/>"#));
    // Sem espaçador duplicado entre Heading1 e primeira caixa, nem entre caixas consecutivas
    assert!(
        doc_xml.contains("Seção Sem Label</w:t></w:r></w:p>\n<w:tbl>"),
        "não deve inserir parágrafo espaçador extra entre Heading1 (que já tem w:after) e o callout"
    );
    assert!(
        !doc_xml.contains(r#"w:line="150" w:lineRule="exact"/></w:pPr></w:p>\n<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="140""#),
        "caixas consecutivas devem ter apenas um parágrafo separador entre si"
    );
    assert!(
        doc_xml.contains("<w:p/></w:tc>"),
        "caixa com corpo vazio deve encerrar <w:tc> com <w:p/> obrigatório"
    );
}
