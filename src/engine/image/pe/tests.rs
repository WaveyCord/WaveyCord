//! A small PE file, built byte by byte.
use super::*;
use crate::engine::index::Index;

const BASE: usize = 0x1_4000_0000;
/// Where the file has the `PE` signature, the optional header and the sections.
const SIGNATURE: usize = 0x80;
const OPTIONAL: usize = SIGNATURE + 24;
const TABLE: usize = OPTIONAL + 240;

fn put(into: &mut [u8], at: usize, value: usize, size: usize) {
    into[at..at + size].copy_from_slice(&value.to_le_bytes()[..size]);
}

/// A program with two functions and a part of each, a text, two pointers, and a section
/// that is gone once loaded:
///
/// | Section  | Address | Size in memory | In the file    |
/// | -------- | ------- | -------------- | -------------- |
/// | `.text`  | 0x1000  | 0x20           | 0x400, 0x200   |
/// | `.rdata` | 0x2000  | 0x100          | 0x600, 0x200   |
/// | `.data`  | 0x3000  | 0x40           | 0x800, 0x10    |
/// | `.pdata` | 0x4000  | 48             | 0xa00, 0x200   |
/// | `.reloc` | 0x5000  | 0x10           | 0xc00, 0x200   |
fn program() -> Vec<u8> {
    let mut file = vec![0; 0xe00];
    file[..2].copy_from_slice(b"MZ");
    put(&mut file, 0x3c, SIGNATURE, 4);
    file[SIGNATURE..SIGNATURE + 4].copy_from_slice(b"PE\0\0");
    put(&mut file, SIGNATURE + 4, AMD64, 2);
    put(&mut file, SIGNATURE + 6, 5, 2);
    put(&mut file, SIGNATURE + 20, 240, 2);
    put(&mut file, OPTIONAL, PE32_PLUS, 2);
    put(&mut file, OPTIONAL + 24, BASE, 8);
    put(&mut file, OPTIONAL + 60, 0x400, 4);
    put(&mut file, OPTIONAL + 108, 16, 4);
    put(&mut file, OPTIONAL + 112 + FUNCTIONS * 8, 0x4000, 4);
    put(&mut file, OPTIONAL + 116 + FUNCTIONS * 8, 48, 4);
    let read = READABLE | 0x40;
    let sections = [
        (0x1000, 0x20, 0x400, 0x200, READABLE | EXECUTABLE | 0x20),
        (0x2000, 0x100, 0x600, 0x200, read),
        (0x3000, 0x40, 0x800, 0x10, read | WRITABLE),
        (0x4000, 48, 0xa00, 0x200, read),
        (0x5000, 0x10, 0xc00, 0x200, read | DISCARDABLE),
    ];
    for (index, (addr, size, offset, file_size, characteristics)) in
        sections.into_iter().enumerate()
    {
        let at = TABLE + index * 40;
        put(&mut file, at + 8, size, 4);
        put(&mut file, at + 12, addr, 4);
        put(&mut file, at + 16, file_size, 4);
        put(&mut file, at + 20, offset, 4);
        put(&mut file, at + 36, characteristics as usize, 4);
    }

    // Padding between the functions, which end with a return.
    file[0x400..0x420].fill(0xcc);
    for (start, end) in [(0x400, 0x40c), (0x410, 0x412), (0x418, 0x41a)] {
        file[start..end].fill(0x90);
        file[end - 1] = 0xc3;
    }
    file[0x600..0x605].copy_from_slice(b"hello");
    put(&mut file, 0x608, BASE + 0x1010, 8);
    // How a function is unwound, and how a part of an earlier one says so.
    file[0x640] = 1;
    file[0x644] = 1 | CHAINED;
    put(&mut file, 0x800, BASE + 0x2000, 8);
    let functions = [
        (0x1000, 0x1008, 0x2040),
        (0x1008, 0x100c, 0x2044),
        (0x1010, 0x1012, 0x2040),
        (0x1018, 0x101a, 0x2044),
    ];
    for (index, (start, end, unwind)) in functions.into_iter().enumerate() {
        let at = 0xa00 + index * ENTRY;
        put(&mut file, at, start, 4);
        put(&mut file, at + 4, end, 4);
        put(&mut file, at + 8, unwind, 4);
    }
    file
}

fn image() -> Image {
    Image::pe(program().leak()).unwrap()
}

#[test]
fn reads_sections_as_segments_where_the_program_asks_to_be() {
    let image = image();
    assert_eq!(image.base, BASE);
    // The one that is gone once loaded is left out.
    assert_eq!(image.segments.len(), 4);
    assert_eq!(image.read(BASE + 0x2000, 5), Some(&b"hello"[..]));
    assert_eq!(image.word(BASE + 0x2008), Some(BASE + 0x1010));
    assert!(image.is_code(BASE + 0x1000) && !image.is_code(BASE + 0x2000));
    assert!(image.read(BASE + 0x5000, 1).is_none());
}

#[test]
fn fills_what_the_file_does_not_hold_with_zeros() {
    let image = image();
    let data = image.segment(BASE + 0x3000).unwrap();
    assert!(data.writable() && !data.executable());
    assert_eq!(data.bytes.len(), 0x40);
    assert_eq!(image.word(BASE + 0x3000), Some(BASE + 0x2000));
    assert_eq!(image.read(BASE + 0x3010, 0x30), Some(&[0; 0x30][..]));
}

#[test]
fn joins_the_parts_of_a_function_that_follow_it() {
    let image = image();
    let Bounds::Ranges(ranges) = &image.bounds else {
        panic!("the table of functions was not read");
    };
    let expected = [(0x1000, 0x100c), (0x1010, 0x1012), (0x1018, 0x101a)];
    assert_eq!(
        *ranges,
        expected.map(|(start, end)| (BASE + start, BASE + end))
    );
    let index = Index::new(image).unwrap();
    assert_eq!(
        index.function(BASE + 0x1009),
        Some(BASE + 0x1000..BASE + 0x100c)
    );
    assert_eq!(index.function(BASE + 0x100d), None);
}

#[test]
fn says_nothing_of_functions_without_their_table() {
    let mut file = program();
    put(&mut file, OPTIONAL + 112 + FUNCTIONS * 8, 0, 4);
    let image = Image::pe(file.leak()).unwrap();
    assert!(matches!(image.bounds, Bounds::Unknown));
}

#[test]
fn refuses_other_programs() {
    let changed = |at: usize, value: usize| {
        let mut file = program();
        put(&mut file, at, value, 2);
        Image::pe(file.leak()).is_err()
    };
    // A 32-bit machine, and a 32-bit optional header.
    assert!(changed(SIGNATURE + 4, 0x14c));
    assert!(changed(OPTIONAL, 0x10b));
    assert!(changed(0, 0));
    assert!(Image::pe(program()[..TABLE + 39].to_vec().leak()).is_err());
    // A section that says it is where the file has nothing.
    let mut file = program();
    put(&mut file, TABLE + 20, 0xe00, 4);
    assert!(Image::pe(file.leak()).is_err());
}
