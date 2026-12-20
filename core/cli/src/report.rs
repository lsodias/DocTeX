//! Contrato do relatório v2. O caminho v1 continua serializando a lista original.
use serde_json::{Value, json};
use std::time::Duration;
use tex2docx_ir::{Block, Document, Inline};

#[derive(Default)]
struct Metrics {
    blocks: usize,
    equations: usize,
    figures: usize,
}

impl Metrics {
    fn inlines(&mut self, content: &[Inline]) {
        for inline in content {
            match inline {
                Inline::Footnote { blocks } => self.visit(blocks),
                Inline::Link { content, .. } => self.inlines(content),
                _ => {}
            }
        }
    }

    fn visit(&mut self, blocks: &[Block]) {
        self.blocks += blocks.len();
        for block in blocks {
            match block {
                Block::MathBlock { .. } => self.equations += 1,
                Block::Heading { content, .. } | Block::Paragraph { content, .. } => {
                    self.inlines(content)
                }
                Block::List { items, .. } => {
                    for item in items {
                        self.visit(item);
                    }
                }
                Block::Theorem { title, body, .. } | Block::Callout { title, body, .. } => {
                    self.inlines(title.as_deref().unwrap_or_default());
                    self.visit(body);
                }
                Block::Table { rows, caption, .. } => {
                    self.inlines(caption.as_deref().unwrap_or_default());
                    for cell in rows.iter().flat_map(|row| &row.cells) {
                        self.visit(&cell.blocks);
                    }
                }
                Block::Figure { caption, .. } => {
                    self.figures += 1;
                    self.inlines(caption.as_deref().unwrap_or_default());
                }
                Block::CodeBlock { caption, .. } => {
                    self.inlines(caption.as_deref().unwrap_or_default())
                }
                Block::GeneratedList { .. } | Block::PageBreak { .. } => {}
            }
        }
    }
}

fn metrics(doc: &Document) -> Value {
    let mut m = Metrics::default();
    m.inlines(&doc.metadata.title);
    m.inlines(&doc.metadata.subtitle);
    m.visit(&doc.metadata.abstract_blocks);
    m.visit(&doc.blocks);
    json!({"blocks":m.blocks,"equations":m.equations,"labels":doc.labels.len(),"figures":m.figures})
}

pub struct Timings {
    pub frontend: Duration,
    pub emission: Duration,
    pub validation: Duration,
}

pub fn envelope(doc: &Document, times: Timings, opc: &Result<(), String>) -> Value {
    json!({
        "schema_version":"v2",
        "command":"compile",
        "ok":opc.is_ok(),
        "error":opc.as_ref().err(),
        "metrics":metrics(doc),
        "timings_ms":{
            "frontend":times.frontend.as_millis(),
            "emission":times.emission.as_millis(),
            "validation":times.validation.as_millis()
        },
        "opc":{"valid":opc.is_ok(),"error":opc.as_ref().err()},
        "diagnostics":doc.diagnostics
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_nested_blocks_and_display_math_only() {
        let mut doc = Document::new();
        doc.metadata.abstract_blocks.push(Block::Paragraph {
            content: vec![
                Inline::MathInline {
                    latex: "x".into(),
                    mathml: None,
                },
                Inline::Footnote {
                    blocks: vec![Block::PageBreak { span: None }],
                },
            ],
            style: None,
            span: None,
        });
        doc.blocks.push(Block::List {
            ordered: false,
            span: None,
            items: vec![vec![
                Block::MathBlock {
                    environment: None,
                    latex: "y".into(),
                    mathml: None,
                    numbered: false,
                    label: None,
                    resolved_number: None,
                    span: None,
                },
                Block::Figure {
                    label: None,
                    caption: None,
                    width_fraction: None,
                    assets: tex2docx_ir::FigureAssets {
                        svg_path: None,
                        fallback_png_path: "a.png".into(),
                        width_pt: None,
                        height_pt: None,
                    },
                    span: None,
                },
            ]],
        });
        assert_eq!(
            metrics(&doc),
            json!({"blocks":5,"equations":1,"labels":0,"figures":1})
        );
    }

    #[test]
    fn reports_opc_failure_and_stage_times() {
        let ms = Duration::from_millis;
        let value = envelope(
            &Document::new(),
            Timings {
                frontend: ms(2),
                emission: ms(3),
                validation: ms(4),
            },
            &Err("alvo ausente".into()),
        );
        assert_eq!(value["opc"], json!({"valid":false,"error":"alvo ausente"}));
        assert_eq!(value["ok"], false);
        assert_eq!(
            value["timings_ms"],
            json!({"frontend":2,"emission":3,"validation":4})
        );
    }
}
