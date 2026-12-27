//! The running program, as dyld mapped it. Its pointers are written already.
use super::{FUNCTION_STARTS, HEADER, Image, Layout, MAGIC, Section, layout, number, starts};
use crate::engine::image::Bounds;

/// The type of a header that is the program itself, not a library.
const EXECUTABLE: usize = 2;

// `<mach-o/dyld.h>`.
unsafe extern "C" {
    fn _dyld_image_count() -> u32;
    fn _dyld_get_image_header(index: u32) -> *const u8;
    fn _dyld_get_image_vmaddr_slide(index: u32) -> isize;
}

impl Image {
    /// The running executable.
    pub fn loaded() -> Result<Self, String> {
        let (header, slide) = program().ok_or("the executable was not found among the images")?;
        // SAFETY: dyld keeps the header and the load commands after it mapped.
        let layout = unsafe {
            let fixed = std::slice::from_raw_parts(header, HEADER);
            let commands = number(fixed, 20, 4).map_err(|error| error.to_string())?;
            layout(std::slice::from_raw_parts(header, HEADER + commands))
        }
        .map_err(|error| error.to_string())?;
        read(&layout, slide)
    }
}

/// The header of the program, and by how much it was moved.
fn program() -> Option<(*const u8, usize)> {
    // SAFETY: only asks dyld what it has loaded.
    unsafe {
        (0.._dyld_image_count()).find_map(|index| {
            let header = _dyld_get_image_header(index);
            if header.is_null() {
                return None;
            }
            let fixed = std::slice::from_raw_parts(header, HEADER);
            (number(fixed, 0, 4).ok() == Some(MAGIC as usize)
                && number(fixed, 12, 4).ok() == Some(EXECUTABLE))
            .then(|| (header, _dyld_get_image_vmaddr_slide(index) as usize))
        })
    }
}

/// The sections and function starts of `layout`, moved by `slide`.
fn read(layout: &Layout, slide: usize) -> Result<Image, String> {
    let mut segments = Vec::new();
    for segment in layout.segments.iter().filter(|segment| segment.kept()) {
        let memory = |section: &Section| {
            let addr = section.addr.wrapping_add(slide) as *const u8;
            // SAFETY: a section of a readable segment that stays mapped.
            (segment.protection & 1 != 0)
                .then(|| unsafe { std::slice::from_raw_parts(addr, section.size) })
        };
        for part in segment.segments(memory) {
            let mut part = part.map_err(|error| error.to_string())?;
            part.addr = part.addr.wrapping_add(slide);
            segments.push(part);
        }
    }
    let base = layout.base.wrapping_add(slide);
    let bounds = match layout.function_starts {
        Some((offset, size)) => {
            // Where the linker's segment holds that part of the file.
            let linker = layout
                .segments
                .iter()
                .find(|one| {
                    offset
                        .checked_sub(one.offset)
                        .is_some_and(|at| at + size <= one.file_size)
                })
                .ok_or_else(|| format!("command {FUNCTION_STARTS:#x} is not mapped"))?;
            let at = linker.addr.wrapping_add(slide) + (offset - linker.offset);
            // SAFETY: within a mapped segment, as just checked.
            let data = unsafe { std::slice::from_raw_parts(at as *const u8, size) };
            starts(data, base).map_err(|error| error.to_string())?
        }
        None => Bounds::Unknown,
    };
    Ok(Image {
        base,
        segments,
        bounds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_in_memory_matches_the_file() {
        let running = Image::loaded().unwrap();
        let file = Image::open(&std::env::current_exe().unwrap()).unwrap();
        assert_eq!(running.segments.len(), file.segments.len());
        let slide = running.base.wrapping_sub(file.base);
        let (Bounds::Starts(moved), Bounds::Starts(starts)) = (running.bounds, file.bounds) else {
            panic!("this program says where its functions start");
        };
        let moved = moved.iter().map(|at| at.wrapping_sub(slide));
        assert!(moved.eq(starts.iter().copied()));
    }
}
