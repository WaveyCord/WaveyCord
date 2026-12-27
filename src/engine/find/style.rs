//! Where a `StyleRefinement` keeps its fields, as Discord's own code to print one
//! names them.
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{Mnemonic, OpKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Style {
    /// Offsets of the two pointers from a `Div` to its style.
    pub path: [usize; 2],
    pub display: usize,
    pub gap: usize,
    pub padding: usize,
    pub size: usize,
    pub min_size: usize,
    pub basis: usize,
    pub grow: usize,
    pub shrink: usize,
    pub align_items: usize,
    pub justify_content: usize,
    pub font_style: usize,
    pub text_color: usize,
    pub position: usize,
    pub inset: usize,
    pub border_widths: usize,
    pub corner_radii: usize,
    pub background: usize,
    pub border_color: usize,
}

/// A field's offset and size, by name.
type Fields = HashMap<String, (usize, usize)>;

/// Reads the fields, and the way from a `Div` to them off its builders `flex` and
/// `flex_col`.
pub fn find(index: &Index, flex: usize, flex_col: usize) -> Result<Style, String> {
    let printed = |name: &str, known: &str| {
        index
            .users(name.as_bytes())
            .into_iter()
            .map(|function| fields(index, function))
            .find(|fields| fields.contains_key(known))
            .ok_or_else(|| format!("nothing prints a {name}"))
    };
    let sized = |fields: &Fields, name: &str, size: usize| match fields.get(name) {
        Some(&(offset, found)) if found == size => Ok(offset),
        found => Err(format!(
            "the style's {name} is not of {size} bytes: {found:?}"
        )),
    };
    let own = printed("StyleRefinement", "flex_direction")?;
    let texts = printed("TextStyleRefinement", "font_style")?;
    let (text, _) = *own.get("text").ok_or("the style has no text")?;
    let placed = |name: &str| {
        let field = own.get(name).map(|&(at, _)| at);
        field.ok_or_else(|| format!("the style has no {name}"))
    };
    let own = |name: &str, size: usize| sized(&own, name, size);
    let text = |name: &str, size: usize| sized(&texts, name, size).map(|at| text + at);
    let path = path(index, flex, own("display", 1)?)?;
    if self::path(index, flex_col, own("flex_direction", 1)?)? != path {
        return Err("builders reach a style in different ways".into());
    }
    Ok(Style {
        path,
        display: own("display", 1)?,
        gap: own("gap", 16)?,
        padding: own("padding", 32)?,
        size: own("size", 16)?,
        min_size: own("min_size", 16)?,
        basis: own("flex_basis", 8)?,
        grow: own("flex_grow", 8)?,
        shrink: own("flex_shrink", 8)?,
        align_items: own("align_items", 1)?,
        justify_content: own("justify_content", 1)?,
        font_style: text("font_style", 1)?,
        text_color: text("color", 20)?,
        position: own("position", 1)?,
        inset: own("inset", 32)?,
        border_widths: own("border_widths", 32)?,
        corner_radii: own("corner_radii", 32)?,
        background: placed("background")?,
        border_color: placed("border_color")?,
    })
}

/// The two pointers `builder` goes through, from the `Div` it is given, to set
/// the one byte at `field`.
fn path(index: &Index, builder: usize, field: usize) -> Result<[usize; 2], String> {
    let mut found = Vec::new();
    let code = index.code(builder);
    let loads = |at: usize| {
        let one = code.get(at)?;
        (one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Register
            && one.op1_kind() == OpKind::Memory
            && one.op0_register().size() == 8)
            .then_some(one)
    };
    let mut at = 0;
    trace(&code, |one, held| {
        if loads(at).is_some()
            && let Some(Value::Argument(1, first @ 0..)) = held.place(one)
            && let Some(second) = loads(at + 1)
            && second.memory_base() == one.op0_register()
            && let Some(set) = code.get(at + 2)
            && set.op0_kind() == OpKind::Memory
            && set.memory_size().size() == 1
            && set.memory_base() == second.op0_register()
            && set.memory_displacement64() as usize == field
        {
            found.push([first as usize, second.memory_displacement64() as usize]);
        }
        at += 1;
    });
    one(found, "the way from an element to its style")
}

/// The fields that `function` prints. Each is a call given the field's name, its
/// length, the field, and the methods to print it with.
fn fields(index: &Index, function: usize) -> Fields {
    let mut found = Fields::new();
    trace(&index.code(function), |one, held| {
        if index.callee(one).is_some()
            && let Some(Value::Address(name)) = held.argument(1)
            && let Some(Value::Number(length @ 1..64)) = held.argument(2)
            && let Some(Value::Argument(0, at @ 0..)) = held.argument(3)
            && let Some(Value::Address(methods)) = held.argument(4)
            && let Some(name) = index.image.read(name, length as usize)
            && let Ok(name) = std::str::from_utf8(name)
            && let Some(size) = index.image.word(methods + 8)
        {
            found.insert(name.to_owned(), (at as usize, size));
        }
    });
    found
}
