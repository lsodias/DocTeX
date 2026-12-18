//! Parser descendente recursivo de expressões matemáticas LaTeX para `MathNode`.

use crate::ast::{MathNode, RunStyle};
use crate::lexer::{Token, tokenize};
use crate::symbols::{
    is_upright_math_function, lookup_accent, lookup_nary_operator, lookup_symbol, to_double_struck,
};
use tex2docx_ir::{Diagnostic, DiagnosticSeverity};

/// Resultado do parsing matemático (AST + eventuais avisos de degradação).
pub struct ParsedMath {
    pub root: MathNode,
    pub diagnostics: Vec<Diagnostic>,
}

/// Faz o parsing de uma expressão LaTeX Math para `MathNode`.
pub fn parse_latex_math(input: &str) -> ParsedMath {
    let tokens = tokenize(input);
    let mut parser = Parser {
        tokens,
        pos: 0,
        diagnostics: Vec::new(),
    };
    let root = parser.parse_sequence(StopCondition::Eof);
    ParsedMath {
        root,
        diagnostics: parser.diagnostics,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum StopCondition {
    Eof,
    RBrace,
    RightCommand,
    EndEnv(String),
    CellSeparator,
    NaryIntegrandEnd,
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    diagnostics: Vec<Diagnostic>,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let tok = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(tok)
        } else {
            None
        }
    }

    fn is_stop(&self, stop: &StopCondition) -> bool {
        let Some(tok) = self.peek() else {
            return true;
        };
        match stop {
            StopCondition::Eof => false,
            StopCondition::RBrace => matches!(tok, Token::RBrace),
            StopCondition::RightCommand => matches!(tok, Token::Command(c) if c == "right"),
            StopCondition::EndEnv(env) => self.is_end_env(env),
            StopCondition::CellSeparator => {
                matches!(tok, Token::Ampersand)
                    || matches!(tok, Token::Command(c) if c == "\\")
                    || self.is_any_end_env()
            }
            StopCondition::NaryIntegrandEnd => {
                matches!(tok, Token::RBrace | Token::Ampersand)
                    || matches!(tok, Token::Command(c) if c == "right" || c == "\\" || c == "end")
                    || is_relation_token(tok)
            }
        }
    }

    fn is_end_env(&self, expected: &str) -> bool {
        if !matches!(self.peek(), Some(Token::Command(c)) if c == "end") {
            return false;
        }
        self.peek_braced_ident(self.pos + 1).as_deref() == Some(expected)
    }

    fn is_any_end_env(&self) -> bool {
        matches!(self.peek(), Some(Token::Command(c)) if c == "end")
    }

    fn peek_braced_ident(&self, mut idx: usize) -> Option<String> {
        if !matches!(self.tokens.get(idx), Some(Token::LBrace)) {
            return None;
        }
        idx += 1;
        let mut s = String::new();
        while let Some(tok) = self.tokens.get(idx) {
            match tok {
                Token::RBrace => return Some(s),
                Token::Char(c) => s.push(*c),
                _ => return None,
            }
            idx += 1;
        }
        None
    }

    fn consume_braced_ident(&mut self) -> Option<String> {
        if !matches!(self.peek(), Some(Token::LBrace)) {
            return None;
        }
        self.next(); // `{`
        let mut s = String::new();
        while let Some(tok) = self.next() {
            match tok {
                Token::RBrace => return Some(s),
                Token::Char(c) => s.push(c),
                Token::Command(c) => s.push_str(&c),
                _ => {}
            }
        }
        Some(s)
    }

    fn parse_sequence(&mut self, stop: StopCondition) -> MathNode {
        let mut nodes = Vec::new();
        let mut over_split: Option<Vec<MathNode>> = None;

        while !self.is_stop(&stop) {
            // Suporte à primitiva TeX infixa `\over` (ex.: `{a + b \over c}`)
            if matches!(self.peek(), Some(Token::Command(c)) if c == "over") {
                self.next();
                over_split = Some(std::mem::take(&mut nodes));
                continue;
            }

            if let Some(node) = self.parse_scripted_atom() {
                nodes.push(node);
            }
        }

        if let Some(num_nodes) = over_split {
            return MathNode::Frac {
                num: Box::new(MathNode::from_vec(num_nodes)),
                den: Box::new(MathNode::from_vec(nodes)),
                barless: false,
            };
        }

        MathNode::from_vec(nodes)
    }

    fn parse_scripted_atom(&mut self) -> Option<MathNode> {
        let mut base = self.parse_atom()?;

        // Caso especial: operador n-ário (`\int`, `\sum`, `\prod`, ...) captura limites + integrando
        if let MathNode::Nary {
            operator,
            mut sub,
            mut sup,
            ..
        } = base
        {
            self.consume_scripts(&mut sub, &mut sup);
            let integrand = self.parse_sequence(StopCondition::NaryIntegrandEnd);
            return Some(MathNode::Nary {
                operator,
                sub,
                sup,
                integrand: Box::new(integrand),
            });
        }

        // Caso especial: `\underbrace`/`\overbrace` captura `_` ou `^` como rótulo nativo do groupChr
        if let MathNode::GroupChr {
            chr,
            top,
            base: inner,
            mut label,
        } = base
        {
            let mut sub = None;
            let mut sup = None;
            self.consume_scripts(&mut sub, &mut sup);
            if top && sup.is_some() {
                label = sup;
            } else if !top && sub.is_some() {
                label = sub;
            }
            return Some(MathNode::GroupChr {
                chr,
                top,
                base: inner,
                label,
            });
        }

        let mut sub: Option<Box<MathNode>> = None;
        let mut sup: Option<Box<MathNode>> = None;
        self.consume_scripts(&mut sub, &mut sup);

        base = match (sub, sup) {
            (None, None) => base,
            (Some(s), None) => MathNode::Sub {
                base: Box::new(base),
                sub: s,
            },
            (None, Some(p)) => MathNode::Sup {
                base: Box::new(base),
                sup: p,
            },
            (Some(s), Some(p)) => MathNode::SubSup {
                base: Box::new(base),
                sub: s,
                sup: p,
            },
        };

        Some(base)
    }

    fn consume_scripts(
        &mut self,
        sub: &mut Option<Box<MathNode>>,
        sup: &mut Option<Box<MathNode>>,
    ) {
        loop {
            match self.peek() {
                Some(Token::Underscore) => {
                    self.next();
                    if let Some(arg) = self.parse_required_arg() {
                        *sub = Some(Box::new(arg));
                    }
                }
                Some(Token::Caret) => {
                    self.next();
                    if let Some(arg) = self.parse_required_arg() {
                        *sup = Some(Box::new(arg));
                    }
                }
                Some(Token::Prime) => {
                    let mut primes = String::new();
                    while matches!(self.peek(), Some(Token::Prime)) {
                        self.next();
                        primes.push('′');
                    }
                    *sup = Some(Box::new(MathNode::plain(primes)));
                }
                Some(Token::Command(c)) if c == "limits" || c == "nolimits" => {
                    self.next();
                }
                _ => break,
            }
        }
    }

    fn parse_required_arg(&mut self) -> Option<MathNode> {
        match self.peek() {
            Some(Token::LBrace) => {
                self.next();
                let node = self.parse_sequence(StopCondition::RBrace);
                if matches!(self.peek(), Some(Token::RBrace)) {
                    self.next();
                }
                Some(node)
            }
            _ => self.parse_atom(),
        }
    }

    fn parse_optional_bracket_arg(&mut self) -> Option<MathNode> {
        if !matches!(self.peek(), Some(Token::LBracket)) {
            return None;
        }
        self.next(); // `[`
        let mut nodes = Vec::new();
        while let Some(tok) = self.peek() {
            if matches!(tok, Token::RBracket) {
                self.next();
                break;
            }
            if let Some(n) = self.parse_scripted_atom() {
                nodes.push(n);
            } else {
                break;
            }
        }
        Some(MathNode::from_vec(nodes))
    }

    fn parse_atom(&mut self) -> Option<MathNode> {
        let tok = self.next()?;
        match tok {
            Token::LBrace => {
                let node = self.parse_sequence(StopCondition::RBrace);
                if matches!(self.peek(), Some(Token::RBrace)) {
                    self.next();
                }
                Some(node)
            }
            Token::TextGroup(s) => Some(MathNode::plain(s)),
            Token::RBrace => Some(MathNode::empty()),
            Token::LBracket => Some(MathNode::Run {
                text: "[".to_string(),
                style: RunStyle::MathItalic,
            }),
            Token::RBracket => Some(MathNode::Run {
                text: "]".to_string(),
                style: RunStyle::MathItalic,
            }),
            Token::Ampersand => Some(MathNode::empty()),
            Token::Caret | Token::Underscore => Some(MathNode::empty()),
            Token::Prime => Some(MathNode::Run {
                text: "′".to_string(),
                style: RunStyle::MathItalic,
            }),
            Token::Char(c) => {
                // Converte hífen ASCII `-` para sinal de menos matemático Unicode `−` (U+2212)
                // e usa RunStyle::MathItalic (sem `<m:nor/>`) para o motor OMML aplicar espaçamento
                // automático em operadores (`=`, `+`, `−`, `<`, `>`) e dígitos.
                let ch = if c == '-' { '−' } else { c };
                Some(MathNode::Run {
                    text: ch.to_string(),
                    style: RunStyle::MathItalic,
                })
            }
            Token::Command(cmd) => self.parse_command(&cmd),
        }
    }

    fn parse_command(&mut self, cmd: &str) -> Option<MathNode> {
        // Ignora comandos puramente de dimensionamento/layout sem semântica em OMML
        if matches!(
            cmd,
            "displaystyle"
                | "textstyle"
                | "scriptstyle"
                | "scriptscriptstyle"
                | "big"
                | "Big"
                | "bigg"
                | "Bigg"
                | "bigl"
                | "bigr"
                | "Bigl"
                | "Bigr"
                | "biggl"
                | "biggr"
                | "Biggl"
                | "Biggr"
                | "nonumber"
                | "notag"
        ) {
            return Some(MathNode::empty());
        }

        // Frações e binômios
        if matches!(cmd, "frac" | "dfrac" | "tfrac" | "cfrac") {
            let num = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            let den = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::Frac {
                num: Box::new(num),
                den: Box::new(den),
                barless: false,
            });
        }
        if matches!(cmd, "binom" | "dbinom" | "tbinom") {
            let num = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            let den = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::Delimited {
                open: "(".to_string(),
                close: ")".to_string(),
                body: Box::new(MathNode::Frac {
                    num: Box::new(num),
                    den: Box::new(den),
                    barless: true,
                }),
            });
        }

        // Raiz quadrada / enésima
        if cmd == "sqrt" {
            let degree = self.parse_optional_bracket_arg().map(Box::new);
            let base = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::Rad {
                degree,
                base: Box::new(base),
            });
        }

        // Operadores n-ários (`\int`, `\sum`, `\prod`, ...)
        if let Some(op) = lookup_nary_operator(cmd) {
            return Some(MathNode::Nary {
                operator: op,
                sub: None,
                sup: None,
                integrand: Box::new(MathNode::empty()),
            });
        }

        // Delimitadores `\left ... \right`
        if cmd == "left" {
            let open = self.parse_delimiter_token();
            let body = self.parse_sequence(StopCondition::RightCommand);
            let close = if matches!(self.peek(), Some(Token::Command(c)) if c == "right") {
                self.next();
                self.parse_delimiter_token()
            } else {
                String::new()
            };
            return Some(MathNode::Delimited {
                open,
                close,
                body: Box::new(body),
            });
        }

        // Acentos (`\hat`, `\bar`, `\vec`, `\tilde`, `\dot`, `\ddot`, `\overline`)
        if let Some(accent_char) = lookup_accent(cmd) {
            let base = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::Accent {
                accent_char,
                base: Box::new(base),
            });
        }

        // Chaves agrupadoras (`\underbrace`, `\overbrace`), barras (`\underline`), limites (`\overset`, `\underset`, `\stackrel`) e `\cancel`
        if cmd == "underbrace" {
            let base = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::GroupChr {
                chr: '⏟',
                top: false,
                base: Box::new(base),
                label: None,
            });
        }
        if cmd == "overbrace" {
            let base = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::GroupChr {
                chr: '⏞',
                top: true,
                base: Box::new(base),
                label: None,
            });
        }
        if cmd == "underline" {
            let base = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::Bar {
                top: false,
                base: Box::new(base),
            });
        }
        if cmd == "overset" || cmd == "stackrel" {
            let top_arg = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            let base = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::LimUpp {
                base: Box::new(base),
                lim: Box::new(top_arg),
            });
        }
        if cmd == "underset" {
            let bot_arg = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            let base = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::LimLow {
                base: Box::new(base),
                lim: Box::new(bot_arg),
            });
        }
        if cmd == "cancel" {
            let base = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::Cancel {
                base: Box::new(base),
            });
        }
        if cmd == "pmod" {
            let arg = self.parse_required_arg().unwrap_or_else(MathNode::empty);
            return Some(MathNode::Sequence(vec![
                MathNode::Run {
                    text: "\u{2001}".to_string(),
                    style: RunStyle::MathItalic,
                },
                MathNode::Delimited {
                    open: "(".to_string(),
                    close: ")".to_string(),
                    body: Box::new(MathNode::Sequence(vec![MathNode::plain("mod "), arg])),
                },
            ]));
        }

        // Operadores matemáticos customizados (`\operatorname{...}` e `\operatorname*{...}`)
        if cmd == "operatorname" || cmd == "operatorname*" {
            let text = normalize_operator_text(&self.parse_raw_text_arg());
            let mut node = MathNode::Run {
                text,
                style: RunStyle::Plain,
            };
            if cmd == "operatorname*" {
                let mut sub: Option<Box<MathNode>> = None;
                let mut sup: Option<Box<MathNode>> = None;
                self.consume_scripts(&mut sub, &mut sup);
                if let Some(s) = sub {
                    node = MathNode::LimLow {
                        base: Box::new(node),
                        lim: s,
                    };
                }
                if let Some(p) = sup {
                    node = MathNode::LimUpp {
                        base: Box::new(node),
                        lim: p,
                    };
                }
            }
            return Some(node);
        }

        // Texto e estilos de fonte em modo matemático
        if matches!(cmd, "text" | "textrm" | "mathrm" | "mbox") {
            let text = self.parse_raw_text_arg();
            return Some(MathNode::Run {
                text,
                style: RunStyle::Plain,
            });
        }
        if matches!(cmd, "mathbf" | "boldsymbol" | "bm" | "textbf") {
            let text = self.parse_raw_text_arg();
            return Some(MathNode::Run {
                text,
                style: RunStyle::Bold,
            });
        }
        if cmd == "mathbb" {
            let raw = self.parse_raw_text_arg();
            let mapped: String = raw.chars().map(to_double_struck).collect();
            return Some(MathNode::Run {
                text: mapped,
                style: RunStyle::MathUpright,
            });
        }
        if cmd == "mathcal" || cmd == "mathscr" {
            let text = self.parse_raw_text_arg();
            return Some(MathNode::Run {
                text,
                style: RunStyle::Script,
            });
        }
        if cmd == "mathfrak" {
            let text = self.parse_raw_text_arg();
            return Some(MathNode::Run {
                text,
                style: RunStyle::Fraktur,
            });
        }
        if cmd == "mathsf" {
            let text = self.parse_raw_text_arg();
            return Some(MathNode::Run {
                text,
                style: RunStyle::SansSerif,
            });
        }
        if cmd == "mathtt" {
            let text = self.parse_raw_text_arg();
            return Some(MathNode::Run {
                text,
                style: RunStyle::Monospace,
            });
        }

        // Ambientes (`\begin{pmatrix}`, `\begin{cases}`, `\begin{align}`, ...)
        if cmd == "begin" {
            if let Some(env) = self.consume_braced_ident() {
                return Some(self.parse_environment(&env));
            }
            return Some(MathNode::empty());
        }

        // Funções matemáticas verticais (`\sin`, `\cos`, `\lim`, `\log`, ...)
        if is_upright_math_function(cmd) {
            return Some(MathNode::plain(cmd));
        }

        // Símbolos Unicode (`\alpha`, `\infty`, `\leq`, `\,`, ...)
        if let Some(sym) = lookup_symbol(cmd) {
            return Some(if sym.is_empty() {
                MathNode::empty()
            } else {
                // Gregas maiúsculas (`\Gamma`, `\Delta`, `\Sigma`, ...) são verticais em LaTeX;
                // gregas minúsculas (`\alpha`, `\beta`, `\pi`) e operadores (`\leq`, `\infty`) usam
                // padrão matemático OMML (sem `<m:nor/>`) para preservar itálico e espaçamento.
                let is_upper_greek = sym
                    .chars()
                    .next()
                    .is_some_and(|ch| ('\u{0391}'..='\u{03A9}').contains(&ch));
                let style = if is_upper_greek {
                    RunStyle::MathUpright
                } else {
                    RunStyle::MathItalic
                };
                MathNode::Run {
                    text: sym.to_string(),
                    style,
                }
            });
        }

        // Comando matemático não reconhecido: registra diagnóstico explícito e preserva texto literal
        self.diagnostics.push(Diagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "MATH001".to_string(),
            message: format!(
                "Comando matemático LaTeX não suportado diretamente em OMML: '\\{cmd}'"
            ),
            suggestion: Some(
                "Revise esta equação no Microsoft Word ou adicione o mapeamento no tradutor math-omml."
                    .to_string(),
            ),
            span: None,
        });
        Some(MathNode::plain(format!("\\{cmd}")))
    }

    fn parse_delimiter_token(&mut self) -> String {
        match self.next() {
            Some(Token::Char('.')) => String::new(), // delimitador invisível `\left.`
            Some(Token::Char(c)) => c.to_string(),
            Some(Token::LBracket) => "[".to_string(),
            Some(Token::RBracket) => "]".to_string(),
            Some(Token::Command(c)) => lookup_symbol(&c).unwrap_or(&c).to_string(),
            _ => String::new(),
        }
    }

    fn parse_raw_text_arg(&mut self) -> String {
        match self.next() {
            Some(Token::TextGroup(s)) => s,
            Some(Token::LBrace) => {
                let mut out = String::new();
                let mut depth = 1usize;
                while let Some(tok) = self.next() {
                    match tok {
                        Token::LBrace => depth += 1,
                        Token::RBrace => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        Token::TextGroup(s) => out.push_str(&s),
                        Token::Char(c) => out.push(c),
                        Token::LBracket => out.push('['),
                        Token::RBracket => out.push(']'),
                        Token::Command(c) => {
                            if let Some(sym) = lookup_symbol(&c) {
                                out.push_str(sym);
                            } else {
                                out.push_str(&c);
                            }
                        }
                        Token::Prime => out.push('′'),
                        Token::Ampersand => out.push('&'),
                        Token::Caret => out.push('^'),
                        Token::Underscore => out.push('_'),
                    }
                }
                out
            }
            Some(Token::Char(c)) => c.to_string(),
            Some(Token::Command(c)) => lookup_symbol(&c).unwrap_or(&c).to_string(),
            _ => String::new(),
        }
    }

    fn parse_environment(&mut self, env: &str) -> MathNode {
        let matrix_delims = match env {
            "matrix" | "smallmatrix" => Some((None, None)),
            "pmatrix" => Some((Some("(".to_string()), Some(")".to_string()))),
            "bmatrix" => Some((Some("[".to_string()), Some("]".to_string()))),
            "Bmatrix" => Some((Some("{".to_string()), Some("}".to_string()))),
            "vmatrix" => Some((Some("|".to_string()), Some("|".to_string()))),
            "Vmatrix" => Some((Some("‖".to_string()), Some("‖".to_string()))),
            "cases" => Some((Some("{".to_string()), Some(String::new()))),
            _ => None,
        };

        if let Some((open, close)) = matrix_delims {
            let mut rows = Vec::new();
            let mut current_row = Vec::new();

            while self.pos < self.tokens.len() && !self.is_end_env(env) {
                let cell = self.parse_sequence(StopCondition::CellSeparator);
                current_row.push(cell);

                if matches!(self.peek(), Some(Token::Ampersand)) {
                    self.next();
                } else if matches!(self.peek(), Some(Token::Command(c)) if c == "\\") {
                    self.next();
                    // Ignora espaçamento opcional `\\[4pt]`
                    let _ = self.parse_optional_bracket_arg();
                    rows.push(std::mem::take(&mut current_row));
                } else {
                    break;
                }
            }
            if !current_row.is_empty() {
                rows.push(current_row);
            }
            self.consume_end_env(env);

            return MathNode::Matrix { open, close, rows };
        }

        // Ambientes multilinhas (`align`, `align*`, `aligned`, `gather`, `gather*`, `multline`)
        if matches!(
            env,
            "align"
                | "align*"
                | "aligned"
                | "gather"
                | "gather*"
                | "gathered"
                | "multline"
                | "multline*"
                | "split"
        ) {
            let mut rows = Vec::new();
            let mut row_parts = Vec::new();

            while self.pos < self.tokens.len() && !self.is_end_env(env) {
                let part = self.parse_sequence(StopCondition::CellSeparator);
                row_parts.push(part);

                if matches!(self.peek(), Some(Token::Ampersand)) {
                    self.next();
                } else if matches!(self.peek(), Some(Token::Command(c)) if c == "\\") {
                    self.next();
                    let _ = self.parse_optional_bracket_arg();
                    rows.push(MathNode::from_vec(std::mem::take(&mut row_parts)));
                } else {
                    break;
                }
            }
            if !row_parts.is_empty() {
                rows.push(MathNode::from_vec(row_parts));
            }
            self.consume_end_env(env);

            return MathNode::EqArray { rows };
        }

        // Outro ambiente não mapeado: extrai conteúdo linearmente + aviso
        self.diagnostics.push(Diagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "MATH002".to_string(),
            message: format!("Ambiente matemático '\\begin{{{env}}}' convertido em modo linear."),
            suggestion: None,
            span: None,
        });
        let body = self.parse_sequence(StopCondition::EndEnv(env.to_string()));
        self.consume_end_env(env);
        body
    }

    fn consume_end_env(&mut self, env: &str) {
        if self.is_end_env(env) {
            self.next(); // `\end`
            let _ = self.consume_braced_ident();
        }
    }
}

fn normalize_operator_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.peek().copied() {
                Some(',') => {
                    chars.next();
                    out.push('\u{2009}');
                }
                Some(':' | ';') => {
                    chars.next();
                    out.push('\u{2005}');
                }
                Some(' ') => {
                    chars.next();
                    out.push(' ');
                }
                Some('!') => {
                    chars.next();
                }
                Some('-') => {
                    chars.next();
                    out.push('-');
                }
                _ => out.push(ch),
            }
        } else if ch == '~' {
            out.push('\u{00A0}');
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_relation_token(tok: &Token) -> bool {
    match tok {
        Token::Char('=' | '<' | '>') => true,
        Token::Command(c) => matches!(
            c.as_str(),
            "leq"
                | "le"
                | "geq"
                | "ge"
                | "neq"
                | "ne"
                | "approx"
                | "equiv"
                | "sim"
                | "simeq"
                | "propto"
                | "to"
                | "rightarrow"
                | "Rightarrow"
                | "implies"
                | "iff"
        ),
        _ => false,
    }
}
