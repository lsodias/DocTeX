//! Partes XML estruturais do pacote OPC `.docx` (ECMA-376).

use tex2docx_ir::HeaderFooterConfig;
use tex2docx_math_omml::{OMML_NS, WORD_NS};

pub const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub const PKG_REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
pub const CONTENT_TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
pub const WP_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
pub const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
pub const PIC_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
pub const ASVG_NS: &str = "http://schemas.microsoft.com/office/drawing/2016/SVG/main";

/// Asset binário (`word/media/...`) embutido no pacote `.docx`.
#[derive(Debug, Clone)]
pub struct MediaAsset {
    pub rel_id: String,
    /// Caminho relativo dentro de `word/` (ex.: `media/image1.png`).
    pub target_in_word: String,
    pub bytes: Vec<u8>,
}

/// Parte extra de cabeçalho ou rodapé (`word/header1.xml`, `word/footer_plain.xml`, etc.).
#[derive(Debug, Clone)]
pub struct ExtraHfPart {
    pub rel_id: String,
    /// Caminho relativo dentro de `word/` (ex.: `header1.xml`, `footer_empty.xml`).
    pub target_in_word: String,
    pub is_header: bool,
}

pub fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

pub fn content_types_xml() -> String {
    content_types_xml_with_parts(&[])
}

pub fn content_types_xml_with_header(include_header: bool) -> String {
    if include_header {
        content_types_xml_with_parts(&[ExtraHfPart {
            rel_id: String::new(),
            target_in_word: "header1.xml".to_string(),
            is_header: true,
        }])
    } else {
        content_types_xml_with_parts(&[])
    }
}

pub fn content_types_xml_with_parts(extra_hf_parts: &[ExtraHfPart]) -> String {
    let mut extra_overrides = String::new();
    for part in extra_hf_parts {
        let ct = if part.is_header {
            "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"
        } else {
            "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"
        };
        extra_overrides.push_str(&format!(
            "\n  <Override PartName=\"/word/{}\" ContentType=\"{ct}\"/>",
            xml_escape(&part.target_in_word)
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="{CONTENT_TYPES_NS}">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
  <Default Extension="jpg" ContentType="image/jpeg"/>
  <Default Extension="jpeg" ContentType="image/jpeg"/>
  <Default Extension="svg" ContentType="image/svg+xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
  <Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/>
  <Override PartName="/word/footnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml"/>
  <Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/>{extra_overrides}
  <Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>
  <Override PartName="/word/fontTable.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml"/>
</Types>
"#
    )
}

pub fn root_rels_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="{PKG_REL_NS}">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>
"#
    )
}

pub fn document_rels_xml(hyperlinks: &[(String, String)], media: &[MediaAsset]) -> String {
    document_rels_xml_with_parts(hyperlinks, media, &[])
}

pub fn document_rels_xml_with_header(
    hyperlinks: &[(String, String)],
    media: &[MediaAsset],
    header_rel_id: Option<&str>,
) -> String {
    let extra: Vec<ExtraHfPart> = header_rel_id
        .map(|rid| ExtraHfPart {
            rel_id: rid.to_string(),
            target_in_word: "header1.xml".to_string(),
            is_header: true,
        })
        .into_iter()
        .collect();
    document_rels_xml_with_parts(hyperlinks, media, &extra)
}

pub fn document_rels_xml_with_parts(
    hyperlinks: &[(String, String)],
    media: &[MediaAsset],
    extra_hf_parts: &[ExtraHfPart],
) -> String {
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="{PKG_REL_NS}">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes" Target="footnotes.xml"/>
  <Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/>
  <Relationship Id="rId5" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/>
  <Relationship Id="rId6" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable" Target="fontTable.xml"/>
"#
    );

    for part in extra_hf_parts {
        let rel_type = if part.is_header {
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header"
        } else {
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer"
        };
        xml.push_str(&format!(
            r#"  <Relationship Id="{}" Type="{rel_type}" Target="{}"/>
"#,
            xml_escape(&part.rel_id),
            xml_escape(&part.target_in_word)
        ));
    }

    for (rid, url) in hyperlinks {
        xml.push_str(&format!(
            r#"  <Relationship Id="{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{}" TargetMode="External"/>
"#,
            xml_escape(rid),
            xml_escape(url)
        ));
    }

    for asset in media {
        xml.push_str(&format!(
            r#"  <Relationship Id="{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="{}"/>
"#,
            xml_escape(&asset.rel_id),
            xml_escape(&asset.target_in_word)
        ));
    }

    xml.push_str("</Relationships>\n");
    xml
}

/// Configurações OOXML (`word/settings.xml`).
/// Não inclui `<w:updateFields w:val="true"/>` para evitar o alerta de segurança
/// do Microsoft Word ao abrir ("Este documento contém campos que podem fazer
/// referência a outros arquivos"); os valores de `SEQ`, `REF` e prévias de `TOC`
/// já são pré-calculados pelo DocTeX e podem ser atualizados manualmente (`F9`).
pub fn settings_xml(math_font: &str) -> String {
    let mf = xml_escape(math_font);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:settings xmlns:w="{WORD_NS}" xmlns:m="{OMML_NS}">
  <w:defaultTabStop w:val="720"/>
  <w:autoHyphenation/>
  <w:hyphenationZone w:val="180"/>
  <m:mathPr>
    <m:mathFont m:val="{mf}"/>
    <m:brkBin m:val="before"/>
    <m:brkBinSub m:val="--"/>
    <m:smallFrac m:val="0"/>
    <m:dispDef/>
    <m:lMargin m:val="0"/>
    <m:rMargin m:val="0"/>
    <m:defJc m:val="centerGroup"/>
    <m:wrapIndent m:val="1440"/>
    <m:intLim m:val="subSup"/>
    <m:naryLim m:val="undOvr"/>
  </m:mathPr>
</w:settings>
"#
    )
}

/// Tabela de fontes OOXML (`word/fontTable.xml`) declarando fallbacks serifados/monoespaçados/matemáticos
/// explícitos para que o Word nunca caia em fontes sans-serif (Calibri/Aptos).
pub fn font_table_xml(body_font: &str, mono_font: &str, math_font: &str) -> String {
    let bf = xml_escape(body_font);
    let mf = xml_escape(mono_font);
    let mathf = xml_escape(math_font);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:fonts xmlns:w="{WORD_NS}">
  <w:font w:name="{bf}">
    <w:altName w:val="Times New Roman"/>
    <w:charset w:val="00"/>
    <w:family w:val="roman"/>
    <w:pitch w:val="variable"/>
  </w:font>
  <w:font w:name="{mf}">
    <w:altName w:val="Courier New"/>
    <w:charset w:val="00"/>
    <w:family w:val="modern"/>
    <w:pitch w:val="fixed"/>
  </w:font>
  <w:font w:name="{mathf}">
    <w:altName w:val="Cambria Math"/>
    <w:charset w:val="00"/>
    <w:family w:val="roman"/>
    <w:pitch w:val="variable"/>
  </w:font>
  <w:font w:name="Times New Roman">
    <w:charset w:val="00"/>
    <w:family w:val="roman"/>
    <w:pitch w:val="variable"/>
  </w:font>
  <w:font w:name="Courier New">
    <w:charset w:val="00"/>
    <w:family w:val="modern"/>
    <w:pitch w:val="fixed"/>
  </w:font>
  <w:font w:name="Cambria Math">
    <w:charset w:val="00"/>
    <w:family w:val="roman"/>
    <w:pitch w:val="variable"/>
  </w:font>
</w:fonts>
"#
    )
}

pub fn styles_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="{WORD_NS}">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="Cambria" w:hAnsi="Cambria" w:cs="Cambria"/>
        <w:sz w:val="22"/>
        <w:szCs w:val="22"/>
        <w:lang w:val="pt-BR"/>
      </w:rPr>
    </w:rPrDefault>
    <w:pPrDefault>
      <w:pPr>
        <w:spacing w:after="120" w:line="276" w:lineRule="auto"/>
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
      <w:spacing w:before="120" w:after="160"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="34"/>
      <w:szCs w:val="34"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Subtitle">
    <w:name w:val="Subtitle"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:jc w:val="center"/>
      <w:spacing w:after="140"/>
    </w:pPr>
    <w:rPr>
      <w:i/>
      <w:sz w:val="24"/>
      <w:szCs w:val="24"/>
      <w:color w:val="444444"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Author">
    <w:name w:val="Author"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:jc w:val="center"/>
      <w:spacing w:after="60"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="22"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Date">
    <w:name w:val="Date"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:jc w:val="center"/>
      <w:spacing w:after="240"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="20"/>
      <w:color w:val="555555"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractHeading">
    <w:name w:val="Abstract Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:jc w:val="center"/>
      <w:spacing w:before="120" w:after="80"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="21"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="AbstractBody">
    <w:name w:val="Abstract Body"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:ind w:left="567" w:right="567"/>
      <w:spacing w:after="200"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="20"/>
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
      <w:spacing w:before="280" w:after="100"/>
      <w:outlineLvl w:val="0"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="28"/>
      <w:szCs w:val="28"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="TOCHeading">
    <w:name w:val="TOC Heading"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:jc w:val="left"/>
      <w:spacing w:before="280" w:after="100"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="28"/>
      <w:szCs w:val="28"/>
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
      <w:spacing w:before="220" w:after="80"/>
      <w:outlineLvl w:val="1"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:sz w:val="25"/>
      <w:szCs w:val="25"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading3">
    <w:name w:val="heading 3"/>
    <w:basedOn w:val="Normal"/>
    <w:next w:val="Normal"/>
    <w:qFormat/>
    <w:pPr>
      <w:keepNext/>
      <w:jc w:val="left"/>
      <w:spacing w:before="180" w:after="60"/>
      <w:outlineLvl w:val="2"/>
    </w:pPr>
    <w:rPr>
      <w:b/>
      <w:i/>
      <w:sz w:val="23"/>
      <w:szCs w:val="23"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading4">
    <w:name w:val="heading 4"/>
    <w:basedOn w:val="Heading3"/>
    <w:pPr><w:outlineLvl w:val="3"/></w:pPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading5">
    <w:name w:val="heading 5"/>
    <w:basedOn w:val="Heading4"/>
    <w:pPr><w:outlineLvl w:val="4"/></w:pPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Heading6">
    <w:name w:val="heading 6"/>
    <w:basedOn w:val="Heading5"/>
    <w:pPr><w:outlineLvl w:val="5"/></w:pPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Caption">
    <w:name w:val="caption"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:keepNext/>
      <w:jc w:val="center"/>
      <w:spacing w:before="160" w:after="80"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="20"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Quote">
    <w:name w:val="Quote"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:ind w:left="720" w:right="360"/>
    </w:pPr>
    <w:rPr>
      <w:i/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="CodeBlock">
    <w:name w:val="Code Block"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:jc w:val="left"/>
      <w:shd w:val="clear" w:color="auto" w:fill="F4F4F4"/>
      <w:ind w:left="240" w:right="240"/>
      <w:spacing w:before="80" w:after="80" w:line="240" w:lineRule="auto"/>
    </w:pPr>
    <w:rPr>
      <w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/>
      <w:sz w:val="19"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="Bibliography">
    <w:name w:val="Bibliography"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:ind w:left="480" w:hanging="480"/>
      <w:spacing w:after="100" w:line="260" w:lineRule="auto"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="20"/>
    </w:rPr>
  </w:style>

  <w:style w:type="paragraph" w:styleId="FootnoteText">
    <w:name w:val="footnote text"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr>
      <w:spacing w:after="60" w:line="240" w:lineRule="auto"/>
    </w:pPr>
    <w:rPr>
      <w:sz w:val="18"/>
    </w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="FootnoteReference">
    <w:name w:val="footnote reference"/>
    <w:rPr>
      <w:vertAlign w:val="superscript"/>
    </w:rPr>
  </w:style>

  <w:style w:type="character" w:styleId="Hyperlink">
    <w:name w:val="Hyperlink"/>
    <w:rPr>
      <w:color w:val="0563C1"/>
      <w:u w:val="single"/>
    </w:rPr>
  </w:style>
</w:styles>
"#
    )
}

pub fn numbering_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:numbering xmlns:w="{WORD_NS}">
  <w:abstractNum w:abstractNumId="0">
    <w:multiLevelType w:val="singleLevel"/>
    <w:lvl w:ilvl="0">
      <w:start w:val="1"/>
      <w:numFmt w:val="bullet"/>
      <w:lvlText w:val="•"/>
      <w:lvlJc w:val="left"/>
      <w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>
    </w:lvl>
  </w:abstractNum>
  <w:abstractNum w:abstractNumId="1">
    <w:multiLevelType w:val="singleLevel"/>
    <w:lvl w:ilvl="0">
      <w:start w:val="1"/>
      <w:numFmt w:val="decimal"/>
      <w:lvlText w:val="%1."/>
      <w:lvlJc w:val="left"/>
      <w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>
    </w:lvl>
  </w:abstractNum>
  <w:num w:numId="1">
    <w:abstractNumId w:val="0"/>
  </w:num>
  <w:num w:numId="2">
    <w:abstractNumId w:val="1"/>
  </w:num>
</w:numbering>
"#
    )
}

pub fn footnotes_xml(footnotes: &[(u32, String)]) -> String {
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:footnotes xmlns:w="{WORD_NS}" xmlns:m="{OMML_NS}" xmlns:r="{REL_NS}">
  <w:footnote w:type="separator" w:id="-1">
    <w:p><w:r><w:separator/></w:r></w:p>
  </w:footnote>
  <w:footnote w:type="continuationSeparator" w:id="0">
    <w:p><w:r><w:continuationSeparator/></w:r></w:p>
  </w:footnote>
"#
    );

    for (id, body_xml) in footnotes {
        xml.push_str(&format!(
            r#"  <w:footnote w:id="{id}">{body_xml}</w:footnote>"#
        ));
        xml.push('\n');
    }

    xml.push_str("</w:footnotes>\n");
    xml
}

/// Rodapé padrão com numeração de página centralizada (igual ao estilo `plain` do LaTeX).
pub fn footer_page_number_xml(font_name: &str, font_size_hp: u32) -> String {
    let f = xml_escape(font_name);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:ftr xmlns:w="{WORD_NS}">
  <w:p>
    <w:pPr><w:jc w:val="center"/></w:pPr>
    <w:r><w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:cs="{f}"/><w:sz w:val="{font_size_hp}"/><w:szCs w:val="{font_size_hp}"/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r>
    <w:r><w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:cs="{f}"/><w:sz w:val="{font_size_hp}"/><w:szCs w:val="{font_size_hp}"/></w:rPr><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>
    <w:r><w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:cs="{f}"/><w:sz w:val="{font_size_hp}"/><w:szCs w:val="{font_size_hp}"/></w:rPr><w:fldChar w:fldCharType="separate"/></w:r>
    <w:r><w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:cs="{f}"/><w:sz w:val="{font_size_hp}"/><w:szCs w:val="{font_size_hp}"/></w:rPr><w:t>1</w:t></w:r>
    <w:r><w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:cs="{f}"/><w:sz w:val="{font_size_hp}"/><w:szCs w:val="{font_size_hp}"/></w:rPr><w:fldChar w:fldCharType="end"/></w:r>
  </w:p>
</w:ftr>
"#
    )
}

/// Cabeçalho vazio (`word/header_empty.xml`) para páginas iniciais de capítulo/capa (`plain`/`empty`).
pub fn header_empty_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:hdr xmlns:w="{WORD_NS}">
  <w:p/>
</w:hdr>
"#
    )
}

/// Rodapé vazio (usado quando `\pagestyle{empty}` ou `\fancyhf{}` suprime a paginação padrão).
pub fn footer_empty_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:ftr xmlns:w="{WORD_NS}">
  <w:p/>
</w:ftr>
"#
    )
}

/// Cabeçalho personalizado em 3 zonas (Esquerda / Centro / Direita) a partir de `fancyhdr`.
pub fn header_fancy_xml(
    hf: &HeaderFooterConfig,
    font_name: &str,
    font_size_hp: u32,
    content_width_twips: u32,
) -> String {
    let para = build_three_zone_hf_paragraph(
        hf.header_left.as_deref(),
        hf.header_center.as_deref(),
        hf.header_right.as_deref(),
        hf.header_rule,
        true,
        font_name,
        font_size_hp,
        content_width_twips,
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:hdr xmlns:w="{WORD_NS}">
{para}</w:hdr>
"#
    )
}

/// Rodapé personalizado em 3 zonas (Esquerda / Centro / Direita) a partir de `fancyhdr`.
pub fn footer_fancy_xml(
    hf: &HeaderFooterConfig,
    font_name: &str,
    font_size_hp: u32,
    content_width_twips: u32,
) -> String {
    let para = build_three_zone_hf_paragraph(
        hf.footer_left.as_deref(),
        hf.footer_center.as_deref(),
        hf.footer_right.as_deref(),
        hf.footer_rule,
        false,
        font_name,
        font_size_hp,
        content_width_twips,
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:ftr xmlns:w="{WORD_NS}">
{para}</w:ftr>
"#
    )
}

#[allow(clippy::too_many_arguments)]
fn build_three_zone_hf_paragraph(
    left: Option<&str>,
    center: Option<&str>,
    right: Option<&str>,
    draw_rule: bool,
    is_header: bool,
    font_name: &str,
    font_size_hp: u32,
    content_width_twips: u32,
) -> String {
    let f = xml_escape(font_name);
    let sz = font_size_hp.saturating_sub(2).max(16);
    let half_w = content_width_twips / 2;
    let border_xml = if draw_rule {
        if is_header {
            r#"<w:pBdr><w:bottom w:val="single" w:sz="4" w:space="4" w:color="auto"/></w:pBdr>"#
        } else {
            r#"<w:pBdr><w:top w:val="single" w:sz="4" w:space="4" w:color="auto"/></w:pBdr>"#
        }
    } else {
        ""
    };

    let mut out = format!(
        r#"  <w:p><w:pPr>{border_xml}<w:tabs><w:tab w:val="center" w:pos="{half_w}"/><w:tab w:val="right" w:pos="{content_width_twips}"/></w:tabs></w:pPr>"#
    );

    if let Some(l) = left
        && !l.is_empty()
    {
        emit_hf_slot_runs(l, &f, sz, &mut out);
    }

    let has_center = center.is_some_and(|c| !c.is_empty());
    let has_right = right.is_some_and(|r| !r.is_empty());

    if has_center || has_right {
        out.push_str("<w:r><w:tab/></w:r>");
        if let Some(c) = center
            && !c.is_empty()
        {
            emit_hf_slot_runs(c, &f, sz, &mut out);
        }
    }
    if has_right {
        out.push_str("<w:r><w:tab/></w:r>");
        if let Some(r) = right {
            emit_hf_slot_runs(r, &f, sz, &mut out);
        }
    }

    out.push_str("</w:p>\n");
    out
}

fn emit_hf_slot_runs(slot: &str, escaped_font: &str, sz: u32, out: &mut String) {
    let rpr = format!(
        r#"<w:rPr><w:rFonts w:ascii="{escaped_font}" w:hAnsi="{escaped_font}" w:cs="{escaped_font}"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr>"#
    );

    let emit_field = |instr: &str, fallback: &str, out: &mut String| {
        out.push_str(&format!(
            r#"<w:r>{rpr}<w:fldChar w:fldCharType="begin"/></w:r><w:r>{rpr}<w:instrText xml:space="preserve"> {instr} </w:instrText></w:r><w:r>{rpr}<w:fldChar w:fldCharType="separate"/></w:r><w:r>{rpr}<w:t>{fallback}</w:t></w:r><w:r>{rpr}<w:fldChar w:fldCharType="end"/></w:r>"#
        ));
    };

    let emit_plain = |text: &str, out: &mut String| {
        if !text.is_empty() {
            out.push_str(&format!(
                r#"<w:r>{rpr}<w:t xml:space="preserve">{}</w:t></w:r>"#,
                xml_escape(text)
            ));
        }
    };

    let mut i = 0usize;
    let mut literal_start = 0usize;
    let bytes = slot.as_bytes();

    while i < bytes.len() {
        let rest = &slot[i..];
        let matched: Option<(usize, &str, &str, bool)> = if rest.starts_with("\\pageref{LastPage}")
        {
            Some(("\\pageref{LastPage}".len(), "NUMPAGES", "1", false))
        } else if rest.starts_with("\\thelastpage")
            && !rest
                .as_bytes()
                .get("\\thelastpage".len())
                .is_some_and(u8::is_ascii_alphabetic)
        {
            Some(("\\thelastpage".len(), "NUMPAGES", "1", false))
        } else if rest.starts_with("\\thepage")
            && !rest
                .as_bytes()
                .get("\\thepage".len())
                .is_some_and(u8::is_ascii_alphabetic)
        {
            let consume_escaped_space = rest["\\thepage".len()..].starts_with("\\ ");
            let len = "\\thepage".len() + if consume_escaped_space { 2 } else { 0 };
            Some((len, "PAGE", "1", consume_escaped_space))
        } else if rest.starts_with("\\leftmark")
            && !rest
                .as_bytes()
                .get("\\leftmark".len())
                .is_some_and(u8::is_ascii_alphabetic)
        {
            Some(("\\leftmark".len(), "STYLEREF 1", "", false))
        } else if rest.starts_with("\\rightmark")
            && !rest
                .as_bytes()
                .get("\\rightmark".len())
                .is_some_and(u8::is_ascii_alphabetic)
        {
            Some(("\\rightmark".len(), "STYLEREF 2", "", false))
        } else {
            None
        };

        if let Some((len, instr, fallback, trailing_space)) = matched {
            emit_plain(&slot[literal_start..i], out);
            emit_field(instr, fallback, out);
            if trailing_space {
                emit_plain(" ", out);
            }
            i += len;
            literal_start = i;
            continue;
        }

        let ch = rest.chars().next().unwrap();
        i += ch.len_utf8();
    }

    emit_plain(&slot[literal_start..], out);
}
