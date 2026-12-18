use tex2docx_ir::DiagnosticSeverity;
use tex2docx_math_omml::{latex_to_omml_display, latex_to_omml_inline, wrap_standalone_omml_xml};

fn assert_valid_xml(omml_fragment: &str) {
    let standalone = wrap_standalone_omml_xml(omml_fragment);

    // Garante que nenhuma entidade HTML nomeada proibida pelo Word apareça
    assert!(
        !standalone.contains("&alpha;")
            && !standalone.contains("&beta;")
            && !standalone.contains("&pi;")
            && !standalone.contains("&infty;")
            && !standalone.contains("&InvisibleTimes;"),
        "XML OMML não pode conter entidades HTML nomeadas: {standalone}"
    );

    roxmltree::Document::parse(&standalone).expect("OMML inválido");
}

#[test]
fn translates_minimal_fixture_inline_and_display_equations() {
    // 1. E = mc^2 (operador `=` não pode ter `<m:nor/>`, senão o Word remove o espaçamento matemático)
    let e_mc2 = latex_to_omml_inline("E = mc^2");
    assert!(e_mc2.diagnostics.is_empty());
    assert!(e_mc2.xml.starts_with("<m:oMath>"));
    assert!(e_mc2.xml.contains("<m:sSup>"));
    assert!(!e_mc2.xml.contains("<m:nor/>"));
    assert_valid_xml(&e_mc2.xml);

    // 2. \alpha + \beta = \gamma (gregas minúsculas itálicas e operadores com espaçamento nativo)
    let greek = latex_to_omml_inline(r"\alpha + \beta = \gamma");
    assert!(greek.diagnostics.is_empty());
    assert!(greek.xml.contains('α'));
    assert!(greek.xml.contains('β'));
    assert!(greek.xml.contains('γ'));
    assert!(!greek.xml.contains("<m:nor/>"));
    assert_valid_xml(&greek.xml);

    // 3. Integral gaussiana em display math (menos matemático Unicode `−` U+2212)
    let gauss = latex_to_omml_display(r"\int_{-\infty}^{+\infty} e^{-x^2}\,dx = \sqrt{\pi}.");
    assert!(gauss.diagnostics.is_empty());
    assert!(gauss.xml.starts_with("<m:oMathPara><m:oMath>"));
    assert!(
        gauss
            .xml
            .contains(r#"<m:nary><m:naryPr><m:chr m:val="∫"/>"#)
    );
    assert!(gauss.xml.contains('∞'));
    assert!(gauss.xml.contains('−'));
    assert!(gauss.xml.contains("<m:rad>"));
    assert!(gauss.xml.contains('π'));
    assert_valid_xml(&gauss.xml);
}

#[test]
fn translates_fractions_over_radicals_and_binomials() {
    let frac = latex_to_omml_inline(r"\frac{a + b}{c^2 + 1}");
    assert!(frac.diagnostics.is_empty());
    assert!(frac.xml.contains("<m:f><m:num>"));
    assert!(frac.xml.contains("</m:num><m:den>"));
    assert_valid_xml(&frac.xml);

    // Primitiva TeX infixa `\over` (onde Pandoc falha historicamente!)
    let over = latex_to_omml_inline(r"{x + 1 \over y - 2}");
    assert!(over.diagnostics.is_empty());
    assert!(over.xml.contains("<m:f><m:num>"));
    assert_valid_xml(&over.xml);

    // Raiz enésima com grau
    let nth_root = latex_to_omml_inline(r"\sqrt[3]{x^2 + 1}");
    assert!(nth_root.diagnostics.is_empty());
    assert!(nth_root.xml.contains("<m:rad><m:deg>"));
    assert!(!nth_root.xml.contains("degHide"));
    assert_valid_xml(&nth_root.xml);

    // Binômio (fração sem barra + parênteses)
    let binom = latex_to_omml_inline(r"\binom{n}{k}");
    assert!(binom.diagnostics.is_empty());
    assert!(binom.xml.contains(r#"<m:type m:val="noBar"/>"#));
    assert_valid_xml(&binom.xml);
}

#[test]
fn translates_summation_delimiters_accents_and_font_styles() {
    let sum = latex_to_omml_display(
        r"\sum_{i=1}^{n} \left( \frac{\hat{x}_i - \bar{x}}{\sigma} \right)^2 \in \mathbb{R}",
    );
    assert!(sum.diagnostics.is_empty());
    assert!(sum.xml.contains(r#"<m:chr m:val="∑"/>"#));
    assert!(sum.xml.contains(r#"<m:limLoc m:val="undOvr"/>"#));
    assert!(sum.xml.contains("<m:d><m:dPr>"));
    assert!(sum.xml.contains("<m:acc><m:accPr>"));
    assert!(sum.xml.contains('∈'));
    assert!(sum.xml.contains('ℝ'));
    assert_valid_xml(&sum.xml);

    // Texto upright + XML escaping seguro (<, >, &)
    let txt = latex_to_omml_inline(r"x < y \text{ para } a > 0");
    assert!(txt.diagnostics.is_empty());
    assert!(txt.xml.contains("&lt;"));
    assert!(txt.xml.contains("&gt;"));
    assert!(txt.xml.contains("para"));
    assert_valid_xml(&txt.xml);
}

#[test]
fn translates_matrices_cases_and_multiline_align() {
    let mat = latex_to_omml_display(r"A = \begin{pmatrix} a & b \\ c & d \end{pmatrix}");
    assert!(mat.diagnostics.is_empty());
    assert!(mat.xml.contains("<m:m><m:mPr>"));
    assert!(mat.xml.contains(r#"<m:count m:val="2"/>"#));
    assert!(mat.xml.contains(r#"<m:begChr m:val="("/>"#));
    assert!(mat.xml.contains(r#"<m:endChr m:val=")"/>"#));
    assert_valid_xml(&mat.xml);

    let cases = latex_to_omml_display(
        r"|x| = \begin{cases} x & \text{se } x \geq 0 \\ -x & \text{se } x < 0 \end{cases}",
    );
    assert!(cases.diagnostics.is_empty());
    assert!(cases.xml.contains(r#"<m:begChr m:val="{"/>"#));
    assert!(cases.xml.contains('≥'));
    assert_valid_xml(&cases.xml);

    let align = latex_to_omml_display(r"\begin{align} f(x) &= x^2 \\ f'(x) &= 2x \end{align}");
    assert!(align.diagnostics.is_empty());
    assert!(align.xml.contains("<m:eqArr>"));
    assert!(align.xml.contains('′'));
    assert_valid_xml(&align.xml);
}

#[test]
fn emits_explicit_diagnostic_on_unknown_math_command_without_breaking_xml() {
    let out = latex_to_omml_inline(r"\myCustomOperator{x} + 1");
    assert_eq!(out.diagnostics.len(), 1);
    assert_eq!(out.diagnostics[0].code, "MATH001");
    assert_eq!(out.diagnostics[0].severity, DiagnosticSeverity::Warning);
    assert!(out.xml.contains(r"\myCustomOperator"));
    assert_valid_xml(&out.xml);
}

#[test]
fn translates_underbrace_overbrace_overset_underline_cancel_and_pmod() {
    let expr = latex_to_omml_display(
        r"S_n \overset{\text{def}}{=} \underbrace{x_1 + \dots + x_n}_{n} + \overbrace{a + b}^{k} + \cancel{\delta} + \underline{M} \pmod{p}",
    );
    assert!(
        expr.diagnostics.is_empty(),
        "não deveria haver avisos: {:?}",
        expr.diagnostics
    );
    assert!(expr.xml.contains("<m:limUpp>"));
    assert!(expr.xml.contains("<m:limLow>"));
    assert!(expr.xml.contains("<m:groupChr>"));
    assert!(expr.xml.contains('⏟'));
    assert!(expr.xml.contains('⏞'));
    assert!(expr.xml.contains("<m:bar>"));
    assert!(expr.xml.contains(r#"<m:strikeBLTR m:val="1"/>"#));
    assert_valid_xml(&expr.xml);

    // Garante preservação exata de espaços dentro de \text{...}
    let spaced = latex_to_omml_inline(
        r"\underbrace{x_1 + x_n}_{n\text{ termos}} + \overbrace{a+b}^{\text{parte fixa}}",
    );
    assert!(spaced.xml.contains(" termos"));
    assert!(spaced.xml.contains("parte fixa"));
    assert_valid_xml(&spaced.xml);
}

#[test]
fn translates_operatorname_and_starred_operator_with_stacked_limits() {
    let op = latex_to_omml_inline(r"\operatorname{tr}(A) + \operatorname{arg\,min} f(x)");
    assert!(
        op.diagnostics.is_empty(),
        "não deveria haver avisos: {:?}",
        op.diagnostics
    );
    assert!(op.xml.contains("tr"));
    assert!(op.xml.contains("arg\u{2009}min"));
    assert!(!op.xml.contains(r"\,"));
    assert_valid_xml(&op.xml);

    let starred =
        latex_to_omml_display(r"\hat{x} = \operatorname*{arg\,max}_{x \in \mathcal{X}} f(x)");
    assert!(
        starred.diagnostics.is_empty(),
        "não deveria haver avisos em operatorname*: {:?}",
        starred.diagnostics
    );
    assert!(starred.xml.contains("<m:limLow>"));
    assert!(starred.xml.contains("arg\u{2009}max"));
    assert!(starred.xml.contains('∈'));
    assert_valid_xml(&starred.xml);
}
