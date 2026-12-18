//! M07 / M22 — Bloco de metadados (título, subtítulo, autores, data, resumo)
//! e seção de referências bibliográficas.

use crate::document_xml::{EmitState, emit_block, emit_inlines, emit_simple_paragraph};
use crate::elements::fields::emit_text_run;
use crate::template::ResolvedTemplate;
use tex2docx_ir::{Block, Inline, TextMark};

pub(crate) fn emit_metadata(
    state: &mut EmitState<'_>,
    template: &ResolvedTemplate,
    out: &mut String,
) {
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

pub(crate) fn emit_bibliography(state: &mut EmitState<'_>, out: &mut String) {
    if state.doc.bibliography.is_empty() {
        return;
    }

    let ref_heading = state.references_label.clone();
    if state.latex_faithful && state.last_block_was_float {
        out.push_str(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:ind w:left="0" w:hanging="0"/><w:spacing w:before="820" w:after="200"/></w:pPr>"#,
        );
        emit_text_run(&ref_heading, &[], out);
        out.push_str("</w:p>\n");
    } else if state.latex_faithful {
        out.push_str(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:ind w:left="0" w:hanging="0"/></w:pPr>"#,
        );
        emit_text_run(&ref_heading, &[], out);
        out.push_str("</w:p>\n");
    } else {
        emit_simple_paragraph(
            state,
            Some("Heading1"),
            None,
            None,
            None,
            &[Inline::plain(ref_heading)],
            out,
        );
    }
    state.last_block_was_float = false;

    let bib_label_marks: Vec<TextMark> = if state.latex_faithful {
        Vec::new()
    } else {
        vec![TextMark::Bold]
    };
    for entry in &state.doc.bibliography {
        if state.latex_faithful {
            out.push_str(r#"<w:p><w:pPr><w:pStyle w:val="Bibliography"/></w:pPr>"#);
            if let Some(lbl) = &entry.label {
                emit_text_run(&format!("[{lbl}]"), &bib_label_marks, out);
                out.push_str("<w:r><w:tab/></w:r>");
            }
            emit_inlines(state, &entry.content, out);
            out.push_str("</w:p>\n");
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
            emit_simple_paragraph(state, Some("Bibliography"), None, None, None, &inlines, out);
        }
    }
}
