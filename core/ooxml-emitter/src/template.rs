//! Perfis tipográficos embutidos (Padrão Acadêmico, ABNT, IEEE) e carregador de templates `.docx`.

use crate::parts::{
    content_types_xml, document_rels_xml, font_table_xml, footer_page_number_xml, footnotes_xml,
    numbering_xml, root_rels_xml, settings_xml, styles_xml, xml_escape,
};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use tex2docx_ir::LayoutMetadata;
use tex2docx_math_omml::WORD_NS;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Converte TeX points (`72.27 pt = 1 in`) em OOXML twips (`1440 twips = 1 in`).
fn tex_pt_to_twips(pt: f64) -> u32 {
    (pt * 1440.0 / 72.27).round().max(0.0) as u32
}

/// Mapeia a família de fonte reportada pelo TeX (`lmr`, `cmr`, `ptm`, ou nome fontspec)
/// para a família OpenType Computer Modern Unicode (`CMU Serif`, reconhecida nativamente pelo
/// Microsoft Word no macOS/Windows/Linux com subfamílias padrão Roman/Bold/Italic/BoldItalic),
/// com fallback serifado seguro (`Times New Roman`) caso não esteja instalada.
pub fn resolve_word_font_family(tex_family: Option<&str>, _font_size_pt: f64) -> String {
    let raw = tex_family.unwrap_or("lmr").trim();
    match raw {
        "lmr" | "cmr" | "" => {
            if has_cmu_serif_installed() {
                "CMU Serif".to_string()
            } else {
                "Times New Roman".to_string()
            }
        }
        "ptm" | "qtm" => "Times New Roman".to_string(),
        "ppl" | "qpl" => "Palatino".to_string(),
        "phv" | "qhv" | "lmss" | "cmss" => {
            if has_cmu_sans_installed() {
                "CMU Sans Serif".to_string()
            } else {
                "Helvetica".to_string()
            }
        }
        other => other.to_string(),
    }
}

pub fn resolve_word_mono_font(_font_size_pt: f64) -> String {
    if has_cmu_mono_installed() {
        "CMU Typewriter Text".to_string()
    } else {
        "Courier New".to_string()
    }
}

pub fn resolve_word_math_font() -> String {
    if has_latin_modern_math_installed() {
        "Latin Modern Math".to_string()
    } else {
        "Cambria Math".to_string()
    }
}

pub fn has_cmu_serif_installed() -> bool {
    has_font_file_matching(|n| n == "cmunrm.otf")
}

pub fn has_cmu_mono_installed() -> bool {
    has_font_file_matching(|n| n == "cmuntt.otf")
}

pub fn has_cmu_sans_installed() -> bool {
    has_font_file_matching(|n| n == "cmunss.otf")
}

pub fn has_latin_modern_math_installed() -> bool {
    has_font_file_matching(|n| n.contains("latinmodern-math"))
}

fn has_font_file_matching(pred: impl Fn(&str) -> bool) -> bool {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from);
    let mut dirs = vec![
        std::path::PathBuf::from("/Library/Fonts"),
        std::path::PathBuf::from("/System/Library/Fonts"),
    ];
    if let Some(h) = home {
        dirs.push(h.join("Library/Fonts"));
        dirs.push(h.join(".local/share/fonts"));
    }
    for dir in dirs {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if pred(&name) {
                    return true;
                }
            }
        }
    }
    false
}

/// Perfis de estilo editoriais disponíveis nativamente.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StyleProfile {
    #[default]
    DefaultAcademic,
    Abnt,
    Ieee,
    CorporateReport,
}

impl StyleProfile {
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "default" | "academic" | "default-academic" => Some(Self::DefaultAcademic),
            "abnt" => Some(Self::Abnt),
            "ieee" => Some(Self::Ieee),
            "corporate" | "corporate-report" | "relatorio" => Some(Self::CorporateReport),
            _ => None,
        }
    }

    pub fn filename(self) -> &'static str {
        match self {
            Self::DefaultAcademic => "default-academic.docx",
            Self::Abnt => "abnt.docx",
            Self::Ieee => "ieee.docx",
            Self::CorporateReport => "corporate-report.docx",
        }
    }
}

/// Recursos tipográficos e de página carregados diretamente do TeX (padrão 1:1),
/// de um perfil interno (`--profile`) ou de um `.docx` externo (`--template`).
#[derive(Debug, Clone)]
pub struct ResolvedTemplate {
    pub styles_xml: String,
    pub sect_pr_xml: String,
    /// Quebra de seção contínua opcional (1 coluna) após Título/Autores para layouts de 2 colunas (ex.: IEEE).
    pub full_width_header_sect_pr_xml: Option<String>,
    /// Largura útil da coluna de texto (twips) para dimensionar tabelas, equações e figuras.
    pub content_width_twips: u32,
    /// Recuo de primeira linha (`\parindent` em twips) para parágrafos após o primeiro parágrafo de cada seção.
    pub parindent_twips: u32,
    /// Nome da fonte principal do corpo (usado também no rodapé de página).
    pub body_font: String,
    /// Nome da fonte monoespaçada (`\texttt` / `CodeBlock`).
    pub mono_font: String,
    /// Nome da fonte matemática (`m:mathFont` e `<m:r>`).
    pub math_font: String,
    /// Tamanho da fonte principal em half-points (ex.: 24 = 12pt).
    pub body_font_size_hp: u32,
    /// Se verdadeiro, segue a fidelidade editorial 1:1 do LaTeX (título regular, tabela autofit, cabeçalho regular).
    pub latex_faithful: bool,
}

impl ResolvedTemplate {
    /// Constrói um template 100% fiel à geometria, fonte e espaçamento reportados pelo próprio `LuaLaTeX`.
    pub fn from_tex_layout(layout: Option<&LayoutMetadata>) -> Self {
        Self::from_tex_layout_for_class(layout, false)
    }

    /// Constrói um template 100% fiel ao `LuaLaTeX`, ajustando a hierarquia tipográfica
    /// quando o documento usa classe com capítulos (`report`, `book`, `scrreprt`, `scrbook`, `memoir`).
    pub fn from_tex_layout_for_class(
        layout: Option<&LayoutMetadata>,
        is_report_class: bool,
    ) -> Self {
        let paper_w = layout
            .and_then(|l| l.paper_width_pt)
            .map_or(11906, tex_pt_to_twips);
        let paper_h = layout
            .and_then(|l| l.paper_height_pt)
            .map_or(16838, tex_pt_to_twips);
        let margin_l = layout
            .and_then(|l| l.margin_left_pt)
            .map_or(2058, tex_pt_to_twips);
        let margin_r = layout
            .and_then(|l| l.margin_right_pt)
            .map_or(2077, tex_pt_to_twips);
        let margin_t = layout
            .and_then(|l| l.margin_top_pt)
            .map_or(2576, tex_pt_to_twips);
        let margin_b = layout
            .and_then(|l| l.margin_bottom_pt)
            .map_or(2466, tex_pt_to_twips);
        let parindent_twips = layout
            .and_then(|l| l.parindent_pt)
            .map_or(359, tex_pt_to_twips);

        let font_size_pt = layout.and_then(|l| l.font_size_pt).unwrap_or(12.0);
        let body_font_size_hp = (font_size_pt * 2.0).round().clamp(14.0, 36.0) as u32;
        let body_font =
            resolve_word_font_family(layout.and_then(|l| l.font_family.as_deref()), font_size_pt);
        let mono_font = resolve_word_mono_font(font_size_pt);
        let math_font = resolve_word_math_font();
        let two_col = layout.is_some_and(|l| l.two_column);

        let usable_total = paper_w.saturating_sub(margin_l + margin_r).max(2880);
        let content_width_twips = if two_col {
            usable_total.saturating_sub(360) / 2
        } else {
            layout
                .and_then(|l| l.text_width_pt)
                .map_or(usable_total, tex_pt_to_twips)
                .min(usable_total)
        };

        // No LaTeX `article`, o rodapé de página fica a `\footskip` (~30pt = 598 twips) abaixo da mancha de texto,
        // ou seja, a `margin_bottom - 598` twips da borda inferior da folha A4.
        let footer_dist = margin_b.saturating_sub(598).clamp(480, 2200);
        let cols_tag = if two_col {
            "\n    <w:type w:val=\"continuous\"/>\n    <w:cols w:num=\"2\" w:space=\"360\"/>"
        } else {
            ""
        };

        let sect_pr_xml = format!(
            "  <w:sectPr>\n    <w:footerReference w:type=\"default\" r:id=\"rId5\"/>{cols_tag}\n    <w:pgSz w:w=\"{paper_w}\" w:h=\"{paper_h}\"/>\n    <w:pgMar w:top=\"{margin_t}\" w:right=\"{margin_r}\" w:bottom=\"{margin_b}\" w:left=\"{margin_l}\" w:header=\"720\" w:footer=\"{footer_dist}\" w:gutter=\"0\"/>\n  </w:sectPr>\n"
        );

        let full_width_header_sect_pr_xml = build_single_col_header_sect_pr(&sect_pr_xml);

        Self {
            styles_xml: latex_faithful_styles_xml(
                &body_font,
                &mono_font,
                body_font_size_hp,
                parindent_twips,
                is_report_class,
            ),
            sect_pr_xml,
            full_width_header_sect_pr_xml,
            content_width_twips,
            parindent_twips,
            body_font,
            mono_font,
            math_font,
            body_font_size_hp,
            latex_faithful: true,
        }
    }

    pub fn from_profile(profile: StyleProfile) -> Self {
        match profile {
            StyleProfile::DefaultAcademic => Self {
                styles_xml: styles_xml(),
                sect_pr_xml: default_sect_pr_xml(),
                full_width_header_sect_pr_xml: None,
                content_width_twips: 9072,
                parindent_twips: 0,
                body_font: "Cambria".to_string(),
                mono_font: "Courier New".to_string(),
                math_font: "Cambria Math".to_string(),
                body_font_size_hp: 22,
                latex_faithful: false,
            },
            StyleProfile::Abnt => Self {
                styles_xml: abnt_styles_xml(),
                sect_pr_xml: abnt_sect_pr_xml(),
                full_width_header_sect_pr_xml: None,
                content_width_twips: 9071,
                parindent_twips: 709,
                body_font: "Times New Roman".to_string(),
                mono_font: "Courier New".to_string(),
                math_font: "Cambria Math".to_string(),
                body_font_size_hp: 24,
                latex_faithful: false,
            },
            StyleProfile::Ieee => {
                let sect_pr = ieee_sect_pr_xml();
                let header_sect = build_single_col_header_sect_pr(&sect_pr);
                Self {
                    styles_xml: ieee_styles_xml(),
                    sect_pr_xml: sect_pr,
                    full_width_header_sect_pr_xml: header_sect,
                    content_width_twips: 4860,
                    parindent_twips: 240,
                    body_font: "Times New Roman".to_string(),
                    mono_font: "Courier New".to_string(),
                    math_font: "Cambria Math".to_string(),
                    body_font_size_hp: 20,
                    latex_faithful: false,
                }
            }
            StyleProfile::CorporateReport => Self {
                styles_xml: corporate_report_styles_xml(),
                sect_pr_xml: corporate_report_sect_pr_xml(),
                full_width_header_sect_pr_xml: None,
                content_width_twips: 9072,
                parindent_twips: 0,
                body_font: "Calibri".to_string(),
                mono_font: "Courier New".to_string(),
                math_font: "Cambria Math".to_string(),
                body_font_size_hp: 22,
                latex_faithful: false,
            },
        }
    }

    /// Carrega `word/styles.xml` e `<w:sectPr>` de um arquivo `.docx` de referência externo.
    pub fn from_docx_file(path: &Path) -> Result<Self, String> {
        let file = File::open(path)
            .map_err(|e| format!("falha ao abrir template '{}': {e}", path.display()))?;
        let mut archive = ZipArchive::new(file).map_err(|e| {
            format!(
                "template '{}' não é um .docx ZIP válido: {e}",
                path.display()
            )
        })?;

        let styles = read_zip_text(&mut archive, "word/styles.xml").unwrap_or_else(styles_xml);

        let doc_xml = read_zip_text(&mut archive, "word/document.xml").unwrap_or_default();
        let sect_pr = extract_last_sect_pr(&doc_xml).unwrap_or_else(default_sect_pr_xml);
        let content_width_twips = infer_content_width_twips(&sect_pr).unwrap_or(9072);
        let full_width_header_sect_pr_xml = build_single_col_header_sect_pr(&sect_pr);

        Ok(Self {
            styles_xml: styles,
            sect_pr_xml: sect_pr,
            full_width_header_sect_pr_xml,
            content_width_twips,
            parindent_twips: 0,
            body_font: "Times New Roman".to_string(),
            mono_font: "Courier New".to_string(),
            math_font: "Cambria Math".to_string(),
            body_font_size_hp: 22,
            latex_faithful: false,
        })
    }
}

/// Gera um arquivo `.docx` de template de referência limpo para um perfil editorial.
pub fn write_reference_template_docx(profile: StyleProfile, out_path: &Path) -> io::Result<()> {
    let tpl = ResolvedTemplate::from_profile(profile);
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{WORD_NS}">
<w:body>
  <w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>Template de Referência ({:?})</w:t></w:r></w:p>
  <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>1 Seção de Exemplo</w:t></w:r></w:p>
  <w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><w:r><w:t>Este arquivo define os estilos e margens utilizados pelo tex2docx --template.</w:t></w:r></w:p>
{}</w:body>
</w:document>
"#,
        profile, tpl.sect_pr_xml
    );

    let file = File::create(out_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for (name, content) in [
        ("[Content_Types].xml", content_types_xml()),
        ("_rels/.rels", root_rels_xml()),
        ("word/_rels/document.xml.rels", document_rels_xml(&[], &[])),
        ("word/styles.xml", tpl.styles_xml),
        ("word/numbering.xml", numbering_xml()),
        ("word/settings.xml", settings_xml(&tpl.math_font)),
        ("word/footnotes.xml", footnotes_xml(&[])),
        (
            "word/footer1.xml",
            footer_page_number_xml(&tpl.body_font, tpl.body_font_size_hp),
        ),
        (
            "word/fontTable.xml",
            font_table_xml(&tpl.body_font, &tpl.mono_font, &tpl.math_font),
        ),
        ("word/document.xml", doc_xml),
    ] {
        zip.start_file(name, opts).map_err(io::Error::other)?;
        zip.write_all(content.as_bytes())?;
    }
    zip.finish().map_err(io::Error::other)?;
    Ok(())
}

fn read_zip_text(archive: &mut ZipArchive<File>, name: &str) -> Option<String> {
    let mut entry = archive.by_name(name).ok()?;
    let mut s = String::new();
    entry.read_to_string(&mut s).ok()?;
    Some(s)
}

fn extract_last_sect_pr(doc_xml: &str) -> Option<String> {
    let start = doc_xml.rfind("<w:sectPr")?;
    let end_rel = doc_xml[start..].find("</w:sectPr>")?;
    let end = start + end_rel + "</w:sectPr>".len();
    Some(format!("  {}\n", &doc_xml[start..end]))
}

fn infer_content_width_twips(sect_pr: &str) -> Option<u32> {
    let page_w = extract_xml_u32_attr(sect_pr, "<w:pgSz", "w:w").unwrap_or(11906);
    let left_m = extract_xml_u32_attr(sect_pr, "<w:pgMar", "w:left").unwrap_or(1417);
    let right_m = extract_xml_u32_attr(sect_pr, "<w:pgMar", "w:right").unwrap_or(1417);
    let total = page_w.saturating_sub(left_m + right_m).max(2880);

    let cols = extract_xml_u32_attr(sect_pr, "<w:cols", "w:num").unwrap_or(1);
    if cols >= 2 {
        let space = extract_xml_u32_attr(sect_pr, "<w:cols", "w:space").unwrap_or(360);
        let col_w = total.saturating_sub(space * (cols - 1)) / cols;
        Some(col_w.max(2400))
    } else {
        Some(total)
    }
}

fn extract_xml_u32_attr(xml: &str, tag_prefix: &str, attr_name: &str) -> Option<u32> {
    let tag_start = xml.find(tag_prefix)?;
    let tag_end = xml[tag_start..].find('>')? + tag_start;
    let tag = &xml[tag_start..tag_end];
    let needle = format!(r#"{attr_name}=""#);
    let val_start = tag.find(&needle)? + needle.len();
    let val_end = tag[val_start..].find('"')? + val_start;
    tag[val_start..val_end].parse::<u32>().ok()
}

fn default_sect_pr_xml() -> String {
    r#"  <w:sectPr>
    <w:footerReference w:type="default" r:id="rId5"/>
    <w:pgSz w:w="11906" w:h="16838"/>
    <w:pgMar w:top="1417" w:right="1417" w:bottom="1417" w:left="1417" w:header="708" w:footer="708" w:gutter="0"/>
  </w:sectPr>
"#
    .to_string()
}

/// Gera `word/styles.xml` espelhando 1:1 a tipografia clássica do LaTeX (`article`/`report` 10pt/11pt/12pt).
fn latex_faithful_styles_xml(
    body_font: &str,
    mono_font: &str,
    body_hp: u32,
    parindent_twips: u32,
    is_report_class: bool,
) -> String {
    let f = xml_escape(body_font);
    let mf = xml_escape(mono_font);
    // Escala tipográfica exata do `article.cls` / `report.cls` / `size12.clo`:
    // `\Huge` = 2.074x (24.88pt), `\LARGE` = 1.728x (20.74pt), `\Large` = 1.44x (17.28pt),
    // `\large` = 1.20x (14.4pt), `\small` = 0.91x (10.95pt)
    let title_hp = ((f64::from(body_hp) * 1.728).round() as u32).max(32);
    let huge_hp = ((f64::from(body_hp) * 2.074).round() as u32).max(40);
    let large_cap_hp = ((f64::from(body_hp) * 1.44).round() as u32).max(28);
    let large_hp = ((f64::from(body_hp) * 1.20).round() as u32).max(24);
    let h1_hp = if is_report_class {
        huge_hp
    } else {
        large_cap_hp
    };
    let h2_hp = if is_report_class {
        large_cap_hp
    } else {
        large_hp
    };
    let h3_hp = if is_report_class { large_hp } else { body_hp };
    let h1_ind = if is_report_class {
        r#"<w:ind w:left="0" w:hanging="0"/>"#
    } else {
        r#"<w:ind w:left="560" w:hanging="560"/><w:tabs><w:tab w:val="left" w:pos="560"/></w:tabs>"#
    };
    let h1_spacing = if is_report_class {
        r#"<w:spacing w:before="0" w:after="800" w:line="600" w:lineRule="atLeast"/>"#
    } else {
        r#"<w:spacing w:before="440" w:after="200"/>"#
    };
    let h2_ind = if is_report_class {
        r#"<w:ind w:left="780" w:hanging="780"/><w:tabs><w:tab w:val="left" w:pos="780"/></w:tabs>"#
    } else {
        r#"<w:ind w:left="640" w:hanging="640"/><w:tabs><w:tab w:val="left" w:pos="640"/></w:tabs>"#
    };
    let h2_spacing = if is_report_class {
        r#"<w:spacing w:before="440" w:after="200"/>"#
    } else {
        r#"<w:spacing w:before="380" w:after="160"/>"#
    };
    let author_hp = large_hp;
    let abstract_hp = ((f64::from(body_hp) * 0.91).round() as u32).max(18);
    let footnote_hp = ((f64::from(body_hp) * 0.83).round() as u32).max(16);
    let code_hp = body_hp.saturating_sub(2).max(16);
    // `\baselineskip` exato do LaTeX (`1.204x` da fonte em twips, ex.: `14.45pt = 289 twips` em 12pt)
    // usando `w:lineRule="atLeast"` para garantir distribuição vertical idêntica ao PDF
    // independentemente de qual fonte (CMU Serif ou Times New Roman) o Word renderizar.
    let body_line_tw = ((f64::from(body_hp) * 10.0) * 1.204).round() as u32; // 289 twips em 12pt
    let title_line_tw = ((f64::from(title_hp) * 10.0) * 1.215).round() as u32; // 498 twips em 20.5pt
    let abstract_line_tw = ((f64::from(abstract_hp) * 10.0) * 1.232).round() as u32; // 271 twips em 11pt

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="{WORD_NS}">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:cs="{f}" w:eastAsia="{f}"/>
        <w:color w:val="000000"/>
        <w:sz w:val="{body_hp}"/>
        <w:szCs w:val="{body_hp}"/>
      </w:rPr>
    </w:rPrDefault>
    <w:pPrDefault>
      <w:pPr>
        <w:spacing w:before="0" w:after="0" w:line="{body_line_tw}" w:lineRule="atLeast"/>
      </w:pPr>
    </w:pPrDefault>
  </w:docDefaults>

  <w:style w:type="paragraph" w:default="1" w:styleId="Normal">
    <w:name w:val="Normal"/>
    <w:qFormat/>
    <w:pPr>
      <w:jc w:val="both"/>
    </w:pPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Title">
    <w:name w:val="Title"/>
    <w:basedOn w:val="Normal"/>
    <w:qFormat/>
    <w:pPr>
      <w:jc w:val="center"/>
      <w:spacing w:before="0" w:after="300" w:line="{title_line_tw}" w:lineRule="atLeast"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="{title_hp}"/>
      <w:szCs w:val="{title_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Subtitle">
    <w:name w:val="Subtitle"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:jc w:val="center"/>
      <w:spacing w:after="160"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="{author_hp}"/>
      <w:szCs w:val="{author_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Author">
    <w:name w:val="Author"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:jc w:val="center"/>
      <w:spacing w:before="0" w:after="200"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="{author_hp}"/>
      <w:szCs w:val="{author_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Date">
    <w:name w:val="Date"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:jc w:val="center"/>
      <w:spacing w:before="0" w:after="500"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="{author_hp}"/>
      <w:szCs w:val="{author_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractHeading">
    <w:name w:val="Abstract Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:jc w:val="center"/>
      <w:spacing w:before="80" w:after="140"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="{abstract_hp}"/>
      <w:szCs w:val="{abstract_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractBody">
    <w:name w:val="Abstract Body"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:ind w:left="540" w:right="540" w:firstLine="{parindent_twips}"/>
      <w:spacing w:after="240" w:line="{abstract_line_tw}" w:lineRule="atLeast"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="{abstract_hp}"/>
      <w:szCs w:val="{abstract_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr>
      <w:keepNext/>
      <w:jc w:val="left"/>
      {h1_ind}
      {h1_spacing}
      <w:outlineLvl w:val="0"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="{h1_hp}"/>
      <w:szCs w:val="{h1_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="TOCHeading">
    <w:name w:val="TOC Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:jc w:val="left"/>
      <w:ind w:left="0" w:hanging="0"/>
      {h1_spacing}
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="{h1_hp}"/>
      <w:szCs w:val="{h1_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading2">
    <w:name w:val="heading 2"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr>
      <w:keepNext/>
      <w:jc w:val="left"/>
      {h2_ind}
      {h2_spacing}
      <w:outlineLvl w:val="1"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="{h2_hp}"/>
      <w:szCs w:val="{h2_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading3">
    <w:name w:val="heading 3"/>
    <w:basedOn w:val="Heading2"/>
    <w:pPr><w:outlineLvl w:val="2"/></w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="{h3_hp}"/>
      <w:szCs w:val="{h3_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading4"><w:name w:val="heading 4"/><w:basedOn w:val="Heading3"/><w:pPr><w:outlineLvl w:val="3"/></w:pPr></w:style>
  <w:style w:type="paragraph" w:styleId="Heading5"><w:name w:val="heading 5"/><w:basedOn w:val="Heading4"/><w:pPr><w:outlineLvl w:val="4"/></w:pPr></w:style>
  <w:style w:type="paragraph" w:styleId="Heading6"><w:name w:val="heading 6"/><w:basedOn w:val="Heading5"/><w:pPr><w:outlineLvl w:val="5"/></w:pPr></w:style>

  <w:style w:type="paragraph" w:styleId="Caption">
    <w:name w:val="caption"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:jc w:val="center"/>
      <w:spacing w:before="280" w:after="20"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="{body_hp}"/>
      <w:szCs w:val="{body_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Quote">
    <w:name w:val="Quote"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:ind w:left="540" w:right="540"/><w:spacing w:before="120" w:after="120"/></w:pPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="CodeBlock">
    <w:name w:val="Code Block"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:jc w:val="left"/>
      <w:ind w:left="240" w:right="240"/>
      <w:spacing w:before="80" w:after="80" w:line="240" w:lineRule="auto"/>
    </w:pPr>
    <w:rPr>
      <w:rFonts w:ascii="{mf}" w:hAnsi="{mf}" w:cs="{mf}"/>
      <w:sz w:val="{code_hp}"/>
      <w:szCs w:val="{code_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Bibliography">
    <w:name w:val="Bibliography"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:ind w:left="364" w:hanging="364"/>
      <w:tabs><w:tab w:val="left" w:pos="364"/></w:tabs>
      <w:spacing w:before="0" w:after="200"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="{body_hp}"/>
      <w:szCs w:val="{body_hp}"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="FootnoteText">
    <w:name w:val="footnote text"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:spacing w:after="60" w:line="240" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:sz w:val="{footnote_hp}"/><w:szCs w:val="{footnote_hp}"/></w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="FootnoteReference">
    <w:name w:val="footnote reference"/>
    <w:rPr><w:vertAlign w:val="superscript"/></w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="Hyperlink">
    <w:name w:val="Hyperlink"/>
    <w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr>
  </w:style>
</w:styles>
"#
    )
}

/// Margens ABNT NBR 14724: A4, superior/esquerda 3cm (1701 twips), inferior/direita 2cm (1134 twips).
fn abnt_sect_pr_xml() -> String {
    r#"  <w:sectPr>
    <w:pgSz w:w="11906" w:h="16838"/>
    <w:pgMar w:top="1701" w:right="1134" w:bottom="1134" w:left="1701" w:header="850" w:footer="850" w:gutter="0"/>
  </w:sectPr>
"#
    .to_string()
}

/// Se o `sectPr` final possuir 2+ colunas (ex.: IEEE), constrói um `sectPr` de 1 coluna
/// para o bloco de Título/Autores ocupar toda a largura da página antes das colunas.
fn build_single_col_header_sect_pr(sect_pr: &str) -> Option<String> {
    let cols = extract_xml_u32_attr(sect_pr, "<w:cols", "w:num").unwrap_or(1);
    if cols < 2 {
        return None;
    }
    let pg_w = extract_xml_u32_attr(sect_pr, "<w:pgSz", "w:w").unwrap_or(12240);
    let pg_h = extract_xml_u32_attr(sect_pr, "<w:pgSz", "w:h").unwrap_or(15840);
    let top = extract_xml_u32_attr(sect_pr, "<w:pgMar", "w:top").unwrap_or(1080);
    let right = extract_xml_u32_attr(sect_pr, "<w:pgMar", "w:right").unwrap_or(1080);
    let bottom = extract_xml_u32_attr(sect_pr, "<w:pgMar", "w:bottom").unwrap_or(1440);
    let left = extract_xml_u32_attr(sect_pr, "<w:pgMar", "w:left").unwrap_or(1080);

    Some(format!(
        r#"<w:sectPr><w:pgSz w:w="{pg_w}" w:h="{pg_h}"/><w:pgMar w:top="{top}" w:right="{right}" w:bottom="{bottom}" w:left="{left}" w:header="720" w:footer="720" w:gutter="0"/><w:cols w:num="1"/></w:sectPr>"#
    ))
}

/// Layout IEEE Transactions/Conference: US Letter, margens 0.75in, 2 colunas contínuas (espaço 0.25in = 360 twips).
fn ieee_sect_pr_xml() -> String {
    r#"  <w:sectPr>
    <w:type w:val="continuous"/>
    <w:pgSz w:w="12240" w:h="15840"/>
    <w:pgMar w:top="1080" w:right="1080" w:bottom="1440" w:left="1080" w:header="720" w:footer="720" w:gutter="0"/>
    <w:cols w:num="2" w:space="360"/>
  </w:sectPr>
"#
    .to_string()
}

/// Estilos ABNT NBR 14724: Times New Roman 12pt, espaçamento 1,5 (360), recuo de primeira linha 1,25cm (709 twips).
fn abnt_styles_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="{WORD_NS}">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:cs="Times New Roman"/>
        <w:sz w:val="24"/>
        <w:szCs w:val="24"/>
        <w:lang w:val="pt-BR"/>
      </w:rPr>
    </w:rPrDefault>
    <w:pPrDefault>
      <w:pPr>
        <w:spacing w:after="120" w:line="360" w:lineRule="auto"/>
      </w:pPr>
    </w:pPrDefault>
  </w:docDefaults>

  <w:style w:type="paragraph" w:default="1" w:styleId="Normal">
    <w:name w:val="Normal"/>
    <w:qFormat/>
    <w:pPr>
      <w:jc w:val="both"/>
      <w:ind w:firstLine="709"/>
    </w:pPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Title">
    <w:name w:val="Title"/>
    <w:basedOn w:val="Normal"/>
    <w:qFormat/>
    <w:pPr>
      <w:jc w:val="center"/>
      <w:ind w:firstLine="0"/>
      <w:spacing w:before="120" w:after="200" w:line="360" w:lineRule="auto"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:caps/>
      <w:sz w:val="28"/>
      <w:szCs w:val="28"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Subtitle">
    <w:name w:val="Subtitle"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:after="160"/></w:pPr>
    <w:rPr><w:sz w:val="24"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Author">
    <w:name w:val="Author"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:after="80"/></w:pPr>
    <w:rPr><w:sz w:val="24"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Date">
    <w:name w:val="Date"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:after="240"/></w:pPr>
    <w:rPr><w:sz w:val="22"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractHeading">
    <w:name w:val="Abstract Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:keepNext/><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:before="120" w:after="100"/></w:pPr>
    <w:rPr><w:b/><w:caps/><w:sz w:val="24"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractBody">
    <w:name w:val="Abstract Body"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:ind w:firstLine="0"/><w:spacing w:after="240" w:line="240" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:sz w:val="22"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr><w:keepNext/><w:jc w:val="left"/><w:ind w:firstLine="0"/><w:spacing w:before="360" w:after="180"/><w:outlineLvl w:val="0"/></w:pPr>
    <w:rPr><w:b/><w:caps/><w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="TOCHeading">
    <w:name w:val="TOC Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:pPr><w:keepNext/><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:before="360" w:after="180"/></w:pPr>
    <w:rPr><w:b/><w:caps/><w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading2">
    <w:name w:val="heading 2"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr><w:keepNext/><w:jc w:val="left"/><w:ind w:firstLine="0"/><w:spacing w:before="280" w:after="140"/><w:outlineLvl w:val="1"/></w:pPr>
    <w:rPr><w:b/><w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading3">
    <w:name w:val="heading 3"/>
    <w:basedOn w:val="Heading2"/>
    <w:pPr><w:outlineLvl w:val="2"/></w:pPr>
    <w:rPr><w:i/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading4"><w:name w:val="heading 4"/><w:basedOn w:val="Heading3"/><w:pPr><w:outlineLvl w:val="3"/></w:pPr></w:style>
  <w:style w:type="paragraph" w:styleId="Heading5"><w:name w:val="heading 5"/><w:basedOn w:val="Heading4"/><w:pPr><w:outlineLvl w:val="4"/></w:pPr></w:style>
  <w:style w:type="paragraph" w:styleId="Heading6"><w:name w:val="heading 6"/><w:basedOn w:val="Heading5"/><w:pPr><w:outlineLvl w:val="5"/></w:pPr></w:style>

  <w:style w:type="paragraph" w:styleId="Caption">
    <w:name w:val="caption"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:keepNext/><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:before="140" w:after="80" w:line="240" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:sz w:val="20"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Quote">
    <w:name w:val="Quote"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:ind w:left="2268" w:firstLine="0"/><w:spacing w:line="240" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:sz w:val="20"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="CodeBlock">
    <w:name w:val="Code Block"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="left"/><w:ind w:firstLine="0" w:left="240" w:right="240"/><w:shd w:val="clear" w:color="auto" w:fill="F4F4F4"/><w:spacing w:line="240" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/><w:sz w:val="19"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Bibliography">
    <w:name w:val="Bibliography"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="left"/><w:ind w:firstLine="0"/><w:spacing w:after="160" w:line="240" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:sz w:val="24"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="FootnoteText">
    <w:name w:val="footnote text"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:ind w:firstLine="0"/><w:spacing w:after="60" w:line="240" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:sz w:val="20"/></w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="FootnoteReference">
    <w:name w:val="footnote reference"/>
    <w:rPr><w:vertAlign w:val="superscript"/></w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="Hyperlink">
    <w:name w:val="Hyperlink"/>
    <w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr>
  </w:style>
</w:styles>
"#
    )
}

/// Estilos IEEE: Times New Roman 10pt, espaçamento simples, títulos em Versalete centralizado.
fn ieee_styles_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="{WORD_NS}">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:cs="Times New Roman"/>
        <w:sz w:val="20"/>
        <w:szCs w:val="20"/>
        <w:lang w:val="pt-BR"/>
      </w:rPr>
    </w:rPrDefault>
    <w:pPrDefault>
      <w:pPr>
        <w:spacing w:after="80" w:line="240" w:lineRule="auto"/>
      </w:pPr>
    </w:pPrDefault>
  </w:docDefaults>

  <w:style w:type="paragraph" w:default="1" w:styleId="Normal">
    <w:name w:val="Normal"/>
    <w:qFormat/>
    <w:pPr><w:jc w:val="both"/><w:ind w:firstLine="240"/></w:pPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Title">
    <w:name w:val="Title"/>
    <w:basedOn w:val="Normal"/>
    <w:qFormat/>
    <w:pPr><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:after="120"/></w:pPr>
    <w:rPr><w:b/><w:sz w:val="40"/><w:szCs w:val="40"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Subtitle">
    <w:name w:val="Subtitle"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:after="100"/></w:pPr>
    <w:rPr><w:i/><w:sz w:val="22"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Author">
    <w:name w:val="Author"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:after="60"/></w:pPr>
    <w:rPr><w:sz w:val="22"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Date">
    <w:name w:val="Date"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:after="160"/></w:pPr>
    <w:rPr><w:sz w:val="18"/><w:color w:val="555555"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractHeading">
    <w:name w:val="Abstract Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:keepNext/><w:jc w:val="left"/><w:ind w:firstLine="0"/><w:spacing w:before="80" w:after="40"/></w:pPr>
    <w:rPr><w:b/><w:i/><w:sz w:val="18"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractBody">
    <w:name w:val="Abstract Body"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:ind w:firstLine="0"/><w:spacing w:after="140"/></w:pPr>
    <w:rPr><w:b/><w:sz w:val="18"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr><w:keepNext/><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:before="200" w:after="80"/><w:outlineLvl w:val="0"/></w:pPr>
    <w:rPr><w:smallCaps/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="TOCHeading">
    <w:name w:val="TOC Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:pPr><w:keepNext/><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:before="200" w:after="80"/></w:pPr>
    <w:rPr><w:smallCaps/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading2">
    <w:name w:val="heading 2"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr><w:keepNext/><w:jc w:val="left"/><w:ind w:firstLine="0"/><w:spacing w:before="140" w:after="60"/><w:outlineLvl w:val="1"/></w:pPr>
    <w:rPr><w:i/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Heading2"/><w:pPr><w:outlineLvl w:val="2"/></w:pPr></w:style>
  <w:style w:type="paragraph" w:styleId="Heading4"><w:name w:val="heading 4"/><w:basedOn w:val="Heading3"/><w:pPr><w:outlineLvl w:val="3"/></w:pPr></w:style>
  <w:style w:type="paragraph" w:styleId="Heading5"><w:name w:val="heading 5"/><w:basedOn w:val="Heading4"/><w:pPr><w:outlineLvl w:val="4"/></w:pPr></w:style>
  <w:style w:type="paragraph" w:styleId="Heading6"><w:name w:val="heading 6"/><w:basedOn w:val="Heading5"/><w:pPr><w:outlineLvl w:val="5"/></w:pPr></w:style>

  <w:style w:type="paragraph" w:styleId="Caption">
    <w:name w:val="caption"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:keepNext/><w:jc w:val="center"/><w:ind w:firstLine="0"/><w:spacing w:before="100" w:after="60"/></w:pPr>
    <w:rPr><w:sz w:val="17"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Quote">
    <w:name w:val="Quote"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:ind w:left="360" w:right="240" w:firstLine="0"/></w:pPr>
    <w:rPr><w:i/><w:sz w:val="18"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="CodeBlock">
    <w:name w:val="Code Block"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="left"/><w:ind w:firstLine="0"/><w:shd w:val="clear" w:color="auto" w:fill="F4F4F4"/></w:pPr>
    <w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/><w:sz w:val="16"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Bibliography">
    <w:name w:val="Bibliography"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:ind w:left="360" w:hanging="360"/><w:spacing w:after="60"/></w:pPr>
    <w:rPr><w:sz w:val="16"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="FootnoteText">
    <w:name w:val="footnote text"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:ind w:firstLine="0"/><w:spacing w:after="40"/></w:pPr>
    <w:rPr><w:sz w:val="16"/></w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="FootnoteReference">
    <w:name w:val="footnote reference"/>
    <w:rPr><w:vertAlign w:val="superscript"/></w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="Hyperlink">
    <w:name w:val="Hyperlink"/>
    <w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr>
  </w:style>
</w:styles>
"#
    )
}

fn corporate_report_sect_pr_xml() -> String {
    // A4 (11906 x 16838 twips), margens executivas 2,5cm esq/dir (1417) e 2,2cm topo/base (1247)
    r#"  <w:sectPr>
    <w:footerReference w:type="default" r:id="rId5"/>
    <w:pgSz w:w="11906" w:h="16838"/>
    <w:pgMar w:top="1247" w:right="1417" w:bottom="1247" w:left="1417" w:header="708" w:footer="708" w:gutter="0"/>
  </w:sectPr>
"#
    .to_string()
}

/// Perfil editorial executivo para relatórios corporativos e técnicos (`corporate-report.docx`).
fn corporate_report_styles_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="{WORD_NS}">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/>
        <w:sz w:val="22"/>
        <w:szCs w:val="22"/>
        <w:color w:val="222222"/>
        <w:lang w:val="pt-BR"/>
      </w:rPr>
    </w:rPrDefault>
    <w:pPrDefault>
      <w:pPr>
        <w:spacing w:after="140" w:line="276" w:lineRule="auto"/>
      </w:pPr>
    </w:pPrDefault>
  </w:docDefaults>

  <w:style w:type="paragraph" w:default="1" w:styleId="Normal">
    <w:name w:val="Normal"/>
    <w:qFormat/>
    <w:pPr><w:jc w:val="left"/><w:ind w:firstLine="0"/></w:pPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Title">
    <w:name w:val="Title"/>
    <w:basedOn w:val="Normal"/>
    <w:qFormat/>
    <w:pPr>
      <w:pBdr><w:bottom w:val="single" w:sz="12" w:space="8" w:color="1F4E79"/></w:pBdr>
      <w:jc w:val="left"/>
      <w:spacing w:before="120" w:after="160"/>
    </w:pPr>
    <w:rPr><w:b/><w:sz w:val="40"/><w:szCs w:val="40"/><w:color w:val="1F4E79"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Subtitle">
    <w:name w:val="Subtitle"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="left"/><w:spacing w:after="140"/></w:pPr>
    <w:rPr><w:i/><w:sz w:val="24"/><w:color w:val="595959"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Author">
    <w:name w:val="Author"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="left"/><w:spacing w:after="60"/></w:pPr>
    <w:rPr><w:b/><w:sz w:val="22"/><w:color w:val="333333"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Date">
    <w:name w:val="Date"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="left"/><w:spacing w:after="240"/></w:pPr>
    <w:rPr><w:sz w:val="20"/><w:color w:val="666666"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractHeading">
    <w:name w:val="Abstract Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:keepNext/><w:jc w:val="left"/><w:spacing w:before="120" w:after="80"/></w:pPr>
    <w:rPr><w:b/><w:sz w:val="24"/><w:color w:val="1F4E79"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractBody">
    <w:name w:val="Abstract Body"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:pBdr><w:left w:val="single" w:sz="18" w:space="10" w:color="2E75B6"/></w:pBdr>
      <w:shd w:val="clear" w:color="auto" w:fill="F4F7FA"/>
      <w:ind w:left="240" w:right="240"/>
      <w:spacing w:after="200"/>
    </w:pPr>
    <w:rPr><w:sz w:val="21"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr>
      <w:keepNext/>
      <w:pBdr><w:bottom w:val="single" w:sz="6" w:space="4" w:color="D9E2EC"/></w:pBdr>
      <w:jc w:val="left"/>
      <w:spacing w:before="300" w:after="120"/>
      <w:outlineLvl w:val="0"/>
    </w:pPr>
    <w:rPr><w:b/><w:sz w:val="32"/><w:szCs w:val="32"/><w:color w:val="1F4E79"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="TOCHeading">
    <w:name w:val="TOC Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:pBdr><w:bottom w:val="single" w:sz="6" w:space="4" w:color="D9E2EC"/></w:pBdr>
      <w:jc w:val="left"/>
      <w:spacing w:before="300" w:after="120"/>
    </w:pPr>
    <w:rPr><w:b/><w:sz w:val="32"/><w:szCs w:val="32"/><w:color w:val="1F4E79"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading2">
    <w:name w:val="heading 2"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr><w:keepNext/><w:jc w:val="left"/><w:spacing w:before="240" w:after="100"/><w:outlineLvl w:val="1"/></w:pPr>
    <w:rPr><w:b/><w:sz w:val="26"/><w:szCs w:val="26"/><w:color w:val="2E75B6"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading3">
    <w:name w:val="heading 3"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr><w:keepNext/><w:jc w:val="left"/><w:spacing w:before="180" w:after="80"/><w:outlineLvl w:val="2"/></w:pPr>
    <w:rPr><w:b/><w:sz w:val="23"/><w:szCs w:val="23"/><w:color w:val="1F4E79"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading4"><w:name w:val="heading 4"/><w:basedOn w:val="Heading3"/><w:pPr><w:outlineLvl w:val="3"/></w:pPr></w:style>
  <w:style w:type="paragraph" w:styleId="Heading5"><w:name w:val="heading 5"/><w:basedOn w:val="Heading4"/><w:pPr><w:outlineLvl w:val="4"/></w:pPr></w:style>
  <w:style w:type="paragraph" w:styleId="Heading6"><w:name w:val="heading 6"/><w:basedOn w:val="Heading5"/><w:pPr><w:outlineLvl w:val="5"/></w:pPr></w:style>

  <w:style w:type="paragraph" w:styleId="Caption">
    <w:name w:val="caption"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:keepNext/><w:jc w:val="left"/><w:spacing w:before="160" w:after="80"/></w:pPr>
    <w:rPr><w:sz w:val="20"/><w:color w:val="404040"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Quote">
    <w:name w:val="Quote"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:pBdr><w:left w:val="single" w:sz="12" w:space="10" w:color="2E75B6"/></w:pBdr>
      <w:shd w:val="clear" w:color="auto" w:fill="F7FAFC"/>
      <w:ind w:left="480" w:right="240"/>
    </w:pPr>
    <w:rPr><w:i/><w:color w:val="334E68"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="CodeBlock">
    <w:name w:val="Code Block"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:jc w:val="left"/><w:shd w:val="clear" w:color="auto" w:fill="F4F6F8"/><w:ind w:left="200" w:right="200"/><w:spacing w:before="80" w:after="80" w:line="240" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/><w:sz w:val="19"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Bibliography">
    <w:name w:val="Bibliography"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:ind w:left="480" w:hanging="480"/><w:spacing w:after="100" w:line="260" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:sz w:val="20"/></w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="FootnoteText">
    <w:name w:val="footnote text"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:spacing w:after="60" w:line="240" w:lineRule="auto"/></w:pPr>
    <w:rPr><w:sz w:val="18"/></w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="FootnoteReference">
    <w:name w:val="footnote reference"/>
    <w:rPr><w:vertAlign w:val="superscript"/></w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="Hyperlink">
    <w:name w:val="Hyperlink"/>
    <w:rPr><w:color w:val="1F4E79"/><w:u w:val="single"/></w:rPr>
  </w:style>
</w:styles>
"#
    )
}
