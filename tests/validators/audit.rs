//! Compara campos complexos do emissor com uma passagem independente do TeX.
use roxmltree::Document;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use tex2docx_ir::LabelKind;
use tex2docx_tex_runner::parse_aux;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
pub type Expected = BTreeMap<String, usize>;

#[derive(Default)]
struct Field {
    start: usize,
    end: usize,
    code: String,
    result: String,
    separated: bool,
}

#[derive(Default)]
struct Bookmark {
    start: usize,
    end: usize,
    text: String,
}

#[derive(Default)]
struct Index {
    bookmarks: BTreeMap<String, Bookmark>,
    fields: Vec<Field>,
}

impl Index {
    fn parse(xml: &str) -> Result<Self, String> {
        let doc = Document::parse(xml).map_err(|e| e.to_string())?;
        let mut index = Self::default();
        let mut open = BTreeMap::new();
        let mut stack: Vec<Field> = Vec::new();
        for (pos, node) in doc.descendants().enumerate() {
            if node.tag_name().namespace() != Some(W) {
                continue;
            }
            let attr = |key: &str| {
                node.attribute((W, key))
                    .ok_or_else(|| format!("atributo ausente: {key}"))
            };
            match node.tag_name().name() {
                "bookmarkStart" => {
                    let name = attr("name")?;
                    if open
                        .insert(
                            attr("id")?,
                            (
                                name,
                                Bookmark {
                                    start: pos,
                                    ..Default::default()
                                },
                            ),
                        )
                        .is_some()
                    {
                        return Err(format!("id de bookmark repetido: {name}"));
                    }
                }
                "bookmarkEnd" => {
                    let (name, mut bookmark) =
                        open.remove(attr("id")?).ok_or("bookmarkEnd órfão")?;
                    bookmark.end = pos;
                    if index.bookmarks.insert(name.to_owned(), bookmark).is_some() {
                        return Err(format!("bookmark duplicado: {name}"));
                    }
                }
                "fldChar" => match attr("fldCharType")? {
                    "begin" => stack.push(Field {
                        start: pos,
                        ..Default::default()
                    }),
                    "separate" => {
                        let field = stack.last_mut().ok_or("separador sem campo")?;
                        if field.separated {
                            return Err("separador duplicado".into());
                        }
                        field.separated = true;
                    }
                    "end" => {
                        let mut field = stack.pop().ok_or("fim de campo órfão")?;
                        field.end = pos;
                        index.fields.push(field);
                    }
                    other => return Err(format!("fldChar inesperado: {other}")),
                },
                "instrText" => {
                    let field = stack.last_mut().ok_or("instrução sem campo")?;
                    if field.separated {
                        return Err("instrução após separador".into());
                    }
                    field.code.push_str(node.text().unwrap_or_default());
                }
                "t" => {
                    let text = node.text().unwrap_or_default();
                    for (_, bm) in open.values_mut() {
                        bm.text.push_str(text);
                    }
                    for f in stack.iter_mut().filter(|f| f.separated) {
                        f.result.push_str(text);
                    }
                }
                _ => {}
            }
        }
        if !open.is_empty() || !stack.is_empty() {
            return Err("bookmark ou campo não fechado".into());
        }
        Ok(index)
    }

    fn fields(&self, kind: &str) -> impl Iterator<Item = (&Field, &str)> {
        self.fields.iter().filter_map(move |f| {
            let mut tokens = f.code.split_whitespace();
            let op = tokens.next()?;
            let arg = tokens.next().unwrap_or_default().trim_matches('"');
            op.eq_ignore_ascii_case(kind).then_some((f, arg))
        })
    }
}

#[derive(Default)]
pub struct Audit {
    pub matched: usize,
    pub labels: Vec<Value>,
    pub gaps: Vec<String>,
}

pub fn compare(aux: &str, xml: &str, expected: &Expected) -> Result<Audit, String> {
    let index = Index::parse(xml)?;
    let mut report = Audit::default();
    let all = parse_aux(aux);
    let mut targets = BTreeSet::new();
    for key in expected.keys() {
        if !all.contains_key(key) {
            report.gaps.push(format!("{key}: ausente do .aux"));
            report
                .labels
                .push(json!({"key":key,"matched":false,"number":null}));
        }
    }
    for (key, label) in &all {
        if !matches!(
            label.kind,
            LabelKind::Section
                | LabelKind::Equation
                | LabelKind::Figure
                | LabelKind::Table
                | LabelKind::Theorem
        ) {
            report
                .gaps
                .push(format!("{key}: tipo não contemplado no corpus"));
            continue;
        }
        let before = report.gaps.len();
        let name = &label.bookmark_id;
        let number = label.resolved_number.as_str();
        if !targets.insert(name.as_str()) {
            report.gaps.push(format!("{key}: colisão de bookmark"));
        }
        if number.is_empty() {
            report.gaps.push(format!("{key}: número vazio no .aux"));
        }
        let bm = index.bookmarks.get(name);
        let counter = label.kind.default_word_seq_name();
        if let Some(b) = bm {
            if b.text != number {
                report.gaps.push(format!(
                    "{key}: bookmark contém {:?}, esperado {number}",
                    b.text
                ));
            }
            let sequences: Vec<_> = index
                .fields("SEQ")
                .filter(|(f, _)| b.start < f.start && f.end < b.end)
                .collect();
            match (counter, sequences.as_slice()) {
                (None, []) => {}
                (Some(kind), [(field, actual)]) if kind == *actual => {
                    let tokens: Vec<_> = field.code.split_whitespace().collect();
                    let reset = tokens.windows(2).any(|p| p == [r"\s", "1"]);
                    let value = if reset {
                        number.rsplit('.').next().unwrap_or_default()
                    } else {
                        number
                    };
                    if !field.separated || field.result != value {
                        report.gaps.push(format!(
                            "{key}: SEQ {kind} contém {:?}, esperado {value}",
                            field.result
                        ));
                    }
                }
                _ => report.gaps.push(format!(
                    "{key}: SEQ incorreto, esperado {counter:?}, encontrado {:?}",
                    sequences.iter().map(|(_, s)| s).collect::<Vec<_>>()
                )),
            }
        } else {
            report
                .gaps
                .push(format!("{key}: bookmark ausente ({name})"));
        }
        let refs: Vec<_> = index
            .fields("REF")
            .filter(|(_, target)| *target == name)
            .collect();
        if expected.get(key) != Some(&refs.len()) {
            report.gaps.push(format!(
                "{key}: {} REF, esperado {:?}",
                refs.len(),
                expected.get(key)
            ));
        }
        for (field, _) in &refs {
            if !field.separated || field.result != number {
                report.gaps.push(format!(
                    "{key}: REF contém {:?}, esperado {number}",
                    field.result
                ));
            }
        }
        let ok = before == report.gaps.len();
        report.matched += usize::from(ok);
        report.labels.push(json!({"key":key,"kind":label.kind,"number":number,"bookmark":name,
            "bookmark_value":bm.map(|b|&b.text),"expected_seq":counter,"ref_count":refs.len(),"matched":ok}));
    }
    for (_, target) in index.fields("REF") {
        if !targets.contains(target) {
            report
                .gaps
                .push(format!("REF sem rótulo no .aux: {target}"));
        }
    }
    if report.labels.is_empty() {
        report.gaps.push("nenhum rótulo suportado no .aux".into());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    const AUX: &str = r"\newlabel{eq:a}{{2}{1}}";
    fn xml() -> String {
        let name = tex2docx_ir::make_bookmark_id("eq:a");
        format!(
            r#"<w:document xmlns:w="{W}"><w:body><w:p>
        <w:bookmarkStart w:id="1" w:name="{name}"/>
        <w:fldChar w:fldCharType="begin"/><w:instrText> SEQ Equation </w:instrText>
        <w:fldChar w:fldCharType="separate"/><w:t>2</w:t><w:fldChar w:fldCharType="end"/>
        <w:bookmarkEnd w:id="1"/>
        <w:fldChar w:fldCharType="begin"/><w:instrText> RE</w:instrText><w:instrText>F {name} \h </w:instrText>
        <w:fldChar w:fldCharType="separate"/><w:t>2</w:t><w:fldChar w:fldCharType="end"/>
        </w:p></w:body></w:document>"#
        )
    }
    fn check(xml: &str) -> Audit {
        compare(AUX, xml, &Expected::from([("eq:a".into(), 1)])).unwrap()
    }
    #[test]
    fn split_instructions_are_joined() {
        let r = check(&xml());
        assert_eq!(r.matched, 1);
        assert!(r.gaps.is_empty());
    }
    #[test]
    fn missing_bookmark_fails_even_with_correct_reference() {
        let mut text = xml();
        let start = text.find("<w:bookmarkStart").unwrap();
        let end = text.find("<w:bookmarkEnd").unwrap();
        let end = end + text[end..].find("/>").unwrap() + 2;
        text.replace_range(start..end, "");
        let r = check(&text);
        assert_eq!(r.matched, 0);
        assert!(r.gaps[0].contains("bookmark ausente"));
    }
    #[test]
    fn wrong_counter_or_cached_number_fails() {
        for text in [
            xml().replace("SEQ Equation", "SEQ Table"),
            xml().replacen(">2<", ">9<", 1),
            xml().replace("SEQ Equation", "PAGE"),
        ] {
            assert_eq!(check(&text).matched, 0);
        }
    }
    #[test]
    fn missing_or_wrong_ref_fails() {
        let mut text = xml();
        let pos = text.rfind(">2<").unwrap();
        text.replace_range(pos..pos + 3, ">3<");
        for value in [
            text,
            xml().replace(" RE<", " XX<"),
            xml().replace("F eq_", "F wrong_"),
        ] {
            assert_eq!(check(&value).matched, 0);
        }
    }
    #[test]
    fn losing_one_of_two_references_fails() {
        let r = compare(AUX, &xml(), &Expected::from([("eq:a".into(), 2)])).unwrap();
        assert_eq!(r.matched, 0);
        assert!(r.gaps[0].contains("1 REF"));
    }

    #[test]
    fn missing_aux_cannot_give_a_vacuous_pass() {
        let r = compare("", &xml(), &Expected::from([("eq:a".into(), 1)])).unwrap();
        assert!(!r.gaps.is_empty());
    }
}
