use crate::ui;
use phoenix_hook::image::Image;
use phoenix_sigs::{
    index::{Index, Isa, Op, flow},
    locate::{
        abi::{Abi, Arg::Scalar},
        settings,
    },
};
use std::{
    ffi::c_void,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
    },
};

type NameFn = unsafe extern "C" fn(*mut ui::SharedString, u8) -> *mut ui::SharedString;
type RenderFn = unsafe extern "C" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *const c_void,
    *mut c_void,
    *mut c_void,
) -> *mut c_void;
type PackedFn = unsafe extern "C" fn(*mut c_void, u32, *const [usize; 5]) -> *mut c_void;
type VisibilityFn = unsafe extern "C" fn(u8, u64) -> bool;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static PAGE: AtomicU8 = AtomicU8::new(0);
static OFFSET: AtomicUsize = AtomicUsize::new(0);
static NAME: OnceLock<NameFn> = OnceLock::new();
static RENDER: OnceLock<RenderFn> = OnceLock::new();
static PACKED: OnceLock<PackedFn> = OnceLock::new();
static VISIBILITY: [OnceLock<VisibilityFn>; 4] = [const { OnceLock::new() }; 4];

pub fn install() -> Result<(), String> {
    // The executable remains mapped for this process; scanning finishes before Discord starts.
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let image = unsafe { Image::loaded() }
        .into_iter()
        .find(|image| std::path::Path::new(&image.path) == executable)
        .ok_or("Phoenix image not found")?;
    let image = Box::leak(Box::new(image));
    let index = Index::new(image, Isa::HOST);
    let label = settings::settings_label(&index)?;
    let section = settings::settings_section(&index).or_else(|_| current_section(&index))?;
    let (page, mut visibility) = match settings::settings_visibility(&index) {
        Ok(guards) => {
            let page = guards.first().ok_or("no visibility guards")?.page();
            let functions = guards
                .iter()
                .map(|guard| {
                    index
                        .function(guard.cmp)
                        .map(|function| function.start)
                        .ok_or_else(|| "visibility function boundary missing".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            (page, functions)
        }
        Err(_) => {
            let tree = settings::settings_visibility_tree(&index)?;
            let functions = tree
                .patches
                .iter()
                .map(|patch| {
                    index
                        .function(patch.site)
                        .map(|function| function.start)
                        .ok_or_else(|| "visibility tree boundary missing".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            (tree.page, functions)
        }
    };
    visibility.sort_unstable();
    visibility.dedup();
    if visibility.is_empty() || visibility.len() > VISIBILITY.len() {
        return Err("unexpected number of settings visibility functions".into());
    }
    for &function in &visibility {
        Abi::plain(&[Scalar, Scalar]).check(&index, "settings visibility", function)?;
    }
    let symbols = ui::locate(&index)?;
    ui::initialize(symbols)?;
    PAGE.store(page, Ordering::Release);
    OFFSET.store(section.page_offset, Ordering::Release);

    // All locators and ABI layouts were checked before installing dormant detours.
    unsafe {
        let name = attach(image, label.func, name_detour as *const () as usize)?;
        NAME.set(std::mem::transmute::<usize, NameFn>(name))
            .map_err(|_| "title hook already installed")?;
        match section.args {
            settings::SectionArgs::Direct => {
                let original = attach(image, section.func, render_detour as *const () as usize)?;
                RENDER
                    .set(std::mem::transmute::<usize, RenderFn>(original))
                    .map_err(|_| "render hook already installed")?;
            }
            settings::SectionArgs::Packed => {
                let original = attach(image, section.func, packed_detour as *const () as usize)?;
                PACKED
                    .set(std::mem::transmute::<usize, PackedFn>(original))
                    .map_err(|_| "render hook already installed")?;
            }
        }
        let detours: [VisibilityFn; 4] = [
            visibility_detour::<0>,
            visibility_detour::<1>,
            visibility_detour::<2>,
            visibility_detour::<3>,
        ];
        for (slot, function) in visibility.into_iter().enumerate() {
            let original = image
                .hook_entry(function, detours[slot] as *const () as usize)
                .map_err(|error| error.to_string())?;
            VISIBILITY[slot]
                .set(std::mem::transmute::<usize, VisibilityFn>(original))
                .map_err(|_| "visibility hook already installed")?;
        }
    }
    ACTIVE.store(true, Ordering::Release);
    eprintln!("[waveycord] Using native page {page}; local staff settings are visible.");
    Ok(())
}

fn current_section(index: &Index<'_>) -> Result<settings::Section, String> {
    let function = index
        .literal(b"family-center-loading")
        .one("settings loading panel")?;
    if ![b"accessibility-loading".as_slice(), b"billing-loading"]
        .iter()
        .all(|label| {
            function
                .loads()
                .iter()
                .any(|&address| index.image.read(address, label.len()) == Some(*label))
        })
    {
        return Err("settings loading panels no longer share a renderer".into());
    }
    let steps = function.head(180);
    let argument = index
        .isa
        .slot_arg(1)
        .ok_or("packed settings arguments unavailable")?;
    let mut state_loads = Vec::new();
    flow::follow(index.isa, &steps, argument, |step, holds| {
        if let Op::Load {
            reg,
            base,
            offset: 0,
            size: 8,
        } = step.op
            && holds(base)
        {
            state_loads.push((reg, step.at));
        }
    });
    let mut offsets = Vec::new();
    for (register, at) in state_loads {
        let start = steps.partition_point(|step| step.at <= at);
        flow::follow(index.isa, &steps[start..], register, |step, holds| {
            if let Op::Load {
                base,
                offset,
                size: 1,
                ..
            }
            | Op::CmpMem {
                base,
                offset,
                size: 1,
                ..
            } = step.op
                && holds(base)
                && (0x100..0x2000).contains(&offset)
            {
                offsets.push(offset as usize);
            }
        });
    }
    offsets.sort_unstable();
    offsets.dedup();
    let [page_offset] = offsets.as_slice() else {
        return Err("settings page state load is ambiguous".into());
    };
    Ok(settings::Section {
        func: function.start,
        page_offset: *page_offset,
        args: settings::SectionArgs::Packed,
    })
}

unsafe fn attach(image: &Image<'static>, target: usize, detour: usize) -> Result<usize, String> {
    // Discovery established the function boundary; each call site supplies its decoded ABI.
    #[cfg(target_arch = "aarch64")]
    let original = unsafe { image.hook_sret_entry(target, detour, None) };
    #[cfg(target_arch = "x86_64")]
    let original = unsafe { image.hook_entry(target, detour) };
    original.map_err(|error| error.to_string())
}

unsafe extern "C" fn visibility_detour<const SLOT: usize>(page: u8, flags: u64) -> bool {
    ACTIVE.load(Ordering::Acquire) || unsafe { VISIBILITY[SLOT].get().unwrap()(page, flags) }
}

unsafe extern "C" fn name_detour(out: *mut ui::SharedString, page: u8) -> *mut ui::SharedString {
    if ACTIVE.load(Ordering::Acquire) && page == PAGE.load(Ordering::Acquire) {
        unsafe { out.write(ui::SharedString::new("Waveycord")) };
        return out;
    }
    unsafe { NAME.get().unwrap()(out, page) }
}

unsafe fn is_waveycord_page(out: *mut c_void, state: *mut c_void) -> bool {
    if !ACTIVE.load(Ordering::Acquire) || state.is_null() || out.is_null() {
        return false;
    }
    // The section locator decoded this byte in HostState; Discord owns it for this render.
    if unsafe { *state.cast::<u8>().add(OFFSET.load(Ordering::Acquire)) }
        != PAGE.load(Ordering::Acquire)
    {
        return false;
    }
    true
}

unsafe extern "C" fn render_detour(
    out: *mut c_void,
    state: *mut c_void,
    data: *mut c_void,
    vtable: *const c_void,
    window: *mut c_void,
    context: *mut c_void,
) -> *mut c_void {
    if unsafe { is_waveycord_page(out, state) } {
        let mut native = ui::AnyElement([0; phoenix_sigs::layout::ANY_ELEMENT]);
        unsafe {
            RENDER.get().unwrap()(
                (&raw mut native).cast(),
                state,
                data,
                vtable,
                window,
                context,
            );
            ui::render(out, &raw mut native, window);
        }
        return out;
    }
    unsafe { RENDER.get().unwrap()(out, state, data, vtable, window, context) }
}

unsafe extern "C" fn packed_detour(
    out: *mut c_void,
    span: u32,
    args: *const [usize; 5],
) -> *mut c_void {
    if !args.is_null() && unsafe { is_waveycord_page(out, (*args)[0] as *mut c_void) } {
        let mut native = ui::AnyElement([0; phoenix_sigs::layout::ANY_ELEMENT]);
        unsafe {
            PACKED.get().unwrap()((&raw mut native).cast(), span, args);
            // Packed in the direct render's order: state, data, vtable, window, context.
            ui::render(out, &raw mut native, (*args)[3] as *const c_void);
        }
        return out;
    }
    unsafe { PACKED.get().unwrap()(out, span, args) }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn original_visibility(page: u8, flags: u64) -> bool {
        page == 7 && flags == 123
    }

    #[test]
    fn inactive_visibility_preserves_the_original_and_activation_opens_local_pages() {
        VISIBILITY[0].set(original_visibility).unwrap();
        assert!(unsafe { visibility_detour::<0>(7, 123) });
        assert!(!unsafe { visibility_detour::<0>(22, 0) });
        ACTIVE.store(true, Ordering::Release);
        assert!(unsafe { visibility_detour::<0>(22, 0) });
        ACTIVE.store(false, Ordering::Release);
        assert!(!unsafe { visibility_detour::<0>(22, 0) });
    }
}
