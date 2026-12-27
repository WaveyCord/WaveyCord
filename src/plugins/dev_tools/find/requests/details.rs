//! What makes the pages of the details of a request.
use crate::engine::{
    find::{names_source, only_calling},
    index::Index,
    one,
};
use iced_x86::{Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Details {
    /// The calls of `headers(out, context, headers, length) -> out`, of the answer and of the
    /// request.
    pub headers: [usize; 2],
    /// The calls of `add(out, box, list) -> out` that each of them goes in by.
    pub added: [usize; 2],
    /// The calls of `body(out, page, text, more, context) -> out`, of the answer and of the
    /// request. They take the text over.
    pub bodies: [usize; 2],
}

pub fn details(index: &Index) -> Result<Details, String> {
    let panel = one(
        index.users(b"devtools-requests-detail-close"),
        "the details of a request",
    )?;
    let (calls, code) = (index.calls(panel), index.code(panel));
    // What is called twice, by where that is.
    let mut twice = BTreeMap::<usize, Vec<usize>>::new();
    for &(site, callee) in &calls {
        twice.entry(callee).or_default().push(site);
    }
    twice.retain(|_, sites| sites.len() == 2);

    let titles = [&b"Response headers"[..], b"Request headers"].map(|title| {
        let texts = index.text(title);
        code.iter()
            .find(|one| {
                one.is_ip_rel_memory_operand()
                    && texts.contains(&(one.ip_rel_memory_address() as usize))
            })
            .map(|one| one.ip() as usize)
    });
    let [Some(answer), Some(request)] = titles else {
        return Err("the titles over the headers not found".into());
    };
    // One of them after each title, with nothing else that is called twice as near.
    let after = |callee: &usize| {
        let [first, second] = twice[callee][..] else {
            return false;
        };
        (answer..request).contains(&first)
            && (request..request + (request - answer)).contains(&second)
    };
    let headers = one(
        twice.keys().copied().filter(after).collect(),
        "what lists headers",
    )?;

    let headers: [usize; 2] = twice[&headers][..].try_into().map_err(|_| "headers")?;
    let next = |site: usize| calls.iter().find(|call| call.0 > site);
    let added = match headers.map(next) {
        [Some(answer), Some(request)] if answer.1 == request.1 => [answer.0, request.0],
        _ => return Err("where the headers go not found".into()),
    };

    // Each is of another field of the page, right before.
    let field = |site: &usize| {
        let at = code.iter().position(|one| one.ip() as usize == *site)?;
        let fields = code[..at].iter().rev().take(20).filter(|one| {
            one.mnemonic() == Mnemonic::Lea
                && one.op1_kind() == OpKind::Memory
                && one.op0_register() == Register::RSI
                && ![Register::RSP, Register::RIP].contains(&one.memory_base())
        });
        fields.map(|one| one.memory_displacement64()).next()
    };
    let ours = |callee: usize| {
        only_calling(index, callee, panel)
            && names_source(index, callee, "/devtools/panels/requests.rs")
    };
    let bodies = twice.iter().filter(|(callee, _)| ours(**callee));
    let bodies = bodies.filter_map(|(_, sites)| {
        let mut sites = [(field(&sites[0])?, sites[0]), (field(&sites[1])?, sites[1])];
        // What is sent is kept before what comes back, a text further.
        sites.sort_unstable();
        (sites[1].0 == sites[0].0 + 24).then(|| [sites[1].1, sites[0].1])
    });
    Ok(Details {
        headers,
        added,
        bodies: one(bodies.collect(), "what shows a body")?,
    })
}
