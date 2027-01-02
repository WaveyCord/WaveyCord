//! What small text and panes that scroll are made with.
use crate::engine::{
    Query,
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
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
    /// `scroll(out, named, window, app, place) -> out`, or with three leading flags
    /// `(out, named, false, false, true, window, app, place) -> out` when `scroll_flags` is set.
    pub scroll: usize,
    pub scroll_flags: bool,
    /// `add(out, scrolling, div) -> out`.
    pub add: usize,
    /// `finish(out, scrolling) -> out`, with the bar at its side.
    pub finish: usize,
    /// `put(out, div, finished) -> out`.
    pub put: usize,
}

pub fn panes(index: &Index) -> Result<Panes, String> {
    let query = Query::new(index);
    let page = query.unique_user(b"devtools-requests-bodies", "the page of requests")?;
    let panel = query.unique_user(
        b"devtools-requests-detail-close",
        "the details of a request",
    )?;
    // The details scroll below their tabs, in a pane that is named after them: it is made,
    // then what goes in it, a box with some room around it.
    let named = query
        .string_ref_ip(panel, b"devtools-requests-detailPress")
        .ok_or("the pane of details not found")?;
    let calls = query.callees_after(panel, named);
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
    heads.retain(|&callee| count(callee) == COLUMNS && query.only_calling(callee, page));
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
        scroll_flags: reads_r9(&index.code(scroll)),
        add,
        finish,
        put,
    })
}

/// Whether `code` reads `r9` as an input argument before overwriting it or calling out.
fn reads_r9(code: &[Instruction]) -> bool {
    for one in code {
        match one.mnemonic() {
            Mnemonic::Call | Mnemonic::Jmp | Mnemonic::Ret => return false,
            _ => {}
        }
        let reads = (one.op1_kind() == OpKind::Register && one.op1_register() == Register::R9)
            || one.memory_base() == Register::R9
            || one.memory_index() == Register::R9;
        if reads {
            return true;
        }
        if one.op0_kind() == OpKind::Register
            && matches!(one.op0_register(), Register::R9 | Register::R9D)
            && matches!(
                one.mnemonic(),
                Mnemonic::Mov | Mnemonic::Xor | Mnemonic::Lea
            )
        {
            return false;
        }
    }
    false
}

/// Mana's styles of text: 12 pixels, the same but bolder, and as code is.
pub const SMALL: u32 = 0x0c;
pub const SMALL_BOLD: u32 = 0x0e;
pub const CODE: u32 = 0x23;
