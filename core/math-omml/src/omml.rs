//! Emissor XML OMML (Office Math Markup Language — ECMA-376 Part 1, §22.1).
//!
//! Garante XML estritamente bem-formado, UTF-8 puro (sem entidades nomeadas HTML
//! proibidas pelo Microsoft Word) e fontes matemáticas explícitas (`Cambria Math`).

use crate::ast::{MathNode, RunStyle};
use crate::parser::parse_latex_math;
use tex2docx_ir::Diagnostic;

pub const OMML_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
pub const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Resultado da conversão de uma expressão LaTeX para OMML.
#[derive(Debug, Clone)]
pub struct MathOmmlOutput {
    /// Fragmento XML `<m:oMath>...</m:oMath>` (inline) ou `<m:oMathPara>...</m:oMathPara>` (display).
    pub xml: String,
    /// Diagnósticos de comandos desconhecidos ou degradações controladas.
    pub diagnostics: Vec<Diagnostic>,
}

/// Traduz matemática inline LaTeX para `<m:oMath>...</m:oMath>`.
pub fn latex_to_omml_inline(latex: &str) -> MathOmmlOutput {
    let parsed = parse_latex_math(latex);
    let mut xml = String::with_capacity(latex.len() * 6 + 64);
    xml.push_str("<m:oMath>");
    emit_node(&parsed.root, &mut xml);
    xml.push_str("</m:oMath>");
    MathOmmlOutput {
        xml,
        diagnostics: parsed.diagnostics,
    }
}

/// Traduz matemática em bloco (display) LaTeX para `<m:oMathPara><m:oMath>...</m:oMath></m:oMathPara>`.
pub fn latex_to_omml_display(latex: &str) -> MathOmmlOutput {
    let inline = latex_to_omml_inline(latex);
    MathOmmlOutput {
        xml: format!("<m:oMathPara>{}</m:oMathPara>", inline.xml),
        diagnostics: inline.diagnostics,
    }
}

/// Envolve um fragmento OMML em um documento XML autônomo completo (útil para validação com `xmllint`).
pub fn wrap_standalone_omml_xml(fragment: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><root xmlns:m="{OMML_NS}" xmlns:w="{WORD_NS}">{fragment}</root>"#
    )
}

fn emit_node(node: &MathNode, out: &mut String) {
    match node {
        MathNode::Sequence(items) => {
            for item in items {
                emit_node(item, out);
            }
        }
        MathNode::Run { text, style } => {
            if text.is_empty() {
                return;
            }
            out.push_str("<m:r>");
            match style {
                RunStyle::MathItalic => {
                    // Padrão nativo do Word para variáveis, dígitos e operadores matemáticos
                }
                RunStyle::MathUpright => {
                    out.push_str(r#"<m:rPr><m:sty m:val="p"/></m:rPr>"#);
                }
                RunStyle::Plain => {
                    out.push_str(r#"<m:rPr><m:nor/><m:sty m:val="p"/></m:rPr>"#);
                }
                RunStyle::Bold => {
                    out.push_str(r#"<m:rPr><m:sty m:val="b"/></m:rPr>"#);
                }
                RunStyle::Script => {
                    out.push_str(r#"<m:rPr><m:scr m:val="script"/></m:rPr>"#);
                }
                RunStyle::Fraktur => {
                    out.push_str(r#"<m:rPr><m:scr m:val="fraktur"/></m:rPr>"#);
                }
                RunStyle::SansSerif => {
                    out.push_str(r#"<m:rPr><m:scr m:val="sans-serif"/></m:rPr>"#);
                }
                RunStyle::Monospace => {
                    out.push_str(r#"<m:rPr><m:scr m:val="monospace"/></m:rPr>"#);
                }
            }
            out.push_str(
                r#"<w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/></w:rPr>"#,
            );
            out.push_str(r#"<m:t xml:space="preserve">"#);
            push_xml_escaped(text, out);
            out.push_str("</m:t></m:r>");
        }
        MathNode::Sup { base, sup } => {
            out.push_str("<m:sSup><m:e>");
            emit_node(base, out);
            out.push_str("</m:e><m:sup>");
            emit_node(sup, out);
            out.push_str("</m:sup></m:sSup>");
        }
        MathNode::Sub { base, sub } => {
            out.push_str("<m:sSub><m:e>");
            emit_node(base, out);
            out.push_str("</m:e><m:sub>");
            emit_node(sub, out);
            out.push_str("</m:sub></m:sSub>");
        }
        MathNode::SubSup { base, sub, sup } => {
            out.push_str("<m:sSubSup><m:e>");
            emit_node(base, out);
            out.push_str("</m:e><m:sub>");
            emit_node(sub, out);
            out.push_str("</m:sub><m:sup>");
            emit_node(sup, out);
            out.push_str("</m:sup></m:sSubSup>");
        }
        MathNode::Frac { num, den, barless } => {
            out.push_str("<m:f>");
            if *barless {
                out.push_str(r#"<m:fPr><m:type m:val="noBar"/></m:fPr>"#);
            }
            out.push_str("<m:num>");
            emit_node(num, out);
            out.push_str("</m:num><m:den>");
            emit_node(den, out);
            out.push_str("</m:den></m:f>");
        }
        MathNode::Rad { degree, base } => {
            out.push_str("<m:rad>");
            if degree.is_none() {
                out.push_str(r#"<m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/>"#);
            } else {
                out.push_str("<m:deg>");
                if let Some(d) = degree {
                    emit_node(d, out);
                }
                out.push_str("</m:deg>");
            }
            out.push_str("<m:e>");
            emit_node(base, out);
            out.push_str("</m:e></m:rad>");
        }
        MathNode::Nary {
            operator,
            sub,
            sup,
            integrand,
        } => {
            out.push_str("<m:nary><m:naryPr>");
            out.push_str(r#"<m:chr m:val=""#);
            push_xml_escaped(&operator.to_string(), out);
            out.push_str(r#""/>"#);
            let lim_loc =
                if *operator == '∫' || *operator == '∬' || *operator == '∭' || *operator == '∮'
                {
                    "subSup"
                } else {
                    "undOvr"
                };
            out.push_str(&format!(r#"<m:limLoc m:val="{lim_loc}"/>"#));
            if sub.is_none() {
                out.push_str(r#"<m:subHide m:val="1"/>"#);
            }
            if sup.is_none() {
                out.push_str(r#"<m:supHide m:val="1"/>"#);
            }
            out.push_str("</m:naryPr><m:sub>");
            if let Some(s) = sub {
                emit_node(s, out);
            }
            out.push_str("</m:sub><m:sup>");
            if let Some(p) = sup {
                emit_node(p, out);
            }
            out.push_str("</m:sup><m:e>");
            emit_node(integrand, out);
            out.push_str("</m:e></m:nary>");
        }
        MathNode::Delimited { open, close, body } => {
            out.push_str("<m:d><m:dPr>");
            out.push_str(r#"<m:begChr m:val=""#);
            push_xml_escaped(open, out);
            out.push_str(r#""/>"#);
            out.push_str(r#"<m:endChr m:val=""#);
            push_xml_escaped(close, out);
            out.push_str(r#""/>"#);
            out.push_str("</m:dPr><m:e>");
            emit_node(body, out);
            out.push_str("</m:e></m:d>");
        }
        MathNode::Accent { accent_char, base } => {
            out.push_str(r#"<m:acc><m:accPr><m:chr m:val=""#);
            push_xml_escaped(&accent_char.to_string(), out);
            out.push_str(r#""/></m:accPr><m:e>"#);
            emit_node(base, out);
            out.push_str("</m:e></m:acc>");
        }
        MathNode::GroupChr {
            chr,
            top,
            base,
            label,
        } => {
            let pos = if *top { "top" } else { "bot" };
            let emit_group = |out: &mut String| {
                out.push_str(r#"<m:groupChr><m:groupChrPr><m:chr m:val=""#);
                push_xml_escaped(&chr.to_string(), out);
                out.push_str(&format!(r#""/><m:pos m:val="{pos}"/></m:groupChrPr><m:e>"#));
                emit_node(base, out);
                out.push_str("</m:e></m:groupChr>");
            };

            if let Some(lbl) = label {
                let tag = if *top { "m:limUpp" } else { "m:limLow" };
                out.push_str(&format!("<{tag}><m:e>"));
                emit_group(out);
                out.push_str("</m:e><m:lim>");
                emit_node(lbl, out);
                out.push_str(&format!("</m:lim></{tag}>"));
            } else {
                emit_group(out);
            }
        }
        MathNode::Bar { top, base } => {
            let pos = if *top { "top" } else { "bot" };
            out.push_str(&format!(
                r#"<m:bar><m:barPr><m:pos m:val="{pos}"/></m:barPr><m:e>"#
            ));
            emit_node(base, out);
            out.push_str("</m:e></m:bar>");
        }
        MathNode::LimUpp { base, lim } => {
            out.push_str("<m:limUpp><m:e>");
            emit_node(base, out);
            out.push_str("</m:e><m:lim>");
            emit_node(lim, out);
            out.push_str("</m:lim></m:limUpp>");
        }
        MathNode::LimLow { base, lim } => {
            out.push_str("<m:limLow><m:e>");
            emit_node(base, out);
            out.push_str("</m:e><m:lim>");
            emit_node(lim, out);
            out.push_str("</m:lim></m:limLow>");
        }
        MathNode::Cancel { base } => {
            out.push_str(
                r#"<m:borderBox><m:borderBoxPr><m:hideTop m:val="1"/><m:hideBot m:val="1"/><m:hideLeft m:val="1"/><m:hideRight m:val="1"/><m:strikeBLTR m:val="1"/></m:borderBoxPr><m:e>"#,
            );
            emit_node(base, out);
            out.push_str("</m:e></m:borderBox>");
        }
        MathNode::Matrix { open, close, rows } => {
            let wrap = open.is_some() || close.is_some();
            if wrap {
                out.push_str("<m:d><m:dPr>");
                out.push_str(r#"<m:begChr m:val=""#);
                push_xml_escaped(open.as_deref().unwrap_or(""), out);
                out.push_str(r#""/>"#);
                out.push_str(r#"<m:endChr m:val=""#);
                push_xml_escaped(close.as_deref().unwrap_or(""), out);
                out.push_str(r#""/>"#);
                out.push_str("</m:dPr><m:e>");
            }

            let max_cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
            out.push_str("<m:m><m:mPr><m:mcs><m:mc><m:mcPr>");
            out.push_str(&format!(r#"<m:count m:val="{max_cols}"/>"#));
            out.push_str(r#"<m:mcJc m:val="center"/>"#);
            out.push_str("</m:mcPr></m:mc></m:mcs></m:mPr>");

            for row in rows {
                out.push_str("<m:mr>");
                for col_idx in 0..max_cols {
                    out.push_str("<m:e>");
                    if let Some(cell) = row.get(col_idx) {
                        emit_node(cell, out);
                    }
                    out.push_str("</m:e>");
                }
                out.push_str("</m:mr>");
            }
            out.push_str("</m:m>");

            if wrap {
                out.push_str("</m:e></m:d>");
            }
        }
        MathNode::EqArray { rows } => {
            out.push_str("<m:eqArr>");
            for row in rows {
                out.push_str("<m:e>");
                emit_node(row, out);
                out.push_str("</m:e>");
            }
            out.push_str("</m:eqArr>");
        }
    }
}

fn push_xml_escaped(input: &str, out: &mut String) {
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
}
