//! Expansor seguro de macros LaTeX personalizadas (`\newcommand`, `\renewcommand`,
//! `\providecommand` e `\DeclareMathOperator` / `\DeclareMathOperator*`).
//!
//! Atua sobre o código-fonte expandido antes do envio ao [`crate::TexFrontend`] e à
//! externalização gráfica, preservando comentários, ambientes verbatim (`verbatim`,
//! `lstlisting`, `minted`, `\verb`) e limites de profundidade contra recursão infinita.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use tex2docx_ir::{Diagnostic, DiagnosticSeverity, SourceSpan};

/// Limite máximo de expansões aninhadas para proteger contra macros recursivas/cíclicas.
const MAX_EXPANSION_DEPTH: usize = 32;

/// Ambientes cujo conteúdo nunca deve sofrer expansão de macros.
const VERBATIM_ENVS: &[&str] = &[
    "verbatim",
    "verbatim*",
    "lstlisting",
    "minted",
    "Verbatim",
    "BVerbatim",
    "LVerbatim",
];

/// Comandos estruturais do LaTeX que não devem ser sobrescritos pelo expansor de macros.
const RESERVED_STRUCTURAL_COMMANDS: &[&str] = &[
    "documentclass",
    "usepackage",
    "begin",
    "end",
    "input",
    "include",
    "title",
    "subtitle",
    "author",
    "date",
    "maketitle",
    "part",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
    "label",
    "ref",
    "eqref",
    "autoref",
    "cref",
    "Cref",
    "cite",
    "citep",
    "citet",
    "caption",
    "includegraphics",
    "bibliography",
    "bibliographystyle",
    "tableofcontents",
    "listoffigures",
    "listoftables",
    "headrulewidth",
    "footrulewidth",
    "footnote",
    "newcommand",
    "renewcommand",
    "providecommand",
    "DeclareMathOperator",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct MacroDef {
    num_args: usize,
    default_first_arg: Option<String>,
    body: String,
}

/// Resultado da expansão de macros em um documento LaTeX.
#[derive(Debug, Clone)]
pub struct MacroExpansionResult {
    pub content: String,
    pub macros_defined: usize,
    pub macro_expansions: usize,
    pub diagnostics: Vec<Diagnostic>,
}

/// Expande definições e invocações de `\newcommand`, `\renewcommand`, `\providecommand`
/// e `\DeclareMathOperator` / `\DeclareMathOperator*` em ordem sequencial.
pub fn expand_custom_macros(input: &str) -> MacroExpansionResult {
    let mut state = ExpanderState {
        macros: BTreeMap::new(),
        macros_defined: 0,
        macro_expansions: 0,
        diagnostics: Vec::new(),
    };

    let content = state.expand_str(input, 0, 1);

    MacroExpansionResult {
        content,
        macros_defined: state.macros_defined,
        macro_expansions: state.macro_expansions,
        diagnostics: state.diagnostics,
    }
}

struct ExpanderState {
    macros: BTreeMap<String, MacroDef>,
    macros_defined: usize,
    macro_expansions: usize,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DefKind {
    New,
    Renew,
    Provide,
    MathOperator,
}

impl ExpanderState {
    fn expand_str(&mut self, input: &str, depth: usize, start_line: u32) -> String {
        let bytes = input.as_bytes();
        let mut out = String::with_capacity(input.len());
        let mut i = 0usize;
        let mut line = start_line;

        while i < bytes.len() {
            let b = bytes[i];

            // 1. Comentário LaTeX (`%` até fim da linha) — preserva literalmente
            if b == b'%' {
                let start = i;
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                out.push_str(&input[start..i]);
                continue;
            }

            // 2. Sequência de controle começando por `\`
            if b == b'\\' {
                if i + 1 >= bytes.len() {
                    out.push('\\');
                    i += 1;
                    continue;
                }

                // Comando de símbolo único (ex.: `\\`, `\%`, `\{`, `\}`, `\,`)
                if !bytes[i + 1].is_ascii_alphabetic() {
                    let ch = input[i + 1..].chars().next().unwrap();
                    let next_i = i + 1 + ch.len_utf8();
                    out.push_str(&input[i..next_i]);
                    if ch == '\n' {
                        line += 1;
                    }
                    i = next_i;
                    continue;
                }

                let cmd_start = i + 1;
                let mut cmd_end = cmd_start;
                while cmd_end < bytes.len() && bytes[cmd_end].is_ascii_alphabetic() {
                    cmd_end += 1;
                }
                let cmd = &input[cmd_start..cmd_end];

                // 2a. Ambientes verbatim (`\begin{verbatim}`, `lstlisting`, `minted`, ...)
                if cmd == "begin"
                    && let Some((env_name, env_end)) = try_match_verbatim_env(input, i)
                {
                    let slice = &input[i..env_end];
                    let _ = env_name;
                    line += count_newlines(slice);
                    out.push_str(slice);
                    i = env_end;
                    continue;
                }

                // 2b. Comandos verbatim inline (`\verb|...|`, `\verb*|...|`, `\lstinline|...|`)
                if (cmd == "verb" || cmd == "lstinline")
                    && let Some(end_pos) = try_consume_inline_verbatim(input, cmd_end, cmd)
                {
                    let slice = &input[i..end_pos];
                    line += count_newlines(slice);
                    out.push_str(slice);
                    i = end_pos;
                    continue;
                }

                // 2c. Diretivas de definição de macros
                if let Some(kind) = match cmd {
                    "newcommand" => Some(DefKind::New),
                    "renewcommand" => Some(DefKind::Renew),
                    "providecommand" => Some(DefKind::Provide),
                    "DeclareMathOperator" => Some(DefKind::MathOperator),
                    _ => None,
                } && let Some((name, def, end_pos)) =
                    parse_macro_definition(input, cmd_end, kind)
                {
                    if RESERVED_STRUCTURAL_COMMANDS.contains(&name.as_str()) {
                        // Preserva diretiva intacta sem sobrescrever comandos estruturais
                        let slice = &input[i..end_pos];
                        line += count_newlines(slice);
                        out.push_str(slice);
                        i = end_pos;
                        continue;
                    }

                    match kind {
                        DefKind::Provide => {
                            if let Entry::Vacant(entry) = self.macros.entry(name) {
                                entry.insert(def);
                                self.macros_defined += 1;
                            }
                        }
                        DefKind::New | DefKind::Renew | DefKind::MathOperator => {
                            if self.macros.insert(name, def).is_none() {
                                self.macros_defined += 1;
                            }
                        }
                    }

                    // Preserva quebras de linha para manter números de linha consistentes
                    let newlines = count_newlines(&input[i..end_pos]);
                    for _ in 0..newlines {
                        out.push('\n');
                    }
                    line += newlines;
                    i = end_pos;
                    continue;
                }

                // 2d. Invocação de macro registrada
                if let Some(def) = self.macros.get(cmd).cloned() {
                    if depth >= MAX_EXPANSION_DEPTH {
                        self.diagnostics.push(Diagnostic {
                            severity: DiagnosticSeverity::Warning,
                            code: "FE012".to_string(),
                            message: format!(
                                "Limite de profundidade ({MAX_EXPANSION_DEPTH}) excedido ao expandir a macro '\\{cmd}' (possível recursão cíclica)."
                            ),
                            suggestion: Some(
                                "Verifique se a macro referencia a si mesma direta ou indiretamente."
                                    .to_string(),
                            ),
                            span: Some(SourceSpan {
                                file: None,
                                line: Some(line),
                                column: None,
                            }),
                        });
                        out.push_str(&input[i..cmd_end]);
                        i = cmd_end;
                        continue;
                    }

                    match parse_invocation_args(input, cmd_end, &def) {
                        Ok((args, after_args)) => {
                            self.macro_expansions += 1;
                            let substituted = substitute_params(&def.body, &args);
                            let expanded = self.expand_str(&substituted, depth + 1, line);
                            out.push_str(&expanded);

                            // Evita fusão acidental de comando alfabético com letra seguinte (ex.: `\varepsilon` + `x`)
                            if ends_with_alpha_command(&expanded)
                                && after_args < bytes.len()
                                && bytes[after_args].is_ascii_alphabetic()
                            {
                                out.push(' ');
                            }

                            line += count_newlines(&input[i..after_args]);
                            i = after_args;
                            continue;
                        }
                        Err(()) => {
                            self.diagnostics.push(Diagnostic {
                                severity: DiagnosticSeverity::Warning,
                                code: "FE013".to_string(),
                                message: format!(
                                    "Argumentos insuficientes ao invocar a macro '\\{cmd}' (esperados {} argumento(s)).",
                                    def.num_args
                                ),
                                suggestion: Some(
                                    "Verifique se todos os argumentos obrigatórios entre chaves foram fornecidos."
                                        .to_string(),
                                ),
                                span: Some(SourceSpan {
                                    file: None,
                                    line: Some(line),
                                    column: None,
                                }),
                            });
                            out.push_str(&input[i..cmd_end]);
                            i = cmd_end;
                            continue;
                        }
                    }
                }

                // Outro comando LaTeX não registrado — copia literalmente
                out.push_str(&input[i..cmd_end]);
                i = cmd_end;
                continue;
            }

            // 3. Qualquer outro caractere UTF-8
            let ch = input[i..].chars().next().unwrap();
            if ch == '\n' {
                line += 1;
            }
            out.push(ch);
            i += ch.len_utf8();
        }

        out
    }
}

fn parse_macro_definition(
    input: &str,
    mut pos: usize,
    kind: DefKind,
) -> Option<(String, MacroDef, usize)> {
    let bytes = input.as_bytes();

    // Consome `*` opcional (`\newcommand*`, `\renewcommand*`, `\providecommand*`, `\DeclareMathOperator*`)
    let starred = if pos < bytes.len() && bytes[pos] == b'*' {
        pos += 1;
        true
    } else {
        false
    };

    pos = skip_ws_and_comments(input, pos);

    // Lê nome da macro (`{\foo}` ou `\foo`)
    let (name, next_pos) = parse_macro_name(input, pos)?;
    pos = skip_ws_and_comments(input, next_pos);

    if kind == DefKind::MathOperator {
        let (op_text, end_pos) = parse_braced_group(input, pos)?;
        let body = if starred {
            format!("\\operatorname*{{{op_text}}}")
        } else {
            format!("\\operatorname{{{op_text}}}")
        };
        return Some((
            name,
            MacroDef {
                num_args: 0,
                default_first_arg: None,
                body,
            },
            end_pos,
        ));
    }

    // Opcional `[N]` (número de argumentos, 0..=9)
    let mut num_args = 0usize;
    let mut default_first_arg = None;

    if pos < bytes.len() && bytes[pos] == b'[' {
        let (raw_n, after_n) = parse_bracket_group(input, pos)?;
        let parsed_n: usize = raw_n.trim().parse().ok()?;
        if parsed_n > 9 {
            return None;
        }
        num_args = parsed_n;
        pos = skip_ws_and_comments(input, after_n);

        // Segundo `[default]` opcional (apenas quando `num_args >= 1`)
        if num_args >= 1 && pos < bytes.len() && bytes[pos] == b'[' {
            let (raw_default, after_def) = parse_bracket_group(input, pos)?;
            default_first_arg = Some(raw_default);
            pos = skip_ws_and_comments(input, after_def);
        }
    }

    let (body, end_pos) = parse_braced_group(input, pos)?;

    Some((
        name,
        MacroDef {
            num_args,
            default_first_arg,
            body,
        },
        end_pos,
    ))
}

fn parse_macro_name(input: &str, pos: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    if pos >= bytes.len() {
        return None;
    }

    if bytes[pos] == b'{' {
        let (inner, end_pos) = parse_braced_group(input, pos)?;
        let trimmed = inner.trim();
        let name = trimmed.strip_prefix('\\')?;
        if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Some((name.to_string(), end_pos));
        }
        return None;
    }

    if bytes[pos] == b'\\' {
        let start = pos + 1;
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
            end += 1;
        }
        if end > start {
            return Some((input[start..end].to_string(), end));
        }
    }

    None
}

fn parse_invocation_args(
    input: &str,
    mut pos: usize,
    def: &MacroDef,
) -> Result<(Vec<String>, usize), ()> {
    if def.num_args == 0 {
        return Ok((Vec::new(), pos));
    }

    let mut args = Vec::with_capacity(def.num_args);

    if let Some(ref default_val) = def.default_first_arg {
        let probe = skip_ws_and_comments(input, pos);
        if probe < input.len() && input.as_bytes()[probe] == b'[' {
            if let Some((opt_arg, next_pos)) = parse_bracket_group(input, probe) {
                args.push(opt_arg);
                pos = next_pos;
            } else {
                return Err(());
            }
        } else {
            args.push(default_val.clone());
        }
    }

    while args.len() < def.num_args {
        let (arg, next_pos) = parse_required_macro_arg(input, pos).ok_or(())?;
        args.push(arg);
        pos = next_pos;
    }

    Ok((args, pos))
}

fn parse_required_macro_arg(input: &str, pos: usize) -> Option<(String, usize)> {
    let pos = skip_ws_and_comments(input, pos);
    let bytes = input.as_bytes();
    if pos >= bytes.len() {
        return None;
    }

    if bytes[pos] == b'{' {
        return parse_braced_group(input, pos);
    }

    if bytes[pos] == b'\\' {
        if pos + 1 >= bytes.len() {
            return None;
        }
        if bytes[pos + 1].is_ascii_alphabetic() {
            let mut end = pos + 1;
            while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
                end += 1;
            }
            return Some((input[pos..end].to_string(), end));
        }
        let ch = input[pos + 1..].chars().next()?;
        let end = pos + 1 + ch.len_utf8();
        return Some((input[pos..end].to_string(), end));
    }

    // Não consome fechamento de grupo/colchete como argumento faltante
    if bytes[pos] == b'}' {
        return None;
    }

    let ch = input[pos..].chars().next()?;
    let end = pos + ch.len_utf8();
    Some((input[pos..end].to_string(), end))
}

fn parse_braced_group(input: &str, start: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    if start >= bytes.len() || bytes[start] != b'{' {
        return None;
    }

    let mut i = start + 1;
    let mut depth = 1usize;

    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                if i + 1 < bytes.len() {
                    let ch = input[i + 1..].chars().next().unwrap();
                    i += 1 + ch.len_utf8();
                } else {
                    i += 1;
                }
            }
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((input[start + 1..i].to_string(), i + 1));
                }
                i += 1;
            }
            _ => {
                let ch = input[i..].chars().next().unwrap();
                i += ch.len_utf8();
            }
        }
    }

    None
}

fn parse_bracket_group(input: &str, start: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    if start >= bytes.len() || bytes[start] != b'[' {
        return None;
    }

    let mut i = start + 1;
    let mut brace_depth = 0usize;
    let mut bracket_depth = 1usize;

    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                if i + 1 < bytes.len() {
                    let ch = input[i + 1..].chars().next().unwrap();
                    i += 1 + ch.len_utf8();
                } else {
                    i += 1;
                }
            }
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'{' => {
                brace_depth += 1;
                i += 1;
            }
            b'}' => {
                brace_depth = brace_depth.saturating_sub(1);
                i += 1;
            }
            b'[' if brace_depth == 0 => {
                bracket_depth += 1;
                i += 1;
            }
            b']' if brace_depth == 0 => {
                bracket_depth -= 1;
                if bracket_depth == 0 {
                    return Some((input[start + 1..i].to_string(), i + 1));
                }
                i += 1;
            }
            _ => {
                let ch = input[i..].chars().next().unwrap();
                i += ch.len_utf8();
            }
        }
    }

    None
}

fn substitute_params(body: &str, args: &[String]) -> String {
    let bytes = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'#' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            if next == b'#' {
                out.push('#');
                i += 2;
                continue;
            }
            if next.is_ascii_digit() && next != b'0' {
                let idx = (next - b'1') as usize;
                if let Some(arg) = args.get(idx) {
                    out.push_str(arg);
                    i += 2;
                    continue;
                }
            }
        }

        let ch = body[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn try_match_verbatim_env(input: &str, begin_pos: usize) -> Option<(&'static str, usize)> {
    let after_begin = begin_pos + "\\begin".len();
    let probe = skip_ws_and_comments(input, after_begin);
    let (env_name, body_start) = parse_braced_group(input, probe)?;
    let env_trimmed = env_name.trim();
    let matched = *VERBATIM_ENVS.iter().find(|&&e| e == env_trimmed)?;

    let end_tag = format!("\\end{{{matched}}}");
    if let Some(rel_end) = input[body_start..].find(&end_tag) {
        Some((matched, body_start + rel_end + end_tag.len()))
    } else {
        Some((matched, input.len()))
    }
}

fn try_consume_inline_verbatim(input: &str, mut pos: usize, cmd: &str) -> Option<usize> {
    let bytes = input.as_bytes();
    if cmd == "verb" {
        if pos < bytes.len() && bytes[pos] == b'*' {
            pos += 1;
        }
        if pos >= bytes.len() {
            return None;
        }
        let delim = input[pos..].chars().next()?;
        if delim == '\n' {
            return None;
        }
        let start = pos + delim.len_utf8();
        let rel = input[start..].find(delim)?;
        return Some(start + rel + delim.len_utf8());
    }

    // `\lstinline[...]{...}` ou `\lstinline|...|`
    pos = skip_ws_and_comments(input, pos);
    if pos < bytes.len() && bytes[pos] == b'[' {
        let (_, after_opt) = parse_bracket_group(input, pos)?;
        pos = skip_ws_and_comments(input, after_opt);
    }
    if pos >= bytes.len() {
        return None;
    }
    if bytes[pos] == b'{' {
        let (_, end_pos) = parse_braced_group(input, pos)?;
        return Some(end_pos);
    }
    let delim = input[pos..].chars().next()?;
    let start = pos + delim.len_utf8();
    let rel = input[start..].find(delim)?;
    Some(start + rel + delim.len_utf8())
}

fn skip_ws_and_comments(input: &str, mut pos: usize) -> usize {
    let bytes = input.as_bytes();
    while pos < bytes.len() {
        if bytes[pos].is_ascii_whitespace() {
            pos += 1;
        } else if bytes[pos] == b'%' {
            while pos < bytes.len() && bytes[pos] != b'\n' {
                pos += 1;
            }
        } else {
            break;
        }
    }
    pos
}

fn ends_with_alpha_command(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() || !bytes[bytes.len() - 1].is_ascii_alphabetic() {
        return false;
    }
    let mut idx = bytes.len() - 1;
    while idx > 0 && bytes[idx - 1].is_ascii_alphabetic() {
        idx -= 1;
    }
    if idx == 0 || bytes[idx - 1] != b'\\' {
        return false;
    }
    // Verifica que a barra invertida não esteja escapada (`\\foo`)
    let mut backslashes = 0usize;
    let mut k = idx;
    while k > 0 && bytes[k - 1] == b'\\' {
        backslashes += 1;
        k -= 1;
    }
    backslashes % 2 == 1
}

fn count_newlines(s: &str) -> u32 {
    s.bytes().filter(|&b| b == b'\n').count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_zero_arg_multi_arg_and_optional_arg_macros() {
        let src = r#"\documentclass{article}
\newcommand{\R}{\mathbb{R}}
\newcommand{\norm}[1]{\left\|#1\right\|}
\newcommand{\inner}[2]{\langle #1, #2 \rangle}
\newcommand{\deriv}[2][x]{\frac{d#2}{d#1}}
\begin{document}
Espaço $\R^n$, norma $\norm{v}$, produto $\inner{u}{v}$, derivadas $\deriv{f}$ e $\deriv[t]{f}$.
\end{document}
"#;

        let res = expand_custom_macros(src);
        assert!(res.diagnostics.is_empty());
        assert_eq!(res.macros_defined, 4);
        assert_eq!(res.macro_expansions, 5);
        assert!(!res.content.contains("\\newcommand"));
        assert!(res.content.contains(r"$\mathbb{R}^n$"));
        assert!(res.content.contains(r"$\left\|v\right\|$"));
        assert!(res.content.contains(r"$\langle u, v \rangle$"));
        assert!(res.content.contains(r"$\frac{df}{dx}$"));
        assert!(res.content.contains(r"$\frac{df}{dt}$"));
    }

    #[test]
    fn supports_renewcommand_providecommand_and_nested_macros() {
        let src = r#"\documentclass{article}
\newcommand{\xvar}{x}
\providecommand{\xvar}{z}
\newcommand{\sq}[1]{#1^2}
\newcommand{\sqx}{\sq{\xvar}}
\begin{document}
Antes: $\sqx$.
\renewcommand{\xvar}{y}
Depois: $\sqx$.
\end{document}
"#;

        let res = expand_custom_macros(src);
        assert!(res.diagnostics.is_empty());
        assert!(res.content.contains("Antes: $x^2$."));
        assert!(res.content.contains("Depois: $y^2$."));
    }

    #[test]
    fn expands_declare_math_operator_normal_and_starred() {
        let src = r#"\documentclass{article}
\DeclareMathOperator{\tr}{tr}
\DeclareMathOperator*{\argmax}{arg\,max}
\begin{document}
$\tr(A) = \argmax_{x \in \mathcal{X}} f(x)$.
\end{document}
"#;

        let res = expand_custom_macros(src);
        assert!(res.diagnostics.is_empty());
        assert_eq!(res.macros_defined, 2);
        assert!(res.content.contains(
            r"$\operatorname{tr}(A) = \operatorname*{arg\,max}_{x \in \mathcal{X}} f(x)$."
        ));
    }

    #[test]
    fn preserves_comments_verbatim_and_command_boundaries() {
        let src = r#"\documentclass{article}
\newcommand{\R}{\mathbb{R}}
\newcommand{\eps}{\varepsilon}
\begin{document}
% Comentário com \R e \eps não deve expandir
Texto $\Re(z)$ e $\eps x$ e \verb|\R \eps|.
\begin{verbatim}
\R + \eps
\end{verbatim}
\end{document}
"#;

        let res = expand_custom_macros(src);
        assert!(res.diagnostics.is_empty());
        assert!(
            res.content
                .contains(r"% Comentário com \R e \eps não deve expandir")
        );
        assert!(res.content.contains(r"$\Re(z)$"));
        assert!(res.content.contains(r"$\varepsilon x$"));
        assert!(res.content.contains(r"\verb|\R \eps|"));
        assert!(
            res.content
                .contains("\\begin{verbatim}\n\\R + \\eps\n\\end{verbatim}")
        );
    }

    #[test]
    fn detects_recursive_macro_cycle_with_diagnostic_fe012() {
        let src = r#"\documentclass{article}
\newcommand{\loopa}{\loopb}
\newcommand{\loopb}{\loopa}
\begin{document}
$\loopa$
\end{document}
"#;

        let res = expand_custom_macros(src);
        assert!(
            res.diagnostics
                .iter()
                .any(|d| d.code == "FE012" && d.severity == DiagnosticSeverity::Warning),
            "esperado diagnóstico FE012 para ciclo de macro: {:?}",
            res.diagnostics
        );
    }

    #[test]
    fn avoids_parameter_collision_and_handles_linebreak_before_macro() {
        let src = r#"\documentclass{article}
\newcommand{\swap}[2]{#2 + #1}
\newcommand{\R}{\mathbb{R}}
\begin{document}
\begin{align}
a &= \swap{#2}{b} \\\R &= c
\end{align}
\end{document}
"#;

        let res = expand_custom_macros(src);
        assert!(res.diagnostics.is_empty());
        assert!(res.content.contains(r"a &= b + #2 \\\mathbb{R} &= c"));
    }
}
