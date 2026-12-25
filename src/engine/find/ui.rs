//! The builders of GPUI and Mana elements, found around the "upload logs" row of
//! Discord's settings, which uses most of them in plain sight.
use super::{
    inline::{self, Inline},
    style::{self, Style},
};
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use std::collections::BTreeMap;

/// More than a `Div` takes, which is checked, and more than any other builder's
/// type does.
pub const DIV: usize = 0x100;
pub const SCRATCH: usize = 0x800;
pub const ANY_ELEMENT: usize = 0x20;

#[derive(Debug)]
pub struct Ui {
    /// A `&Location`, which builders take to say who called them.
    pub caller: usize,
    pub div_new: usize,
    pub div_flex: usize,
    pub div_flex_col: usize,
    pub div_child_div: usize,
    pub div_into_any: usize,
    /// `push(&mut children, element)`, and where a `Div` keeps its children.
    pub push: usize,
    pub children: usize,
    /// `block(out, &title, &description) -> out`.
    pub text_block: usize,
    /// `text(out, style: u32, &string, &Location) -> out`, Mana's text, and the style
    /// that a row's title has.
    pub text_styled: usize,
    pub title: u32,
    /// `muted(out, &string) -> out`, the same for its description.
    pub text_muted: usize,
    /// `Div::child::<Text>(out, &mut parent, &mut text) -> out`.
    pub child_text: usize,
    /// These three only add to a page, which does without what is not found.
    pub style: Option<Style>,
    pub listen: Option<Listen>,
    pub controls: Option<Controls>,
    pub paint: Option<Paint>,
    pub inline: Option<Inline>,
}

/// How Discord paints a box, and some of its theme's colors, as `0xRRGGBBAA`. All are
/// see-through, which suits light themes and dark ones.
#[derive(Debug)]
pub struct Paint {
    /// `background(out, div, color) -> out`, and the same for its border.
    pub background: usize,
    pub border: usize,
    pub surface: u32,
    pub outline: u32,
    /// Laid over what is behind a modal.
    pub scrim: u32,
}

/// How to listen for presses on a `Div`.
#[derive(Debug)]
pub struct Listen {
    /// Where a `Div`'s `Interactivity` has its `Vec` of mouse-down listeners.
    pub listeners: usize,
    /// Makes room in that `Vec` for one more.
    pub grow: usize,
    /// `is_hovered(&Hitbox, &Window) -> bool`.
    pub hovered: usize,
}

/// Discord's button, the settings row that holds one, and its switch.
#[derive(Debug)]
pub struct Controls {
    /// `Button::new(out, id, length, &label) -> out`.
    pub button_new: usize,
    /// The button's `Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>`.
    pub on_click: usize,
    /// `Div::child::<Button>(out, &mut parent, &mut button) -> out`.
    pub child: usize,
    /// `SwitchIndicator::into_any(out, &mut switch, &Location) -> out`.
    pub switch_into_any: usize,
    pub looks: Option<Looks>,
}

/// How a button keeps its looks.
#[derive(Clone, Copy, Debug)]
pub struct Looks {
    /// `Button::icon_only(out, id, length, icon: u32, &label) -> out`.
    pub icon_new: usize,
    /// A byte each: which style it has, and which of three sizes.
    pub style: usize,
    pub size: usize,
    /// Whether it has a background of its own, a `u32`, then the three colors of
    /// that: at rest, hovered and pressed. Its border's come right after.
    pub background: usize,
    /// A `u32` for the size of its icon, out of Mana's own.
    pub icon_size: usize,
}

/// From one `u32` that tells whether a button has colors of its own to the next.
pub const COLORS: usize = 0x10;

pub fn find(index: &Index) -> Result<Ui, String> {
    const LABEL: &[u8] = b"phoenix-upload-logs";
    let logs = one(index.users(LABEL), "the upload logs row")?;
    let label = index
        .text(LABEL)
        .into_iter()
        .flat_map(|at| index.references(at))
        .find(|&site| index.function(site).is_some_and(|own| own.start == logs))
        .ok_or("the upload logs row loads no label")?;
    let calls = index.calls(logs);
    let (columns, caller) = columns(index, logs, &calls)?;
    let [div_new, div_flex, div_flex_col] = columns;

    // The row is built after its button, and starts with a column of its own.
    let after = calls.iter().filter(|(site, _)| *site > label);
    let rows = after
        .clone()
        .map(|&(_, callee)| callee)
        .filter(|&callee| {
            let calls = index.calls(callee);
            calls.first().is_some_and(|call| call.1 == div_new)
                && calls.iter().take(4).any(|call| call.1 == div_flex)
        })
        .collect();
    let action_row = one(rows, "the settings row's builder")?;
    let row = called(index, action_row);
    // It puts the text block in the first column before it starts a second.
    let second = row
        .iter()
        .skip(1)
        .position(|&call| call == div_new)
        .map(|at| at + 1)
        .filter(|&at| at >= 4)
        .ok_or("the settings row has no second column")?;
    let (div_child_div, text_block) = (row[second - 1], row[second - 4]);
    if !row[second..].contains(&div_child_div) {
        return Err("the settings row puts its columns together differently".into());
    }
    for builder in [div_new, div_child_div, text_block] {
        let extent = written(index, builder, 0, 2);
        if extent == 0 || extent > DIV {
            return Err(format!("the {extent:#x} bytes of {builder:#x} do not fit"));
        }
    }
    let (push, children) = push(index, div_child_div)?;
    // The block adds a title, then a muted description: what it calls twice
    // first adds text, and what precedes that builds the text to add.
    let block = called(index, text_block);
    let (text_title, text_muted, child_text) = block
        .iter()
        .enumerate()
        .find_map(|(at, call)| {
            let again = at + 1 + block[at + 1..].iter().position(|other| other == call)?;
            Some((block[at.checked_sub(1)?], block[again - 1], *call))
        })
        .ok_or("the text block adds no two texts")?;
    let kept = |what: &str, error: String| eprintln!("[waveycord] {what} unavailable: {error}");
    let mut title = None;
    trace(&index.code(text_block), |one, held| {
        if index.callee(one) == Some(text_title)
            && let Some(Value::Number(style)) = held.argument(1)
            && matches!(held.argument(2), Some(Value::Stack(_)))
            && let Some(Value::Address(caller)) = held.argument(3)
            && index.location(caller).is_some()
        {
            title = u32::try_from(style).ok();
        }
    });
    let title = title.ok_or("a title's text is made in another way")?;
    let style = style::find(index, div_flex, div_flex_col)
        .map_err(|error| kept("Styling", error))
        .ok();
    let listen = style.as_ref().and_then(|style| {
        listen(index, style.path)
            .map_err(|error| kept("Page clicks", error))
            .ok()
    });
    let setters = after
        .map(|&(_, callee)| callee)
        .take_while(|&callee| callee != action_row)
        .collect::<Vec<_>>();
    Ok(Ui {
        caller,
        div_new,
        div_flex,
        div_flex_col,
        div_child_div,
        div_into_any: into_any(index, action_row)?,
        push,
        children,
        text_block,
        text_styled: text_title,
        title,
        text_muted,
        child_text,
        paint: style.as_ref().and_then(|style| {
            paint(index, div_child_div, style)
                .map_err(|error| kept("Cards", error))
                .ok()
        }),
        style,
        listen,
        controls: controls(index, &setters, action_row, div_child_div)
            .map_err(|error| kept("Buttons and switches", error))
            .ok(),
        inline: inline::find(index, text_title, text_muted, title)
            .map_err(|error| kept("Icons and links in text", error))
            .ok(),
    })
}

/// Everything the function at `function` calls, in the order of its code.
fn called(index: &Index, function: usize) -> Vec<usize> {
    let calls = index.calls(function);
    calls.into_iter().map(|(_, callee)| callee).collect()
}

/// `Div::new`, `flex` and `flex_col`, which the row calls one after the other for
/// each of its columns, and the location it hands the first.
fn columns(
    index: &Index,
    logs: usize,
    calls: &[(usize, usize)],
) -> Result<([usize; 3], usize), String> {
    let code = index.code(logs);
    let located = |from: usize, to: usize| {
        code.iter()
            .filter(|one| (from..to).contains(&(one.ip() as usize)))
            .filter(|one| one.is_ip_rel_memory_operand())
            .map(|one| one.ip_rel_memory_address() as usize)
            .find(|&at| index.location(at).is_some())
    };
    let mut seen = BTreeMap::<[usize; 3], (usize, usize)>::new();
    let mut from = logs;
    for three in calls.windows(3) {
        if let Some(location) = located(from, three[0].0) {
            seen.entry([three[0].1, three[1].1, three[2].1])
                .or_insert((0, location))
                .0 += 1;
        }
        from = three[0].0;
    }
    let found = seen
        .into_iter()
        .filter(|(_, (count, _))| *count >= 2)
        .map(|(columns, (_, location))| (columns, location))
        .collect();
    one(found, "the builders of a column")
}

/// What turns a `Div` into an element: mostly the next thing done with a row.
fn into_any(index: &Index, action_row: usize) -> Result<usize, String> {
    let mut next = BTreeMap::<usize, usize>::new();
    for site in index.callers(action_row) {
        let calls = index.function(site).map(|own| index.calls(own.start));
        if let Some((_, callee)) = calls.into_iter().flatten().find(|(after, _)| *after > site) {
            *next.entry(callee).or_default() += 1;
        }
    }
    let most = next.values().copied().max().unwrap_or_default();
    let found = next.into_iter().filter(|(_, count)| *count == most);
    one(
        found.map(|(callee, _)| callee).collect(),
        "the builder of an element",
    )
}

/// How many bytes `function` writes to its argument `out`, looking into what it
/// calls `depth` deep.
fn written(index: &Index, function: usize, out: usize, depth: usize) -> usize {
    let mut extent = 0;
    let mut deeper = Vec::new();
    trace(&index.code(function), |one, held| {
        let within = |value| match value {
            Some(Value::Argument(number, at)) if number == out => usize::try_from(at).ok(),
            _ => None,
        };
        if matches!(
            one.flow_control(),
            FlowControl::Call | FlowControl::IndirectCall
        ) {
            if let Some(at) = within(held.argument(0))
                && let Some(Value::Number(length)) = held.argument(2)
            {
                // A copy of that many bytes.
                extent = extent.max(at + length as usize);
            } else if depth > 0
                && let Some(callee) = index.callee(one)
            {
                for number in 0..6 {
                    if let Some(at) = within(held.argument(number)) {
                        deeper.push((callee, number, at));
                    }
                }
            }
        } else if one.op_count() > 0
            && one.op0_kind() == OpKind::Memory
            && one.mnemonic() != Mnemonic::Cmp
            && let Some(at) = within(held.place(one))
        {
            extent = extent.max(at + one.memory_size().size());
        }
    });
    for (callee, number, at) in deeper {
        let inner = written(index, callee, number, depth - 1);
        if inner > 0 {
            extent = extent.max(at + inner);
        }
    }
    extent
}

/// What `Div::child` hands the parent's children first, and where they are.
fn push(index: &Index, child: usize) -> Result<(usize, usize), String> {
    let mut found = Vec::new();
    trace(&index.code(child), |one, held| {
        if let Some(Value::Argument(1, at @ 1..)) = held.argument(0)
            && let Some(callee) = index.callee(one)
            && one.flow_control() != FlowControl::UnconditionalBranch
            && at as usize + 24 <= DIV
        {
            found.push((callee, at as usize));
        }
    });
    one(found, "the function that adds a child")
}

fn listen(index: &Index, path: [usize; 2]) -> Result<Listen, String> {
    /// The most code it takes to add a listener.
    const LONGEST: usize = 0x200;
    let grow = one(
        index
            .search(1..0x30, |code| {
                let number = |register, value| {
                    code.iter().any(|one| {
                        one.mnemonic() == Mnemonic::Mov
                            && one.op0_register() == register
                            && one.op1_kind() == OpKind::Immediate32
                            && one.immediate32() == value
                    })
                };
                // Room for one more, aligned to 8, of 16 bytes.
                number(Register::EDX, 1) && number(Register::ECX, 8) && number(Register::R8D, 0x10)
            })
            .into_iter()
            .map(|grow| (std::cmp::Reverse(index.callers(grow).len()), grow))
            .min()
            .into_iter()
            .collect(),
        "the function that grows a list of listeners",
    )?
    .1;
    // `Interactivity`'s own functions take it first. More of them listen for
    // presses than for anything else.
    let mut lists = BTreeMap::<usize, usize>::new();
    for site in index.callers(grow) {
        if index.function(site).is_none_or(|own| own.len() > LONGEST) {
            continue;
        }
        trace(&index.code(site), |one, held| {
            if one.ip() as usize == site
                && let Some(Value::Argument(0, at)) = held.argument(0)
                && let Ok(at) = usize::try_from(at)
                && at < path[1]
            {
                *lists.entry(at).or_default() += 1;
            }
        });
    }
    let listeners = lists
        .iter()
        .max_by_key(|(_, count)| **count)
        .map(|(&at, _)| at)
        .ok_or("no element listens for presses")?;
    let hovered = index
        .search(0x60..0x200, compares_hitbox)
        .into_iter()
        .max_by_key(|&function| index.callers(function).len())
        .ok_or("the function that tests a hitbox not found")?;
    Ok(Listen {
        listeners,
        grow,
        hovered,
    })
}

fn paint(index: &Index, child: usize, style: &Style) -> Result<Paint, String> {
    let sizes = |code: &[Instruction]| {
        code.iter()
            .filter(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_register() == Register::EDX
                    && one.op1_kind() == OpKind::Immediate32
            })
            .map(Instruction::immediate32)
            .next_back()
    };
    let div = sizes(&index.code(child)).ok_or("the size of a box is unknown")?;
    // Each moves the box, converts the color it is given, and sets that.
    let painters = index.search(0x30..0xC0, |code| {
        let keeps_color = code.iter().take(8).any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Register
                && one.op1_register() == Register::EDX
        });
        keeps_color && sizes(code) == Some(div)
    });
    let writes = |function: usize, at: usize| {
        index.code(function).iter().any(|one| {
            one.op_count() > 1
                && one.op0_kind() == OpKind::Memory
                && one.memory_base() != Register::RSP
                && one.memory_displacement64() as usize == at
        })
    };
    let painter = |at: usize, what: &str| {
        painters
            .iter()
            .copied()
            .filter(|&function| {
                let calls = index.calls(function);
                // The first may be a copy, which is another library's.
                calls.iter().take(3).any(|&(_, callee)| writes(callee, at))
            })
            .max_by_key(|&function| index.callers(function).len())
            .ok_or_else(|| format!("what sets a box's {what} not found"))
    };
    Ok(Paint {
        background: painter(style.background, "background")?,
        border: painter(style.border_color, "border")?,
        surface: color(index, "background-mod-subtle")?,
        outline: color(index, "card-border-default")?,
        scrim: color(index, "background-scrim")?,
    })
}

/// What most of the themes that Discord comes with have for `name`.
fn color(index: &Index, name: &str) -> Result<u32, String> {
    let key = format!("\"{name}\": \"#");
    let mut colors = BTreeMap::<u32, usize>::new();
    for at in index.text(key.as_bytes()) {
        let digits = index.image.read(at + key.len(), 8);
        let color = digits
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u32::from_str_radix(digits, 16).ok());
        if let Some(color) = color {
            *colors.entry(color).or_default() += 1;
        }
    }
    colors
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(color, _)| color)
        .ok_or_else(|| format!("no theme has {name}"))
}

/// Whether `code` starts as the test of a hitbox does: against the one that has
/// captured the pointer, if the window has one.
fn compares_hitbox(code: &[Instruction]) -> bool {
    let [id, captured, rest @ ..] = code else {
        return false;
    };
    id.mnemonic() == Mnemonic::Mov
        && id.op1_kind() == OpKind::Memory
        && id.memory_base() == Register::RDI
        && id.memory_displacement64() == 0
        && captured.mnemonic() == Mnemonic::Cmp
        && captured.memory_base() == Register::RSI
        && captured.op1_kind() != OpKind::Register
        && rest.iter().take(4).any(|one| {
            one.mnemonic() == Mnemonic::Cmp
                && one.memory_base() == Register::RSI
                && one.memory_displacement64() == captured.memory_displacement64() + 8
                && one.op1_register() == id.op0_register()
        })
}

/// Where `code` keeps a handler: `on_click` stores the boxed one, then the address of
/// its methods.
pub(super) fn handler(index: &Index, code: &[Instruction]) -> Option<usize> {
    /// Where a handler's method table holds its call: past drop, size, align and
    /// the two other ways to call it.
    const CALL: usize = 0x28;
    code.windows(2).find_map(|two| {
        let methods = two[0].is_ip_rel_memory_operand()
            && two[0].mnemonic() == Mnemonic::Lea
            && index
                .image
                .word(two[0].ip_rel_memory_address() as usize + CALL)
                .is_some_and(|call| index.image.is_code(call));
        let stored = two[1].mnemonic() == Mnemonic::Mov
            && two[1].op0_kind() == OpKind::Memory
            && two[1].op1_kind() == OpKind::Register
            && two[1].op1_register() == two[0].op0_register();
        (methods && stored)
            .then(|| two[1].memory_displacement64() as usize)
            .and_then(|at| at.checked_sub(8))
            .filter(|&at| at > 0 && at < SCRATCH)
    })
}

/// The button is made right after its label is loaded, then set up by `setters`.
fn controls(
    index: &Index,
    setters: &[usize],
    action_row: usize,
    child_div: usize,
) -> Result<Controls, String> {
    const SWITCH: &[u8] = b"mana_gpui::components::switch::SwitchIndicator";
    let (&button_new, setters) = setters.split_first().ok_or("the row has no button")?;
    let on_click = setters
        .iter()
        .find_map(|&callee| handler(index, &index.code(callee)))
        .ok_or("nothing sets the button's handler")?;
    // A new button has none, so ours replaces nothing.
    let empty = index.code(button_new).iter().any(|one| {
        one.op_count() > 0
            && one.op0_kind() == OpKind::Memory
            && one.memory_displacement64() as usize == on_click
    });
    if !empty {
        return Err("a new button's handler is elsewhere".into());
    }
    let switch_into_any = index
        .users(SWITCH)
        .into_iter()
        .max_by_key(|&function| index.callers(function).len())
        .ok_or("the switch not found")?;
    // Last, the row adds its button to a second column, and that to itself.
    let mut child = Vec::new();
    let mut last = None;
    trace(&index.code(action_row), |one, held| {
        let Some(callee) = index.callee(one) else {
            return;
        };
        let stack = |number| matches!(held.argument(number), Some(Value::Stack(_)));
        if callee == child_div && held.argument(0) == Some(Value::Argument(0, 0)) {
            child.extend(last);
        }
        last = (callee != child_div && (0..3).all(stack)).then_some(callee);
    });
    Ok(Controls {
        button_new,
        on_click,
        child: one(child, "what adds a button to a box")?,
        switch_into_any,
        looks: looks(index, button_new),
    })
}

/// Reads where a button keeps its looks off what `button_new` writes: no icon, that
/// it is not only one, the first style, and the largest size.
fn looks(index: &Index, button_new: usize) -> Option<Looks> {
    const LARGEST: u64 = 2;
    let mut held = BTreeMap::<Register, u64>::new();
    let mut stores = Vec::new();
    for one in index.code(button_new) {
        if one.op_count() != 2 {
            continue;
        }
        let value = match one.op1_kind() {
            _ if one.mnemonic() == Mnemonic::Xor && one.op0_register() == one.op1_register() => {
                Some(0)
            }
            OpKind::Register => held.get(&one.op1_register().full_register()).copied(),
            OpKind::Memory => None,
            _ => one.try_immediate(1).ok(),
        };
        if one.op0_kind() == OpKind::Register {
            let to = one.op0_register().full_register();
            match value {
                Some(value) => held.insert(to, value),
                None => held.remove(&to),
            };
        } else if one.op0_kind() == OpKind::Memory
            && one.mnemonic() == Mnemonic::Mov
            && let Some(value) = value
        {
            let size = one.memory_size().size();
            let mask = u64::MAX >> (64 - 8 * size);
            stores.push((one.memory_displacement64() as usize, size, value & mask));
        }
    }
    let (icon, style, size) = stores.windows(4).find_map(|four| match *four {
        [
            (icon, 2, 0xFFFF),
            (only, 1, 0),
            (style, 1, 0),
            (size, 1, LARGEST),
        ] if only == icon + 2 => Some((icon, style, size)),
        _ => None,
    })?;
    // Each kind of color is a flag, then room for three: nothing writes there.
    let flag = |at: usize| stores.contains(&(at, 4, 0));
    let empty = |at: usize| {
        !stores
            .iter()
            .any(|(store, ..)| (at + 4..at + COLORS).contains(store))
    };
    let background = stores
        .iter()
        .map(|&(at, ..)| at)
        .filter(|&at| (0..3).all(|kind| flag(at + kind * COLORS) && empty(at + kind * COLORS)))
        .min()?;
    // Two sizes are left open like this. The icon's is the later one.
    let icon_size = stores
        .iter()
        .filter(|&&(at, size, value)| size == 4 && value == 0xFFFF_FFFF && at > background)
        .map(|&(at, ..)| at)
        .max()?;
    // One with only an icon starts as any other, then has its icon put in.
    const SMALL: usize = 0x600;
    let puts_icon = |function: usize| {
        if index.function(function).is_none_or(|own| own.len() > SMALL) {
            return false;
        }
        let code = index.code(function);
        code.windows(2).any(|two| {
            let to = |one: &Instruction, at: usize, size: usize| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_kind() == OpKind::Memory
                    && one.memory_displacement64() as usize == at
                    && one.memory_size().size() == size
            };
            to(&two[0], icon, 2)
                && two[0].op1_kind() == OpKind::Register
                && to(&two[1], icon + 2, 1)
                && two[1].try_immediate(1).ok() == Some(1)
        }) && code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op1_register() == Register::ECX
                && one.op0_kind() == OpKind::Register
        })
    };
    let mut makers = super::calling(index, button_new);
    makers.retain(|&function| puts_icon(function));
    // There may be a copy for each crate that uses it.
    let icon_new = makers
        .into_iter()
        .max_by_key(|&function| index.callers(function).len())?;
    Some(Looks {
        icon_new,
        style,
        size,
        background,
        icon_size,
    })
}
