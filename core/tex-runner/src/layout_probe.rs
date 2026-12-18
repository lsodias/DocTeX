//! Sonda não-intrusiva de registradores TeX (`\AtBeginDocument`) para extrair geometria,
//! fonte, recuo e rótulos localizados reais diretamente do motor `LuaLaTeX`.

use tex2docx_ir::LayoutMetadata;

const PROBE_SINGLE_LINE: &str = concat!(
    "\\makeatletter\\AtBeginDocument{",
    "\\typeout{TEX2DOCX_LAYOUT:paper_w=\\the\\paperwidth}",
    "\\typeout{TEX2DOCX_LAYOUT:paper_h=\\the\\paperheight}",
    "\\typeout{TEX2DOCX_LAYOUT:text_w=\\the\\textwidth}",
    "\\typeout{TEX2DOCX_LAYOUT:text_h=\\the\\textheight}",
    "\\typeout{TEX2DOCX_LAYOUT:margin_l=\\the\\dimexpr 1in+\\hoffset+\\oddsidemargin\\relax}",
    "\\typeout{TEX2DOCX_LAYOUT:margin_t=\\the\\dimexpr 1in+\\voffset+\\topmargin+\\headheight+\\headsep\\relax}",
    "\\typeout{TEX2DOCX_LAYOUT:parindent=\\the\\parindent}",
    "\\typeout{TEX2DOCX_LAYOUT:font_size=\\f@size}",
    "\\typeout{TEX2DOCX_LAYOUT:font_family=\\f@family}",
    "\\typeout{TEX2DOCX_LAYOUT:twocolumn=\\if@twocolumn 1\\else 0\\fi}",
    "\\typeout{TEX2DOCX_LAYOUT:abstractname=\\ifdefined\\abstractname\\abstractname\\fi}",
    "\\typeout{TEX2DOCX_LAYOUT:figurename=\\ifdefined\\figurename\\figurename\\fi}",
    "\\typeout{TEX2DOCX_LAYOUT:tablename=\\ifdefined\\tablename\\tablename\\fi}",
    "\\typeout{TEX2DOCX_LAYOUT:refname=\\ifdefined\\refname\\refname\\else\\ifdefined\\bibname\\bibname\\fi\\fi}",
    "\\typeout{TEX2DOCX_LAYOUT:chaptername=\\ifdefined\\chaptername\\chaptername\\fi}",
    "\\typeout{TEX2DOCX_LAYOUT:contentsname=\\ifdefined\\contentsname\\contentsname\\fi}",
    "\\typeout{TEX2DOCX_LAYOUT:listfigurename=\\ifdefined\\listfigurename\\listfigurename\\fi}",
    "\\typeout{TEX2DOCX_LAYOUT:listtablename=\\ifdefined\\listtablename\\listtablename\\fi}",
    "}\\makeatother"
);

/// Injeta a sonda na mesma linha imediatamente antes de `\begin{document}` (zero deslocamento de número de linha!).
pub fn inject_layout_probe(tex_src: &str) -> String {
    if let Some(idx) = tex_src.find("\\begin{document}") {
        let mut out = String::with_capacity(tex_src.len() + PROBE_SINGLE_LINE.len());
        out.push_str(&tex_src[..idx]);
        out.push_str(PROBE_SINGLE_LINE);
        out.push_str(&tex_src[idx..]);
        out
    } else {
        tex_src.to_string()
    }
}

/// Extrai `LayoutMetadata` das linhas `TEX2DOCX_LAYOUT:chave=valor` gravadas no `.log`.
pub fn parse_layout_from_log(log_content: &str) -> Option<LayoutMetadata> {
    let mut meta = LayoutMetadata::default();
    let mut found_any = false;

    for line in log_content.lines() {
        let Some(idx) = line.find("TEX2DOCX_LAYOUT:") else {
            continue;
        };
        let payload = &line[idx + "TEX2DOCX_LAYOUT:".len()..];
        let Some((key, val)) = payload.split_once('=') else {
            continue;
        };
        let val = val.trim();
        found_any = true;

        match key.trim() {
            "paper_w" => meta.paper_width_pt = parse_tex_pt(val),
            "paper_h" => meta.paper_height_pt = parse_tex_pt(val),
            "text_w" => meta.text_width_pt = parse_tex_pt(val),
            "text_h" => meta.text_height_pt = parse_tex_pt(val),
            "margin_l" => meta.margin_left_pt = parse_tex_pt(val),
            "margin_t" => meta.margin_top_pt = parse_tex_pt(val),
            "parindent" => meta.parindent_pt = parse_tex_pt(val),
            "font_size" => meta.font_size_pt = parse_tex_pt(val),
            "font_family" if !val.is_empty() => meta.font_family = Some(val.to_string()),
            "twocolumn" => meta.two_column = val == "1",
            "abstractname" if !val.is_empty() => meta.abstract_name = Some(val.to_string()),
            "figurename" if !val.is_empty() => meta.figure_name = Some(val.to_string()),
            "tablename" if !val.is_empty() => meta.table_name = Some(val.to_string()),
            "refname" if !val.is_empty() => meta.references_name = Some(val.to_string()),
            "chaptername" if !val.is_empty() => meta.chapter_name = Some(val.to_string()),
            "contentsname" if !val.is_empty() => meta.contents_name = Some(val.to_string()),
            "listfigurename" if !val.is_empty() => meta.list_figures_name = Some(val.to_string()),
            "listtablename" if !val.is_empty() => meta.list_tables_name = Some(val.to_string()),
            _ => {}
        }
    }

    if !found_any {
        return None;
    }

    // Calcula margens direita e inferior exatas a partir das dimensões reais do TeX
    if let (Some(pw), Some(ml), Some(tw)) =
        (meta.paper_width_pt, meta.margin_left_pt, meta.text_width_pt)
    {
        meta.margin_right_pt = Some((pw - ml - tw).max(18.0));
    }
    if let (Some(ph), Some(mt), Some(th)) = (
        meta.paper_height_pt,
        meta.margin_top_pt,
        meta.text_height_pt,
    ) {
        meta.margin_bottom_pt = Some((ph - mt - th).max(18.0));
    }

    Some(meta)
}

fn parse_tex_pt(raw: &str) -> Option<f64> {
    let cleaned = raw.trim().trim_end_matches("pt").trim();
    cleaned
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
}
