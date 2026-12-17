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

    #[test]
    fn normalizes_cmu_serif_weight_and_subfamily_with_valid_checksum() {
        let sample = std::path::Path::new(
            "/usr/local/texlive/2026/texmf-dist/fonts/opentype/public/cm-unicode/cmunrm.otf",
        );
        if !sample.is_file() {
            return;
        }
        let raw = std::fs::read(sample).unwrap();
        let patched = normalize_font_for_word(&raw);
        assert_eq!(&patched[0..4], b"OTTO");

        // Valida checksum global OpenType (soma total do arquivo deve igualar 0xB1B0AFBA)
        assert_eq!(calc_table_checksum(&patched), 0xB1B0_AFBA);

        // Verifica OS/2.usWeightClass == 400
        let num_tables = u16::from_be_bytes([patched[4], patched[5]]) as usize;
        let mut found_weight = None;
        for i in 0..num_tables {
            let rec = 12 + i * 16;
            if &patched[rec..rec + 4] == b"OS/2" {
                let off = u32::from_be_bytes([
                    patched[rec + 8],
                    patched[rec + 9],
                    patched[rec + 10],
                    patched[rec + 11],
                ]) as usize;
                found_weight = Some(u16::from_be_bytes([patched[off + 4], patched[off + 5]]));
            }
        }
        assert_eq!(found_weight, Some(400));
    }
}
