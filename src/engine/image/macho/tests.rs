//! Small Mach-O files, built byte by byte.
use super::*;

const BASE: u64 = 0x1_0000_0000;
const PAGE: usize = 0x1000;

fn put(into: &mut [u8], at: usize, value: u64, size: usize) {
    into[at..at + size].copy_from_slice(&value.to_le_bytes()[..size]);
}

/// A segment command with `sections` of `(address, size, flags)`.
fn command(
    name: &str,
    [addr, size, offset, file_size]: [u64; 4],
    protection: u32,
    sections: &[(u64, u64, u32)],
) -> Vec<u8> {
    let mut command = vec![0; 72 + sections.len() * 80];
    let length = command.len() as u64;
    put(&mut command, 0, SEGMENT_64.into(), 4);
    put(&mut command, 4, length, 4);
    command[8..8 + name.len()].copy_from_slice(name.as_bytes());
    for (at, value) in [(24, addr), (32, size), (40, offset), (48, file_size)] {
        put(&mut command, at, value, 8);
    }
    put(&mut command, 60, protection.into(), 4);
    put(&mut command, 64, sections.len() as u64, 4);
    for (index, &(addr, size, flags)) in sections.iter().enumerate() {
        let at = 72 + index * 80;
        put(&mut command, at + 32, addr, 8);
        put(&mut command, at + 40, size, 8);
        put(&mut command, at + 64, flags.into(), 4);
    }
    command
}

/// `__LINKEDIT`'s data, and the command that names it.
fn linked(kind: u32, offset: usize, data: &[u8]) -> Vec<u8> {
    let mut command = vec![0; 16];
    put(&mut command, 0, kind.into(), 4);
    put(&mut command, 4, 16, 4);
    put(&mut command, 8, offset as u64, 4);
    put(&mut command, 12, data.len() as u64, 4);
    command
}

/// A program with two functions, a text, and a `__DATA` page of two pointers chained
/// in `format`: one into the program, then an import.
fn program(format: u64) -> Vec<u8> {
    // The text segment's page, the data page, then the linker's.
    let mut file = vec![0; PAGE * 3];
    // Functions at 0x800 and 0x808.
    file[0x800..0x802].copy_from_slice(&[0x90, 0xc3]);
    file[0x808] = 0xc3;
    file[0x900..0x905].copy_from_slice(b"hello");
    let target = if format == 6 { 0x900 } else { BASE + 0x900 };
    put(&mut file, PAGE, target | (16 / 4) << 51, 8);
    put(&mut file, PAGE + 16, 1 << 63 | 5, 8);

    let starts = [0x80, 0x10, 0x08, 0x00];
    let mut fixups = vec![0; 64];
    put(&mut fixups, 4, 28, 4); // starts_offset
    put(&mut fixups, 28, 2, 4); // two segments, the first without pointers
    put(&mut fixups, 36, 12, 4);
    put(&mut fixups, 40 + 4, PAGE as u64, 2);
    put(&mut fixups, 40 + 6, format, 2);
    put(&mut fixups, 40 + 8, PAGE as u64, 8);
    put(&mut fixups, 40 + 20, 1, 2);
    put(&mut fixups, 40 + 22, 0, 2);
    let linker = PAGE * 2;
    file[linker..linker + starts.len()].copy_from_slice(&starts);
    file[linker + 16..linker + 16 + fixups.len()].copy_from_slice(&fixups);

    let page = PAGE as u64;
    let commands = [
        command("__PAGEZERO", [0, BASE, 0, 0], 0, &[]),
        command(
            "__TEXT",
            [BASE, page, 0, page],
            5,
            &[(BASE + 0x800, 0x10, INSTRUCTIONS), (BASE + 0x900, 5, 0)],
        ),
        command(
            "__DATA",
            [BASE + page, page * 2, page, page],
            3,
            &[(BASE + page, 24, 0), (BASE + page * 2, 8, 1)],
        ),
        command(
            "__LINKEDIT",
            [BASE + page * 3, page, page * 2, page],
            1,
            &[],
        ),
        linked(FUNCTION_STARTS, linker, &starts),
        linked(CHAINED_FIXUPS, linker + 16, &fixups),
    ];
    put(&mut file, 0, MAGIC.into(), 4);
    put(&mut file, 4, X86_64.into(), 4);
    put(&mut file, 12, 2, 4);
    put(&mut file, 16, commands.len() as u64, 4);
    let commands = commands.concat();
    put(&mut file, 20, commands.len() as u64, 4);
    file[HEADER..HEADER + commands.len()].copy_from_slice(&commands);
    file
}

fn universal(parts: &[(u32, &[u8])]) -> Vec<u8> {
    let mut file = vec![0; PAGE];
    file[..4].copy_from_slice(&FAT.to_be_bytes());
    file[4..8].copy_from_slice(&(parts.len() as u32).to_be_bytes());
    for (index, (kind, part)) in parts.iter().enumerate() {
        let (at, offset) = (8 + index * 20, file.len());
        for (field, value) in [(0, *kind), (8, offset as u32), (12, part.len() as u32)] {
            file[at + field..at + field + 4].copy_from_slice(&value.to_be_bytes());
        }
        file.extend_from_slice(part);
    }
    file
}

fn check(image: &Image) {
    let base = BASE as usize;
    assert_eq!(image.base, base);
    assert!(
        matches!(&image.bounds, Bounds::Starts(starts) if *starts == [base + 0x800, base + 0x808])
    );
    assert!(image.is_code(base + 0x800));
    assert!(!image.is_code(base + 0x900));
    assert_eq!(image.read(base + 0x900, 5), Some(&b"hello"[..]));
    assert_eq!(image.word(base + PAGE), Some(base + 0x900));
    assert_eq!(image.word(base + PAGE + 16), Some(0));
    assert!(image.segment(base + PAGE).is_some_and(Segment::writable));
    // Zero-filled memory is there; the header, the linker's part and page zero are not.
    assert_eq!(image.word(base + PAGE * 2), Some(0));
    for outside in [0, base, base + PAGE * 3] {
        assert!(image.segment(outside).is_none());
    }
}

#[test]
fn reads_sections_function_starts_and_both_pointer_formats() {
    for format in [2, 6] {
        check(&Image::macho(&program(format)).unwrap());
    }
}

#[test]
fn reads_the_x86_64_part_of_a_universal_file() {
    const ARM64: u32 = 0x0100_000c;
    let program = program(6);
    check(&Image::macho(&universal(&[(ARM64, b"other"), (X86_64, &program)])).unwrap());
    let error = |file: &[u8]| Image::macho(file).err().unwrap().to_string();
    assert!(error(&universal(&[(ARM64, b"other")])).contains("no x86-64 part"));
    let mut arm = program.clone();
    put(&mut arm, 4, ARM64.into(), 4);
    assert!(error(&arm).contains("not x86-64"));
}

#[test]
fn refuses_what_it_cannot_read() {
    let other = Image::macho(&program(1)).err().unwrap();
    assert!(other.to_string().contains("format 1"));
    let whole = program(6);
    for length in [0, 3, 16, 100, PAGE, PAGE * 2 + 8] {
        assert!(Image::macho(&whole[..length]).is_err(), "{length}");
    }
}

#[test]
fn indexes_the_functions_by_their_starts() {
    let index = crate::engine::index::Index::new(Image::macho(&program(6)).unwrap()).unwrap();
    let base = BASE as usize;
    assert_eq!(
        index.function(base + 0x801),
        Some(base + 0x800..base + 0x808)
    );
    assert_eq!(
        index.function(base + 0x808),
        Some(base + 0x808..base + 0x810)
    );
    assert_eq!(index.function(base + 0x900), None);
    assert_eq!(index.words(base + 0x900), [base + PAGE]);
}
