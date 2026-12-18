use std::io::{Cursor, Read, Write};
use std::process::{Command, Stdio};
use tex2docx_ir::{
    Author, BibliographyEntry, Block, Document, GeneratedListKind, HeaderFooterConfig, Inline,
    LabelEntry, LabelKind, LayoutMetadata, Metadata, RefKind, TableCell, TableRow, TextAlign,
    TextMark, make_bookmark_id,
};
use tex2docx_ooxml_emitter::{
    EmitConfig, StyleProfile, emit_docx_bytes, emit_docx_bytes_with_config,
};
use zip::ZipArchive;

fn assert_xml_valid(name: &str, bytes: &[u8]) {
    let mut child = Command::new("xmllint")
        .args(["--noout", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("xmllint deve estar disponível");

    child.stdin.take().unwrap().write_all(bytes).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "xmllint rejeitou '{name}'!\nstderr: {}\ncontent:\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(bytes)
    );
}

#[test]
fn emits_valid_opc_docx_where_every_xml_part_passes_xmllint() {
    let mut doc = Document::new();
    doc.metadata = Metadata {
        title: vec![Inline::plain("Artigo de Validação OOXML")],
        authors: vec![Author {
            name: "Autor Teste".to_string(),
            affiliation: None,
            email: None,
        }],
        date: Some("2026".to_string()),
        abstract_blocks: vec![Block::Paragraph {
            style: None,
            content: vec![Inline::plain("Resumo de teste.")],
            span: None,
        }],
        ..Metadata::default()
    };

    doc.labels.insert(
        "sec:1".to_string(),
        LabelEntry {
            bookmark_id: make_bookmark_id("sec:1"),
            kind: LabelKind::Section,
            counter_name: None,
            resolved_number: "1".to_string(),
            resolved_page: Some(1),
            title: Some("Introdução".to_string()),
        },
    );
    doc.labels.insert(
        "eq:einstein".to_string(),
        LabelEntry {
            bookmark_id: make_bookmark_id("eq:einstein"),
            kind: LabelKind::Equation,
            counter_name: Some("Equation".to_string()),
            resolved_number: "1".to_string(),
            resolved_page: Some(1),
            title: None,
        },
    );
    doc.labels.insert(
        "tab:1".to_string(),
        LabelEntry {
            bookmark_id: make_bookmark_id("tab:1"),
            kind: LabelKind::Table,
            counter_name: Some("Table".to_string()),
            resolved_number: "1".to_string(),
            resolved_page: Some(1),
            title: None,
        },
    );

    doc.blocks = vec![
        Block::Heading {
            level: 1,
            numbered: true,
            label: Some("sec:1".to_string()),
            content: vec![Inline::plain("Introdução")],
            span: None,
        },
        Block::Paragraph {
            style: None,
            content: vec![
                Inline::Text {
                    text: "Veja ".to_string(),
                    marks: vec![TextMark::Bold],
                    color: None,
                },
                Inline::CrossRef {
                    target_label: "eq:einstein".to_string(),
                    ref_kind: RefKind::Eqref,
                    fallback_text: Some("(1)".to_string()),
                },
                Inline::plain(" com link "),
                Inline::Link {
                    url: "https://example.org/docs?a=1&b=2".to_string(),
                    content: vec![Inline::plain("externo")],
                },
                Inline::Footnote {
                    blocks: vec![Block::Paragraph {
                        style: None,
                        content: vec![
                            Inline::plain("Nota com matemática "),
                            Inline::MathInline {
                                latex: r"\alpha^2".to_string(),
                                mathml: None,
                            },
                        ],
                        span: None,
                    }],
                },
            ],
            span: None,
        },
        Block::MathBlock {
            environment: Some("equation".to_string()),
            latex: "E = mc^2".to_string(),
            mathml: None,
            numbered: true,
            label: Some("eq:einstein".to_string()),
            resolved_number: Some("1".to_string()),
            span: None,
        },
        Block::List {
            ordered: false,
            items: vec![vec![Block::Paragraph {
                style: None,
                content: vec![Inline::plain("Item com bullet")],
                span: None,
            }]],
            span: None,
        },
        Block::Table {
            label: Some("tab:1".to_string()),
            caption: Some(vec![Inline::plain("Tabela de teste")]),
            booktabs: true,
            long_table: false,
            full_width: false,
            rows: vec![
                TableRow {
                    is_header: true,
                    shading_hex: None,
                    cells: vec![TableCell {
                        colspan: 2,
                        rowspan: 1,
                        align: TextAlign::Center,
                        shading_hex: None,
                        blocks: vec![Block::Paragraph {
                            style: None,
                            content: vec![Inline::plain("Cabeçalho")],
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
                            shading_hex: None,
                            blocks: vec![], // célula vazia deve emitir <w:p/> obrigatório!
                        },
                        TableCell {
                            colspan: 1,
                            rowspan: 1,
                            align: TextAlign::Right,
                            shading_hex: None,
                            blocks: vec![Block::Paragraph {
                                style: None,
                                content: vec![Inline::plain("Valor")],
                                span: None,
                            }],
                        },
                    ],
                },
            ],
            span: None,
        },
        Block::CodeBlock {
            language: Some("rust".to_string()),
            code: "let x = 1 < 2 && 3 > 2;".to_string(),
            caption: None,
            label: None,
            span: None,
        },
    ];

    doc.bibliography = vec![BibliographyEntry {
        key: "knuth1984".to_string(),
        label: Some("1".to_string()),
        content: vec![Inline::plain("D. E. Knuth, The TeXbook.")],
    }];

    let emitted = emit_docx_bytes(&doc).expect("emissão DOCX deve funcionar");
    assert!(emitted.diagnostics.is_empty());

    let mut archive = ZipArchive::new(Cursor::new(emitted.bytes)).expect("ZIP deve ser válido");
    let required_entries = [
        "[Content_Types].xml",
        "_rels/.rels",
        "word/_rels/document.xml.rels",
        "word/styles.xml",
        "word/numbering.xml",
        "word/settings.xml",
        "word/footnotes.xml",
        "word/footer1.xml",
        "word/fontTable.xml",
        "word/document.xml",
    ];
    for req in required_entries {
        assert!(
            archive.by_name(req).is_ok(),
            "entrada OPC obrigatória ausente no .docx: {req}"
        );
    }

    let mut doc_xml_text = String::new();
    let mut rels_text = String::new();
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
            doc_xml_text = String::from_utf8(buf).unwrap();
        } else if name == "word/_rels/document.xml.rels" {
            rels_text = String::from_utf8(buf).unwrap();
        }
    }

    assert!(doc_xml_text.contains("<m:oMathPara><m:oMath>"));
    assert!(doc_xml_text.contains("SEQ Equation \\* ARABIC"));
    assert!(doc_xml_text.contains("SEQ Table \\* ARABIC"));
    assert!(doc_xml_text.contains("REF "));
    assert!(doc_xml_text.contains("<w:hyperlink r:id=\"rId7\""));
    assert!(doc_xml_text.contains("<w:footnoteReference w:id=\"1\""));
    assert!(rels_text.contains("https://example.org/docs?a=1&amp;b=2"));
}

#[test]
fn emits_report_with_chapters_toc_lof_lot_page_break_and_fancyhdr() {
    let mut doc = Document::new();
    doc.metadata = Metadata {
        title: vec![Inline::plain("Relatório Corporativo 2026")],
        language: Some("pt-BR".to_string()),
        document_class: Some("report".to_string()),
        layout: Some(LayoutMetadata {
            chapter_name: Some("Capítulo".to_string()),
            contents_name: Some("Sumário".to_string()),
            list_figures_name: Some("Lista de Figuras".to_string()),
            list_tables_name: Some("Lista de Tabelas".to_string()),
            header_footer: Some(HeaderFooterConfig {
                header_left: Some("Relatório Corporativo".to_string()),
                header_center: None,
                header_right: Some(r"\leftmark".to_string()),
                footer_left: Some("Uso Interno".to_string()),
                footer_center: None,
                footer_right: Some(r"Página \thepage\ de \pageref{LastPage}".to_string()),
                header_rule: true,
                footer_rule: true,
                suppress_footer: false,
            }),
            ..LayoutMetadata::default()
        }),
        ..Metadata::default()
    };

    for (key, kind, num) in [
        ("ch:intro", LabelKind::Section, "1"),
        ("sec:contexto", LabelKind::Section, "1.1"),
        ("ch:res", LabelKind::Section, "2"),
        ("tab:kpis", LabelKind::Table, "1"),
    ] {
        doc.labels.insert(
            key.to_string(),
            LabelEntry {
                bookmark_id: make_bookmark_id(key),
                kind,
                counter_name: kind.default_word_seq_name().map(str::to_string),
                resolved_number: num.to_string(),
                resolved_page: Some(1),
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
        Block::PageBreak { span: None },
        Block::Heading {
            level: 1,
            numbered: true,
            label: Some("ch:intro".to_string()),
            content: vec![Inline::plain("Introdução")],
            span: None,
        },
        Block::Heading {
            level: 2,
            numbered: true,
            label: Some("sec:contexto".to_string()),
            content: vec![Inline::plain("Contexto")],
            span: None,
        },
        Block::Table {
            label: Some("tab:kpis".to_string()),
            caption: Some(vec![Inline::plain("Indicadores principais")]),
            booktabs: true,
            long_table: true,
            full_width: false,
            rows: vec![TableRow {
                is_header: true,
                shading_hex: Some("E9EFF7".to_string()),
                cells: vec![TableCell {
                    colspan: 1,
                    rowspan: 1,
                    align: TextAlign::Left,
                    shading_hex: Some("D2DCE4".to_string()),
                    blocks: vec![Block::Paragraph {
                        style: None,
                        content: vec![Inline::Text {
                            text: "KPI".to_string(),
                            marks: vec![TextMark::Bold],
                            color: Some("1F4E79".to_string()),
                        }],
                        span: None,
                    }],
                }],
            }],
            span: None,
        },
        Block::Heading {
            level: 1,
            numbered: true,
            label: Some("ch:res".to_string()),
            content: vec![Inline::plain("Resultados")],
            span: None,
        },
    ];

    let emitted = emit_docx_bytes(&doc).expect("emissão DOCX de relatório deve funcionar");
    assert!(emitted.diagnostics.is_empty());

    let mut archive = ZipArchive::new(Cursor::new(emitted.bytes)).expect("ZIP deve ser válido");
    let mut doc_xml = String::new();
    let mut header_xml = String::new();
    let mut footer_xml = String::new();
    let mut rels_xml = String::new();
    let mut content_types = String::new();
    let mut settings_xml = String::new();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().expect("nome válido").into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        assert_xml_valid(&name, &buf);
        match name.as_str() {
            "word/document.xml" => doc_xml = String::from_utf8(buf).unwrap(),
            "word/header1.xml" => header_xml = String::from_utf8(buf).unwrap(),
            "word/footer1.xml" => footer_xml = String::from_utf8(buf).unwrap(),
            "word/_rels/document.xml.rels" => rels_xml = String::from_utf8(buf).unwrap(),
            "[Content_Types].xml" => content_types = String::from_utf8(buf).unwrap(),
            "word/settings.xml" => settings_xml = String::from_utf8(buf).unwrap(),
            _ => {}
        }
    }

    assert!(
        !settings_xml.contains("updateFields"),
        "word/settings.xml não deve incluir w:updateFields para evitar alerta ao abrir no Word"
    );
    assert!(
        settings_xml.contains("<w:autoHyphenation/>"),
        "word/settings.xml deve habilitar hifenização automática fiel ao LaTeX"
    );
    assert!(
        settings_xml.contains(r#"<w:hyphenationZone w:val="180"/>"#),
        "word/settings.xml deve definir zona de hifenização compatível com o LaTeX"
    );
    assert!(
        !doc_xml.contains("w:dirty"),
        "campos não devem ser marcados com w:dirty para evitar alerta ao abrir no Word"
    );

    assert!(!header_xml.is_empty(), "word/header1.xml deve ser emitido");
    assert!(content_types.contains("/word/header1.xml"));
    assert!(content_types.contains("/word/header_empty.xml"));
    assert!(content_types.contains("/word/footer_plain.xml"));
    assert!(rels_xml.contains(r#"Target="header1.xml""#));
    assert!(doc_xml.contains("<w:headerReference w:type=\"default\""));
    assert!(doc_xml.contains("<w:headerReference w:type=\"first\""));
    assert!(doc_xml.contains("<w:footerReference w:type=\"first\""));
    assert!(doc_xml.contains("<w:titlePg/>"));
    assert!(doc_xml.contains(r#"<w:type w:val="nextPage"/>"#));
    assert!(doc_xml.contains(r#"<w:pgNumType w:start="1"/>"#));
    assert!(doc_xml.contains(r#"<w:vAlign w:val="center"/>"#));
    assert!(doc_xml.contains(r#"TOC \o &quot;1-3&quot; \h \z \u"#));
    assert!(doc_xml.contains(r#"TOC \h \z \c &quot;Figure&quot;"#));
    assert!(doc_xml.contains(r#"TOC \h \z \c &quot;Table&quot;"#));
    assert!(doc_xml.contains(r#"<w:pStyle w:val="TOCHeading"/>"#));
    assert!(doc_xml.contains("Capítulo "));
    assert!(doc_xml.contains("Indicadores principais"));

    assert!(header_xml.contains("Relatório Corporativo"));
    assert!(header_xml.contains("STYLEREF 1"));
    assert!(header_xml.contains(r#"<w:bottom w:val="single""#));

    assert!(footer_xml.contains("Uso Interno"));
    assert!(footer_xml.contains(" PAGE "));
    assert!(footer_xml.contains(" NUMPAGES "));
    assert!(footer_xml.contains(r#"<w:top w:val="single""#));
    assert!(doc_xml.contains("<w:cantSplit/>"));
    assert!(doc_xml.contains("<w:tblHeader/>"));
    assert!(doc_xml.contains(r#"w:fill="D2DCE4""#));
    assert!(doc_xml.contains(r#"<w:color w:val="1F4E79"/>"#));

    // Valida também emissão com perfil CorporateReport
    let corp = emit_docx_bytes_with_config(
        &doc,
        &EmitConfig {
            profile: Some(StyleProfile::CorporateReport),
            template_path: None,
        },
    )
    .expect("emissão com perfil CorporateReport deve funcionar");
    let mut corp_archive = ZipArchive::new(Cursor::new(corp.bytes)).expect("ZIP válido");
    let mut styles_xml = String::new();
    for i in 0..corp_archive.len() {
        let mut entry = corp_archive.by_index(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).unwrap();
        assert_xml_valid(&name, &buf);
        if name == "word/styles.xml" {
            styles_xml = String::from_utf8(buf).unwrap();
        }
    }
    assert!(styles_xml.contains(r#"w:ascii="Calibri""#));
    assert!(styles_xml.contains(r#"w:color w:val="1F4E79""#));
}
