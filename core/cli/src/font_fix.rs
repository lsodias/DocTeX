//! Normalizador OpenType (OTF/TTF) para compatibilidade total com Microsoft Word (macOS/Windows).
//!
//! As fontes Computer Modern Unicode (`cm-unicode`) do TeX Live definem `OS/2.usWeightClass = 500`
//! (`Medium`) e `nameID 2 = "Roman"` / `"BoldItalic"`, o que faz o Microsoft Word rejeitar a família
//! e cair em `Times New Roman` / `Courier New`.
//!
//! Este módulo ajusta em memória `usWeightClass` (`500 -> 400`) e `nameID 2` para subfamílias RIBBI
//! padrão (`Regular`, `Bold`, `Italic`, `Bold Italic`) e recalcula rigorosamente todos os checksums
//! das tabelas OpenType e `head.checkSumAdjustment`.

/// Normaliza uma fonte OpenType (`OTTO` ou TrueType `\x00\x01\x00\x00`) para compatibilidade com Word.
/// Se o buffer não for uma fonte SFNT válida, devolve os bytes originais intactos.
pub fn normalize_font_for_word(data: &[u8]) -> Vec<u8> {
    if data.len() < 12 {
        return data.to_vec();
    }
    let sig = &data[0..4];
    if sig != b"OTTO" && sig != [0, 1, 0, 0] {
        return data.to_vec();
    }

    let num_tables = u16::from_be_bytes([data[4], data[5]]) as usize;
    if data.len() < 12 + num_tables * 16 {
        return data.to_vec();
    }

    let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::with_capacity(num_tables);
    for i in 0..num_tables {
        let rec = 12 + i * 16;
        let tag: [u8; 4] = [data[rec], data[rec + 1], data[rec + 2], data[rec + 3]];
        let offset =
            u32::from_be_bytes([data[rec + 8], data[rec + 9], data[rec + 10], data[rec + 11]])
                as usize;
        let length = u32::from_be_bytes([
            data[rec + 12],
            data[rec + 13],
            data[rec + 14],
            data[rec + 15],
        ]) as usize;
        if offset
            .checked_add(length)
            .is_none_or(|end| end > data.len())
        {
            return data.to_vec();
        }
        let mut payload = data[offset..offset + length].to_vec();

        if &tag == b"OS/2" {
            patch_os2_weight(&mut payload);
        } else if &tag == b"name" {
            payload = patch_name_subfamily(&payload);
        } else if &tag == b"head" && payload.len() >= 12 {
            // Zera `checkSumAdjustment` antes de calcular checksums
            payload[8..12].copy_from_slice(&[0, 0, 0, 0]);
        }

        tables.push((tag, payload));
    }

    // A especificação OpenType exige diretório ordenado lexicograficamente por tag
    tables.sort_by_key(|(tag, _)| *tag);

    let header_len = 12 + tables.len() * 16;
    let mut out = Vec::with_capacity(data.len() + 256);

    // Cabeçalho SFNT preservando `sfntVersion` e recalculando searchRange/entrySelector/rangeShift
    out.extend_from_slice(sig);
    let nt_u16 = tables.len() as u16;
    let max_pow2 =
        (tables.len().next_power_of_two() >> usize::from(!tables.len().is_power_of_two())).max(1);
    let search_range = (max_pow2 * 16) as u16;
    let entry_selector = max_pow2.trailing_zeros() as u16;
    let range_shift = (tables.len() * 16).saturating_sub(search_range as usize) as u16;
    out.extend_from_slice(&nt_u16.to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&entry_selector.to_be_bytes());
    out.extend_from_slice(&range_shift.to_be_bytes());

    // Reserva espaço do diretório
    out.resize(header_len, 0);

    let mut head_offset: Option<usize> = None;
    for (idx, (tag, payload)) in tables.iter().enumerate() {
        let offset = out.len();
        if tag == b"head" {
            head_offset = Some(offset);
        }
        let checksum = calc_table_checksum(payload);
        let length = payload.len() as u32;

        let rec = 12 + idx * 16;
        out[rec..rec + 4].copy_from_slice(tag);
        out[rec + 4..rec + 8].copy_from_slice(&checksum.to_be_bytes());
        out[rec + 8..rec + 12].copy_from_slice(&(offset as u32).to_be_bytes());
        out[rec + 12..rec + 16].copy_from_slice(&length.to_be_bytes());

        out.extend_from_slice(payload);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }

    // Recalcula `head.checkSumAdjustment` global
    if let Some(h_off) = head_offset
        && h_off + 12 <= out.len()
    {
        let whole_checksum = calc_table_checksum(&out);
        let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(whole_checksum);
        out[h_off + 8..h_off + 12].copy_from_slice(&adjustment.to_be_bytes());
    }

    out
}

fn patch_os2_weight(os2: &mut [u8]) {
    if os2.len() >= 6 {
        let weight = u16::from_be_bytes([os2[4], os2[5]]);
        if weight == 500 {
            os2[4..6].copy_from_slice(&400u16.to_be_bytes());
        }
    }
}

fn map_subfamily(raw: &str) -> Option<&'static str> {
    match raw {
        "Roman" | "Medium" => Some("Regular"),
        "Oblique" => Some("Italic"),
        "BoldItalic" | "BoldOblique" => Some("Bold Italic"),
        _ => None,
    }
}

fn patch_name_subfamily(table: &[u8]) -> Vec<u8> {
    if table.len() < 6 {
        return table.to_vec();
    }
    let format = u16::from_be_bytes([table[0], table[1]]);
    if format != 0 {
        return table.to_vec();
    }
    let count = u16::from_be_bytes([table[2], table[3]]) as usize;
    let string_offset = u16::from_be_bytes([table[4], table[5]]) as usize;
    if table.len() < 6 + count * 12 || string_offset > table.len() {
        return table.to_vec();
    }

    struct NameRec {
        pid: u16,
        eid: u16,
        lid: u16,
        nid: u16,
        bytes: Vec<u8>,
    }

    let mut records = Vec::with_capacity(count);
    for i in 0..count {
        let base = 6 + i * 12;
        let pid = u16::from_be_bytes([table[base], table[base + 1]]);
        let eid = u16::from_be_bytes([table[base + 2], table[base + 3]]);
        let lid = u16::from_be_bytes([table[base + 4], table[base + 5]]);
        let nid = u16::from_be_bytes([table[base + 6], table[base + 7]]);
        let slen = u16::from_be_bytes([table[base + 8], table[base + 9]]) as usize;
        let soff = u16::from_be_bytes([table[base + 10], table[base + 11]]) as usize;
        let start = string_offset + soff;
        let end = start + slen;
        if end > table.len() {
            return table.to_vec();
        }
        let mut bytes = table[start..end].to_vec();

        if nid == 2 {
            if pid == 3 {
                let decoded = decode_utf16be(&bytes);
                if let Some(mapped) = map_subfamily(&decoded) {
                    bytes = encode_utf16be(mapped);
                }
            } else if pid == 1
                && let Ok(decoded) = std::str::from_utf8(&bytes)
                && let Some(mapped) = map_subfamily(decoded)
            {
                bytes = mapped.as_bytes().to_vec();
            }
        }

        records.push(NameRec {
            pid,
            eid,
            lid,
            nid,
            bytes,
        });
    }

    let new_string_offset = 6 + records.len() * 12;
    let mut out = Vec::with_capacity(table.len() + 64);
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&(records.len() as u16).to_be_bytes());
    out.extend_from_slice(&(new_string_offset as u16).to_be_bytes());

    let mut pool = Vec::new();
    for rec in &records {
        let off = pool.len() as u16;
        let len = rec.bytes.len() as u16;
        out.extend_from_slice(&rec.pid.to_be_bytes());
        out.extend_from_slice(&rec.eid.to_be_bytes());
        out.extend_from_slice(&rec.lid.to_be_bytes());
        out.extend_from_slice(&rec.nid.to_be_bytes());
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&off.to_be_bytes());
        pool.extend_from_slice(&rec.bytes);
    }
    out.extend_from_slice(&pool);
    out
}

fn decode_utf16be(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_be_bytes(c))
        .collect();
    String::from_utf16_lossy(&units)
}

fn encode_utf16be(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() * 2);
    for u in s.encode_utf16() {
        out.extend_from_slice(&u.to_be_bytes());
    }
    out
}

fn calc_table_checksum(bytes: &[u8]) -> u32 {
    let mut sum: u32 = 0;
    let (chunks, rem) = bytes.as_chunks::<4>();
    for &chunk in chunks {
        sum = sum.wrapping_add(u32::from_be_bytes(chunk));
    }
    if !rem.is_empty() {
        let mut tail = [0u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(tail));
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_name_table(entries: &[(u16, u16, u16, u16, Vec<u8>)]) -> Vec<u8> {
        let string_offset = 6 + entries.len() * 12;
        let mut out = Vec::new();
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_be_bytes());
        out.extend_from_slice(&(string_offset as u16).to_be_bytes());

        let mut pool = Vec::new();
        for (pid, eid, lid, nid, bytes) in entries {
            let offset = pool.len() as u16;
            let len = bytes.len() as u16;
            out.extend_from_slice(&pid.to_be_bytes());
            out.extend_from_slice(&eid.to_be_bytes());
            out.extend_from_slice(&lid.to_be_bytes());
            out.extend_from_slice(&nid.to_be_bytes());
            out.extend_from_slice(&len.to_be_bytes());
            out.extend_from_slice(&offset.to_be_bytes());
            pool.extend_from_slice(bytes);
        }
        out.extend_from_slice(&pool);
        out
    }

    fn build_synthetic_otf(weight_class: u16, win_subfamily: &str, mac_subfamily: &str) -> Vec<u8> {
        let mut head = vec![0u8; 54];
        head[0..4].copy_from_slice(&0x0001_0000_u32.to_be_bytes());
        // Preenche checkSumAdjustment intencionalmente errado para validar recálculo
        head[8..12].copy_from_slice(&0xDEAD_BEEF_u32.to_be_bytes());
        head[12..16].copy_from_slice(&0x5F0F_3CF5_u32.to_be_bytes()); // magicNumber

        let mut os2 = vec![0u8; 78];
        os2[4..6].copy_from_slice(&weight_class.to_be_bytes());

        let name = build_name_table(&[
            (3, 1, 0x0409, 1, encode_utf16be("CMU Serif")),
            (3, 1, 0x0409, 2, encode_utf16be(win_subfamily)),
            (1, 0, 0, 2, mac_subfamily.as_bytes().to_vec()),
        ]);

        // Insere deliberadamente fora da ordem alfabética para testar a ordenação de diretório
        let tables: [([u8; 4], Vec<u8>); 3] = [(*b"name", name), (*b"head", head), (*b"OS/2", os2)];

        let header_len = 12 + tables.len() * 16;
        let mut out = Vec::new();
        out.extend_from_slice(b"OTTO");
        out.extend_from_slice(&(tables.len() as u16).to_be_bytes());
        out.extend_from_slice(&32u16.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&16u16.to_be_bytes());
        out.resize(header_len, 0);

        for (idx, (tag, payload)) in tables.iter().enumerate() {
            let offset = out.len() as u32;
            let len = payload.len() as u32;
            let checksum = calc_table_checksum(payload);
            let rec = 12 + idx * 16;
            out[rec..rec + 4].copy_from_slice(tag);
            out[rec + 4..rec + 8].copy_from_slice(&checksum.to_be_bytes());
            out[rec + 8..rec + 12].copy_from_slice(&offset.to_be_bytes());
            out[rec + 12..rec + 16].copy_from_slice(&len.to_be_bytes());
            out.extend_from_slice(payload);
            while out.len() % 4 != 0 {
                out.push(0);
            }
        }
        out
    }

    fn read_table<'a>(font: &'a [u8], wanted: &[u8; 4]) -> Option<(&'a [u8], u32)> {
        let num_tables = u16::from_be_bytes([font[4], font[5]]) as usize;
        for i in 0..num_tables {
            let rec = 12 + i * 16;
            if &font[rec..rec + 4] == wanted {
                let checksum = u32::from_be_bytes([
                    font[rec + 4],
                    font[rec + 5],
                    font[rec + 6],
                    font[rec + 7],
                ]);
                let off = u32::from_be_bytes([
                    font[rec + 8],
                    font[rec + 9],
                    font[rec + 10],
                    font[rec + 11],
                ]) as usize;
                let len = u32::from_be_bytes([
                    font[rec + 12],
                    font[rec + 13],
                    font[rec + 14],
                    font[rec + 15],
                ]) as usize;
                return Some((&font[off..off + len], checksum));
            }
        }
        None
    }

    fn read_name_record(name_table: &[u8], pid_target: u16, nid_target: u16) -> Option<String> {
        let count = u16::from_be_bytes([name_table[2], name_table[3]]) as usize;
        let string_offset = u16::from_be_bytes([name_table[4], name_table[5]]) as usize;
        for i in 0..count {
            let base = 6 + i * 12;
            let pid = u16::from_be_bytes([name_table[base], name_table[base + 1]]);
            let nid = u16::from_be_bytes([name_table[base + 6], name_table[base + 7]]);
            let slen = u16::from_be_bytes([name_table[base + 8], name_table[base + 9]]) as usize;
            let soff = u16::from_be_bytes([name_table[base + 10], name_table[base + 11]]) as usize;
            if pid == pid_target && nid == nid_target {
                let raw = &name_table[string_offset + soff..string_offset + soff + slen];
                return if pid == 3 {
                    Some(decode_utf16be(raw))
                } else {
                    std::str::from_utf8(raw).ok().map(ToString::to_string)
                };
            }
        }
        None
    }

    #[test]
    fn normalizes_synthetic_otf_weight_subfamily_and_checksums() {
        let raw = build_synthetic_otf(500, "Roman", "Roman");
        let patched = normalize_font_for_word(&raw);
        assert_eq!(&patched[0..4], b"OTTO");

        // Diretório de tabelas deve estar ordenado lexicograficamente
        let tags: Vec<&[u8]> = (0..3)
            .map(|i| &patched[12 + i * 16..12 + i * 16 + 4])
            .collect();
        assert_eq!(tags, vec![&b"OS/2"[..], &b"head"[..], &b"name"[..]]);

        // Valida checksum global OpenType (soma total do arquivo deve igualar 0xB1B0AFBA)
        assert_eq!(calc_table_checksum(&patched), 0xB1B0_AFBA);

        // Verifica OS/2.usWeightClass == 400 e checksum da tabela OS/2
        let (os2, os2_checksum) = read_table(&patched, b"OS/2").unwrap();
        assert_eq!(u16::from_be_bytes([os2[4], os2[5]]), 400);
        assert_eq!(calc_table_checksum(os2), os2_checksum);

        // Verifica subfamílias normalizadas em Platform 3 (UTF-16BE) e Platform 1 (MacRoman)
        let (name, name_checksum) = read_table(&patched, b"name").unwrap();
        assert_eq!(calc_table_checksum(name), name_checksum);
        assert_eq!(read_name_record(name, 3, 1).as_deref(), Some("CMU Serif"));
        assert_eq!(read_name_record(name, 3, 2).as_deref(), Some("Regular"));
        assert_eq!(read_name_record(name, 1, 2).as_deref(), Some("Regular"));
    }

    #[test]
    fn normalizes_oblique_and_bold_italic_without_changing_bold_weight() {
        let bold_italic_raw = build_synthetic_otf(700, "BoldItalic", "BoldOblique");
        let bold_italic = normalize_font_for_word(&bold_italic_raw);
        assert_eq!(calc_table_checksum(&bold_italic), 0xB1B0_AFBA);

        let (os2, _) = read_table(&bold_italic, b"OS/2").unwrap();
        assert_eq!(u16::from_be_bytes([os2[4], os2[5]]), 700);

        let (name, _) = read_table(&bold_italic, b"name").unwrap();
        assert_eq!(read_name_record(name, 3, 2).as_deref(), Some("Bold Italic"));
        assert_eq!(read_name_record(name, 1, 2).as_deref(), Some("Bold Italic"));

        let oblique_raw = build_synthetic_otf(500, "Oblique", "Oblique");
        let oblique = normalize_font_for_word(&oblique_raw);
        let (oblique_name, _) = read_table(&oblique, b"name").unwrap();
        assert_eq!(
            read_name_record(oblique_name, 3, 2).as_deref(),
            Some("Italic")
        );
        assert_eq!(
            read_name_record(oblique_name, 1, 2).as_deref(),
            Some("Italic")
        );
    }

    #[test]
    fn returns_invalid_or_truncated_buffers_unchanged() {
        let short = b"short";
        assert_eq!(normalize_font_for_word(short), short);

        let not_sfnt = b"NOT_AN_OPENTYPE_FONT_BUFFER";
        assert_eq!(normalize_font_for_word(not_sfnt), not_sfnt);
    }
}
