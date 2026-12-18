//! Gerador de `word/document.xml` a partir da IR Canônica (`tex2docx-ir`).

use crate::parts::{A_NS, ASVG_NS, ExtraHfPart, MediaAsset, PIC_NS, REL_NS, WP_NS, xml_escape};
use crate::template::ResolvedTemplate;
use std::fs;
use std::path::Path;
use tex2docx_ir::{
    Block, Diagnostic, DiagnosticSeverity, Document, FigureAssets, GeneratedListKind,
    HeaderFooterConfig, Inline, RefKind, TextAlign, TextMark, make_bookmark_id,
};
use tex2docx_math_omml::{OMML_NS, WORD_NS, latex_to_omml_display, latex_to_omml_inline};

/// 1 twip = 635 EMUs; 1 pt = 12700 EMUs.
const EMU_PER_TWIP: u64 = 635;
const EMU_PER_PT: f64 = 12_700.0;

/// Saída da geração de `word/document.xml` + recursos auxiliares coletados.
pub struct DocumentXmlResult {
    pub document_xml: String,
    pub hyperlinks: Vec<(String, String)>,
    pub media_assets: Vec<MediaAsset>,
    pub footnotes: Vec<(u32, String)>,
    pub extra_hf_parts: Vec<ExtraHfPart>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Opções de seção OOXML para espelhar `titlepage`, `plain` e `fancyhdr` do LaTeX.
#[derive(Debug, Clone, Default)]
struct SectionOpts {
    header_default: Option<String>,
    header_first: Option<String>,
    footer_default: Option<String>,
    footer_first: Option<String>,
    next_page: bool,
    page_num_start: Option<u32>,
    v_align_center: bool,
    title_pg: bool,
}

/// Serializa um `Document` IR para `word/document.xml` respeitando a geometria, tipografia e rótulos do template/TeX.
pub fn build_document_xml(doc: &Document, template: &ResolvedTemplate) -> DocumentXmlResult {
    let layout = doc.metadata.layout.as_ref();
    let is_pt = doc
        .metadata
        .language
        .as_deref()
        .is_some_and(|l| l.to_ascii_lowercase().starts_with("pt"));
    let is_report_class = matches!(
        doc.metadata.document_class.as_deref(),
        Some("report" | "book" | "scrreprt" | "scrbook" | "memoir")
    );
    let mut state = EmitState {
        doc,
        content_width_twips: template.content_width_twips,
        parindent_twips: template.parindent_twips,
        latex_faithful: template.latex_faithful,
        is_report_class,
        suppress_next_parindent: true,
        last_block_was_float: false,
        last_block_was_page_break: false,
        has_emitted_content_before: false,
        abstract_label: layout
            .and_then(|l| l.abstract_name.clone())
            .unwrap_or_else(|| "Abstract".to_string()),
        figure_label: layout
            .and_then(|l| l.figure_name.clone())
            .unwrap_or_else(|| "Figure".to_string()),
        table_label: layout
            .and_then(|l| l.table_name.clone())
            .unwrap_or_else(|| "Table".to_string()),
        references_label: layout
            .and_then(|l| l.references_name.clone())
            .unwrap_or_else(|| "References".to_string()),
        chapter_label: layout
            .and_then(|l| l.chapter_name.clone())
            .unwrap_or_else(|| if is_pt { "Capítulo" } else { "Chapter" }.to_string()),
        contents_label: layout
            .and_then(|l| l.contents_name.clone())
            .unwrap_or_else(|| if is_pt { "Sumário" } else { "Contents" }.to_string()),
        list_figures_label: layout
            .and_then(|l| l.list_figures_name.clone())
            .unwrap_or_else(|| {
                if is_pt {
                    "Lista de Figuras"
                } else {
                    "List of Figures"
                }
                .to_string()
            }),
        list_tables_label: layout
            .and_then(|l| l.list_tables_name.clone())
            .unwrap_or_else(|| {
                if is_pt {
                    "Lista de Tabelas"
                } else {
                    "List of Tables"
                }
                .to_string()
            }),
        next_bookmark_id: 1,
        next_rel_idx: 7, // rId1..rId6 reservados para styles/numbering/footnotes/settings/footer1/fontTable
        next_media_idx: 1,
        body_font_size_hp: template.body_font_size_hp,
        mono_font: template.mono_font.clone(),
        math_font: template.math_font.clone(),
        next_doc_pr_id: 1,
        next_footnote_id: 1,
        hyperlinks: Vec::new(),
        media_assets: Vec::new(),
        footnotes: Vec::new(),
        diagnostics: Vec::new(),
    };

    let hf_cfg = layout.and_then(|l| l.header_footer.as_ref());
    let has_custom_header = hf_cfg.is_some_and(HeaderFooterConfig::has_header);
    let has_custom_footer = hf_cfg.is_some_and(HeaderFooterConfig::has_custom_footer);
    let report_faithful = is_report_class && template.latex_faithful;
    let has_titlepage = report_faithful && !doc.metadata.title.is_empty();

    let mut extra_hf_parts: Vec<ExtraHfPart> = Vec::new();
    let header_fancy_rid = if has_custom_header {
        let rid = state.alloc_rel_id();
        extra_hf_parts.push(ExtraHfPart {
            rel_id: rid.clone(),
            target_in_word: "header1.xml".to_string(),
            is_header: true,
        });
        Some(rid)
    } else {
        None
    };
    let header_empty_rid = if report_faithful && has_custom_header {
        let rid = state.alloc_rel_id();
        extra_hf_parts.push(ExtraHfPart {
            rel_id: rid.clone(),
            target_in_word: "header_empty.xml".to_string(),
            is_header: true,
        });
        Some(rid)
    } else {
        None
    };
    let footer_plain_rid = if report_faithful && has_custom_footer {
        let rid = state.alloc_rel_id();
        extra_hf_parts.push(ExtraHfPart {
            rel_id: rid.clone(),
            target_in_word: "footer_plain.xml".to_string(),
            is_header: false,
        });
        Some(rid)
    } else {
        None
    };
    let footer_empty_rid = if has_titlepage {
        let rid = state.alloc_rel_id();
        extra_hf_parts.push(ExtraHfPart {
            rel_id: rid.clone(),
            target_in_word: "footer_empty.xml".to_string(),
            is_header: false,
        });
        Some(rid)
    } else {
        None
    };

    let make_plain_first_section = |next_page: bool, page_num_start: Option<u32>| SectionOpts {
        header_default: header_fancy_rid.clone(),
        header_first: header_empty_rid.clone(),
        footer_default: Some("rId5".to_string()),
        footer_first: if has_custom_footer {
            footer_plain_rid.clone()
        } else {
            Some("rId5".to_string())
        },
        next_page,
        page_num_start,
        v_align_center: false,
        title_pg: has_custom_header || has_custom_footer,
    };

    let mut body = String::with_capacity(16 * 1024);

    // 1. Bloco de Metadados (Título, Subtítulo, Autores, Data, Resumo)
    let len_before_meta = body.len();
    emit_metadata(&mut state, template, &mut body);
    if body.len() > len_before_meta {
        state.has_emitted_content_before = true;
    }

    let mut current_report_section = make_plain_first_section(false, None);
    let mut report_section_has_content = !has_titlepage && state.has_emitted_content_before;
    let mut report_has_closed_section = false;
    let mut pending_page_num_start: Option<u32> = None;

    if has_titlepage {
        // No `report.cls`, `\maketitle` ocupa uma página dedicada centralizada verticalmente,
        // sem cabeçalho nem rodapé (`empty`), e a página seguinte reinicia a contagem em 1.
        let title_sect_pr = build_custom_sect_pr(
            &template.sect_pr_xml,
            &SectionOpts {
                header_default: header_empty_rid.clone(),
                header_first: None,
                footer_default: footer_empty_rid.clone(),
                footer_first: None,
                next_page: false,
                page_num_start: None,
                v_align_center: true,
                title_pg: false,
            },
        );
        emit_section_break_paragraph(&mut body, &title_sect_pr);
        report_has_closed_section = true;
        report_section_has_content = false;
        pending_page_num_start = Some(1);
        current_report_section = make_plain_first_section(true, Some(1));
        state.last_block_was_page_break = true;
    }

    // 2. Blocos principais do documento (agrupa sistemas `align` consecutivos para alinhar pelo `&`
    //    e detecta páginas finais exclusivas de floats via `.aux` para centralização vertical 1:1)
    let trailing_float_page_start = if state.latex_faithful && !report_faithful {
        detect_trailing_float_page_start(doc)
    } else {
        None
    };

    let mut b_idx = 0usize;
    while b_idx < doc.blocks.len() {
        if trailing_float_page_start == Some(b_idx) {
            emit_section_break_paragraph(&mut body, &template.sect_pr_xml);
        }

        if report_faithful {
            // No LaTeX (`report`), `\newpage`/`\clearpage` imediatamente antes de `\chapter`,
            // `\tableofcontents`, `\listoffigures` ou `\listoftables` não gera página em branco.
            if matches!(doc.blocks[b_idx], Block::PageBreak { .. })
                && matches!(
                    doc.blocks.get(b_idx + 1),
                    Some(Block::Heading { level: 1, .. } | Block::GeneratedList { .. })
                )
            {
                b_idx += 1;
                continue;
            }

            if matches!(
                doc.blocks[b_idx],
                Block::Heading { level: 1, .. } | Block::GeneratedList { .. }
            ) {
                if report_section_has_content {
                    let prev_sect_pr =
                        build_custom_sect_pr(&template.sect_pr_xml, &current_report_section);
                    emit_section_break_paragraph(&mut body, &prev_sect_pr);
                    report_has_closed_section = true;
                }
                let start_num = pending_page_num_start.take();
                current_report_section =
                    make_plain_first_section(report_has_closed_section, start_num);
                // Equivalente ao `\vspace*{50pt}` de `\@makechapterhead` / `\@makeschapterhead` no `report.cls`
                body.push_str(
                    r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="1000" w:lineRule="exact"/></w:pPr></w:p>
"#,
                );
                state.last_block_was_page_break = true;
                report_section_has_content = true;
            } else {
                if pending_page_num_start.is_some() && !report_section_has_content {
                    let start_num = pending_page_num_start.take();
                    current_report_section =
                        make_plain_first_section(report_has_closed_section, start_num);
                }
                report_section_has_content = true;
            }
        }

        if is_align_math_block(&doc.blocks[b_idx]) {
            let start = b_idx;
            while b_idx < doc.blocks.len()
                && trailing_float_page_start != Some(b_idx)
                && is_align_math_block(&doc.blocks[b_idx])
            {
                b_idx += 1;
            }
            let slice = &doc.blocks[start..b_idx];
            if slice.len() > 1
                || slice.first().is_some_and(
                    |b| matches!(b, Block::MathBlock { latex, .. } if latex.contains('&')),
                )
            {
                emit_aligned_equation_table(&mut state, slice, &mut body);
                continue;
            }
            for block in slice {
                emit_block(&mut state, block, None, &mut body);
            }
            continue;
        }
        emit_block(&mut state, &doc.blocks[b_idx], None, &mut body);
        b_idx += 1;
    }

    // 3. Bibliografia (se presente)
    if !doc.bibliography.is_empty() {
        let ref_heading = state.references_label.clone();
        if state.latex_faithful && state.last_block_was_float {
            body.push_str(
                r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:ind w:left="0" w:hanging="0"/><w:spacing w:before="820" w:after="200"/></w:pPr>"#,
            );
            emit_text_run(&ref_heading, &[], &mut body);
            body.push_str("</w:p>\n");
        } else if state.latex_faithful {
            body.push_str(
                r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:ind w:left="0" w:hanging="0"/></w:pPr>"#,
            );
            emit_text_run(&ref_heading, &[], &mut body);
            body.push_str("</w:p>\n");
        } else {
            emit_simple_paragraph(
                &mut state,
                Some("Heading1"),
                None,
                None,
                None,
                &[Inline::plain(ref_heading)],
                &mut body,
            );
        }
        state.last_block_was_float = false;

        let bib_label_marks: Vec<TextMark> = if state.latex_faithful {
            Vec::new()
        } else {
            vec![TextMark::Bold]
        };
        for entry in &doc.bibliography {
            if state.latex_faithful {
                body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="Bibliography"/></w:pPr>"#);
                if let Some(lbl) = &entry.label {
                    emit_text_run(&format!("[{lbl}]"), &bib_label_marks, &mut body);
                    body.push_str("<w:r><w:tab/></w:r>");
                }
                emit_inlines(&mut state, &entry.content, &mut body);
                body.push_str("</w:p>\n");
            } else {
                let mut inlines = Vec::new();
                if let Some(lbl) = &entry.label {
                    inlines.push(Inline::Text {
                        text: format!("[{lbl}] "),
                        marks: bib_label_marks.clone(),
                        color: None,
                    });
                }
                inlines.extend(entry.content.iter().cloned());
                emit_simple_paragraph(
                    &mut state,
                    Some("Bibliography"),
                    None,
                    None,
                    None,
                    &inlines,
                    &mut body,
                );
            }
        }
    }

    // 4. Se o corpo terminou com </w:tbl>, Word exige um <w:p> antes de <w:sectPr>;
    // usamos um parágrafo de 1pt para NUNCA gerar página em branco no final!
    if body.trim_end().ends_with("</w:tbl>") {
        body.push_str(
            r#"  <w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:r></w:p>
"#,
        );
    }

    // 5. Propriedades de seção (sempre último filho direto de <w:body>)
    let final_sect_pr = if report_faithful {
        build_custom_sect_pr(&template.sect_pr_xml, &current_report_section)
    } else {
        let base = if trailing_float_page_start.is_some() {
            make_centered_float_page_sect_pr(&template.sect_pr_xml)
        } else {
            template.sect_pr_xml.clone()
        };
        match header_fancy_rid.as_deref() {
            Some(rid) => inject_header_reference_into_sect_pr(&base, rid),
            None => base,
        }
    };
    body.push_str(&final_sect_pr);

    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{WORD_NS}" xmlns:m="{OMML_NS}" xmlns:r="{REL_NS}" xmlns:wp="{WP_NS}" xmlns:a="{A_NS}" xmlns:pic="{PIC_NS}" xmlns:asvg="{ASVG_NS}">
<w:body>
{body}</w:body>
</w:document>
"#
    );

    DocumentXmlResult {
        document_xml,
        hyperlinks: state.hyperlinks,
        media_assets: state.media_assets,
        footnotes: state.footnotes,
        extra_hf_parts,
        diagnostics: state.diagnostics,
    }
}

struct EmitState<'a> {
    doc: &'a Document,
    content_width_twips: u32,
    parindent_twips: u32,
    latex_faithful: bool,
    is_report_class: bool,
    suppress_next_parindent: bool,
    last_block_was_float: bool,
    last_block_was_page_break: bool,
    has_emitted_content_before: bool,
    abstract_label: String,
    figure_label: String,
    table_label: String,
    references_label: String,
    chapter_label: String,
    contents_label: String,
    list_figures_label: String,
    list_tables_label: String,
    next_bookmark_id: u32,
    next_rel_idx: u32,
    next_media_idx: u32,
    body_font_size_hp: u32,
    mono_font: String,
    math_font: String,
    next_doc_pr_id: u32,
    next_footnote_id: u32,
    hyperlinks: Vec<(String, String)>,
    media_assets: Vec<MediaAsset>,
    footnotes: Vec<(u32, String)>,
    diagnostics: Vec<Diagnostic>,
}

impl EmitState<'_> {
    fn alloc_bookmark_num(&mut self) -> u32 {
        let id = self.next_bookmark_id;
        self.next_bookmark_id += 1;
        id
    }

    fn alloc_rel_id(&mut self) -> String {
        let rid = format!("rId{}", self.next_rel_idx);
        self.next_rel_idx += 1;
        rid
    }

    fn alloc_hyperlink(&mut self, url: &str) -> String {
        let rid = self.alloc_rel_id();
        self.hyperlinks.push((rid.clone(), url.to_string()));
        rid
    }

    fn alloc_media(&mut self, ext: &str, bytes: Vec<u8>) -> String {
        let rid = self.alloc_rel_id();
        let idx = self.next_media_idx;
        self.next_media_idx += 1;
        let target_in_word = format!("media/image{idx}.{ext}");
        self.media_assets.push(MediaAsset {
            rel_id: rid.clone(),
            target_in_word,
            bytes,
        });
        rid
    }

    fn alloc_doc_pr_id(&mut self) -> u32 {
        let id = self.next_doc_pr_id;
        self.next_doc_pr_id += 1;
        id
    }

    fn alloc_footnote(&mut self, blocks: &[Block]) -> u32 {
        let id = self.next_footnote_id;
        self.next_footnote_id += 1;

        let mut fn_body = String::new();
        if blocks.is_empty() {
            fn_body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr></w:p>"#);
        } else {
            for b in blocks {
                emit_block(self, b, None, &mut fn_body);
            }
        }
        self.footnotes.push((id, fn_body));
        id
    }

    fn bookmark_name_for_label(&self, label: &str) -> String {
        self.doc
            .labels
            .get(label)
            .map(|e| e.bookmark_id.clone())
            .unwrap_or_else(|| make_bookmark_id(label))
    }
}

fn emit_metadata(state: &mut EmitState<'_>, template: &ResolvedTemplate, out: &mut String) {
    let md = &state.doc.metadata;
    let has_header_meta = !md.title.is_empty()
        || !md.subtitle.is_empty()
        || !md.authors.is_empty()
        || md.date.as_deref().is_some_and(|d| !d.is_empty());

    if !md.title.is_empty() {
        if state.latex_faithful && !state.is_report_class {
            // Equivalente exato ao `\null\vskip 2em` de `\@maketitle` no `article.cls`:
            // o Word suprime `w:before` no 1º parágrafo da página, então um parágrafo-espaçador
            // de altura exata (`860` twips = 43pt) posiciona o título exatamente em y = 189pt.
            out.push_str(
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="860" w:lineRule="exact"/></w:pPr></w:p>
"#,
            );
        }
        emit_simple_paragraph(state, Some("Title"), None, None, None, &md.title, out);
    }
    if !md.subtitle.is_empty() {
        emit_simple_paragraph(state, Some("Subtitle"), None, None, None, &md.subtitle, out);
    }
    if !md.authors.is_empty() {
        let names = md
            .authors
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        emit_simple_paragraph(
            state,
            Some("Author"),
            None,
            None,
            None,
            &[Inline::plain(names)],
            out,
        );
    }
    if let Some(date) = &md.date
        && !date.is_empty()
    {
        if state.latex_faithful && !state.is_report_class && md.abstract_blocks.is_empty() {
            // Sem Abstract, `\maketitle` + primeira `\section` somam ~53pt entre baseline da Data e Seção 1
            out.push_str(
                r#"<w:p><w:pPr><w:pStyle w:val="Date"/><w:spacing w:before="0" w:after="680"/></w:pPr>"#,
            );
            emit_text_run(date, &[], out);
            out.push_str("</w:p>\n");
        } else {
            emit_simple_paragraph(
                state,
                Some("Date"),
                None,
                None,
                None,
                &[Inline::plain(date.clone())],
                out,
            );
        }
    }

    // Em templates de 2 colunas (ex.: IEEE), fecha a seção de 1 coluna do Título/Autores
    // para que o corpo do artigo flua em 2 colunas logo abaixo.
    if has_header_meta && let Some(ref header_sect_pr) = template.full_width_header_sect_pr_xml {
        out.push_str(&format!("<w:p><w:pPr>{header_sect_pr}</w:pPr></w:p>\n"));
    }

    if !md.abstract_blocks.is_empty() {
        let abs_title = state.abstract_label.clone();
        emit_simple_paragraph(
            state,
            Some("AbstractHeading"),
            None,
            None,
            None,
            &[Inline::plain(abs_title)],
            out,
        );
        for b in &md.abstract_blocks {
            match b {
                Block::Paragraph { content, .. } => {
                    emit_simple_paragraph(
                        state,
                        Some("AbstractBody"),
                        None,
                        None,
                        None,
                        content,
                        out,
                    );
                }
                other => emit_block(state, other, None, out),
            }
        }
    }
    state.suppress_next_parindent = true;
}

fn emit_block(
    state: &mut EmitState<'_>,
    block: &Block,
    align_override: Option<TextAlign>,
    out: &mut String,
) {
    match block {
        Block::Heading {
            level,
            numbered,
            label,
            content,
            ..
        } => {
            let style = format!("Heading{}", (*level).clamp(1, 6));
            let is_chapter = state.is_report_class && *level == 1;
            let has_number = *numbered
                && label
                    .as_deref()
                    .and_then(|l| state.doc.labels.get(l))
                    .is_some();

            // No `report.cls` (modo fiel 1:1), `\chapter{Título}` renderiza em dois parágrafos:
            //   1) `Chapter N` em `\huge\bfseries` (20.74pt) + 20pt de espaço inferior (com o bookmark no número)
            //   2) `Título` em `Heading1` (`\Huge\bfseries`, 24.88pt) + 40pt de espaço inferior
            if is_chapter && state.latex_faithful {
                state.last_block_was_float = false;
                state.last_block_was_page_break = false;
                state.has_emitted_content_before = true;

                if *numbered
                    && let Some(lbl) = label
                    && let Some(entry) = state.doc.labels.get(lbl)
                {
                    // Em `size12.clo` (`12pt`), `\huge` e `\Huge` são ambos 24.88pt (2.074x);
                    // em `10pt`/`11pt`, `\huge` é 20.74pt (~1.728x) e `\Huge` é 24.88pt.
                    let chap_label_hp = if state.body_font_size_hp >= 23 {
                        ((f64::from(state.body_font_size_hp) * 2.074).round() as u32).max(40)
                    } else {
                        ((f64::from(state.body_font_size_hp) * 1.728).round() as u32).max(34)
                    };
                    let chap_prefix = format!("{} ", state.chapter_label);
                    let bm_num = state.alloc_bookmark_num();
                    let bm_name = xml_escape(&entry.bookmark_id);
                    out.push_str(
                        r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:keepNext/><w:jc w:val="left"/><w:ind w:left="0" w:firstLine="0"/><w:spacing w:before="0" w:after="400" w:line="600" w:lineRule="atLeast"/></w:pPr>"#,
                    );
                    out.push_str(&format!(
                        r#"<w:r><w:rPr><w:b/><w:sz w:val="{chap_label_hp}"/><w:szCs w:val="{chap_label_hp}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
                        xml_escape(&chap_prefix)
                    ));
                    out.push_str(&format!(
                        r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/>"#
                    ));
                    out.push_str(&format!(
                        r#"<w:r><w:rPr><w:b/><w:sz w:val="{chap_label_hp}"/><w:szCs w:val="{chap_label_hp}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
                        xml_escape(&entry.resolved_number)
                    ));
                    out.push_str(&format!(r#"<w:bookmarkEnd w:id="{bm_num}"/></w:p>"#));
                    out.push('\n');
                } else if let Some(lbl) = label {
                    let bm_num = state.alloc_bookmark_num();
                    let bm_name = xml_escape(&state.bookmark_name_for_label(lbl));
                    out.push_str(&format!(
                        r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/><w:bookmarkEnd w:id="{bm_num}"/>"#
                    ));
                }

                out.push_str(
                    r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:ind w:left="0" w:hanging="0"/></w:pPr>"#,
                );
                emit_inlines(state, content, out);
                out.push_str("</w:p>\n");
                state.suppress_next_parindent = true;
                return;
            }

            out.push_str("<w:p><w:pPr>");
            out.push_str(&format!(r#"<w:pStyle w:val="{style}"/>"#));
            if is_chapter && state.has_emitted_content_before && !state.last_block_was_page_break {
                out.push_str("<w:pageBreakBefore/>");
            }
            if state.latex_faithful && (!has_number || is_chapter) {
                out.push_str(r#"<w:ind w:left="0" w:hanging="0"/>"#);
            }
            if state.latex_faithful && state.last_block_was_float && !is_chapter {
                // Em Word, `after` da figura e `before` da seção colapsam (`max`);
                // no LaTeX, `\intextsep` + espaço de `\section` somam ~56.5pt baseline-a-baseline (~41pt = 820 twips).
                let before_tw = if *level <= 1 { 820 } else { 620 };
                let after_tw = if *level <= 1 { 200 } else { 160 };
                out.push_str(&format!(
                    r#"<w:spacing w:before="{before_tw}" w:after="{after_tw}"/>"#
                ));
            }
            out.push_str("</w:pPr>");
            state.last_block_was_float = false;
            state.last_block_was_page_break = false;
            state.has_emitted_content_before = true;

            // Se a seção/capítulo tem número no .aux, envolve o número com bookmark para REF funcionar
            if *numbered
                && let Some(lbl) = label
                && let Some(entry) = state.doc.labels.get(lbl)
            {
                if is_chapter {
                    let chap_prefix = format!("{} ", state.chapter_label);
                    emit_text_run(&chap_prefix, &[], out);
                }
                let bm_num = state.alloc_bookmark_num();
                let bm_name = xml_escape(&entry.bookmark_id);
                out.push_str(&format!(
                    r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/>"#
                ));
                emit_text_run(&entry.resolved_number, &[], out);
                out.push_str(&format!(r#"<w:bookmarkEnd w:id="{bm_num}"/>"#));
                if is_chapter {
                    emit_text_run(" — ", &[], out);
                } else if state.latex_faithful {
                    out.push_str("<w:r><w:tab/></w:r>");
                } else {
                    emit_text_run(" ", &[], out);
                }
            } else if let Some(lbl) = label {
                let bm_num = state.alloc_bookmark_num();
                let bm_name = xml_escape(&state.bookmark_name_for_label(lbl));
                out.push_str(&format!(
                    r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/>"#
                ));
                out.push_str(&format!(r#"<w:bookmarkEnd w:id="{bm_num}"/>"#));
            }

            emit_inlines(state, content, out);
            out.push_str("</w:p>\n");
            state.suppress_next_parindent = true;
        }
        Block::Paragraph { style, content, .. } => {
            state.last_block_was_float = false;
            state.last_block_was_page_break = false;
            state.has_emitted_content_before = true;
            let first_line_override = if state.latex_faithful && style.is_none() {
                let indent = if state.suppress_next_parindent {
                    0
                } else {
                    state.parindent_twips
                };
                state.suppress_next_parindent = false;
                Some(indent)
            } else {
                None
            };
            emit_simple_paragraph(
                state,
                style.as_deref().or(Some("Normal")),
                align_override,
                None,
                first_line_override,
                content,
                out,
            );
        }
        Block::MathBlock {
            latex,
            numbered,
            label,
            resolved_number,
            ..
        } => {
            state.last_block_was_float = false;
            state.last_block_was_page_break = false;
            state.has_emitted_content_before = true;
            let omml = latex_to_omml_display(latex);
            state.diagnostics.extend(omml.diagnostics);
            let omml_xml = if state.math_font != "Cambria Math" {
                omml.xml.replace("Cambria Math", &state.math_font)
            } else {
                omml.xml
            };

            if *numbered {
                emit_numbered_equation_table(
                    state,
                    &omml_xml,
                    label.as_deref(),
                    resolved_number.as_deref(),
                    out,
                );
            } else {
                out.push_str(
                    r#"<w:p><w:pPr><w:jc w:val="center"/><w:spacing w:before="80" w:after="80"/></w:pPr>"#,
                );
                out.push_str(&omml_xml);
                out.push_str("</w:p>\n");
            }
        }
        Block::List { ordered, items, .. } => {
            state.last_block_was_float = false;
            state.last_block_was_page_break = false;
            state.has_emitted_content_before = true;
            let num_id = if *ordered { 2 } else { 1 };
            for item_blocks in items {
                for (b_idx, b) in item_blocks.iter().enumerate() {
                    if b_idx == 0
                        && let Block::Paragraph { content, .. } = b
                    {
                        emit_simple_paragraph(
                            state,
                            Some("Normal"),
                            None,
                            Some(num_id),
                            None,
                            content,
                            out,
                        );
                    } else {
                        emit_block(state, b, None, out);
                    }
                }
            }
        }
        Block::Table {
            label,
            caption,
            booktabs,
            long_table,
            full_width,
            rows,
            ..
        } => {
            state.last_block_was_page_break = false;
            state.has_emitted_content_before = true;
            emit_table_block(
                state,
                label.as_deref(),
                caption.as_deref(),
                *booktabs,
                *long_table,
                *full_width,
                rows,
                out,
            );
        }
        Block::Figure {
            label,
            caption,
            width_fraction,
            assets,
            ..
        } => {
            state.last_block_was_page_break = false;
            state.has_emitted_content_before = true;
            emit_figure_block(
                state,
                label.as_deref(),
                caption.as_deref(),
                *width_fraction,
                assets,
                out,
            );
        }
        Block::Theorem {
            kind,
            title,
            numbered,
            label,
            body,
            ..
        } => {
            state.last_block_was_float = false;
            state.last_block_was_page_break = false;
            state.has_emitted_content_before = true;
            let is_proof = !*numbered;
            let header_marks: &[TextMark] = if is_proof {
                &[TextMark::Italic]
            } else {
                &[TextMark::Bold]
            };

            // Integra o cabeçalho do teorema diretamente no primeiro parágrafo (estilo editorial amsthm)
            let mut iter = body.iter();
            let right_tab_pos = state.content_width_twips;
            if is_proof {
                out.push_str(&format!(
                    r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:ind w:firstLine="0"/><w:tabs><w:tab w:val="right" w:pos="{right_tab_pos}"/></w:tabs><w:spacing w:before="160" w:after="180"/></w:pPr>"#
                ));
            } else {
                out.push_str(
                    r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:ind w:firstLine="0"/><w:spacing w:before="180" w:after="180"/></w:pPr>"#,
                );
            }
            emit_text_run(kind, header_marks, out);
            if *numbered {
                emit_text_run(" ", header_marks, out);
                let cached = label
                    .as_deref()
                    .and_then(|l| state.doc.labels.get(l))
                    .map(|e| e.resolved_number.as_str())
                    .unwrap_or("1");
                emit_bookmarked_seq_field(state, label.as_deref(), "Theorem", cached, true, out);
            }
            if let Some(t) = title {
                let title_marks: &[TextMark] = if state.latex_faithful {
                    &[]
                } else {
                    &[TextMark::Bold]
                };
                emit_text_run(" (", title_marks, out);
                emit_inlines(state, t, out);
                emit_text_run(")", title_marks, out);
            }
            emit_text_run(". ", header_marks, out);

            if let Some(first_block) = iter.next() {
                if let Block::Paragraph { content, .. } = first_block {
                    emit_inlines(state, content, out);
                    out.push_str("</w:p>\n");
                } else {
                    out.push_str("</w:p>\n");
                    emit_block(state, first_block, None, out);
                }
            } else {
                out.push_str("</w:p>\n");
            }

            for b in iter {
                emit_block(state, b, None, out);
            }
            state.suppress_next_parindent = false;
        }
        Block::CodeBlock { code, caption, .. } => {
            state.last_block_was_float = false;
            state.last_block_was_page_break = false;
            state.has_emitted_content_before = true;
            if let Some(cap) = caption {
                emit_simple_paragraph(state, Some("Caption"), None, None, None, cap, out);
            }
            out.push_str(r#"<w:p><w:pPr><w:pStyle w:val="CodeBlock"/></w:pPr>"#);
            for (idx, line) in code.lines().enumerate() {
                if idx > 0 {
                    out.push_str("<w:r><w:br/></w:r>");
                }
                emit_text_run(line, &[], out);
            }
            out.push_str("</w:p>\n");
        }
        Block::PageBreak { .. } => {
            state.last_block_was_float = false;
            state.last_block_was_page_break = true;
            state.suppress_next_parindent = true;
            state.has_emitted_content_before = true;
            out.push_str(r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#);
            out.push('\n');
        }
        Block::GeneratedList { kind, title, .. } => {
            state.last_block_was_float = false;
            state.last_block_was_page_break = false;
            state.has_emitted_content_before = true;
            emit_generated_list_block(state, *kind, title.as_deref(), out);
            state.suppress_next_parindent = true;
        }
    }
}

struct TocPreviewEntry {
    level: u8,
    number: String,
    title: String,
    page: Option<u32>,
    bold: bool,
    dot_leader: bool,
}

/// Emite um campo nativo do Microsoft Word para `\tableofcontents` (`TOC`),
/// `\listoffigures` (`TOC \c "Figure"`) ou `\listoftables` (`TOC \c "Table"`),
/// com prévia formatada em parágrafos (números de página do `.aux` e pontilhado)
/// fiel ao PDF do LaTeX já na abertura — sem exigir atualização manual imediata.
fn emit_generated_list_block(
    state: &EmitState<'_>,
    kind: GeneratedListKind,
    title_override: Option<&str>,
    out: &mut String,
) {
    let (default_title, field_instr, entries) = match kind {
        GeneratedListKind::TableOfContents => (
            state.contents_label.as_str(),
            r#" TOC \o "1-3" \h \z \u "#,
            collect_toc_preview_entries(state.doc, state.is_report_class),
        ),
        GeneratedListKind::ListOfFigures => (
            state.list_figures_label.as_str(),
            r#" TOC \h \z \c "Figure" "#,
            collect_caption_preview_entries(state.doc, true),
        ),
        GeneratedListKind::ListOfTables => (
            state.list_tables_label.as_str(),
            r#" TOC \h \z \c "Table" "#,
            collect_caption_preview_entries(state.doc, false),
        ),
    };

    let heading_title = title_override.unwrap_or(default_title);

    // Estilo dedicado `TOCHeading` (sem `outlineLvl`): garante que `Contents` / `List of Tables`
    // nunca sejam incluídos dentro do próprio TOC nem capturados por `STYLEREF 1`.
    out.push_str(
        r#"<w:p><w:pPr><w:pStyle w:val="TOCHeading"/><w:ind w:left="0" w:hanging="0"/></w:pPr>"#,
    );
    emit_text_run(heading_title, &[], out);
    out.push_str("</w:p>\n");

    if entries.is_empty() {
        out.push_str(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:ind w:firstLine="0"/></w:pPr><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">"#,
        );
        out.push_str(&xml_escape(field_instr));
        out.push_str(r#"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#);
        emit_text_run(
            "Atualize os campos no Word (Selecionar Tudo + F9).",
            &[TextMark::Italic],
            out,
        );
        out.push_str(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#);
        out.push('\n');
        return;
    }

    let right_pos = state.content_width_twips;
    let total = entries.len();
    for (idx, entry) in entries.iter().enumerate() {
        let (left_ind, title_tab, before_sp, after_sp) = match entry.level {
            1 => (0u32, 360u32, if idx == 0 { 0u32 } else { 200u32 }, 40u32),
            2 => (360u32, 920u32, 30u32, 40u32),
            _ => (720u32, 1360u32, 20u32, 30u32),
        };
        let leader_attr = if entry.dot_leader {
            r#" w:leader="dot""#
        } else {
            ""
        };
        out.push_str(&format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:jc w:val="left"/><w:ind w:left="{left_ind}" w:firstLine="0"/><w:tabs><w:tab w:val="left" w:pos="{title_tab}"/><w:tab w:val="right"{leader_attr} w:pos="{right_pos}"/></w:tabs><w:spacing w:before="{before_sp}" w:after="{after_sp}"/></w:pPr>"#
        ));

        if idx == 0 {
            out.push_str(r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">"#);
            out.push_str(&xml_escape(field_instr));
            out.push_str(r#"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#);
        }

        let marks: &[TextMark] = if entry.bold { &[TextMark::Bold] } else { &[] };
        if !entry.number.is_empty() {
            emit_text_run(&entry.number, marks, out);
            out.push_str("<w:r><w:tab/></w:r>");
        }
        emit_text_run(&entry.title, marks, out);
        if let Some(pg) = entry.page {
            out.push_str("<w:r><w:tab/></w:r>");
            emit_text_run(&pg.to_string(), marks, out);
        }

        if idx + 1 == total {
            out.push_str(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#);
        }
        out.push_str("</w:p>\n");
    }
}

fn collect_toc_preview_entries(doc: &Document, is_report_class: bool) -> Vec<TocPreviewEntry> {
    let mut entries = Vec::new();
    for block in &doc.blocks {
        if let Block::Heading {
            level,
            numbered,
            label,
            content,
            ..
        } = block
            && *level <= 3
        {
            let text = flatten_inlines_plain(content);
            if text.is_empty() {
                continue;
            }
            let lbl_entry = label.as_deref().and_then(|l| doc.labels.get(l));
            let number = if *numbered {
                lbl_entry
                    .map(|e| e.resolved_number.clone())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let page = lbl_entry.and_then(|e| e.resolved_page);
            let is_top_bold = *level == 1;
            entries.push(TocPreviewEntry {
                level: *level,
                number,
                title: text,
                page,
                bold: is_top_bold,
                dot_leader: !(is_report_class && *level == 1),
            });
        }
    }
    entries
}

fn collect_caption_preview_entries(doc: &Document, figures: bool) -> Vec<TocPreviewEntry> {
    let mut entries = Vec::new();
    let mut seq = 0usize;
    for block in &doc.blocks {
        let cap_and_label = match block {
            Block::Figure { label, caption, .. } if figures => Some((label.as_deref(), caption)),
            Block::Table { label, caption, .. } if !figures => Some((label.as_deref(), caption)),
            _ => None,
        };
        if let Some((label, Some(cap))) = cap_and_label {
            seq += 1;
            let text = flatten_inlines_plain(cap);
            if text.is_empty() {
                continue;
            }
            let lbl_entry = label.and_then(|l| doc.labels.get(l));
            let number = lbl_entry
                .map(|e| e.resolved_number.clone())
                .unwrap_or_else(|| seq.to_string());
            let page = lbl_entry.and_then(|e| e.resolved_page);
            entries.push(TocPreviewEntry {
                level: 2,
                number,
                title: text,
                page,
                bold: false,
                dot_leader: true,
            });
        }
    }
    entries
}

fn flatten_inlines_plain(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inl in inlines {
        match inl {
            Inline::Text { text, .. } => out.push_str(text),
            Inline::MathInline { latex, .. } => out.push_str(latex),
            Inline::CrossRef {
                fallback_text,
                target_label,
                ..
            } => out.push_str(fallback_text.as_deref().unwrap_or(target_label)),
            Inline::Citation {
                rendered_text,
                keys,
            } => {
                if let Some(txt) = rendered_text {
                    out.push_str(txt);
                } else {
                    out.push_str(&keys.join(", "));
                }
            }
            Inline::Link { content, .. } => out.push_str(&flatten_inlines_plain(content)),
            Inline::Footnote { .. } => {}
        }
    }
    out.trim().to_string()
}

fn inject_header_reference_into_sect_pr(sect_pr: &str, header_rel_id: &str) -> String {
    if sect_pr.contains("<w:headerReference") {
        return sect_pr.to_string();
    }
    let header_tag = format!(
        "\n    <w:headerReference w:type=\"default\" r:id=\"{}\"/>",
        xml_escape(header_rel_id)
    );
    if let Some(pos) = sect_pr.find("<w:sectPr>") {
        let insert_at = pos + "<w:sectPr>".len();
        let mut out = String::with_capacity(sect_pr.len() + header_tag.len());
        out.push_str(&sect_pr[..insert_at]);
        out.push_str(&header_tag);
        out.push_str(&sect_pr[insert_at..]);
        out
    } else {
        sect_pr.to_string()
    }
}

/// Constrói um `<w:sectPr>` em ordem estrita ECMA-376 preservando `<w:pgSz>`, `<w:pgMar>` e `<w:cols>`
/// do template base, aplicando referências de cabeçalho/rodapé (`default`/`first`), `nextPage`,
/// reinício de numeração (`pgNumType`), centralização vertical (`vAlign`) e `titlePg`.
fn build_custom_sect_pr(base_sect_pr: &str, opts: &SectionOpts) -> String {
    let extract_tag = |tag_prefix: &str| -> Option<String> {
        let start = base_sect_pr.find(tag_prefix)?;
        let rest = &base_sect_pr[start..];
        let end = rest.find("/>")? + 2;
        Some(rest[..end].to_string())
    };
    let pg_sz = extract_tag("<w:pgSz")
        .unwrap_or_else(|| r#"<w:pgSz w:w="11906" w:h="16838"/>"#.to_string());
    let pg_mar = extract_tag("<w:pgMar").unwrap_or_else(|| {
        r#"<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#
            .to_string()
    });
    let cols = extract_tag("<w:cols");

    let mut out = String::from("  <w:sectPr>\n");
    if let Some(rid) = opts.header_default.as_deref() {
        out.push_str(&format!(
            "    <w:headerReference w:type=\"default\" r:id=\"{}\"/>\n",
            xml_escape(rid)
        ));
    }
    if opts.title_pg
        && let Some(rid) = opts.header_first.as_deref()
    {
        out.push_str(&format!(
            "    <w:headerReference w:type=\"first\" r:id=\"{}\"/>\n",
            xml_escape(rid)
        ));
    }
    if let Some(rid) = opts.footer_default.as_deref() {
        out.push_str(&format!(
            "    <w:footerReference w:type=\"default\" r:id=\"{}\"/>\n",
            xml_escape(rid)
        ));
    }
    if opts.title_pg
        && let Some(rid) = opts.footer_first.as_deref()
    {
        out.push_str(&format!(
            "    <w:footerReference w:type=\"first\" r:id=\"{}\"/>\n",
            xml_escape(rid)
        ));
    }
    if opts.next_page {
        out.push_str("    <w:type w:val=\"nextPage\"/>\n");
    }
    out.push_str(&format!("    {pg_sz}\n"));
    out.push_str(&format!("    {pg_mar}\n"));
    if let Some(start) = opts.page_num_start {
        out.push_str(&format!("    <w:pgNumType w:start=\"{start}\"/>\n"));
    }
    if let Some(c) = cols {
        out.push_str(&format!("    {c}\n"));
    }
    if opts.v_align_center {
        out.push_str("    <w:vAlign w:val=\"center\"/>\n");
    }
    if opts.title_pg {
        out.push_str("    <w:titlePg/>\n");
    }
    out.push_str("  </w:sectPr>\n");
    out
}

/// Emite uma figura em DrawingML com `asvg:svgBlip` (vetor SVG) + fallback PNG 2x obrigatório,
/// seguida de legenda com `SEQ Figure \* ARABIC` + Bookmark.
fn emit_figure_block(
    state: &mut EmitState<'_>,
    label: Option<&str>,
    caption: Option<&[Inline]>,
    width_fraction: Option<f64>,
    assets: &FigureAssets,
    out: &mut String,
) {
    let fallback_path = Path::new(&assets.fallback_png_path);
    let fallback_bytes = fs::read(fallback_path).ok();

    if let Some(png_bytes) = fallback_bytes {
        let ext = fallback_path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg"))
            .unwrap_or_else(|| "png".to_string());
        let png_rid = state.alloc_media(&ext, png_bytes);

        let svg_rid = assets
            .svg_path
            .as_deref()
            .and_then(|p| fs::read(p).ok())
            .map(|svg_bytes| state.alloc_media("svg", svg_bytes));

        let (cx, cy) = compute_drawing_emus(assets, width_fraction, state.content_width_twips);
        let doc_pr_id = state.alloc_doc_pr_id();

        let blip_xml = if let Some(s_rid) = svg_rid {
            format!(
                r#"<a:blip r:embed="{png_rid}"><a:extLst><a:ext uri="{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}"><asvg:svgBlip r:embed="{s_rid}"/></a:ext></a:extLst></a:blip>"#
            )
        } else {
            format!(r#"<a:blip r:embed="{png_rid}"/>"#)
        };

        out.push_str(
            r#"<w:p><w:pPr><w:jc w:val="center"/><w:keepNext/><w:spacing w:before="320" w:after="0"/></w:pPr><w:r><w:drawing>"#,
        );
        out.push_str(&format!(
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">
  <wp:extent cx="{cx}" cy="{cy}"/>
  <wp:effectExtent l="0" t="0" r="0" b="0"/>
  <wp:docPr id="{doc_pr_id}" name="Picture {doc_pr_id}"/>
  <wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></wp:cNvGraphicFramePr>
  <a:graphic>
    <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
      <pic:pic>
        <pic:nvPicPr>
          <pic:cNvPr id="{doc_pr_id}" name="Picture {doc_pr_id}"/>
          <pic:cNvPicPr/>
        </pic:nvPicPr>
        <pic:blipFill>
          {blip_xml}
          <a:stretch><a:fillRect/></a:stretch>
        </pic:blipFill>
        <pic:spPr>
          <a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
        </pic:spPr>
      </pic:pic>
    </a:graphicData>
  </a:graphic>
</wp:inline>"#
        ));
        out.push_str("</w:drawing></w:r></w:p>\n");
    } else {
        state.diagnostics.push(Diagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "EMIT001".to_string(),
            message: format!(
                "Arquivo de imagem não encontrado ao emitir .docx: '{}'",
                assets.fallback_png_path
            ),
            suggestion: Some(
                "Verifique se o caminho da figura existe em relação ao arquivo .tex principal."
                    .to_string(),
            ),
            span: None,
        });
        emit_simple_paragraph(
            state,
            Some("Caption"),
            None,
            None,
            None,
            &[Inline::Text {
                text: format!("[Imagem ausente: {}]", assets.fallback_png_path),
                marks: vec![TextMark::Italic],
                color: None,
            }],
            out,
        );
    }

    // Legenda da figura abaixo da imagem com SEQ Figure + Bookmark (usando \figurename real do TeX!)
    if caption.is_some() || label.is_some() {
        let cached = label
            .and_then(|l| state.doc.labels.get(l))
            .map(|e| e.resolved_number.as_str())
            .unwrap_or("1");
        let bold_caption_prefix = !state.latex_faithful;
        let prefix_marks: &[TextMark] = if bold_caption_prefix {
            &[TextMark::Bold]
        } else {
            &[]
        };
        let fig_word = format!("{} ", state.figure_label);
        out.push_str(
            r#"<w:p><w:pPr><w:pStyle w:val="Caption"/><w:spacing w:before="220" w:after="360"/></w:pPr>"#,
        );
        emit_text_run(&fig_word, prefix_marks, out);
        emit_bookmarked_seq_field(state, label, "Figure", cached, bold_caption_prefix, out);
        if let Some(cap) = caption {
            emit_text_run(": ", prefix_marks, out);
            emit_inlines(state, cap, out);
        }
        out.push_str("</w:p>\n");
    }
    state.last_block_was_float = true;
}

fn compute_drawing_emus(
    assets: &FigureAssets,
    width_fraction: Option<f64>,
    content_width_twips: u32,
) -> (u64, u64) {
    let max_width_emu = u64::from(content_width_twips) * EMU_PER_TWIP;
    let raw_w = assets.width_pt.unwrap_or(320.0).max(16.0);
    let raw_h = assets.height_pt.unwrap_or(200.0).max(16.0);
    let aspect = raw_h / raw_w;

    let mut cx = if let Some(frac) = width_fraction {
        (max_width_emu as f64 * frac.clamp(0.05, 1.0)).round() as u64
    } else {
        (raw_w * EMU_PER_PT).round() as u64
    };

    if cx > max_width_emu {
        cx = max_width_emu;
    }
    let cy = ((cx as f64) * aspect).round().max(12_700.0) as u64;
    (cx, cy)
}

/// Detecta se o final do documento (sem bibliografia) consiste exclusivamente em floats
/// (`Table`/`Figure`) que o motor TeX posicionou em uma página final dedicada (`resolved_page > max_anterior`),
/// caso em que o LaTeX centraliza verticalmente a página de floats (`<w:vAlign w:val="center"/>`).
fn detect_trailing_float_page_start(doc: &Document) -> Option<usize> {
    if !doc.bibliography.is_empty() || doc.blocks.len() < 2 {
        return None;
    }
    let page_of = |b: &Block| -> Option<u32> {
        let lbl = match b {
            Block::Heading { label, .. }
            | Block::MathBlock { label, .. }
            | Block::Table { label, .. }
            | Block::Figure { label, .. }
            | Block::Theorem { label, .. } => label.as_deref()?,
            _ => return None,
        };
        doc.labels.get(lbl).and_then(|e| e.resolved_page)
    };

    let last_float_page = match doc.blocks.last()? {
        b @ (Block::Table { .. } | Block::Figure { .. }) => page_of(b)?,
        _ => return None,
    };
    if last_float_page < 2 {
        return None;
    }

    let mut split_idx = doc.blocks.len() - 1;
    while split_idx > 0 {
        let prev = &doc.blocks[split_idx - 1];
        if matches!(prev, Block::Table { .. } | Block::Figure { .. })
            && page_of(prev) == Some(last_float_page)
        {
            split_idx -= 1;
        } else {
            break;
        }
    }
    if split_idx == 0 {
        return None;
    }

    let max_prev_page = doc.blocks[..split_idx]
        .iter()
        .filter_map(page_of)
        .max()
        .unwrap_or(1);

    (max_prev_page < last_float_page).then_some(split_idx)
}

/// Emite um parágrafo invisível de 1pt (`w:line="20"`) com `<w:sectPr>` para encerrar a seção anterior
/// sem afetar a justificação da última linha do parágrafo precedente no Word (que esticaria a última linha
/// se `<w:sectPr>` estivesse dentro do `<w:pPr>` de um parágrafo justificado `w:jc="both"`).
fn emit_section_break_paragraph(body: &mut String, sect_pr_xml: &str) {
    let trimmed_sect = sect_pr_xml.trim();
    body.push_str(&format!(
        r#"<w:p><w:pPr><w:jc w:val="left"/><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>{trimmed_sect}</w:pPr></w:p>
"#
    ));
}

/// Constrói o `<w:sectPr>` final da página exclusiva de floats com `<w:type w:val="nextPage"/>`
/// e `<w:vAlign w:val="center"/>` (espelhando 1:1 o alinhamento vertical centralizado do LaTeX).
fn make_centered_float_page_sect_pr(base_sect_pr: &str) -> String {
    let mut out = base_sect_pr.to_string();
    if !out.contains("<w:type ")
        && let Some(pos) = out.find("<w:pgSz")
    {
        out.insert_str(pos, "<w:type w:val=\"nextPage\"/>\n    ");
    }
    if !out.contains("<w:vAlign ")
        && let Some(pos) = out.rfind("</w:sectPr>")
    {
        out.insert_str(pos, "  <w:vAlign w:val=\"center\"/>\n  ");
    }
    out
}

fn is_align_math_block(block: &Block) -> bool {
    matches!(
        block,
        Block::MathBlock { environment: Some(env), .. }
            if matches!(env.as_str(), "align" | "align*" | "aligned" | "eqnarray" | "eqnarray*")
    )
}

/// Divide uma linha de `align` no primeiro `&` de nível superior (fora de `{...}`).
fn split_first_top_level_amp(latex: &str) -> (&str, &str) {
    let bytes = latex.as_bytes();
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b'&' if depth == 0 => {
                return (latex[..i].trim(), latex[i + 1..].trim());
            }
            _ => {}
        }
        i += 1;
    }
    ("", latex.trim())
}

/// Estima largura visual aproximada (em unidades de caractere) de um fragmento LaTeX math
/// para centralizar horizontalmente o eixo `&` em blocos `align`.
fn estimate_math_width_units(latex: &str) -> usize {
    let mut units = 0usize;
    let mut chars = latex.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let mut cmd = String::new();
                while let Some(&nc) = chars.peek() {
                    if nc.is_ascii_alphabetic() {
                        cmd.push(nc);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if cmd.is_empty() {
                    let _ = chars.next();
                    units += 1;
                } else {
                    match cmd.as_str() {
                        "quad" => units += 2,
                        "qquad" => units += 4,
                        "dots" | "cdots" | "ldots" | "pmod" => units += 3,
                        "text" | "textrm" | "mathrm" | "underbrace" | "overbrace" | "overset"
                        | "underset" | "underline" | "cancel" => {}
                        _ => units += 1,
                    }
                }
            }
            '{' | '}' | '^' | '_' | ' ' | '\t' | '\n' => {}
            _ => units += 1,
        }
    }
    units
}

/// Emite um sistema `align` multilinha em uma única tabela sem bordas de 3 colunas
/// (`[LHS alinhado à direita, RHS alinhado à esquerda, (X) alinhado à direita]`),
/// garantindo alinhamento vertical perfeito no operador `&` (ex.: `=`, `\leq`) e numeração `SEQ Equation` por linha.
fn emit_aligned_equation_table(state: &mut EmitState<'_>, blocks: &[Block], out: &mut String) {
    state.last_block_was_float = false;

    struct AlignRow<'a> {
        lhs: &'a str,
        rhs: &'a str,
        numbered: bool,
        label: Option<&'a str>,
        resolved_number: Option<&'a str>,
    }

    let mut rows: Vec<AlignRow<'_>> = Vec::with_capacity(blocks.len());
    let mut max_lhs = 0usize;
    let mut max_rhs = 0usize;

    for b in blocks {
        if let Block::MathBlock {
            latex,
            numbered,
            label,
            resolved_number,
            ..
        } = b
        {
            let (lhs, rhs) = split_first_top_level_amp(latex);
            max_lhs = max_lhs.max(estimate_math_width_units(lhs));
            max_rhs = max_rhs.max(estimate_math_width_units(rhs));
            rows.push(AlignRow {
                lhs,
                rhs,
                numbered: *numbered,
                label: label.as_deref(),
                resolved_number: resolved_number.as_deref(),
            });
        }
    }
    if rows.is_empty() {
        return;
    }

    let table_w = state.content_width_twips;
    let num_w = (table_w / 9).clamp(640, 1000);
    let usable_eq = table_w.saturating_sub(num_w);
    let lhs_est = (max_lhs as u32) * 105;
    let rhs_est = (max_rhs as u32) * 105;
    let total_est = (lhs_est + rhs_est).min(usable_eq);
    let left_pad = table_w.saturating_sub(total_est) / 2;
    let lhs_w = (left_pad + lhs_est).clamp(usable_eq / 5, usable_eq * 3 / 5);
    let rhs_w = usable_eq.saturating_sub(lhs_w).max(1200);

    out.push_str("<w:tbl><w:tblPr>");
    out.push_str(&format!(
        r#"<w:tblW w:w="{table_w}" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#
    ));
    out.push_str(
        r#"<w:tblBorders>
      <w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>
    </w:tblBorders><w:tblCellMar>
      <w:top w:w="15" w:type="dxa"/>
      <w:left w:w="0" w:type="dxa"/>
      <w:bottom w:w="15" w:type="dxa"/>
      <w:right w:w="0" w:type="dxa"/>
    </w:tblCellMar></w:tblPr>"#,
    );
    out.push_str(&format!(
        r#"<w:tblGrid><w:gridCol w:w="{lhs_w}"/><w:gridCol w:w="{rhs_w}"/><w:gridCol w:w="{num_w}"/></w:tblGrid>"#
    ));

    let total_rows = rows.len();
    for (
        idx,
        AlignRow {
            lhs,
            rhs,
            numbered,
            label,
            resolved_number,
        },
    ) in rows.into_iter().enumerate()
    {
        let sp_before = if idx == 0 { 100 } else { 20 };
        let sp_after = if idx + 1 == total_rows { 100 } else { 20 };

        out.push_str("<w:tr>");

        // Coluna 1: LHS alinhado à direita contra o eixo `&` usando `<m:oMathParaPr><m:jc m:val="right"/>`
        // (sem `<m:jc>`, um parágrafo contendo apenas `<m:oMath>` é centralizado automaticamente pelo Word!)
        out.push_str(&format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{lhs_w}" w:type="dxa"/><w:tcMar><w:right w:w="60" w:type="dxa"/></w:tcMar><w:vAlign w:val="center"/></w:tcPr>"#
        ));
        if lhs.is_empty() {
            out.push_str(&format!(
                r#"<w:p><w:pPr><w:jc w:val="right"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr></w:p>"#
            ));
        } else {
            let omml = latex_to_omml_inline(lhs);
            state.diagnostics.extend(omml.diagnostics);
            let xml = if state.math_font != "Cambria Math" {
                omml.xml.replace("Cambria Math", &state.math_font)
            } else {
                omml.xml
            };
            out.push_str(&format!(
                r#"<w:p><w:pPr><w:jc w:val="right"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr><m:oMathPara><m:oMathParaPr><m:jc m:val="right"/></m:oMathParaPr>{xml}</m:oMathPara></w:p>"#
            ));
        }
        out.push_str("</w:tc>");

        // Coluna 2: RHS alinhado à esquerda a partir do eixo `&` usando `<m:oMathParaPr><m:jc m:val="left"/>`
        out.push_str(&format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{rhs_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr>"#
        ));
        if rhs.is_empty() {
            out.push_str(&format!(
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr></w:p>"#
            ));
        } else {
            let omml = latex_to_omml_inline(rhs);
            state.diagnostics.extend(omml.diagnostics);
            let xml = if state.math_font != "Cambria Math" {
                omml.xml.replace("Cambria Math", &state.math_font)
            } else {
                omml.xml
            };
            out.push_str(&format!(
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr><m:oMathPara><m:oMathParaPr><m:jc m:val="left"/></m:oMathParaPr>{xml}</m:oMathPara></w:p>"#
            ));
        }
        out.push_str("</w:tc>");

        // Coluna 3: número `(X)` alinhado à direita (se linha numerada)
        out.push_str(&format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{num_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:pPr><w:jc w:val="right"/><w:spacing w:before="{sp_before}" w:after="{sp_after}"/></w:pPr>"#
        ));
        if numbered {
            let cached_num = resolved_number
                .or_else(|| {
                    label
                        .and_then(|k| state.doc.labels.get(k))
                        .map(|e| e.resolved_number.as_str())
                })
                .unwrap_or("1");
            emit_text_run("(", &[], out);
            emit_bookmarked_seq_field(state, label, "Equation", cached_num, false, out);
            emit_text_run(")", &[], out);
        }
        out.push_str("</w:p></w:tc></w:tr>");
    }

    out.push_str("</w:tbl>\n");
}

/// Emite uma equação numerada em tabela sem bordas de 3 colunas (equação centralizada + número `(X)` à direita)
/// usando campo dinâmico `SEQ Equation \* ARABIC` envolvido por Bookmark.
fn emit_numbered_equation_table(
    state: &mut EmitState<'_>,
    omml_para_xml: &str,
    label: Option<&str>,
    resolved_number: Option<&str>,
    out: &mut String,
) {
    let table_w = state.content_width_twips;
    let side_w = (table_w / 9).clamp(640, 1000);
    let center_w = table_w.saturating_sub(2 * side_w);
    let cached_num = resolved_number
        .or_else(|| {
            label
                .and_then(|k| state.doc.labels.get(k))
                .map(|e| e.resolved_number.as_str())
        })
        .unwrap_or("1");

    out.push_str("<w:tbl><w:tblPr>");
    out.push_str(&format!(
        r#"<w:tblW w:w="{table_w}" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#
    ));
    out.push_str(
        r#"<w:tblBorders>
      <w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>
    </w:tblBorders></w:tblPr>"#,
    );
    out.push_str(&format!(
        r#"<w:tblGrid><w:gridCol w:w="{side_w}"/><w:gridCol w:w="{center_w}"/><w:gridCol w:w="{side_w}"/></w:tblGrid>"#
    ));
    out.push_str("<w:tr>");

    // Coluna 1 (espaçador esquerdo)
    out.push_str(&format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="{side_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p/></w:tc>"#
    ));

    // Coluna 2 (equação OMML centralizada)
    out.push_str(&format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="{center_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:pPr><w:jc w:val="center"/><w:spacing w:before="120" w:after="110"/></w:pPr>"#
    ));
    out.push_str(omml_para_xml);
    out.push_str("</w:p></w:tc>");

    // Coluna 3 (número `(X)` alinhado à direita com campo SEQ + Bookmark)
    out.push_str(&format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="{side_w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:pPr><w:jc w:val="right"/><w:spacing w:before="120" w:after="110"/></w:pPr>"#
    ));
    emit_text_run("(", &[], out);
    emit_bookmarked_seq_field(state, label, "Equation", cached_num, false, out);
    emit_text_run(")", &[], out);
    out.push_str("</w:p></w:tc></w:tr></w:tbl>\n");
}

#[allow(clippy::too_many_arguments)]
fn emit_table_block(
    state: &mut EmitState<'_>,
    label: Option<&str>,
    caption: Option<&[Inline]>,
    booktabs: bool,
    long_table: bool,
    full_width: bool,
    rows: &[tex2docx_ir::TableRow],
    out: &mut String,
) {
    // Legenda da tabela acima com SEQ Table + Bookmark (usando \tablename real do TeX!)
    if caption.is_some() || label.is_some() {
        let cached = label
            .and_then(|l| state.doc.labels.get(l))
            .map(|e| e.resolved_number.as_str())
            .unwrap_or("1");
        let bold_caption_prefix = !state.latex_faithful;
        let prefix_marks: &[TextMark] = if bold_caption_prefix {
            &[TextMark::Bold]
        } else {
            &[]
        };
        let tab_word = format!("{} ", state.table_label);
        out.push_str(r#"<w:p><w:pPr><w:pStyle w:val="Caption"/></w:pPr>"#);
        emit_text_run(&tab_word, prefix_marks, out);
        emit_bookmarked_seq_field(state, label, "Table", cached, bold_caption_prefix, out);
        if let Some(cap) = caption {
            emit_text_run(": ", prefix_marks, out);
            emit_inlines(state, cap, out);
        }
        out.push_str("</w:p>\n");
        if state.latex_faithful && long_table {
            // No pacote `longtable`, `\caption{...} \\` introduz uma folga vertical adicional
            // (~11pt) acima do `\toprule` em relação ao `\begin{table}` padrão. Usamos parágrafo
            // espaçador exato com `keepNext` (100% determinístico no Word antes de `<w:tbl>`).
            out.push_str(
                r#"<w:p><w:pPr><w:keepNext/><w:spacing w:before="0" w:after="0" w:line="220" w:lineRule="exact"/></w:pPr></w:p>
"#,
            );
        }
    }

    // Calcula largura máxima considerando células mescladas verticalmente (grade 2D)
    let mut grid_cols: usize = 1;
    let mut active_spans: Vec<(usize, u32)> = Vec::new(); // (remaining_rows, colspan_owner_col)
    for row in rows {
        let occupied: usize = active_spans.iter().filter(|(rem, _)| *rem > 0).count();
        let row_new_cols: usize = row.cells.iter().map(|c| c.colspan as usize).sum();
        grid_cols = grid_cols.max(occupied + row_new_cols);
        active_spans.resize(grid_cols, (0, 0));

        let mut col_idx = 0usize;
        for cell in &row.cells {
            while col_idx < grid_cols && active_spans[col_idx].0 > 0 {
                col_idx += 1;
            }
            if col_idx + cell.colspan as usize > grid_cols {
                grid_cols = col_idx + cell.colspan as usize;
                active_spans.resize(grid_cols, (0, 0));
            }
            if cell.rowspan > 1 {
                for slot in &mut active_spans[col_idx..col_idx + cell.colspan as usize] {
                    *slot = (cell.rowspan as usize, cell.colspan);
                }
            }
            col_idx += cell.colspan as usize;
        }
        for slot in &mut active_spans {
            if slot.0 > 0 {
                slot.0 -= 1;
            }
        }
    }

    let max_cols = grid_cols.max(1);
    let table_w = state.content_width_twips;
    let use_autofit = state.latex_faithful && booktabs && !full_width;
    let col_widths =
        compute_proportional_col_widths(rows, max_cols, table_w, state.body_font_size_hp);

    out.push_str("<w:tbl><w:tblPr>");
    if use_autofit {
        out.push_str(r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="autofit"/>"#);
    } else {
        out.push_str(&format!(
            r#"<w:tblW w:w="{table_w}" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#
        ));
    }
    out.push_str(r#"<w:jc w:val="center"/>"#);
    if booktabs {
        out.push_str(
            r#"<w:tblBorders>
      <w:top w:val="single" w:sz="6" w:space="0" w:color="000000"/>
      <w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:bottom w:val="single" w:sz="6" w:space="0" w:color="000000"/>
      <w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>
      <w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>
    </w:tblBorders>"#,
        );
    } else {
        out.push_str(
            r#"<w:tblBorders>
      <w:top w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>
      <w:left w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>
      <w:bottom w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>
      <w:right w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>
      <w:insideH w:val="single" w:sz="4" w:space="0" w:color="D9D9D9"/>
      <w:insideV w:val="single" w:sz="4" w:space="0" w:color="D9D9D9"/>
    </w:tblBorders>"#,
        );
    }
    let (cell_mar_top, cell_mar_bottom) = if state.latex_faithful && booktabs {
        (0u32, 0u32)
    } else {
        (20u32, 20u32)
    };
    out.push_str(&format!(
        r#"<w:tblCellMar>
      <w:top w:w="{cell_mar_top}" w:type="dxa"/>
      <w:left w:w="120" w:type="dxa"/>
      <w:bottom w:w="{cell_mar_bottom}" w:type="dxa"/>
      <w:right w:w="120" w:type="dxa"/>
    </w:tblCellMar></w:tblPr><w:tblGrid>"#
    ));
    for w in &col_widths {
        out.push_str(&format!(r#"<w:gridCol w:w="{w}"/>"#));
    }
    out.push_str("</w:tblGrid>");

    let span_width = |start_col: usize, span: u32| -> u32 {
        let end = (start_col + span as usize).min(col_widths.len());
        col_widths[start_col..end]
            .iter()
            .copied()
            .sum::<u32>()
            .max(360)
    };

    // Grade de ocupação 2D para emitir `<w:vMerge/>` de continuação exata nas linhas cobertas por `rowspan > 1`
    let mut vmerge_remaining: Vec<u32> = vec![0; max_cols];
    let mut vmerge_colspan: Vec<u32> = vec![1; max_cols];
    let total_rows = rows.len();

    for (row_idx, row) in rows.iter().enumerate() {
        let prev_was_header = row_idx > 0 && rows[row_idx - 1].is_header;
        let is_last_row = row_idx + 1 == total_rows;
        let row_tc_mar = if state.latex_faithful && booktabs {
            let top = if row.is_header {
                30
            } else if prev_was_header {
                35
            } else {
                0
            };
            let bottom = if row.is_header {
                30
            } else if is_last_row {
                35
            } else {
                0
            };
            if top > 0 || bottom > 0 {
                let mut m = String::from("<w:tcMar>");
                if top > 0 {
                    m.push_str(&format!(r#"<w:top w:w="{top}" w:type="dxa"/>"#));
                }
                if bottom > 0 {
                    m.push_str(&format!(r#"<w:bottom w:w="{bottom}" w:type="dxa"/>"#));
                }
                m.push_str("</w:tcMar>");
                Some(m)
            } else {
                None
            }
        } else {
            None
        };
        out.push_str("<w:tr>");
        if row.is_header || long_table {
            out.push_str("<w:trPr>");
            if long_table {
                out.push_str("<w:cantSplit/>");
            }
            if row.is_header {
                out.push_str("<w:tblHeader/>");
            }
            out.push_str("</w:trPr>");
        }
        let mut col_idx: usize = 0;
        let mut cell_iter = row.cells.iter().peekable();

        while col_idx < max_cols {
            if vmerge_remaining[col_idx] > 0 {
                let span = vmerge_colspan[col_idx].max(1);
                let cell_w = span_width(col_idx, span);
                out.push_str("<w:tc><w:tcPr>");
                if use_autofit {
                    out.push_str(r#"<w:tcW w:w="0" w:type="auto"/>"#);
                } else {
                    out.push_str(&format!(r#"<w:tcW w:w="{cell_w}" w:type="dxa"/>"#));
                }
                if span > 1 {
                    out.push_str(&format!(r#"<w:gridSpan w:val="{span}"/>"#));
                }
                out.push_str("<w:vMerge/>");
                if let Some(hex) = row.shading_hex.as_deref() {
                    out.push_str(&format!(
                        r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#,
                        xml_escape(hex)
                    ));
                }
                out.push_str("<w:vAlign w:val=\"center\"/>");
                out.push_str("</w:tcPr><w:p/></w:tc>");

                for offset in 0..span as usize {
                    if col_idx + offset < vmerge_remaining.len() {
                        vmerge_remaining[col_idx + offset] =
                            vmerge_remaining[col_idx + offset].saturating_sub(1);
                    }
                }
                col_idx += span as usize;
                continue;
            }

            let Some(cell) = cell_iter.next() else {
                let cell_w = span_width(col_idx, 1);
                out.push_str("<w:tc><w:tcPr>");
                if use_autofit {
                    out.push_str(r#"<w:tcW w:w="0" w:type="auto"/>"#);
                } else {
                    out.push_str(&format!(r#"<w:tcW w:w="{cell_w}" w:type="dxa"/>"#));
                }
                if let Some(hex) = row.shading_hex.as_deref() {
                    out.push_str(&format!(
                        r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#,
                        xml_escape(hex)
                    ));
                }
                out.push_str("</w:tcPr><w:p/></w:tc>");
                col_idx += 1;
                continue;
            };

            let cell_w = span_width(col_idx, cell.colspan);
            out.push_str("<w:tc><w:tcPr>");
            if use_autofit {
                out.push_str(r#"<w:tcW w:w="0" w:type="auto"/>"#);
            } else {
                out.push_str(&format!(r#"<w:tcW w:w="{cell_w}" w:type="dxa"/>"#));
            }
            if cell.colspan > 1 {
                out.push_str(&format!(r#"<w:gridSpan w:val="{}"/>"#, cell.colspan));
            }
            if cell.rowspan > 1 {
                out.push_str(r#"<w:vMerge w:val="restart"/>"#);
                for offset in 0..cell.colspan as usize {
                    if col_idx + offset < vmerge_remaining.len() {
                        vmerge_remaining[col_idx + offset] = cell.rowspan - 1;
                        vmerge_colspan[col_idx + offset] = cell.colspan;
                    }
                }
            }
            if booktabs && row.is_header {
                out.push_str(
                    r#"<w:tcBorders><w:bottom w:val="single" w:sz="4" w:space="0" w:color="000000"/></w:tcBorders>"#,
                );
            }
            if let Some(hex) = cell.shading_hex.as_deref().or(row.shading_hex.as_deref()) {
                out.push_str(&format!(
                    r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#,
                    xml_escape(hex)
                ));
            }
            if let Some(ref tc_mar) = row_tc_mar {
                out.push_str(tc_mar);
            }
            if state.latex_faithful && cell.rowspan == 1 {
                out.push_str(r#"<w:vAlign w:val="top"/>"#);
            } else {
                out.push_str(r#"<w:vAlign w:val="center"/>"#);
            }
            out.push_str("</w:tcPr>");

            if cell.blocks.is_empty() {
                out.push_str("<w:p/>");
            } else {
                let force_header_bold = row.is_header && !state.latex_faithful;
                for b in &cell.blocks {
                    if let Block::Paragraph { content, .. } = b {
                        let final_content: Vec<Inline> = if force_header_bold {
                            content
                                .iter()
                                .map(|inl| match inl {
                                    Inline::Text { text, marks, color } => {
                                        let mut m = marks.clone();
                                        if !m.contains(&TextMark::Bold) {
                                            m.push(TextMark::Bold);
                                        }
                                        Inline::Text {
                                            text: text.clone(),
                                            marks: m,
                                            color: color.clone(),
                                        }
                                    }
                                    other => other.clone(),
                                })
                                .collect()
                        } else {
                            content.clone()
                        };
                        emit_table_cell_paragraph(state, cell.align, &final_content, out);
                    } else {
                        emit_block(state, b, Some(cell.align), out);
                    }
                }
            }
            out.push_str("</w:tc>");
            col_idx += cell.colspan as usize;
        }
        out.push_str("</w:tr>");
    }

    out.push_str("</w:tbl>\n");
    state.last_block_was_float = true;
}

/// Calcula larguras proporcionais de coluna (em twips) ponderadas pelo conteúdo real de cada coluna,
/// espelhando o comportamento do `tabularx`: colunas curtas (`l`/`r`/`c`) recebem largura real
/// suficiente para caber em uma única linha sem quebrar palavras (`Código`, `Planejado`, `Concluído`),
/// e colunas descritivas longas (`X`) absorvem o restante de `\textwidth`.
fn compute_proportional_col_widths(
    rows: &[tex2docx_ir::TableRow],
    max_cols: usize,
    table_w: u32,
    body_font_size_hp: u32,
) -> Vec<u32> {
    if max_cols <= 1 {
        return vec![table_w.max(360)];
    }

    let mut max_chars = vec![4usize; max_cols];
    for row in rows {
        let mut col = 0usize;
        for cell in &row.cells {
            if cell.colspan == 1 && col < max_cols {
                let len: usize = cell
                    .blocks
                    .iter()
                    .map(|b| match b {
                        Block::Paragraph { content, .. } => {
                            flatten_inlines_plain(content).chars().count()
                        }
                        _ => 0,
                    })
                    .max()
                    .unwrap_or(0);
                max_chars[col] = max_chars[col].max(len);
            }
            col += cell.colspan as usize;
        }
    }

    // Largura aproximada por caractere em twips (~5.5 * half_points => ~132 twips em 12pt) + margem interna (240) + folga (80)
    let char_tw = (f64::from(body_font_size_hp) * 5.5).round().max(80.0);
    let cell_pad_tw = 320.0;
    let min_col = (table_w / (max_cols as u32 * 3)).clamp(480, 960);

    // Identifica colunas curtas (estilo `l`/`r`/`c`) vs. colunas expansíveis (estilo `X` do `tabularx`)
    let max_overall = max_chars.iter().copied().max().unwrap_or(4);
    let is_short: Vec<bool> = max_chars
        .iter()
        .map(|&c| c <= 20 && max_overall > c.saturating_mul(2))
        .collect();
    let has_short = is_short.iter().any(|&s| s);
    let has_wide = is_short.iter().any(|&s| !s);

    let mut widths = vec![min_col; max_cols];
    if has_short && has_wide {
        let mut short_total = 0u32;
        for (i, &short) in is_short.iter().enumerate() {
            if short {
                let needed = ((max_chars[i] as f64) * char_tw + cell_pad_tw).round() as u32;
                widths[i] = needed.max(min_col);
                short_total += widths[i];
            }
        }
        // Garante que colunas curtas nunca consumam mais de 60% da largura total
        let max_short_budget = (table_w * 3) / 5;
        if short_total > max_short_budget && short_total > 0 {
            let scale = f64::from(max_short_budget) / f64::from(short_total);
            short_total = 0;
            for (i, &short) in is_short.iter().enumerate() {
                if short {
                    widths[i] = ((f64::from(widths[i]) * scale).round() as u32).max(min_col);
                    short_total += widths[i];
                }
            }
        }
        let rem = table_w.saturating_sub(short_total);
        let wide_weight_sum: f64 = is_short
            .iter()
            .enumerate()
            .filter(|&(_, &s)| !s)
            .map(|(i, _)| (max_chars[i].max(8)) as f64)
            .sum::<f64>()
            .max(1.0);
        for (i, &short) in is_short.iter().enumerate() {
            if !short {
                let w = ((f64::from(rem) * (max_chars[i].max(8) as f64) / wide_weight_sum).round()
                    as u32)
                    .max(min_col);
                widths[i] = w;
            }
        }
    } else {
        let weights: Vec<f64> = max_chars.iter().map(|&c| (c.min(64) + 3) as f64).collect();
        let total_w: f64 = weights.iter().sum::<f64>().max(1.0);
        for (i, &w) in weights.iter().enumerate() {
            widths[i] = ((f64::from(table_w) * w / total_w).round() as u32).max(min_col);
        }
    }

    // Ajusta eventual diferença de arredondamento na coluna mais larga para que `sum == table_w`
    let sum: u32 = widths.iter().sum();
    if let Some((widest_idx, _)) = widths.iter().enumerate().max_by_key(|&(_, w)| *w) {
        if sum > table_w {
            let excess = sum - table_w;
            widths[widest_idx] = widths[widest_idx].saturating_sub(excess).max(min_col);
        } else if sum < table_w {
            widths[widest_idx] += table_w - sum;
        }
    }
    widths
}

/// Parágrafo dedicado para células de tabela: zera recuo de primeira linha (`firstLine="0"`),
/// suprime hifenização automática dentro de células (como o LaTeX em colunas `l`/`r`/`c`)
/// e usa espaçamento compacto fiel ao `booktabs` do LaTeX.
fn emit_table_cell_paragraph(
    state: &mut EmitState<'_>,
    align: TextAlign,
    inlines: &[Inline],
    out: &mut String,
) {
    let jc = match align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
    };
    if state.latex_faithful {
        let cell_line_tw = ((f64::from(state.body_font_size_hp) * 10.0) * 1.204).round() as u32;
        out.push_str(&format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:suppressAutoHyphens/><w:spacing w:before="0" w:after="0" w:line="{cell_line_tw}" w:lineRule="exact"/><w:ind w:left="0" w:right="0" w:firstLine="0"/><w:jc w:val="{jc}"/></w:pPr>"#
        ));
    } else {
        out.push_str(&format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:suppressAutoHyphens/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:ind w:left="0" w:right="0" w:firstLine="0"/><w:jc w:val="{jc}"/></w:pPr>"#
        ));
    }
    emit_inlines(state, inlines, out);
    out.push_str("</w:p>\n");
}

fn emit_simple_paragraph(
    state: &mut EmitState<'_>,
    style: Option<&str>,
    align: Option<TextAlign>,
    list_num_id: Option<u32>,
    first_line_indent_twips: Option<u32>,
    inlines: &[Inline],
    out: &mut String,
) {
    out.push_str("<w:p>");
    if style.is_some()
        || align.is_some()
        || list_num_id.is_some()
        || first_line_indent_twips.is_some()
    {
        out.push_str("<w:pPr>");
        if let Some(st) = style {
            out.push_str(&format!(r#"<w:pStyle w:val="{}"/>"#, xml_escape(st)));
        }
        if let Some(num_id) = list_num_id {
            out.push_str(&format!(
                r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{num_id}"/></w:numPr>"#
            ));
        }
        if let Some(al) = align {
            let val = match al {
                TextAlign::Left => "left",
                TextAlign::Center => "center",
                TextAlign::Right => "right",
            };
            out.push_str(&format!(r#"<w:jc w:val="{val}"/>"#));
        }
        if let Some(fl) = first_line_indent_twips {
            out.push_str(&format!(r#"<w:ind w:firstLine="{fl}"/>"#));
        }
        out.push_str("</w:pPr>");
    }
    emit_inlines(state, inlines, out);
    out.push_str("</w:p>\n");
}

fn emit_inlines(state: &mut EmitState<'_>, inlines: &[Inline], out: &mut String) {
    for inl in inlines {
        match inl {
            Inline::Text { text, marks, color } => {
                if text.contains('\n') {
                    for (idx, part) in text.split('\n').enumerate() {
                        if idx > 0 {
                            out.push_str("<w:r><w:br/></w:r>");
                        }
                        if !part.is_empty() {
                            emit_text_run_styled(
                                part,
                                marks,
                                color.as_deref(),
                                &state.mono_font,
                                &state.math_font,
                                out,
                            );
                        }
                    }
                } else if !text.is_empty() {
                    emit_text_run_styled(
                        text,
                        marks,
                        color.as_deref(),
                        &state.mono_font,
                        &state.math_font,
                        out,
                    );
                }
            }
            Inline::MathInline { latex, .. } => {
                let omml = latex_to_omml_inline(latex);
                state.diagnostics.extend(omml.diagnostics);
                let xml = if state.math_font != "Cambria Math" {
                    omml.xml.replace("Cambria Math", &state.math_font)
                } else {
                    omml.xml
                };
                out.push_str(&xml);
            }
            Inline::CrossRef {
                target_label,
                ref_kind,
                fallback_text,
            } => {
                emit_cross_ref_field(
                    state,
                    target_label,
                    *ref_kind,
                    fallback_text.as_deref(),
                    out,
                );
            }
            Inline::Citation {
                keys,
                rendered_text,
            } => {
                let txt = rendered_text
                    .clone()
                    .unwrap_or_else(|| format!("[{}]", keys.join(", ")));
                emit_text_run(&txt, &[], out);
            }
            Inline::Link { url, content } => {
                let rid = state.alloc_hyperlink(url);
                out.push_str(&format!(r#"<w:hyperlink r:id="{rid}" w:history="1">"#));
                for child in content {
                    match child {
                        Inline::Text { text, marks, color } => {
                            out.push_str("<w:r><w:rPr><w:rStyle w:val=\"Hyperlink\"/>");
                            emit_mark_rpr(marks, color.as_deref(), &state.mono_font, out);
                            out.push_str(r#"</w:rPr><w:t xml:space="preserve">"#);
                            out.push_str(&xml_escape(text));
                            out.push_str("</w:t></w:r>");
                        }
                        other => emit_inlines(state, std::slice::from_ref(other), out),
                    }
                }
                out.push_str("</w:hyperlink>");
            }
            Inline::Footnote { blocks } => {
                let fn_id = state.alloc_footnote(blocks);
                out.push_str(&format!(
                    r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="{fn_id}"/></w:r>"#
                ));
            }
        }
    }
}

/// Emite um campo `SEQ <seq_name> \* ARABIC` envolvido em `<w:bookmarkStart>/<w:bookmarkEnd>`.
/// Em classes com capítulos (`report`/`book`) cujo número resolvido tem formato `C.N` (ex.: `1.1`, `2.1`),
/// preserva o prefixo `C.` e usa `\s 1` para reiniciar a sequência a cada `Heading1`, garantindo que
/// `F9` no Microsoft Word nunca perca a numeração composta (`1.1`, `2.1`).
fn emit_bookmarked_seq_field(
    state: &mut EmitState<'_>,
    label: Option<&str>,
    seq_name: &str,
    cached_value: &str,
    bold: bool,
    out: &mut String,
) {
    let bm = label.map(|lbl| {
        let id = state.alloc_bookmark_num();
        let name = xml_escape(&state.bookmark_name_for_label(lbl));
        (id, name)
    });

    if let Some((id, ref name)) = bm {
        out.push_str(&format!(
            r#"<w:bookmarkStart w:id="{id}" w:name="{name}"/>"#
        ));
    }

    let marks: &[TextMark] = if bold { &[TextMark::Bold] } else { &[] };
    if state.is_report_class
        && let Some((prefix, seq_num)) = cached_value.rsplit_once('.')
        && !prefix.is_empty()
        && !seq_num.is_empty()
        && seq_num.chars().all(|c| c.is_ascii_digit())
    {
        emit_text_run(&format!("{prefix}."), marks, out);
        emit_complex_field(
            &format!(" SEQ {seq_name} \\* ARABIC \\s 1 "),
            seq_num,
            marks,
            out,
        );
    } else {
        emit_complex_field(
            &format!(" SEQ {seq_name} \\* ARABIC "),
            cached_value,
            marks,
            out,
        );
    }

    if let Some((id, _)) = bm {
        out.push_str(&format!(r#"<w:bookmarkEnd w:id="{id}"/>"#));
    }
}

/// Emite um campo `REF <bookmark_id> \h` pré-populado com o valor exato do `.aux`.
fn emit_cross_ref_field(
    state: &mut EmitState<'_>,
    target_label: &str,
    ref_kind: RefKind,
    fallback_text: Option<&str>,
    out: &mut String,
) {
    let entry = state.doc.labels.get(target_label);
    let raw_num = entry
        .map(|e| e.resolved_number.as_str())
        .or(fallback_text)
        .unwrap_or("??");

    let bm_name = entry
        .map(|e| e.bookmark_id.clone())
        .unwrap_or_else(|| make_bookmark_id(target_label));

    let wrap_parens = matches!(ref_kind, RefKind::Eqref);
    let cached_inner = if wrap_parens {
        raw_num
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(raw_num)
    } else {
        raw_num
    };

    if wrap_parens {
        emit_text_run("(", &[], out);
    }

    if entry.is_some() {
        emit_complex_field(
            &format!(" REF {bm_name} \\h \\* CHARFORMAT "),
            cached_inner,
            &[],
            out,
        );
    } else {
        emit_text_run(cached_inner, &[], out);
    }

    if wrap_parens {
        emit_text_run(")", &[], out);
    }
}

fn emit_complex_field(instr: &str, cached_value: &str, marks: &[TextMark], out: &mut String) {
    let rpr = if marks.is_empty() {
        String::new()
    } else {
        let mut s = String::from("<w:rPr>");
        emit_mark_rpr(marks, None, "Courier New", &mut s);
        s.push_str("</w:rPr>");
        s
    };
    out.push_str(&format!(
        r#"<w:r>{rpr}<w:fldChar w:fldCharType="begin"/></w:r>"#
    ));
    out.push_str(&format!(r#"<w:r>{rpr}<w:instrText xml:space="preserve">"#));
    out.push_str(&xml_escape(instr));
    out.push_str("</w:instrText></w:r>");
    out.push_str(&format!(
        r#"<w:r>{rpr}<w:fldChar w:fldCharType="separate"/></w:r>"#
    ));
    emit_text_run(cached_value, marks, out);
    out.push_str(&format!(
        r#"<w:r>{rpr}<w:fldChar w:fldCharType="end"/></w:r>"#
    ));
}

fn emit_text_run(text: &str, marks: &[TextMark], out: &mut String) {
    emit_text_run_styled(text, marks, None, "Courier New", "Cambria Math", out);
}

fn emit_text_run_styled(
    text: &str,
    marks: &[TextMark],
    color_hex: Option<&str>,
    mono_font: &str,
    math_font: &str,
    out: &mut String,
) {
    // Substitui U+25FB (◻, que o macOS renderiza como emoji cinza) por U+25A1 (□, Q.E.D. nítido)
    if text.contains('\u{25FB}') {
        let mf = xml_escape(math_font);
        let mut segments = text.split('\u{25FB}').peekable();
        while let Some(seg) = segments.next() {
            if !seg.is_empty() {
                emit_plain_text_run(seg, marks, color_hex, mono_font, out);
            }
            if segments.peek().is_some() {
                out.push_str(&format!(
                    r#"<w:r><w:tab/></w:r><w:r><w:rPr><w:rFonts w:ascii="{mf}" w:hAnsi="{mf}"/></w:rPr><w:t xml:space="preserve">□</w:t></w:r>"#
                ));
            }
        }
        return;
    }
    emit_plain_text_run(text, marks, color_hex, mono_font, out);
}

fn emit_plain_text_run(
    text: &str,
    marks: &[TextMark],
    color_hex: Option<&str>,
    mono_font: &str,
    out: &mut String,
) {
    // Em parágrafos justificados no Word, U+00A0 (vindo do `~` do LaTeX) não estica como no TeX,
    // deixando `Conforme (1)` colado e esticando exageradamente `(1)   e (2)`. Normalizamos para
    // espaço comum em prosa (preservando código `\texttt`).
    let normalized;
    let slice = if !marks.contains(&TextMark::Code) && text.contains('\u{00A0}') {
        normalized = text.replace('\u{00A0}', " ");
        normalized.as_str()
    } else {
        text
    };
    out.push_str("<w:r>");
    if !marks.is_empty() || color_hex.is_some() {
        out.push_str("<w:rPr>");
        emit_mark_rpr(marks, color_hex, mono_font, out);
        out.push_str("</w:rPr>");
    }
    out.push_str(r#"<w:t xml:space="preserve">"#);
    out.push_str(&xml_escape(slice));
    out.push_str("</w:t></w:r>");
}

fn emit_mark_rpr(marks: &[TextMark], color_hex: Option<&str>, mono_font: &str, out: &mut String) {
    for mark in marks {
        match mark {
            TextMark::Bold => out.push_str("<w:b/>"),
            TextMark::Italic => out.push_str("<w:i/>"),
            TextMark::Underline => out.push_str(r#"<w:u w:val="single"/>"#),
            TextMark::Code => {
                let mf = xml_escape(mono_font);
                out.push_str(&format!(
                    r#"<w:rFonts w:ascii="{mf}" w:hAnsi="{mf}" w:cs="{mf}"/>"#
                ));
            }
            TextMark::Superscript => out.push_str(r#"<w:vertAlign w:val="superscript"/>"#),
            TextMark::Subscript => out.push_str(r#"<w:vertAlign w:val="subscript"/>"#),
            TextMark::Smallcaps => out.push_str("<w:smallCaps/>"),
        }
    }
    if let Some(hex) = color_hex {
        out.push_str(&format!(r#"<w:color w:val="{}"/>"#, xml_escape(hex)));
    }
}
