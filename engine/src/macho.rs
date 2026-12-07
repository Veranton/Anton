//! Bounded structural inspection of Mach-O headers and load-command tables.
const MAX_COMMANDS: u32 = 8192;
const MAX_SLICES: u32 = 32;

#[derive(Clone, Copy)]
enum Format {
    Thin { little: bool, wide: bool },
    Fat { little: bool, wide: bool },
}
fn format(bytes: &[u8]) -> Option<Format> {
    let magic = u32::from_be_bytes(bytes.get(..4)?.try_into().ok()?);
    Some(match magic {
        0xfeedface | 0xfeedfacf | 0xcefaedfe | 0xcffaedfe => Format::Thin {
            little: matches!(magic, 0xcefaedfe | 0xcffaedfe),
            wide: matches!(magic, 0xfeedfacf | 0xcffaedfe),
        },
        0xcafebabe | 0xbebafeca | 0xcafebabf | 0xbfbafeca => Format::Fat {
            little: matches!(magic, 0xbebafeca | 0xbfbafeca),
            wide: matches!(magic, 0xcafebabf | 0xbfbafeca),
        },
        _ => return None,
    })
}
pub fn recognized(bytes: &[u8]) -> bool {
    format(bytes).is_some()
}
fn word(bytes: &[u8], offset: usize, little: bool) -> Option<u32> {
    let raw = bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(raw)
    } else {
        u32::from_be_bytes(raw)
    })
}
fn field(bytes: &[u8], offset: usize, little: bool, wide: bool) -> Option<usize> {
    if !wide {
        return usize::try_from(word(bytes, offset, little)?).ok();
    }
    let raw = bytes.get(offset..offset.checked_add(8)?)?.try_into().ok()?;
    usize::try_from(if little {
        u64::from_le_bytes(raw)
    } else {
        u64::from_be_bytes(raw)
    })
    .ok()
}
fn thin(bytes: &[u8], little: bool, wide: bool) -> Option<()> {
    let header = if wide { 32usize } else { 28 };
    let count = word(bytes, 16, little)?;
    let size = word(bytes, 20, little)? as usize;
    let table = bytes.get(header..header.checked_add(size)?)?;
    if count > MAX_COMMANDS {
        return None;
    }
    let mut offset = 0usize;
    for _ in 0..count {
        let length = word(table, offset.checked_add(4)?, little)? as usize;
        if length < 8 || !length.is_multiple_of(if wide { 8 } else { 4 }) {
            return None;
        }
        offset = offset.checked_add(length)?;
        if offset > table.len() {
            return None;
        }
    }
    (offset == table.len()).then_some(())
}
pub fn valid_command_tables(bytes: &[u8]) -> bool {
    inspect_tables(bytes).is_some()
}
fn inspect_tables(bytes: &[u8]) -> Option<()> {
    match format(bytes)? {
        Format::Thin { little, wide } => thin(bytes, little, wide),
        Format::Fat { little, wide } => {
            let n = word(bytes, 4, little)?;
            if n == 0 || n > MAX_SLICES {
                return None;
            }
            let stride = if wide { 32 } else { 20 };
            let table_end = 8 + n as usize * stride;
            let table = bytes.get(8..table_end)?;
            let mut ranges = Vec::new();
            for arch in table.chunks_exact(stride) {
                let start = field(arch, 8, little, wide)?;
                let length = field(arch, if wide { 16 } else { 12 }, little, wide)?;
                let end = start.checked_add(length)?;
                if start < table_end || ranges.iter().any(|&(a, b)| start < b && end > a) {
                    return None;
                }
                ranges.push((start, end));
                let data = bytes.get(start..end)?;
                let Format::Thin { little, wide } = format(data)? else {
                    return None;
                };
                thin(data, little, wide)?;
            }
            Some(())
        }
    }
}
