//! M02a / M02b — Emissão de Sumário (`TOC`), Lista de Figuras (`LOF`) e Lista de Tabelas (`LOT`)
//! com prévia formatada em cache a partir dos rótulos/páginas resolvidos do `.aux`.

use crate::document_xml::EmitState;
use crate::elements::fields::emit_text_run;
use crate::parts::xml_escape;
use tex2docx_ir::{Block, Document, GeneratedListKind, Inline, TextMark};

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
pub(crate) fn emit_generated_list_block(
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
            out.push_str(
                r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">"#,
            );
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

pub(crate) fn flatten_inlines_plain(inlines: &[Inline]) -> String {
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
