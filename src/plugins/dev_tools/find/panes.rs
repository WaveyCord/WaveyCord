//! What small text and panes that scroll are made with.
use crate::engine::{
    find::only_calling,
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::Mnemonic;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Panes {
    /// `text_style(out, div, style) -> out`.
    pub text_style: usize,
    /// `with_text(out, div, text) -> out`, which takes the text.
    pub with_text: usize,
    /// `named(out, div, id) -> out`, a box that is remembered from frame to frame.
    pub named: usize,
    /// `grow(out, named) -> out` and `least(out, named) -> out`: it has what room there is,
    /// however much is in it.
    pub grow: usize,
    pub least: usize,
    /// `scroll(out, named, window, app, place) -> out`.
    pub scroll: usize,
    /// `add(out, scrolling, div) -> out`.
    pub add: usize,
    /// `finish(out, scrolling) -> out`, with the bar at its side.
    pub finish: usize,
    /// `put(out, div, finished) -> out`.
    pub put: usize,
}

pub fn panes(index: &Index) -> Result<Panes, String> {
    let page = one(
        index.users(b"devtools-requests-bodies"),
        "the page of requests",
    )?;
    let panel = one(
        index.users(b"devtools-requests-detail-close"),
        "the details of a request",
    )?;
    // The details scroll below their tabs, in a pane that is named after them: it is made,
    // then what goes in it, a box with some room around it.
    let places = index.text(b"devtools-requests-detailPress");
    let code = index.code(panel);
    let named = code.iter().find(|one| {
        one.is_ip_rel_memory_operand() && places.contains(&(one.ip_rel_memory_address() as usize))
    });
    let named = named.ok_or("the pane of details not found")?.ip() as usize;
    let calls = index.calls(panel);
    let calls = calls.iter().filter(|call| call.0 > named);
    let calls = calls.map(|call| call.1).collect::<Vec<_>>();
    let [
        id,
        grow,
        least,
        scroll,
        new,
        _,
        _,
        _,
        _,
        _,
        fill,
        add,
        finish,
        put,
        ..,
    ] = calls[..]
    else {
        return Err("the pane of details is made another way".into());
    };
    let of_page = index.calls(page);
    let count = |callee: usize| of_page.iter().filter(|call| call.1 == callee).count();
    if count(new) < 4 || count(fill) < 3 {
        return Err("the pane of details has something else in it".into());
    }

    // The names of columns are texts in a style, by a function of their own.
    const COLUMNS: usize = 10;
    let mut heads = of_page.iter().map(|call| call.1).collect::<Vec<_>>();
    heads.retain(|&callee| count(callee) == COLUMNS && only_calling(index, callee, page));
    heads.sort_unstable();
    heads.dedup();
    let head = one(heads, "the names of the columns")?;
    let (mut styles, mut texts) = (Vec::new(), Vec::new());
    // After it returns is only what it does if something in it fails.
    let code = index.code(head);
    let end = code.iter().position(|one| one.mnemonic() == Mnemonic::Ret);
    trace(&code[..end.unwrap_or(code.len())], |one, held| {
        let Some(callee) = index.callee(one) else {
            return;
        };
        if held.argument(2) == Some(Value::Number(SMALL_BOLD.into())) {
            styles.push(callee);
        }
        if held.argument(0) == Some(Value::Argument(0, 0)) {
            texts.push(callee);
        }
    });
    Ok(Panes {
        text_style: one(styles, "what gives text a style")?,
        with_text: one(texts, "what puts text in a box")?,
        named: id,
        grow,
        least,
        scroll,
        add,
        finish,
        put,
    })
}

/// Mana's styles of text: 12 pixels, the same but bolder, and as code is.
pub const SMALL: u32 = 0x0c;
pub const SMALL_BOLD: u32 = 0x0e;
pub const CODE: u32 = 0x23;
