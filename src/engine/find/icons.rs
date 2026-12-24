//! The names of Discord's Mana icons, in the order of their ids.
use crate::engine::{index::Index, one};
use iced_x86::{Mnemonic, OpKind, Register};

/// The names come space separated in one string. Each place that reads one
/// passes that string with its length.
pub fn find(index: &Index) -> Result<Vec<String>, String> {
    let lists = index
        .text(b"A Accessibility Achievements ")
        .into_iter()
        .flat_map(|at| index.references(at).map(move |site| (at, site)))
        .filter_map(|(at, site)| Some((at, length_after(index, site)?)))
        .collect();
    let (at, length) = one(lists, "the list of icon names")?;
    let list = index
        .image
        .read(at, length)
        .and_then(|list| std::str::from_utf8(list).ok())
        .ok_or("the list of icon names is not text")?;
    Ok(list.split(' ').map(str::to_owned).collect())
}

/// The length put in `edx` right after the list's address is loaded at `site`.
fn length_after(index: &Index, site: usize) -> Option<usize> {
    index
        .code(site)
        .iter()
        .skip_while(|one| one.ip() as usize != site)
        .take(3)
        .find(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_register() == Register::EDX
                && one.op1_kind() == OpKind::Immediate32
        })
        .map(|one| one.immediate32() as usize)
}
