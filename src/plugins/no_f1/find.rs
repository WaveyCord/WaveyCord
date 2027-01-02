//! Locates the length words of the `TOGGLE_HELP` keybind combo slices.
use crate::engine::{Query, index::Index, one};
use serde::{Deserialize, Serialize};

const TOGGLE_HELP: &[u8] = b"TOGGLE_HELP";
const MOD_SHIFT_H: &[u8] = b"mod+shift+h";
const F1: &[u8] = b"f1";
const RUNTIME_COMBOS_OFF: usize = 0x18;
const DISPLAY_COMBOS_OFF: usize = 0x10;

/// Addresses of the combo slice length fields whose low byte drops from 2 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keybinds {
    pub runtime: usize,
    pub display: usize,
}

pub fn find(index: &Index) -> Result<Keybinds, String> {
    let mut runtime = Vec::new();
    let mut display = Vec::new();

    for va in index.text(TOGGLE_HELP) {
        for slot in index.words(va) {
            let Some(name_len_at) = slot.checked_add(8) else {
                continue;
            };
            if index.image.word(name_len_at) != Some(TOGGLE_HELP.len()) {
                continue;
            }
            for combos_off in [RUNTIME_COMBOS_OFF, DISPLAY_COMBOS_OFF] {
                let Some(combos_at) = slot.checked_add(combos_off) else {
                    continue;
                };
                let Some(len_at) = combos_at.checked_add(8) else {
                    continue;
                };
                let Some(combos_ptr) = index.image.word(combos_at) else {
                    continue;
                };
                if index.image.word(len_at) != Some(2) {
                    continue;
                }
                if !matches_help_combos(Query::new(index), combos_ptr) {
                    continue;
                }
                if combos_off == RUNTIME_COMBOS_OFF {
                    runtime.push(len_at);
                } else {
                    display.push(len_at);
                }
            }
        }
    }

    Ok(Keybinds {
        runtime: one(runtime, "runtime F1 help keybind")?,
        display: one(display, "display F1 help keybind")?,
    })
}

fn matches_help_combos(query: Query<'_>, combos_ptr: usize) -> bool {
    let Some(first) = query.read_slice(combos_ptr) else {
        return false;
    };
    let Some(second_at) = combos_ptr.checked_add(16) else {
        return false;
    };
    let Some(second) = query.read_slice(second_at) else {
        return false;
    };
    is_help_combos(first, second)
}

pub(super) fn is_help_combos(first: &[u8], second: &[u8]) -> bool {
    first == MOD_SHIFT_H && second == F1
}
