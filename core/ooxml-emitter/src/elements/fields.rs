//! M01c / M20 / M21 — Campos dinâmicos (`SEQ`, `REF`), bookmarks determinísticos
//! e serialização de runs de texto com marcas tipográficas e cores `xcolor`.

use crate::document_xml::EmitState;
use crate::parts::xml_escape;
use tex2docx_ir::{RefKind, TextMark, make_bookmark_id};

/// Emite um campo `SEQ <seq_name> \* ARABIC` envolvido em `<w:bookmarkStart>/<w:bookmarkEnd>`.
/// Em classes com capítulos (`report`/`book`) cujo número resolvido tem formato `C.N` (ex.: `1.1`, `2.1`),
/// preserva o prefixo `C.` e usa `\s 1` para reiniciar a sequência a cada `Heading1`, garantindo que
/// `F9` no Microsoft Word nunca perca a numeração composta (`1.1`, `2.1`).
pub(crate) fn emit_bookmarked_seq_field(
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
pub(crate) fn emit_cross_ref_field(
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

pub(crate) fn emit_complex_field(
    instr: &str,
    cached_value: &str,
    marks: &[TextMark],
    out: &mut String,
) {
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

pub(crate) fn emit_text_run(text: &str, marks: &[TextMark], out: &mut String) {
    emit_text_run_styled(text, marks, None, "Courier New", "Cambria Math", out);
}

pub(crate) fn emit_text_run_styled(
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

pub(crate) fn emit_mark_rpr(
    marks: &[TextMark],
    color_hex: Option<&str>,
    mono_font: &str,
    out: &mut String,
) {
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
