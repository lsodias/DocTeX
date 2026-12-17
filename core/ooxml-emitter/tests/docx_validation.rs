use std::io::{Cursor, Read, Write};
use std::process::{Command, Stdio};
use tex2docx_ir::{
    Author, BibliographyEntry, Block, Document, Inline, LabelEntry, LabelKind, Metadata, RefKind,
    TableCell, TableRow, TextAlign, TextMark, make_bookmark_id,
};
use tex2docx_ooxml_emitter::emit_docx_bytes;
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
            rows: vec![
                TableRow {
                    is_header: true,
                    cells: vec![TableCell {
                        colspan: 2,
                        rowspan: 1,
                        align: TextAlign::Center,
                        blocks: vec![Block::Paragraph {
                            style: None,
                            content: vec![Inline::plain("Cabeçalho")],
                            span: None,
                        }],
                    }],
                },
                TableRow {
                    is_header: false,
                    cells: vec![
                        TableCell {
                            colspan: 1,
                            rowspan: 1,
                            align: TextAlign::Left,
                            blocks: vec![], // célula vazia deve emitir <w:p/> obrigatório!
                        },
                        TableCell {
                            colspan: 1,
                            rowspan: 1,
                            align: TextAlign::Right,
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
