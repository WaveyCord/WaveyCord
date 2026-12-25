//! What puts Discord's page of experiments together.
use crate::engine::{index::Index, one};
use iced_x86::Mnemonic;

/// `page(name, length, content, ...) -> node`, whose content is a node.
pub fn find(index: &Index) -> Result<usize, String> {
    const NAME: &[u8] = b"experiments-page";
    let user = one(index.users(NAME), "the page of experiments")?;
    let code = index.code(user);
    let named = |at: usize| index.image.read(at, NAME.len()) == Some(NAME);
    let at = code.iter().position(|one| {
        one.mnemonic() == Mnemonic::Lea
            && one.is_ip_rel_memory_operand()
            && named(one.ip_rel_memory_address() as usize)
    });
    let after = at.map_or(&[][..], |at| &code[at..code.len().min(at + 14)]);
    let page = after
        .iter()
        .find_map(|one| index.callee(one))
        .ok_or("the page of experiments has no content")?;
    // Its content is only known to be a node where this page is made.
    if index.callers(page).len() != 1 {
        return Err("the page of experiments is made like others".into());
    }
    Ok(page)
}
