use std::{collections::HashMap, io};

pub struct Image<'a> {
    bytes: &'a [u8],
    loads: Vec<(usize, usize, usize)>,
    pub relocations: HashMap<usize, usize>,
}

impl<'a> Image<'a> {
    pub fn parse(bytes: &'a [u8]) -> io::Result<Self> {
        if bytes.get(..6) != Some(b"\x7fELF\x02\x01") || word(bytes, 18, 2)? != 62 {
            return Err(io::Error::other("expected a little-endian x86-64 ELF"));
        }
        let phoff = word(bytes, 32, 8)?;
        let phsize = word(bytes, 54, 2)?;
        let phcount = word(bytes, 56, 2)?;
        let shoff = word(bytes, 40, 8)?;
        let shsize = word(bytes, 58, 2)?;
        let shcount = word(bytes, 60, 2)?;
        if phsize < 56 || shsize < 64 {
            return Err(io::Error::other("unsupported ELF header layout"));
        }
        let mut image = Self {
            bytes,
            loads: Vec::new(),
            relocations: HashMap::new(),
        };
        for index in 0..phcount {
            let offset = table_entry(bytes, phoff, phsize, index)?;
            if word(bytes, offset, 4)? == 1 {
                let file = word(bytes, offset + 8, 8)?;
                let address = word(bytes, offset + 16, 8)?;
                let size = word(bytes, offset + 32, 8)?;
                region(bytes, file, size)?;
                address.checked_add(size).ok_or_else(invalid)?;
                image.loads.push((address, file, size));
            }
        }
        for index in 0..shcount {
            let offset = table_entry(bytes, shoff, shsize, index)?;
            if word(bytes, offset + 4, 4)? != 4 {
                continue;
            }
            let file = word(bytes, offset + 24, 8)?;
            let size = word(bytes, offset + 32, 8)?;
            if word(bytes, offset + 56, 8)? != 24 || size % 24 != 0 {
                return Err(invalid());
            }
            let data = region(bytes, file, size)?;
            for entry in data.as_chunks::<24>().0 {
                if word(entry, 8, 8)? == 8 {
                    image
                        .relocations
                        .insert(word(entry, 0, 8)?, word(entry, 16, 8)?);
                }
            }
        }
        Ok(image)
    }

    pub fn data(&self, address: usize, size: usize) -> io::Result<&'a [u8]> {
        for &(start, file, len) in &self.loads {
            if address >= start && address - start <= len && size <= len - (address - start) {
                return region(self.bytes, file + (address - start), size);
            }
        }
        Err(invalid())
    }

    pub fn value(&self, address: usize) -> io::Result<usize> {
        match self.relocations.get(&address) {
            Some(&value) => Ok(value),
            None => word(self.data(address, 8)?, 0, 8),
        }
    }

    pub fn descriptor(&self, id: &str, kind: usize) -> io::Result<usize> {
        let mut matches = Vec::new();
        for (&slot, &target) in &self.relocations {
            if slot < 64 || self.data(target, id.len()).ok() != Some(id.as_bytes()) {
                continue;
            }
            let node = slot - 64;
            if self.data(node, 200).is_ok()
                && self.value(slot + 8).ok() == Some(id.len())
                && self.value(node + 192).ok() == Some(kind)
            {
                matches.push(node);
            }
        }
        match matches.as_slice() {
            [node] => Ok(*node),
            _ => Err(io::Error::other(format!(
                "unsupported settings layout: {id} has {} matches",
                matches.len()
            ))),
        }
    }
}

fn invalid() -> io::Error {
    io::Error::other("invalid or truncated ELF data")
}

fn region(bytes: &[u8], offset: usize, size: usize) -> io::Result<&[u8]> {
    bytes
        .get(offset..offset.checked_add(size).ok_or_else(invalid)?)
        .ok_or_else(invalid)
}

fn word(bytes: &[u8], offset: usize, size: usize) -> io::Result<usize> {
    let mut value = [0; 8];
    value[..size].copy_from_slice(region(bytes, offset, size)?);
    Ok(u64::from_le_bytes(value) as usize)
}

fn table_entry(bytes: &[u8], start: usize, size: usize, index: usize) -> io::Result<usize> {
    let offset = start
        .checked_add(size.checked_mul(index).ok_or_else(invalid)?)
        .ok_or_else(invalid)?;
    region(bytes, offset, size)?;
    Ok(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_truncated_and_non_elf_input() {
        for size in 0..128 {
            assert!(Image::parse(&vec![0; size]).is_err());
        }
        let mut header = vec![0; 64];
        header[..6].copy_from_slice(b"\x7fELF\x02\x01");
        header[18] = 62;
        assert!(Image::parse(&header).is_err());
        header[54] = 56;
        header[58] = 64;
        header[56] = 1;
        header[32..40].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(Image::parse(&header).is_err());
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0; 1400];
        bytes[..6].copy_from_slice(b"\x7fELF\x02\x01");
        bytes[18] = 62;
        bytes[32] = 64;
        bytes[40] = 120;
        bytes[54] = 56;
        bytes[56] = 1;
        bytes[58] = 64;
        bytes[60] = 1;
        bytes[64] = 1;
        bytes[96..104].copy_from_slice(&1400u64.to_le_bytes());
        bytes[124] = 4;
        bytes[144..152].copy_from_slice(&256u64.to_le_bytes());
        bytes[152] = 24;
        bytes[176] = 24;
        bytes[256..264].copy_from_slice(&764u64.to_le_bytes());
        bytes[264] = 8;
        bytes[272..280].copy_from_slice(&600u64.to_le_bytes());
        bytes[600..607].copy_from_slice(b"example");
        bytes[772] = 7;
        bytes[892] = 12;
        bytes
    }

    #[test]
    fn resolves_relative_relocations_and_unique_descriptors() {
        let bytes = fixture();
        let image = Image::parse(&bytes).unwrap();
        assert_eq!(image.value(764).unwrap(), 600);
        assert_eq!(image.descriptor("example", 12).unwrap(), 700);
        assert!(image.descriptor("example", 13).is_err());
        assert!(image.descriptor("missing", 12).is_err());
        assert!(image.data(usize::MAX, 8).is_err());
    }

    #[test]
    fn rejects_ambiguous_descriptors() {
        let mut bytes = fixture();
        bytes[152] = 48;
        bytes[280..288].copy_from_slice(&1064u64.to_le_bytes());
        bytes[288] = 8;
        bytes[296..304].copy_from_slice(&600u64.to_le_bytes());
        bytes[1072] = 7;
        bytes[1192] = 12;
        let image = Image::parse(&bytes).unwrap();
        assert!(image.descriptor("example", 12).is_err());
    }

    #[test]
    fn invalid_relocation_addresses_do_not_overflow() {
        let mut bytes = fixture();
        bytes[256..264].copy_from_slice(&(u64::MAX - 7).to_le_bytes());
        let image = Image::parse(&bytes).unwrap();
        assert!(image.descriptor("example", 12).is_err());
    }
}
