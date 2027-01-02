//! Locates the avatar crop zoom slider props builder and zoom setter.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind};
use serde::{Deserialize, Serialize};

/// Packed `(1.0_f32, 2.0_f32)` immediate written as slider min/max bounds.
const SLIDER_BOUNDS_IMM: u64 = 0x4000_0000_3f80_0000;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CropZoom {
    /// `slider_props(out, edit_image) -> out`.
    pub slider_props: usize,
    /// `set_zoom(state, zoom)`.
    pub set_zoom: usize,
}

/// Finds the zoom slider props builder and the zoom update function for the image crop tool.
pub fn find(index: &Index) -> Result<CropZoom, String> {
    let render = one(
        index.users(b"image-crop-zoom-slider"),
        "avatar crop zoom slider",
    )?;
    let slider_props = one(
        distinct_callees(index, render)
            .into_iter()
            .filter(|&callee| {
                index.code(callee).iter().any(|ins| {
                    (0..ins.op_count()).any(|op| ins.op_kind(op) == OpKind::Immediate64)
                        && ins.immediate64() == SLIDER_BOUNDS_IMM
                })
            })
            .collect(),
        "avatar crop zoom slider props",
    )?;
    let handler = one(
        unique_callers(index, slider_props)
            .into_iter()
            .filter(|&caller| caller != render)
            .collect(),
        "avatar crop zoom handler",
    )?;
    let set_zoom = one(
        distinct_callees(index, handler)
            .into_iter()
            .filter(|&callee| is_set_zoom(index, &index.code(callee)))
            .collect(),
        "avatar crop set_zoom",
    )?;
    Ok(CropZoom {
        slider_props,
        set_zoom,
    })
}

fn is_set_zoom(index: &Index, code: &[Instruction]) -> bool {
    let one_bits = 1.0_f32.to_bits();
    let two_bits = 2.0_f32.to_bits();
    let mut loads_one = false;
    let mut loads_two = false;
    let mut has_max = false;
    let mut has_min = false;
    for ins in code {
        match ins.mnemonic() {
            Mnemonic::Movss if ins.is_ip_rel_memory_operand() => {
                let addr = ins.ip_rel_memory_address() as usize;
                if let Some(bytes) = index.image.read(addr, 4)
                    && let Ok(array) = <[u8; 4]>::try_from(bytes)
                {
                    let bits = u32::from_le_bytes(array);
                    if bits == one_bits {
                        loads_one = true;
                    } else if bits == two_bits {
                        loads_two = true;
                    }
                }
            }
            Mnemonic::Maxss => has_max = true,
            Mnemonic::Minss => has_min = true,
            _ => {}
        }
    }
    loads_one && loads_two && has_max && has_min
}

fn unique_callers(index: &Index, target: usize) -> Vec<usize> {
    let mut callers: Vec<usize> = index
        .callers(target)
        .into_iter()
        .filter_map(|site| index.function(site))
        .map(|range| range.start)
        .collect();
    callers.sort_unstable();
    callers.dedup();
    callers
}

fn distinct_callees(index: &Index, function: usize) -> Vec<usize> {
    let mut callees: Vec<usize> = index
        .calls(function)
        .into_iter()
        .map(|(_, callee)| callee)
        .collect();
    callees.sort_unstable();
    callees.dedup();
    callees
}
