//! M03 / M09 — Propriedades de seção (`w:sectPr`), cabeçalhos/rodapés (`plain`/`fancyhdr`),
//! quebras de seção e páginas dedicadas de floats.

use crate::parts::xml_escape;
use tex2docx_ir::{Block, Document};

/// Opções de seção OOXML para espelhar `titlepage`, `plain` e `fancyhdr` do LaTeX.
#[derive(Debug, Clone, Default)]
pub(crate) struct SectionOpts {
    pub header_default: Option<String>,
    pub header_first: Option<String>,
    pub footer_default: Option<String>,
    pub footer_first: Option<String>,
    pub next_page: bool,
    pub page_num_start: Option<u32>,
    pub v_align_center: bool,
    pub title_pg: bool,
}

pub(crate) fn inject_header_reference_into_sect_pr(sect_pr: &str, header_rel_id: &str) -> String {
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
pub(crate) fn build_custom_sect_pr(base_sect_pr: &str, opts: &SectionOpts) -> String {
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

/// Detecta se o final do documento (sem bibliografia) consiste exclusivamente em floats
/// (`Table`/`Figure`) que o motor TeX posicionou em uma página final dedicada (`resolved_page > max_anterior`),
/// caso em que o LaTeX centraliza verticalmente a página de floats (`<w:vAlign w:val="center"/>`).
pub(crate) fn detect_trailing_float_page_start(doc: &Document) -> Option<usize> {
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
pub(crate) fn emit_section_break_paragraph(body: &mut String, sect_pr_xml: &str) {
    let trimmed_sect = sect_pr_xml.trim();
    body.push_str(&format!(
        r#"<w:p><w:pPr><w:jc w:val="left"/><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>{trimmed_sect}</w:pPr></w:p>
"#
    ));
}

/// Constrói o `<w:sectPr>` final da página exclusiva de floats com `<w:type w:val="nextPage"/>`
/// e `<w:vAlign w:val="center"/>` (espelhando 1:1 o alinhamento vertical centralizado do LaTeX).
pub(crate) fn make_centered_float_page_sect_pr(base_sect_pr: &str) -> String {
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
