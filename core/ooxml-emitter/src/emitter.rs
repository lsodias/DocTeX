//! Empacotador OPC/ZIP para emissão final de arquivos `.docx` com suporte a perfis e templates externos.

use crate::document_xml::build_document_xml;
use crate::parts::{
    content_types_xml_with_parts, document_rels_xml_with_parts, font_table_xml, footer_empty_xml,
    footer_fancy_xml, footer_page_number_xml, footnotes_xml, header_empty_xml, header_fancy_xml,
    numbering_xml, root_rels_xml, settings_xml,
};
use crate::template::{ResolvedTemplate, StyleProfile};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};
use tex2docx_ir::{Diagnostic, Document, ValidationError, validate_document};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Configuração do Emissor OOXML.
#[derive(Debug, Clone, Default)]
pub struct EmitConfig {
    /// Perfil tipográfico explícito (`--profile`). Quando `None` (padrão), replica 1:1 o layout do `.tex`.
    pub profile: Option<StyleProfile>,
    /// Caminho opcional para um `.docx` de referência (`--template`).
    pub template_path: Option<PathBuf>,
}

/// Resultado da emissão de um `.docx`.
#[derive(Debug, Clone)]
pub struct EmitResult {
    pub bytes: Vec<u8>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Erros de emissão OOXML.
#[derive(Debug)]
pub enum EmitError {
    InvalidIr(Vec<ValidationError>),
    TemplateLoad(String),
    Io(io::Error),
    Zip(zip::result::ZipError),
}

impl fmt::Display for EmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIr(errs) => {
                let joined = errs
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ");
                write!(f, "IR inválida para emissão OOXML: {joined}")
            }
            Self::TemplateLoad(msg) => write!(f, "erro ao carregar template .docx: {msg}"),
            Self::Io(e) => write!(f, "erro de E/S ao gravar .docx: {e}"),
            Self::Zip(e) => write!(f, "erro ao empacotar ZIP .docx: {e}"),
        }
    }
}

impl std::error::Error for EmitError {}

impl From<io::Error> for EmitError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<zip::result::ZipError> for EmitError {
    fn from(value: zip::result::ZipError) -> Self {
        Self::Zip(value)
    }
}

/// Emite um `.docx` em memória usando o perfil padrão acadêmico.
pub fn emit_docx_bytes(doc: &Document) -> Result<EmitResult, EmitError> {
    emit_docx_bytes_with_config(doc, &EmitConfig::default())
}

/// Emite um `.docx` em memória aplicando um perfil editorial ou template `.docx` externo.
pub fn emit_docx_bytes_with_config(
    doc: &Document,
    config: &EmitConfig,
) -> Result<EmitResult, EmitError> {
    validate_document(doc).map_err(EmitError::InvalidIr)?;

    let is_report_class = matches!(
        doc.metadata.document_class.as_deref(),
        Some("report" | "book" | "scrreprt" | "scrbook" | "memoir")
    );
    let mut resolved_template = match (&config.template_path, config.profile) {
        (Some(path), _) => {
            ResolvedTemplate::from_docx_file(path).map_err(EmitError::TemplateLoad)?
        }
        (None, Some(prof)) => ResolvedTemplate::from_profile(prof),
        (None, None) => ResolvedTemplate::from_tex_layout_for_class(
            doc.metadata.layout.as_ref(),
            is_report_class,
        ),
    };
    if let Some(word_lang) = normalize_word_language(doc.metadata.language.as_deref()) {
        resolved_template.styles_xml =
            inject_default_language(&resolved_template.styles_xml, word_lang);
    }

    let built = build_document_xml(doc, &resolved_template);

    let cursor = Cursor::new(Vec::new());
    let mut zip = ZipWriter::new(cursor);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let hf_cfg = doc
        .metadata
        .layout
        .as_ref()
        .and_then(|l| l.header_footer.as_ref());

    write_entry(
        &mut zip,
        "[Content_Types].xml",
        &content_types_xml_with_parts(&built.extra_hf_parts),
        opts,
    )?;
    write_entry(&mut zip, "_rels/.rels", &root_rels_xml(), opts)?;
    write_entry(
        &mut zip,
        "word/_rels/document.xml.rels",
        &document_rels_xml_with_parts(
            &built.hyperlinks,
            &built.media_assets,
            &built.extra_hf_parts,
        ),
        opts,
    )?;
    write_entry(
        &mut zip,
        "word/styles.xml",
        &resolved_template.styles_xml,
        opts,
    )?;
    write_entry(&mut zip, "word/numbering.xml", &numbering_xml(), opts)?;
    write_entry(
        &mut zip,
        "word/settings.xml",
        &settings_xml(&resolved_template.math_font),
        opts,
    )?;
    write_entry(
        &mut zip,
        "word/footnotes.xml",
        &footnotes_xml(&built.footnotes),
        opts,
    )?;
    for part in &built.extra_hf_parts {
        let content = match part.target_in_word.as_str() {
            "header1.xml" => hf_cfg.map_or_else(header_empty_xml, |hf| {
                header_fancy_xml(
                    hf,
                    &resolved_template.body_font,
                    resolved_template.body_font_size_hp,
                    resolved_template.content_width_twips,
                )
            }),
            "header_empty.xml" => header_empty_xml(),
            "footer_plain.xml" => footer_page_number_xml(
                &resolved_template.body_font,
                resolved_template.body_font_size_hp,
            ),
            "footer_empty.xml" => footer_empty_xml(),
            _ => continue,
        };
        write_entry(
            &mut zip,
            &format!("word/{}", part.target_in_word),
            &content,
            opts,
        )?;
    }
    let footer_xml = match hf_cfg {
        Some(hf) if hf.has_custom_footer() => footer_fancy_xml(
            hf,
            &resolved_template.body_font,
            resolved_template.body_font_size_hp,
            resolved_template.content_width_twips,
        ),
        Some(hf) if hf.suppress_footer => footer_empty_xml(),
        _ => footer_page_number_xml(
            &resolved_template.body_font,
            resolved_template.body_font_size_hp,
        ),
    };
    write_entry(&mut zip, "word/footer1.xml", &footer_xml, opts)?;
    write_entry(
        &mut zip,
        "word/fontTable.xml",
        &font_table_xml(
            &resolved_template.body_font,
            &resolved_template.mono_font,
            &resolved_template.math_font,
        ),
        opts,
    )?;
    write_entry(&mut zip, "word/document.xml", &built.document_xml, opts)?;

    for asset in &built.media_assets {
        let zip_path = format!("word/{}", asset.target_in_word);
        zip.start_file(&zip_path, opts)?;
        zip.write_all(&asset.bytes)?;
    }

    let finished = zip.finish()?;
    Ok(EmitResult {
        bytes: finished.into_inner(),
        diagnostics: built.diagnostics,
    })
}

/// Emite e grava um `.docx` com o perfil padrão.
pub fn emit_docx_to_file(doc: &Document, output_path: &Path) -> Result<EmitResult, EmitError> {
    emit_docx_to_file_with_config(doc, output_path, &EmitConfig::default())
}

/// Emite e grava um `.docx` aplicando perfil ou template `.docx` externo.
pub fn emit_docx_to_file_with_config(
    doc: &Document,
    output_path: &Path,
    config: &EmitConfig,
) -> Result<EmitResult, EmitError> {
    let result = emit_docx_bytes_with_config(doc, config)?;
    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let mut file = File::create(output_path)?;
    file.write_all(&result.bytes)?;
    Ok(result)
}

fn write_entry(
    zip: &mut ZipWriter<Cursor<Vec<u8>>>,
    name: &str,
    content: &str,
    opts: SimpleFileOptions,
) -> Result<(), EmitError> {
    zip.start_file(name, opts)?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}

/// Normaliza códigos de idioma do LaTeX/Pandoc (`pt`, `brazil`, `pt-BR`, `en`, `es`, etc.)
/// para tags BCP-47 aceitas pelo verificador e hifenizador do Microsoft Word.
fn normalize_word_language(lang: Option<&str>) -> Option<&'static str> {
    let raw = lang?.trim().to_ascii_lowercase();
    match raw.as_str() {
        "pt" | "pt-br" | "pt_br" | "brazil" | "brazilian" => Some("pt-BR"),
        "pt-pt" | "pt_pt" | "portuguese" | "portuges" => Some("pt-PT"),
        "en" | "en-us" | "en_us" | "english" | "american" => Some("en-US"),
        "en-gb" | "en_gb" | "british" => Some("en-GB"),
        "es" | "es-es" | "es_es" | "spanish" => Some("es-ES"),
        "fr" | "fr-fr" | "fr_fr" | "french" => Some("fr-FR"),
        "de" | "de-de" | "de_de" | "german" | "ngerman" => Some("de-DE"),
        "it" | "it-it" | "it_it" | "italian" => Some("it-IT"),
        _ => None,
    }
}

/// Injeta `<w:lang w:val="..."/>` em `<w:docDefaults><w:rPrDefault><w:rPr>` (se ainda ausente)
/// para que a hifenização automática e a correção ortográfica do Word respeitem o idioma do `.tex`.
fn inject_default_language(styles_xml: &str, word_lang: &str) -> String {
    let Some(rpr_def_start) = styles_xml.find("<w:rPrDefault>") else {
        return styles_xml.to_string();
    };
    let Some(rel_end) = styles_xml[rpr_def_start..].find("</w:rPr>") else {
        return styles_xml.to_string();
    };
    let insert_at = rpr_def_start + rel_end;
    if styles_xml[rpr_def_start..insert_at].contains("<w:lang") {
        return styles_xml.to_string();
    }
    let tag = format!("        <w:lang w:val=\"{word_lang}\"/>\n      ");
    let mut out = String::with_capacity(styles_xml.len() + tag.len());
    out.push_str(&styles_xml[..insert_at]);
    out.push_str(&tag);
    out.push_str(&styles_xml[insert_at..]);
    out
}
