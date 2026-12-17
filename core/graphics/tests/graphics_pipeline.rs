use std::fs;
use std::path::PathBuf;
use tex2docx_graphics::{
    GraphicsConfig, externalize_programmatic_graphics, extract_programmatic_graphics,
    inspect_raster_dimensions_pt,
};

fn fixture_tikz_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/02-graphics-tikz/main.tex")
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
        assert!(png_w_pt > asset.width_pt); // escala 2.5x -> PNG tem mais pixels que 1x
        assert!(png_h_pt > asset.height_pt);
    }

    let _ = fs::remove_dir_all(&out_dir);
}
