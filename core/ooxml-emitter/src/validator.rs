//! Validação Tier 0 dos pacotes DOCX produzidos pelo DocTeX.
//! Verifica o grafo OPC e invariantes Word, sem XSD, renderização ou acesso à rede.
//! Retorna o primeiro erro com a parte afetada. XML em UTF-8, sem DTD.
//! O perfil aceita nomes relativos canônicos, sem escapes URI ou travessia.

use crate::parts::{ASVG_NS, CONTENT_TYPES_NS, PKG_REL_NS, REL_NS, WP_NS};
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Seek};
use tex2docx_math_omml::{OMML_NS, WORD_NS as W};
use zip::ZipArchive;

const TYPES: &str = "[Content_Types].xml";
const ROOT: &str = "_rels/.rels";
const DOCUMENT: &str = "word/document.xml";
const STYLES: &str = "word/styles.xml";

fn parse(xml: &str) -> Result<Document<'_>, String> {
    let doc = Document::parse_with_options(
        xml,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 1_000_000,
        },
    )
    .map_err(|e| e.to_string())?;
    for node in doc.descendants().filter(Node::is_element) {
        for ns in node.namespaces() {
            let expected = match ns.name() {
                Some("w") => W,
                Some("m") => OMML_NS,
                Some("r") => REL_NS,
                Some("asvg") => ASVG_NS,
                Some("wp") => WP_NS,
                _ => continue,
            };
            if ns.uri() != expected {
                return Err(format!(
                    "namespace incorreto para {:?}: {}",
                    ns.name(),
                    ns.uri()
                ));
            }
        }
    }
    Ok(doc)
}

/// Verifica uma parte XML avulsa, inclusive SVG e fragmentos OMML encapsulados.
pub fn validate_xml(name: &str, bytes: &[u8]) -> Result<(), String> {
    let xml = std::str::from_utf8(bytes).map_err(|e| format!("{name}: {e}"))?;
    parse(xml).map(|_| ()).map_err(|e| format!("{name}: {e}"))
}

/// Valida um DOCX em memória sem extrair arquivos em disco.
pub fn validate_docx(bytes: &[u8]) -> Result<(), String> {
    validate_reader(Cursor::new(bytes))
}

/// Valida diretamente um arquivo ou outro leitor com acesso aleatório.
pub fn validate_reader<R: Read + Seek>(reader: R) -> Result<(), String> {
    let mut zip = ZipArchive::new(reader).map_err(|e| format!("ZIP: {e}"))?;
    validate_archive(&mut zip)
}

fn safe(path: &str) -> Result<(), String> {
    if path.contains(['\\', ':', '%', '?', '#'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(format!("caminho inseguro: {path:?}"));
    }
    Ok(())
}

type Index = BTreeMap<String, usize>;

fn read<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    index: &Index,
    name: &str,
) -> Result<String, String> {
    let i = index
        .get(name)
        .ok_or_else(|| format!("parte ausente: {name}"))?;
    let entry = zip.by_index(*i).map_err(|e| format!("{name}: {e}"))?;
    let size = entry.size();
    if size > 64 * 1024 * 1024 {
        return Err(format!("{name}: XML excede 64 MiB"));
    }
    let mut xml = String::new();
    entry
        .take(size + 1)
        .read_to_string(&mut xml)
        .map_err(|e| format!("{name}: {e}"))?;
    if xml.len() as u64 != size {
        return Err(format!("{name}: tamanho inconsistente"));
    }
    Ok(xml)
}

fn attr<'a>(node: Node<'a, '_>, name: &str) -> Result<&'a str, String> {
    node.attribute(name)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("atributo {name} ausente em {}", node.tag_name().name()))
}

fn content_types(xml: &str, index: &Index) -> Result<BTreeSet<String>, String> {
    let doc = parse(xml)?;
    let root = doc.root_element();
    if !root.has_tag_name((CONTENT_TYPES_NS, "Types")) {
        return Err("raiz Types inválida".into());
    }
    let mut defaults = BTreeMap::new();
    let mut overrides = BTreeMap::new();
    for n in root.children().filter(Node::is_element) {
        let mime = attr(n, "ContentType")?;
        let prev = if n.has_tag_name((CONTENT_TYPES_NS, "Default")) {
            defaults.insert(attr(n, "Extension")?.to_ascii_lowercase(), mime)
        } else if n.has_tag_name((CONTENT_TYPES_NS, "Override")) {
            let part = attr(n, "PartName")?
                .strip_prefix('/')
                .ok_or("PartName inválido")?;
            if !index.contains_key(part) {
                return Err(format!("Override sem parte: {part}"));
            }
            overrides.insert(part, mime)
        } else {
            return Err("elemento inesperado em Types".into());
        };
        if prev.is_some() {
            return Err("ContentType duplicado".into());
        }
    }
    let mut xml_parts = BTreeSet::new();
    for name in index.keys().filter(|s| s.as_str() != TYPES) {
        let ext = name
            .rsplit_once('.')
            .map_or("", |(_, e)| e)
            .to_ascii_lowercase();
        let mime = overrides
            .get(name.as_str())
            .or_else(|| defaults.get(&ext))
            .ok_or_else(|| format!("sem ContentType: {name}"))?;
        if matches!(ext.as_str(), "xml" | "svg" | "rels")
            || mime.ends_with("+xml")
            || mime.ends_with("/xml")
        {
            xml_parts.insert(name.clone());
        }
    }
    Ok(xml_parts)
}

struct Link {
    kind: String,
    target: Option<String>,
}
type Links = BTreeMap<String, Link>;

fn source(name: &str) -> Result<String, String> {
    if name == ROOT {
        return Ok(String::new());
    }
    let (dir, file) = name
        .rsplit_once("_rels/")
        .ok_or("local de relacionamentos inválido")?;
    if (!dir.is_empty() && !dir.ends_with('/')) || file.contains('/') {
        return Err("parte .rels inválida".into());
    }
    Ok(format!(
        "{dir}{}",
        file.strip_suffix(".rels").ok_or("sufixo inválido")?
    ))
}

fn relationships(xml: &str, owner: &str, index: &Index) -> Result<Links, String> {
    let doc = parse(xml)?;
    let root = doc.root_element();
    if !root.has_tag_name((PKG_REL_NS, "Relationships")) {
        return Err("raiz Relationships inválida".into());
    }
    let mut links = Links::new();
    for n in root.children().filter(Node::is_element) {
        if !n.has_tag_name((PKG_REL_NS, "Relationship")) {
            return Err("Relationship inválido".into());
        }
        let id = attr(n, "Id")?;
        let kind = attr(n, "Type")?.to_owned();
        let raw = attr(n, "Target")?;
        let target = match n.attribute("TargetMode").unwrap_or("Internal") {
            "External" => None,
            "Internal" => {
                safe(raw)?;
                let path = owner
                    .rsplit_once('/')
                    .map_or_else(|| raw.to_owned(), |(dir, _)| format!("{dir}/{raw}"));
                if !index.contains_key(&path) {
                    return Err(format!("{id}: alvo ausente {path}"));
                }
                Some(path)
            }
            _ => return Err(format!("{id}: TargetMode inválido")),
        };
        if links.insert(id.to_owned(), Link { kind, target }).is_some() {
            return Err(format!("Id duplicado: {id}"));
        }
    }
    Ok(links)
}

fn required(links: &Links, kind: &str, path: &str) -> Result<(), String> {
    let uri = format!("{REL_NS}/{kind}");
    let mut matches = links.values().filter(|l| l.kind == uri);
    if matches.next().and_then(|l| l.target.as_deref()) != Some(path) || matches.next().is_some() {
        return Err(format!("relacionamento {kind} inválido para {path}"));
    }
    Ok(())
}

#[derive(Default)]
struct Checks {
    drawings: BTreeSet<u32>,
    styles: BTreeSet<String>,
    references: BTreeSet<(String, String)>,
}

impl Checks {
    fn part(
        &mut self,
        name: &str,
        xml: &str,
        links: &Links,
        expected: Option<&str>,
    ) -> Result<(), String> {
        let doc = parse(xml)?;
        let root = doc.root_element();
        if let Some(tag) = expected
            && !root.has_tag_name((W, tag))
        {
            return Err(format!("raiz w:{tag} inválida"));
        }
        let mut starts = BTreeSet::new();
        let mut ends = BTreeSet::new();
        for n in doc.descendants().filter(Node::is_element) {
            for a in n.attributes().filter(|a| a.namespace() == Some(REL_NS)) {
                if !links.contains_key(a.value()) {
                    return Err(format!("relacionamento órfão: {}", a.value()));
                }
            }
            if n.has_tag_name((WP_NS, "docPr")) {
                let id = attr(n, "id")?
                    .parse::<u32>()
                    .map_err(|_| "docPr inválido")?;
                if !self.drawings.insert(id) {
                    return Err(format!("docPr duplicado: {id}"));
                }
            }
            if n.tag_name().namespace() != Some(W) {
                continue;
            }
            let tag = n.tag_name().name();
            let word_attr = |key: &str| {
                n.attribute((W, key))
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| format!("w:{tag} sem w:{key}"))
            };
            match tag {
                "bookmarkStart" | "bookmarkEnd" => {
                    let id = word_attr("id")?
                        .parse::<i64>()
                        .map_err(|_| "bookmark inválido")?;
                    let valid = if tag == "bookmarkStart" {
                        starts.insert(id)
                    } else {
                        starts.contains(&id) && ends.insert(id)
                    };
                    if !valid {
                        return Err(format!("bookmark fora de ordem ou duplicado: {id}"));
                    }
                }
                "style" if name == STYLES => {
                    self.styles.insert(word_attr("styleId")?.to_owned());
                }
                "pStyle" | "rStyle" | "tblStyle" | "basedOn" | "next" | "link" | "numStyleLink"
                | "styleLink" => {
                    self.references
                        .insert((word_attr("val")?.to_owned(), name.to_owned()));
                }
                "headerReference" | "footerReference" => {
                    let id = n
                        .attribute((REL_NS, "id"))
                        .ok_or_else(|| format!("{tag} sem r:id"))?;
                    let link = links.get(id).ok_or("referência órfã")?;
                    let kind = tag.trim_end_matches("Reference");
                    if link.kind != format!("{REL_NS}/{kind}") || link.target.is_none() {
                        return Err(format!("{tag} inválido: {id}"));
                    }
                }
                _ => {}
            }
        }
        if starts != ends {
            return Err("bookmark sem fechamento".into());
        }
        Ok(())
    }
}

/// Valida o pacote aberto. IDs de relacionamento são locais à parte de origem.
/// As partes XML são lidas uma por vez, com limite de 64 MiB por parte.
pub fn validate_archive<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Result<(), String> {
    let mut index = Index::new();
    for i in 0..zip.len() {
        let entry = zip.by_index_data(i).map_err(|e| e.to_string())?;
        let name = entry.name().map_err(|e| e.to_string())?;
        safe(name.strip_suffix('/').unwrap_or(&name))?;
        if !name.ends_with('/') && index.insert(name.into_owned(), i).is_some() {
            return Err("parte ZIP duplicada".into());
        }
    }
    let parts =
        content_types(&read(zip, &index, TYPES)?, &index).map_err(|e| format!("{TYPES}: {e}"))?;
    let mut graph = BTreeMap::new();
    for name in parts.iter().filter(|p| p.ends_with(".rels")) {
        let owner = source(name).map_err(|e| format!("{name}: {e}"))?;
        if !owner.is_empty() && !index.contains_key(&owner) {
            return Err(format!("{name}: origem ausente"));
        }
        let links = relationships(&read(zip, &index, name)?, &owner, &index)
            .map_err(|e| format!("{name}: {e}"))?;
        graph.insert(owner, links);
    }
    required(
        graph.get("").ok_or("_rels/.rels ausente")?,
        "officeDocument",
        DOCUMENT,
    )?;
    required(
        graph
            .get(DOCUMENT)
            .ok_or("word/_rels/document.xml.rels ausente")?,
        "styles",
        STYLES,
    )?;
    let mut roots = BTreeMap::from([(DOCUMENT, "document"), (STYLES, "styles")]);
    for link in graph[DOCUMENT].values() {
        let tag = match link.kind.strip_prefix(REL_NS) {
            Some("/header") => "hdr",
            Some("/footer") => "ftr",
            _ => continue,
        };
        if let Some(target) = link.target.as_deref()
            && (!parts.contains(target)
                || target.ends_with(".rels")
                || roots.insert(target, tag).is_some_and(|old| old != tag))
        {
            return Err(format!(
                "{DOCUMENT}: alvo incompatível para w:{tag}: {target}"
            ));
        }
    }
    let mut checks = Checks::default();
    let empty = Links::new();
    for name in parts.iter().filter(|p| !p.ends_with(".rels")) {
        checks
            .part(
                name,
                &read(zip, &index, name)?,
                graph.get(name).unwrap_or(&empty),
                roots.get(name.as_str()).copied(),
            )
            .map_err(|e| format!("{name}: {e}"))?;
    }
    for (id, name) in checks.references {
        if !checks.styles.contains(&id) {
            return Err(format!("{name}: estilo ausente em {STYLES}: {id}"));
        }
    }
    Ok(())
}
