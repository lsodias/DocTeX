//! Tabelas de símbolos Unicode, operadores n-ários, funções matemáticas e acentos para OMML.

/// Retorna o caractere/string Unicode correspondente a um comando LaTeX de símbolo matemático.
///
/// Todos os valores são UTF-8 puro — nunca entidades HTML nomeadas (`&alpha;`, etc.),
/// que o Microsoft Word rejeita em XML OMML autônomo.
pub fn lookup_symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        // Letras gregas minúsculas
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ϵ",
        "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "varpi" => "ϖ",
        "rho" => "ρ",
        "varrho" => "ϱ",
        "sigma" => "σ",
        "varsigma" => "ς",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "ϕ",
        "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",

        // Letras gregas maiúsculas
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",

        // Operadores aritméticos e binários
        "pm" => "±",
        "mp" => "∓",
        "times" => "×",
        "div" => "÷",
        "cdot" => "·",
        "ast" => "∗",
        "star" => "⋆",
        "circ" => "∘",
        "bullet" => "•",
        "oplus" => "⊕",
        "otimes" => "⊗",
        "odot" => "⊙",
        "cup" => "∪",
        "cap" => "∩",
        "setminus" => "∖",
        "wedge" | "land" => "∧",
        "vee" | "lor" => "∨",
        "neg" | "lnot" => "¬",

        // Relações
        "leq" | "le" => "≤",
        "geq" | "ge" => "≥",
        "neq" | "ne" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "simeq" => "≃",
        "cong" => "≅",
        "propto" => "∝",
        "ll" => "≪",
        "gg" => "≫",
        "in" => "∈",
        "notin" => "∉",
        "ni" => "∋",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "supset" => "⊃",
        "supseteq" => "⊇",
        "perp" => "⊥",
        "parallel" => "∥",
        "mid" => "∣",
        "models" => "⊨",
        "vdash" => "⊢",

        // Setas
        "to" | "rightarrow" => "→",
        "leftarrow" | "gets" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" => "⇔",
        "implies" => "⟹",
        "iff" => "⟺",
        "mapsto" => "↦",
        "uparrow" => "↑",
        "downarrow" => "↓",

        // Cálculo, lógica e conjuntos
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "forall" => "∀",
        "exists" => "∃",
        "nexists" => "∄",
        "emptyset" => "∅",
        "varnothing" => "∅",
        "aleph" => "ℵ",
        "hbar" => "ℏ",
        "ell" => "ℓ",
        "Re" => "ℜ",
        "Im" => "ℑ",
        "wp" => "℘",
        "angle" => "∠",
        "triangle" => "△",
        "square" => "□",
        "prime" => "′",
        "dagger" => "†",
        "ddagger" => "‡",
        "degree" => "°",
        "therefore" => "∴",
        "because" => "∵",
        "lVert" | "rVert" => "‖",
        "lvert" | "rvert" => "|",

        // Reticências
        "ldots" | "dots" => "…",
        "cdots" => "⋯",
        "vdots" => "⋮",
        "ddots" => "⋱",

        // Delimitadores escapados e espaçamento
        "{" => "{",
        "}" => "}",
        "|" => "‖",
        "langle" => "⟨",
        "rangle" => "⟩",
        "lfloor" => "⌊",
        "rfloor" => "⌋",
        "lceil" => "⌈",
        "rceil" => "⌉",
        "%" => "%",
        "$" => "$",
        "#" => "#",
        "_" => "_",
        "&" => "&",
        "," => "\u{2009}", // thin space
        ":" | ";" => "\u{2005}",
        " " => " ",
        "quad" => "\u{2001}",
        "qquad" => "\u{2001}\u{2001}",
        "!" => "",

        _ => return None,
    })
}

/// Operadores n-ários nativos de `<m:nary>` no OMML.
pub fn lookup_nary_operator(cmd: &str) -> Option<char> {
    Some(match cmd {
        "int" => '∫',
        "iint" => '∬',
        "iiint" => '∭',
        "oint" => '∮',
        "sum" => '∑',
        "prod" => '∏',
        "coprod" => '∐',
        "bigcup" => '⋃',
        "bigcap" => '⋂',
        "bigoplus" => '⨁',
        "bigotimes" => '⨂',
        _ => return None,
    })
}

/// Funções matemáticas padrão (renderizadas em estilo normal/vertical, não itálico).
pub fn is_upright_math_function(cmd: &str) -> bool {
    matches!(
        cmd,
        "sin"
            | "cos"
            | "tan"
            | "cot"
            | "sec"
            | "csc"
            | "arcsin"
            | "arccos"
            | "arctan"
            | "sinh"
            | "cosh"
            | "tanh"
            | "coth"
            | "log"
            | "ln"
            | "exp"
            | "lim"
            | "limsup"
            | "liminf"
            | "sup"
            | "inf"
            | "max"
            | "min"
            | "det"
            | "dim"
            | "ker"
            | "gcd"
            | "arg"
            | "deg"
            | "hom"
            | "Pr"
            | "mod"
            | "bmod"
    )
}

/// Acentos matemáticos mapeados para `<m:acc>`.
pub fn lookup_accent(cmd: &str) -> Option<char> {
    Some(match cmd {
        "hat" | "widehat" => '\u{0302}',     // combining circumflex
        "bar" | "overline" => '\u{0304}',    // combining macron
        "vec" => '\u{20D7}',                 // combining right arrow above
        "tilde" | "widetilde" => '\u{0303}', // combining tilde
        "dot" => '\u{0307}',                 // combining dot above
        "ddot" => '\u{0308}',                // combining diaeresis
        "check" => '\u{030C}',               // combining caron
        "breve" => '\u{0306}',               // combining breve
        _ => return None,
    })
}

/// Mapeia letra ASCII para Unicode Mathematical Double-Struck (`\mathbb`).
pub fn to_double_struck(ch: char) -> char {
    match ch {
        'C' => 'ℂ',
        'H' => 'ℍ',
        'N' => 'ℕ',
        'P' => 'ℙ',
        'Q' => 'ℚ',
        'R' => 'ℝ',
        'Z' => 'ℤ',
        'A'..='Z' => char::from_u32(0x1D538 + (ch as u32 - 'A' as u32)).unwrap_or(ch),
        'a'..='z' => char::from_u32(0x1D552 + (ch as u32 - 'a' as u32)).unwrap_or(ch),
        _ => ch,
    }
}
