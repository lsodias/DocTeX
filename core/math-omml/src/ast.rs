//! AST intermediária de expressões matemáticas antes da emissão XML OMML.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStyle {
    /// Padrão matemático OMML (sem `<m:rPr>`): letras latinas/gregas minúsculas em itálico,
    /// dígitos e operadores (`=`, `+`, `−`, `≤`) verticais com espaçamento matemático nativo do Word.
    MathItalic,
    /// Símbolo matemático vertical sem `<m:nor/>` (`<m:sty m:val="p"/>`): gregas maiúsculas (`Γ`, `Δ`, `Σ`) e `\mathbb`.
    MathUpright,
    /// Texto normal vertical (`<m:nor/>` + `<m:sty m:val="p"/>`): funções `\sin`, `\cos` e `\text{...}`.
    Plain,
    /// Negrito matemático (`m:sty val="b"`): `\mathbf`, `\boldsymbol`.
    Bold,
    /// Script / caligráfico (`m:scr val="script"`): `\mathcal`.
    Script,
    /// Fraktur (`m:scr val="fraktur"`): `\mathfrak`.
    Fraktur,
    /// Sans-serif (`m:scr val="sans-serif"`): `\mathsf`.
    SansSerif,
    /// Monospace (`m:scr val="monospace"`): `\mathtt`.
    Monospace,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MathNode {
    Sequence(Vec<MathNode>),
    Run {
        text: String,
        style: RunStyle,
    },
    Sup {
        base: Box<MathNode>,
        sup: Box<MathNode>,
    },
    Sub {
        base: Box<MathNode>,
        sub: Box<MathNode>,
    },
    SubSup {
        base: Box<MathNode>,
        sub: Box<MathNode>,
        sup: Box<MathNode>,
    },
    Frac {
        num: Box<MathNode>,
        den: Box<MathNode>,
        barless: bool,
    },
    Rad {
        degree: Option<Box<MathNode>>,
        base: Box<MathNode>,
    },
    Nary {
        operator: char,
        sub: Option<Box<MathNode>>,
        sup: Option<Box<MathNode>>,
        integrand: Box<MathNode>,
    },
    Delimited {
        open: String,
        close: String,
        body: Box<MathNode>,
    },
    Accent {
        accent_char: char,
        base: Box<MathNode>,
    },
    GroupChr {
        chr: char,
        top: bool,
        base: Box<MathNode>,
        label: Option<Box<MathNode>>,
    },
    Bar {
        top: bool,
        base: Box<MathNode>,
    },
    LimUpp {
        base: Box<MathNode>,
        lim: Box<MathNode>,
    },
    LimLow {
        base: Box<MathNode>,
        lim: Box<MathNode>,
    },
    Cancel {
        base: Box<MathNode>,
    },
    Matrix {
        open: Option<String>,
        close: Option<String>,
        rows: Vec<Vec<MathNode>>,
    },
    EqArray {
        rows: Vec<MathNode>,
    },
}

impl MathNode {
    pub fn empty() -> Self {
        Self::Sequence(Vec::new())
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self::Run {
            text: text.into(),
            style: RunStyle::Plain,
        }
    }

    pub fn from_vec(mut nodes: Vec<MathNode>) -> Self {
        match nodes.len() {
            0 => Self::empty(),
            1 => nodes.pop().unwrap(),
            _ => Self::Sequence(nodes),
        }
    }
}
