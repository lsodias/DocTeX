//! Utilitários determinísticos para geração de `bookmark_id` compatíveis com Microsoft Word.
//!
//! O Microsoft Word (OOXML `w:bookmarkStart/@w:name`) exige:
//! - comprimento máximo de 40 caracteres;
//! - iniciar com letra ASCII (`A-Z`, `a-z`) ou underscore (`_`);
//! - conter apenas caracteres ASCII alfanuméricos ou `_`.

const MAX_WORD_BOOKMARK_LEN: usize = 40;
const HASH_SUFFIX_LEN: usize = 8; // 32-bit FNV-1a em hexadecimal

/// Gera um identificador de marcador determinístico e seguro para OOXML a partir de uma chave `\label{...}`.
///
/// Sempre inclui um sufixo hash curto quando há normalização ou truncamento para evitar colisões
/// (por exemplo, `eq:a-b` vs. `eq:a_b`, ou dois rótulos longos com o mesmo prefixo).
pub fn make_bookmark_id(raw_label: &str) -> String {
    let trimmed = raw_label.trim();
    let hash = fnv1a_32(trimmed.as_bytes());
    let mut sanitized = String::with_capacity(trimmed.len() + 4);
    let mut modified = trimmed != raw_label || trimmed.is_empty();

    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() {
            sanitized.push(ch);
        } else if ch == '_' {
            sanitized.push('_');
        } else {
            sanitized.push('_');
            modified = true;
        }
    }

    // Garante prefixo válido (letra ASCII) e evita conflito com nomes reservados do Word (ex.: `_Toc`, `_Ref`).
    let mut base = if sanitized.is_empty() {
        "lbl".to_string()
    } else if !sanitized.as_bytes()[0].is_ascii_alphabetic() {
        modified = true;
        format!("lbl_{sanitized}")
    } else {
        sanitized
    };

    // Colapsa múltiplos underscores consecutivos para legibilidade.
    while base.contains("__") {
        base = base.replace("__", "_");
        modified = true;
    }
    let base = base.trim_end_matches('_');
    let base = if base.is_empty() { "lbl" } else { base };

    if !modified && base.len() <= MAX_WORD_BOOKMARK_LEN {
        return base.to_string();
    }

    // Reserva espaço para `_` + 8 hex chars.
    let max_prefix = MAX_WORD_BOOKMARK_LEN - 1 - HASH_SUFFIX_LEN;
    let prefix = if base.len() > max_prefix {
        &base[..max_prefix]
    } else {
        base
    };
    let prefix = prefix.trim_end_matches('_');
    let prefix = if prefix.is_empty() { "lbl" } else { prefix };

    format!("{prefix}_{hash:08x}")
}

/// Verifica se uma string satisfaz estritamente as regras de `w:bookmarkStart/@w:name` do Word.
pub fn is_valid_word_bookmark_id(id: &str) -> bool {
    if id.is_empty() || id.len() > MAX_WORD_BOOKMARK_LEN {
        return false;
    }
    let bytes = id.as_bytes();
    if !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_') {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

/// Hash FNV-1a de 32 bits determinístico (independente de plataforma e versão do Rust).
fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}
