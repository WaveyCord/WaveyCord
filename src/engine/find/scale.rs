//! How large Discord draws everything, by the zoom that was chosen in its settings.
use crate::engine::{index::Index, one};
use iced_x86::{Mnemonic, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Scale {
    /// `read(key) -> f32`, of what a thread has for `key`.
    pub read: usize,
    pub key: usize,
}

/// A badge is 20 pixels by the scale, which each part of their row reads.
pub fn find(index: &Index) -> Result<Scale, String> {
    let read = index.search(0x10..0x30, |code| {
        code.len() > 6
            && code[3].mnemonic() == Mnemonic::Call
            && code[3].memory_base() == Register::RAX
            && code.iter().any(|one| {
                one.mnemonic() == Mnemonic::Movss
                    && one.op0_register() == Register::XMM0
                    && one.memory_base() == Register::RAX
                    && one.memory_displacement64() == 0
            })
    });
    // One of a few that read a number of a thread, but this one is read all over.
    let read = read
        .into_iter()
        .max_by_key(|&read| index.callers(read).len())
        .ok_or("could not find what reads the scale")?;
    let mut keys = BTreeSet::new();
    for user in index.users(b"badges-row") {
        let code = index.code(user);
        for (at, one) in code.iter().enumerate() {
            if index.callee(one) == Some(read) {
                let key = code[..at].iter().rev().take(4).find(|before| {
                    before.mnemonic() == Mnemonic::Lea && before.op0_register() == Register::RDI
                });
                keys.extend(key.map(|key| key.ip_rel_memory_address() as usize));
            }
        }
    }
    Ok(Scale {
        read,
        key: one(keys.into_iter().collect(), "the scale of badges")?,
    })
}
