//! M20 / M21 / M22 — Referências cruzadas (`\ref`, `\eqref`, `\cref`), hiperlinks e citações.

use crate::pandoc::{ConvertContext, convert_inlines, parse_attr};
use serde_json::Value;
use tex2docx_ir::{Diagnostic, DiagnosticSeverity, Inline, RefKind, TextMark};

pub(crate) fn convert_link_or_crossref(
    c: Option<&Value>,
    marks: &[TextMark],
    out: &mut Vec<Inline>,
    ctx: &mut ConvertContext<'_>,
) {
    let Some(arr) = c.and_then(Value::as_array) else {
        return;
    };
    if arr.len() < 3 {
        return;
    }
    let (_id, _classes, kvs) = parse_attr(&arr[0]);

    // Detecta referências cruzadas preservadas pelo Pandoc (\ref, \eqref, \autoref, \cref, \pageref)
    let ref_type = kvs
        .iter()
        .find(|(k, _)| k == "reference-type")
        .map(|(_, v)| v.as_str());
    let ref_target = kvs
        .iter()
        .find(|(k, _)| k == "reference")
        .map(|(_, v)| v.as_str());

    if let (Some(rtype), Some(target)) = (ref_type, ref_target) {
        let ref_kind = match rtype {
            "eqref" => RefKind::Eqref,
            "autoref" => RefKind::Autoref,
            "cref" | "Cref" => RefKind::Cref,
            "pageref" => RefKind::Pageref,
            _ => RefKind::Ref,
        };

        let fallback_text = if let Some(entry) = ctx.labels.get(target) {
            Some(match ref_kind {
                RefKind::Eqref => format!("({})", entry.resolved_number),
                _ => entry.resolved_number.clone(),
            })
        } else {
            ctx.diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "FE001".to_string(),
                message: format!(
                    "Referência cruzada '{target}' ({rtype}) não encontrada no arquivo .aux."
                ),
                suggestion: Some(
                    "Verifique se \\label existe e se o documento compilou sem erros no LuaLaTeX."
                        .to_string(),
                ),
                span: None,
            });
            Some(format!("??({target})"))
        };

        out.push(Inline::CrossRef {
            target_label: target.to_string(),
            ref_kind,
            fallback_text,
        });
        return;
    }

    let content = arr[1]
        .as_array()
        .map(|inls| convert_inlines(inls, marks, ctx))
        .unwrap_or_default();
    let url = arr[2]
        .as_array()
        .and_then(|t| t.first())
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    out.push(Inline::Link { url, content });
}

pub(crate) fn convert_cite(c: Option<&Value>, out: &mut Vec<Inline>, ctx: &mut ConvertContext<'_>) {
    let Some(arr) = c.and_then(Value::as_array) else {
        return;
    };
    if arr.len() < 2 {
        return;
    }
    let keys: Vec<String> = arr[0]
        .as_array()
        .map(|cites| {
            cites
                .iter()
                .filter_map(|ci| ci.get("citationId").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    let rendered = if !ctx.citations.is_empty() && !keys.is_empty() {
        let mut resolved_parts = Vec::with_capacity(keys.len());
        for k in &keys {
            if let Some(lbl) = ctx.citations.get(k) {
                resolved_parts.push(lbl.clone());
            } else {
                ctx.diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "FE005".to_string(),
                    message: format!("Chave de citação '{k}' não resolvida no arquivo .aux/.bbl."),
                    suggestion: Some(
                        "Verifique se a entrada existe no arquivo .bib e se BibTeX/Biber executou."
                            .to_string(),
                    ),
                    span: None,
                });
                resolved_parts.push(format!("?{k}"));
            }
        }
        Some(format!("[{}]", resolved_parts.join(", ")))
    } else {
        Some(format!("[{}]", keys.join(", ")))
    };

    out.push(Inline::Citation {
        keys,
        rendered_text: rendered,
    });
}
