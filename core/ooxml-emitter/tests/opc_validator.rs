//! Cada mutação parte do mesmo grafo válido, sem arquivos externos.
use std::io::{Cursor, Write};
use tex2docx_math_omml::{OMML_NS, WORD_NS};
use tex2docx_ooxml_emitter::parts::{ASVG_NS, CONTENT_TYPES_NS, PKG_REL_NS, REL_NS, WP_NS};
use tex2docx_ooxml_emitter::validator::validate_docx;
use zip::{ZipWriter, write::SimpleFileOptions};

const TYPES: &str = "[Content_Types].xml";
const ROOT: &str = "_rels/.rels";
const DOC: &str = "word/document.xml";
const RELS: &str = "word/_rels/document.xml.rels";
const HEADER: &str = "word/header.xml";
const SVG: &str = "word/media/a.svg";

fn package(part: &str, from: &str, to: &str) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut changed = false;
    for (name, mut xml) in [
        (
            TYPES,
            format!(
                r#"<Types xmlns="{CONTENT_TYPES_NS}">
        <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
        <Default Extension="xml" ContentType="application/xml"/>
        <Override PartName="/word/media/a.svg" ContentType="image/svg+xml"/>
        </Types>"#
            ),
        ),
        (
            ROOT,
            format!(
                r#"<Relationships xmlns="{PKG_REL_NS}"><Relationship Id="r1" Type="{REL_NS}/officeDocument" Target="word/document.xml"/></Relationships>"#
            ),
        ),
        (
            RELS,
            format!(
                r#"<Relationships xmlns="{PKG_REL_NS}">
        <Relationship Id="r1" Type="{REL_NS}/styles" Target="styles.xml"/>
        <Relationship Id="r2" Type="{REL_NS}/header" Target="header.xml"/>
        <Relationship Id="r3" Type="{REL_NS}/footer" Target="footer.xml"/>
        <Relationship Id="r4" Type="{REL_NS}/hyperlink" TargetMode="External" Target="https://example.org"/>
        </Relationships>"#
            ),
        ),
        (
            DOC,
            format!(
                r#"<w:document xmlns:w="{WORD_NS}" xmlns:wp="{WP_NS}" xmlns:r="{REL_NS}" xmlns:m="{OMML_NS}">
        <w:body><w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr>
        <w:bookmarkStart w:id="1" w:name="a"/><w:hyperlink r:id="r4"/><w:bookmarkEnd w:id="1"/>
        <wp:docPr id="7"/></w:p><w:sectPr><w:headerReference r:id="r2"/><w:footerReference r:id="r3"/></w:sectPr>
        </w:body></w:document>"#
            ),
        ),
        (
            "word/styles.xml",
            format!(r#"<w:styles xmlns:w="{WORD_NS}"><w:style w:styleId="Normal"/></w:styles>"#),
        ),
        (
            HEADER,
            format!(
                r#"<w:hdr xmlns:w="{WORD_NS}" xmlns:wp="{WP_NS}" xmlns:r="{REL_NS}" xmlns:asvg="{ASVG_NS}"><wp:docPr id="8"/><asvg:svgBlip r:embed="r1"/></w:hdr>"#
            ),
        ),
        (
            "word/_rels/header.xml.rels",
            format!(
                r#"<Relationships xmlns="{PKG_REL_NS}"><Relationship Id="r1" Type="{REL_NS}/image" Target="media/a.svg"/></Relationships>"#
            ),
        ),
        (
            "word/footer.xml",
            format!(r#"<w:ftr xmlns:w="{WORD_NS}"/>"#),
        ),
        (SVG, r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#.into()),
    ] {
        if part == name {
            let altered = xml.replacen(from, to, 1);
            assert_ne!(xml, altered);
            xml = altered;
            changed = true;
        }
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    assert!(changed || part.is_empty());
    zip.finish().unwrap().into_inner()
}

fn rejects(part: &str, from: &str, to: &str, reason: &str) {
    let error = validate_docx(&package(part, from, to)).unwrap_err();
    assert!(
        error.contains(reason),
        "{part}: esperado {reason}, recebido {error}"
    );
}

#[test]
fn ids_are_local_to_the_source_and_external_links_need_no_zip_entry() {
    validate_docx(&package("", "", "")).unwrap();
}

#[test]
fn rejects_malformed_xml_dtd_and_wrong_namespaces() {
    rejects(SVG, "/>", ">", SVG);
    rejects(
        DOC,
        "<w:document",
        "<!DOCTYPE w:document><w:document",
        "DTD",
    );
    for (part, ns) in [
        (DOC, WORD_NS),
        (DOC, OMML_NS),
        (DOC, REL_NS),
        (HEADER, ASVG_NS),
        (DOC, WP_NS),
    ] {
        rejects(part, ns, "urn:wrong", "namespace");
    }
}

#[test]
fn checks_root_and_all_local_edges() {
    rejects(ROOT, "/officeDocument", "/other", "officeDocument");
    rejects(RELS, "/styles", "/other", "styles");
    rejects(RELS, "Id=\"r2\"", "Id=\"r1\"", "Id duplicado");
    rejects(DOC, "r:id=\"r4\"", "r:id=\"missing\"", "órfão");
    rejects(HEADER, "r:embed=\"r1\"", "r:embed=\"r4\"", "órfão");
    rejects(
        "word/_rels/header.xml.rels",
        "media/a.svg",
        "media/missing.svg",
        "alvo ausente",
    );
}

#[test]
fn rejects_unsafe_internal_targets() {
    for target in [
        "../x",
        "/x",
        r"C:\x",
        "a/../../x",
        "%2e%2e/x",
        "https://example.org",
    ] {
        rejects(RELS, "header.xml", target, "inseguro");
    }
}

#[test]
fn checks_defaults_and_overrides() {
    rejects(
        TYPES,
        "Extension=\"rels\"",
        "Extension=\"txt\"",
        "sem ContentType",
    );
    rejects(
        TYPES,
        r#"<Override PartName="/word/media/a.svg" ContentType="image/svg+xml"/>"#,
        "",
        "sem ContentType",
    );
    rejects(TYPES, "media/a.svg", "media/b.svg", "Override sem parte");
}

#[test]
fn pairs_bookmarks_in_order() {
    rejects(
        DOC,
        "<w:bookmarkEnd w:id=\"1\"/>",
        "",
        "bookmark sem fechamento",
    );
    rejects(
        DOC,
        "bookmarkEnd w:id=\"1\"",
        "bookmarkEnd w:id=\"2\"",
        "bookmark fora",
    );
    rejects(
        DOC,
        "<w:hyperlink",
        "<w:bookmarkStart w:id=\"1\"/><w:hyperlink",
        "duplicado",
    );
}

#[test]
fn drawing_ids_are_unique_across_parts() {
    rejects(HEADER, "id=\"8\"", "id=\"07\"", "docPr duplicado");
}

#[test]
fn checks_referenced_styles() {
    rejects(DOC, "Normal", "Missing", "estilo ausente");
    rejects(
        HEADER,
        "<wp:docPr",
        "<w:rStyle w:val=\"Bad\"/><wp:docPr",
        "estilo ausente",
    );
}

#[test]
fn section_references_require_matching_internal_relationships() {
    rejects("word/footer.xml", "w:ftr", "w:hdr", "raiz w:ftr");
    rejects(RELS, "header.xml", "footer.xml", "alvo incompatível");
    rejects(DOC, "r:id=\"r2\"", "", "headerReference sem");
    rejects(DOC, "r:id=\"r3\"", "r:id=\"r9\"", "órfão");
    rejects(
        DOC,
        "r:id=\"r3\"",
        "r:id=\"r2\"",
        "footerReference inválido",
    );
    rejects(
        RELS,
        "Target=\"header.xml\"",
        "TargetMode=\"External\" Target=\"header.xml\"",
        "headerReference inválido",
    );
}

#[test]
fn rejects_unsafe_zip_entries_before_reading_parts() {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("../part.xml", SimpleFileOptions::default())
        .unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(validate_docx(&bytes).unwrap_err().contains("inseguro"));
}
