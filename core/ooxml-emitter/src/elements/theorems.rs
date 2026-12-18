//! M14 — Emissão OOXML de teoremas, lemas, definições, proposições e provas (`amsthm`).

use crate::document_xml::{EmitState, emit_block, emit_inlines};
use crate::elements::fields::{emit_bookmarked_seq_field, emit_text_run};
use tex2docx_ir::{Block, Inline, TextMark};

pub(crate) fn emit_theorem_block(
    state: &mut EmitState<'_>,
    kind: &str,
    title: Option<&[Inline]>,
    numbered: bool,
    label: Option<&str>,
    body: &[Block],
    out: &mut String,
) {
    state.last_block_was_float = false;
    state.last_block_was_page_break = false;
    state.has_emitted_content_before = true;
    let is_proof = !numbered;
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
    if numbered {
        emit_text_run(" ", header_marks, out);
        let cached = label
            .and_then(|l| state.doc.labels.get(l))
            .map(|e| e.resolved_number.as_str())
            .unwrap_or("1");
        emit_bookmarked_seq_field(state, label, "Theorem", cached, true, out);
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
