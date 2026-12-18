//! Lexer (tokenizador) para expressões matemáticas LaTeX.
//!
//! Preserva espaços internos dentro de argumentos de comandos textuais
//! (`\text{...}`, `\textrm{...}`, `\textbf{...}`, `\mbox{...}`, `\operatorname{...}`).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Command(String),
    /// Argumento textual bruto com espaços preservados (ex.: `\text{parte fixa}`).
    TextGroup(String),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Caret,
    Underscore,
    Ampersand,
    Prime,
    Char(char),
}

fn is_text_preserving_command(cmd: &str) -> bool {
    matches!(
        cmd,
        "text" | "textrm" | "textbf" | "textit" | "mbox" | "operatorname" | "operatorname*"
    )
}

/// Tokeniza uma expressão matemática LaTeX ignorando espaços fora de blocos textuais
/// e comentários `%`.
pub fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '%' => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => continue,
            '\\' => {
                if let Some(&next) = chars.peek() {
                    if next.is_ascii_alphabetic() {
                        let mut name = String::new();
                        while let Some(&c) = chars.peek() {
                            if c.is_ascii_alphabetic() {
                                name.push(c);
                                chars.next();
                            } else {
                                break;
                            }
                        }
                        if name == "operatorname" && matches!(chars.peek(), Some('*')) {
                            chars.next();
                            name.push('*');
                        }
                        let is_text_cmd = is_text_preserving_command(&name);
                        tokens.push(Token::Command(name));

                        // Captura `{...}` imediatamente preservando espaços literais
                        if is_text_cmd {
                            while let Some(&ws) = chars.peek() {
                                if ws.is_whitespace() {
                                    chars.next();
                                } else {
                                    break;
                                }
                            }
                            if matches!(chars.peek(), Some('{')) {
                                chars.next(); // consome `{`
                                let mut raw = String::new();
                                let mut depth = 1usize;
                                for tc in chars.by_ref() {
                                    match tc {
                                        '{' => {
                                            depth += 1;
                                            raw.push('{');
                                        }
                                        '}' => {
                                            depth -= 1;
                                            if depth == 0 {
                                                break;
                                            }
                                            raw.push('}');
                                        }
                                        '\n' | '\r' | '\t' => raw.push(' '),
                                        other => raw.push(other),
                                    }
                                }
                                tokens.push(Token::TextGroup(raw));
                            }
                        }
                    } else {
                        chars.next();
                        tokens.push(Token::Command(next.to_string()));
                    }
                }
            }
            '{' => tokens.push(Token::LBrace),
            '}' => tokens.push(Token::RBrace),
            '[' => tokens.push(Token::LBracket),
            ']' => tokens.push(Token::RBracket),
            '^' => tokens.push(Token::Caret),
            '_' => tokens.push(Token::Underscore),
            '&' => tokens.push(Token::Ampersand),
            '\'' => tokens.push(Token::Prime),
            other => tokens.push(Token::Char(other)),
        }
    }

    tokens
}
