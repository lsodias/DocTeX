//! Orquestrador de `word/document.xml` a partir da IR Canônica (`tex2docx-ir`).
//!
//! A serialização OOXML detalhada de cada elemento textual reside nos submódulos
//! coesos de [`crate::elements`] (ADR 0003). Este arquivo mantém apenas o estado
//! compartilhado de emissão (`EmitState`), o despacho principal (`emit_block`,
//! `emit_inlines`, `emit_simple_paragraph`) e a montagem final de `word/document.xml`.

use crate::elements::{
    callouts::emit_callout_block,
    fields::{emit_cross_ref_field, emit_mark_rpr, emit_text_run, emit_text_run_styled},
    figures::emit_figure_block,
    math::{emit_aligned_equation_table, emit_numbered_equation_table, is_align_math_block},
    metadata::{emit_bibliography, emit_metadata},
    sections::{
        SectionOpts, build_custom_sect_pr, detect_trailing_float_page_start,
        emit_section_break_paragraph, inject_header_reference_into_sect_pr,
        make_centered_float_page_sect_pr,
    },
    tables::emit_table_block,
    theorems::emit_theorem_block,
    toc::emit_generated_list_block,
};
use crate::parts::{A_NS, ASVG_NS, ExtraHfPart, MediaAsset, PIC_NS, REL_NS, WP_NS, xml_escape};
use crate::template::ResolvedTemplate;
use tex2docx_ir::{
    Block, Diagnostic, Document, HeaderFooterConfig, Inline, TextAlign, make_bookmark_id,
};
use tex2docx_math_omml::{OMML_NS, WORD_NS, latex_to_omml_display, latex_to_omml_inline};

/// Saída da geração de `word/document.xml` + recursos auxiliares coletados.
pub struct DocumentXmlResult {
    pub document_xml: String,
    pub hyperlinks: Vec<(String, String)>,
    pub media_assets: Vec<MediaAsset>,
    pub footnotes: Vec<(u32, String)>,
    pub extra_hf_parts: Vec<ExtraHfPart>,
    pub diagnostics: Vec<Diagnostic>,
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
        last_block_was_callout: false,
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
        heading_counters: [0; 6],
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
    emit_bibliography(&mut state, &mut body);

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

pub(crate) struct EmitState<'a> {
    pub(crate) doc: &'a Document,
    pub(crate) content_width_twips: u32,
    pub(crate) parindent_twips: u32,
    pub(crate) latex_faithful: bool,
    pub(crate) is_report_class: bool,
    pub(crate) suppress_next_parindent: bool,
    pub(crate) last_block_was_float: bool,
    pub(crate) last_block_was_page_break: bool,
    pub(crate) last_block_was_callout: bool,
    pub(crate) has_emitted_content_before: bool,
    pub(crate) abstract_label: String,
    pub(crate) figure_label: String,
    pub(crate) table_label: String,
    pub(crate) references_label: String,
    pub(crate) chapter_label: String,
    pub(crate) contents_label: String,
    pub(crate) list_figures_label: String,
    pub(crate) list_tables_label: String,
    next_bookmark_id: u32,
    next_rel_idx: u32,
    next_media_idx: u32,
    pub(crate) body_font_size_hp: u32,
    pub(crate) mono_font: String,
    pub(crate) math_font: String,
    next_doc_pr_id: u32,
    next_footnote_id: u32,
    heading_counters: [u32; 6],
    hyperlinks: Vec<(String, String)>,
    media_assets: Vec<MediaAsset>,
    footnotes: Vec<(u32, String)>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

impl EmitState<'_> {
    pub(crate) fn alloc_bookmark_num(&mut self) -> u32 {
        let id = self.next_bookmark_id;
        self.next_bookmark_id += 1;
        id
    }

    pub(crate) fn alloc_rel_id(&mut self) -> String {
        let rid = format!("rId{}", self.next_rel_idx);
        self.next_rel_idx += 1;
        rid
    }

    pub(crate) fn alloc_hyperlink(&mut self, url: &str) -> String {
        let rid = self.alloc_rel_id();
        self.hyperlinks.push((rid.clone(), url.to_string()));
        rid
    }

    pub(crate) fn alloc_media(&mut self, ext: &str, bytes: Vec<u8>) -> String {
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

    pub(crate) fn alloc_doc_pr_id(&mut self) -> u32 {
        let id = self.next_doc_pr_id;
        self.next_doc_pr_id += 1;
        id
    }

    pub(crate) fn alloc_footnote(&mut self, blocks: &[Block]) -> u32 {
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

    pub(crate) fn bookmark_name_for_label(&self, label: &str) -> String {
        self.doc
            .labels
            .get(label)
            .map(|e| e.bookmark_id.clone())
            .unwrap_or_else(|| make_bookmark_id(label))
    }

    /// Resolve o número hierárquico de um título numerado (`\section`, `\subsection`, `\chapter`),
    /// priorizando o ground truth do `.aux` quando há `\label` e mantendo contadores sequenciais
    /// fiéis quando o título não possui `\label`.
    pub(crate) fn resolve_heading_number(&mut self, level: u8, aux_number: Option<&str>) -> String {
        let idx = (level.clamp(1, 6) - 1) as usize;
        if let Some(raw) = aux_number
            && !raw.trim().is_empty()
        {
            let trimmed = raw.trim();
            let parsed: Vec<u32> = trimmed
                .split('.')
                .filter_map(|p| p.parse::<u32>().ok())
                .collect();
            if !parsed.is_empty() && parsed.len() <= 6 {
                for (i, val) in parsed.iter().enumerate() {
                    self.heading_counters[i] = *val;
                }
                for slot in &mut self.heading_counters[parsed.len()..] {
                    *slot = 0;
                }
            }
            return trimmed.to_string();
        }

        self.heading_counters[idx] += 1;
        for slot in &mut self.heading_counters[(idx + 1)..] {
            *slot = 0;
        }
        self.heading_counters[..=idx]
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(".")
    }
}

pub(crate) fn emit_block(
    state: &mut EmitState<'_>,
    block: &Block,
    align_override: Option<TextAlign>,
    out: &mut String,
) {
    if !matches!(block, Block::Callout { .. }) {
        state.last_block_was_callout = false;
    }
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
            let aux_entry = label
                .as_deref()
                .and_then(|l| state.doc.labels.get(l))
                .cloned();
            let resolved_number = if *numbered {
                Some(state.resolve_heading_number(
                    *level,
                    aux_entry.as_ref().map(|e| e.resolved_number.as_str()),
                ))
            } else {
                None
            };
            let has_number = resolved_number.is_some();

            // No `report.cls` (modo fiel 1:1), `\chapter{Título}` renderiza em dois parágrafos:
            //   1) `Chapter N` em `\huge\bfseries` (20.74pt) + 20pt de espaço inferior (com o bookmark no número)
            //   2) `Título` em `Heading1` (`\Huge\bfseries`, 24.88pt) + 40pt de espaço inferior
            if is_chapter && state.latex_faithful {
                state.last_block_was_float = false;
                state.last_block_was_page_break = false;
                state.has_emitted_content_before = true;

                if let Some(num_text) = resolved_number.as_deref() {
                    // Em `size12.clo` (`12pt`), `\huge` e `\Huge` são ambos 24.88pt (2.074x);
                    // em `10pt`/`11pt`, `\huge` é 20.74pt (~1.728x) e `\Huge` é 24.88pt.
                    let chap_label_hp = if state.body_font_size_hp >= 23 {
                        ((f64::from(state.body_font_size_hp) * 2.074).round() as u32).max(40)
                    } else {
                        ((f64::from(state.body_font_size_hp) * 1.728).round() as u32).max(34)
                    };
                    let chap_prefix = format!("{} ", state.chapter_label);
                    out.push_str(
                        r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:keepNext/><w:jc w:val="left"/><w:ind w:left="0" w:firstLine="0"/><w:spacing w:before="0" w:after="400" w:line="600" w:lineRule="atLeast"/></w:pPr>"#,
                    );
                    out.push_str(&format!(
                        r#"<w:r><w:rPr><w:b/><w:sz w:val="{chap_label_hp}"/><w:szCs w:val="{chap_label_hp}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
                        xml_escape(&chap_prefix)
                    ));
                    if let Some(entry) = aux_entry.as_ref() {
                        let bm_num = state.alloc_bookmark_num();
                        let bm_name = xml_escape(&entry.bookmark_id);
                        out.push_str(&format!(
                            r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/>"#
                        ));
                        out.push_str(&format!(
                            r#"<w:r><w:rPr><w:b/><w:sz w:val="{chap_label_hp}"/><w:szCs w:val="{chap_label_hp}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
                            xml_escape(num_text)
                        ));
                        out.push_str(&format!(r#"<w:bookmarkEnd w:id="{bm_num}"/></w:p>"#));
                    } else {
                        out.push_str(&format!(
                            r#"<w:r><w:rPr><w:b/><w:sz w:val="{chap_label_hp}"/><w:szCs w:val="{chap_label_hp}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
                            xml_escape(num_text)
                        ));
                    }
                    out.push('\n');
                } else if let Some(lbl) = label {
                    let bm_num = state.alloc_bookmark_num();
                    let bm_name = xml_escape(&state.bookmark_name_for_label(lbl));
                    out.push_str(&format!(
                        r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/><w:bookmarkEnd w:id="{bm_num}"/>"#
                    ));
                }

                out.push_str(
                    r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:ind w:left="0" w:firstLine="0" w:hanging="0"/></w:pPr>"#,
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
                out.push_str(r#"<w:ind w:left="0" w:firstLine="0" w:hanging="0"/>"#);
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

            // Emite o número da seção/capítulo (com bookmark para REF quando houver `\label`)
            if let Some(num_text) = resolved_number.as_deref() {
                if is_chapter {
                    let chap_prefix = format!("{} ", state.chapter_label);
                    emit_text_run(&chap_prefix, &[], out);
                }
                if let Some(entry) = aux_entry.as_ref() {
                    let bm_num = state.alloc_bookmark_num();
                    let bm_name = xml_escape(&entry.bookmark_id);
                    out.push_str(&format!(
                        r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/>"#
                    ));
                    emit_text_run(num_text, &[], out);
                    out.push_str(&format!(r#"<w:bookmarkEnd w:id="{bm_num}"/>"#));
                } else if let Some(lbl) = label {
                    let bm_num = state.alloc_bookmark_num();
                    let bm_name = xml_escape(&state.bookmark_name_for_label(lbl));
                    out.push_str(&format!(
                        r#"<w:bookmarkStart w:id="{bm_num}" w:name="{bm_name}"/>"#
                    ));
                    emit_text_run(num_text, &[], out);
                    out.push_str(&format!(r#"<w:bookmarkEnd w:id="{bm_num}"/>"#));
                } else {
                    emit_text_run(num_text, &[], out);
                }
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
            emit_theorem_block(
                state,
                kind,
                title.as_deref(),
                *numbered,
                label.as_deref(),
                body,
                out,
            );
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
        Block::Callout {
            title,
            frame_color,
            bg_color,
            label,
            compact,
            body,
            ..
        } => {
            emit_callout_block(
                state,
                title.as_deref(),
                frame_color.as_deref(),
                bg_color.as_deref(),
                label.as_deref(),
                *compact,
                body,
                out,
            );
        }
    }
}

pub(crate) fn emit_simple_paragraph(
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

pub(crate) fn emit_inlines(state: &mut EmitState<'_>, inlines: &[Inline], out: &mut String) {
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
