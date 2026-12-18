use std::fs;
use std::path::PathBuf;
use tex2docx_graphics::{
    GraphicsConfig, externalize_graphics_in_dir, externalize_programmatic_graphics,
    extract_graphics_paths, extract_includegraphics_refs, extract_programmatic_graphics,
    inspect_raster_dimensions_pt,
};

fn fixture_tikz_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/02-graphics-tikz/main.tex")
}

fn fixture_pgfplots_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/elements/m06_pgfplots_and_pdf_vector/main.tex")
}

fn sample_pdf_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/01-minimal/main.pdf")
}

#[test]
fn extracts_two_tikz_blocks_and_inherits_tikz_libraries() {
    let src = fs::read_to_string(fixture_tikz_path()).unwrap();
    let res = extract_programmatic_graphics(&src);

    assert_eq!(res.graphics.len(), 2);
    assert_eq!(res.graphics[0].environment, "tikzpicture");
    assert_eq!(res.graphics[1].environment, "tikzpicture");
    assert!(
        res.graphic_preamble
            .contains("\\usetikzlibrary{arrows.meta,positioning,shapes.geometric}")
    );
    assert!(res.templated_tex.contains("%%TEX2DOCX_GRAPHIC_gfx_001%%"));
    assert!(res.templated_tex.contains("%%TEX2DOCX_GRAPHIC_gfx_002%%"));
}

#[test]
fn extracts_multiline_pgfplotsset_graphicspath_and_vector_includegraphics() {
    let tex = r#"
\documentclass[12pt,a4paper]{article}
\usepackage{xcolor}
\usepackage{pgfplots}
\usepgfplotslibrary{groupplots,fillbetween}
\definecolor{brandblue}{HTML}{1F4E79}
\pgfplotsset{
  compat=1.18,
  every axis/.append style={
    grid=major,
    tick style={color=brandblue},
  },
}
\graphicspath{{figs/}{assets/vectors/}}
\begin{document}
% \includegraphics{commented.pdf}
\begin{verbatim}
\includegraphics{verbatim_ignored.eps}
\end{verbatim}
\begin{tikzpicture}
\begin{axis}[width=0.8\textwidth]
\addplot coordinates {(0,0) (1,2)};
\end{axis}
\end{tikzpicture}
\includegraphics[width=0.75\textwidth]{chart_a.pdf}
\includegraphics[scale=0.9]{diagram_b}
\end{document}
"#;

    let res = extract_programmatic_graphics(tex);
    assert_eq!(res.doc_font_size_opt.as_deref(), Some("12pt"));
    assert_eq!(res.graphics.len(), 1);
    assert!(res.graphics[0].uses_pgfplots);
    assert!(res.graphic_preamble.contains("\\usepackage{pgfplots}"));
    assert!(
        res.graphic_preamble
            .contains("\\usepgfplotslibrary{groupplots,fillbetween}")
    );
    assert!(res.graphic_preamble.contains("compat=1.18"));
    assert!(
        res.graphic_preamble
            .contains("tick style={color=brandblue}")
    );
    assert_eq!(res.graphics_paths, vec!["figs/", "assets/vectors/"]);
    assert_eq!(
        extract_graphics_paths(tex),
        vec!["figs/", "assets/vectors/"]
    );

    let refs = extract_includegraphics_refs(tex);
    assert_eq!(refs.len(), 2);
    assert_eq!(refs[0].raw_path, "chart_a.pdf");
    assert_eq!(refs[0].options.as_deref(), Some("[width=0.75\\textwidth]"));
    assert_eq!(refs[1].raw_path, "diagram_b");
    assert_eq!(refs[1].options.as_deref(), Some("[scale=0.9]"));
}

#[test]
fn compiles_two_tikz_diagrams_in_parallel_to_valid_svg_and_2x_png() {
    let src = fs::read_to_string(fixture_tikz_path()).unwrap();
    let out_dir = std::env::temp_dir().join(format!("tex2docx-gfx-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out_dir);

    let ext = externalize_programmatic_graphics(&src, &out_dir, &GraphicsConfig::default())
        .expect("compilação TikZ -> SVG + PNG deve funcionar");

    assert!(
        ext.diagnostics.is_empty(),
        "diagnósticos inesperados: {:?}",
        ext.diagnostics
    );
    assert_eq!(ext.assets_by_png_path.len(), 2);

    for asset in ext.assets_by_png_path.values() {
        let svg_bytes = fs::read(&asset.svg_path).expect("SVG deve existir");
        let svg_text = String::from_utf8(svg_bytes).expect("SVG deve ser UTF-8");
        assert!(svg_text.contains("<svg"));
        assert!(svg_text.contains("<path"));

        let png_bytes = fs::read(&asset.fallback_png_path).expect("PNG fallback deve existir");
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(asset.width_pt > 40.0);
        assert!(asset.height_pt > 20.0);

        let (png_w_pt, png_h_pt) =
            inspect_raster_dimensions_pt(&png_bytes).expect("PNG deve ter dimensões IHDR válidas");
        assert!(png_w_pt > asset.width_pt);
        assert!(png_h_pt > asset.height_pt);
    }

    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn compiles_pgfplots_with_multiline_settings_to_svg_and_png() {
    let src = fs::read_to_string(fixture_pgfplots_path()).unwrap();
    let out_dir =
        std::env::temp_dir().join(format!("tex2docx-pgfplots-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out_dir);

    let cfg = GraphicsConfig {
        text_width_pt: Some(430.0),
        ..GraphicsConfig::default()
    };
    let ext = externalize_programmatic_graphics(&src, &out_dir, &cfg)
        .expect("compilação pgfplots -> SVG + PNG deve funcionar");

    assert!(
        ext.diagnostics.is_empty(),
        "diagnósticos inesperados ao compilar pgfplots: {:?}",
        ext.diagnostics
    );
    assert_eq!(ext.assets_by_png_path.len(), 1);
    let asset = ext.assets_by_png_path.values().next().unwrap();
    let svg_text = fs::read_to_string(&asset.svg_path).expect("SVG do pgfplots deve existir");
    assert!(svg_text.contains("<svg"));
    assert!(svg_text.contains("<path"));
    assert!(
        asset.width_pt > 200.0,
        "largura do gráfico pgfplots deve respeitar text_width_pt (obtido: {} pt)",
        asset.width_pt
    );
    let png_bytes = fs::read(&asset.fallback_png_path).expect("PNG do pgfplots deve existir");
    assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn converts_external_pdf_figure_via_graphicspath_to_svg_and_png() {
    let tmp_dir =
        std::env::temp_dir().join(format!("tex2docx-pdf-vec-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    let figs_dir = tmp_dir.join("figs");
    let out_dir = tmp_dir.join("assets");
    fs::create_dir_all(&figs_dir).unwrap();
    fs::copy(sample_pdf_path(), figs_dir.join("sample_chart.pdf")).unwrap();

    let tex = r#"
\documentclass[11pt,a4paper]{article}
\usepackage{graphicx}
\graphicspath{{figs/}}
\begin{document}
\begin{figure}[ht]
\centering
\includegraphics[width=0.75\textwidth]{sample_chart}
\caption{Figura vetorial PDF.}
\end{figure}
\end{document}
"#;

    let ext = externalize_graphics_in_dir(tex, &tmp_dir, &out_dir, &GraphicsConfig::default())
        .expect("conversão de figura externa PDF deve funcionar");

    assert!(
        ext.diagnostics.is_empty(),
        "diagnósticos inesperados na conversão PDF -> SVG+PNG: {:?}",
        ext.diagnostics
    );
    assert_eq!(ext.assets_by_png_path.len(), 1);
    assert!(
        ext.rewritten_tex
            .contains("\\includegraphics[width=0.75\\textwidth]{"),
        "opções originais [width=0.75\\textwidth] devem ser preservadas na reescrita"
    );

    let asset = ext.assets_by_png_path.values().next().unwrap();
    assert_eq!(asset.environment, "pdf");
    let svg_text = fs::read_to_string(&asset.svg_path).expect("SVG convertido do PDF deve existir");
    assert!(svg_text.contains("<svg"));
    let png_bytes = fs::read(&asset.fallback_png_path).expect("PNG fallback do PDF deve existir");
    assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    let _ = fs::remove_dir_all(&tmp_dir);
}
