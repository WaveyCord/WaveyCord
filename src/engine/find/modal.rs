//! Discord's modal, the text field in one, and the layer of User Settings that ours
//! is drawn over.
use super::{calling, names_source, ui::Ui};
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Modals {
    /// `new(out, &title) -> out`, `child(out, modal, div) -> out`,
    /// `footer(out, modal, button) -> out`, `into_any(out, modal) -> out`.
    pub new: usize,
    pub child: usize,
    pub footer: usize,
    pub into_any: usize,
    /// Where a modal has its subtitle, an `Option<SharedString>`, and its
    /// `Option<Rc<dyn Fn(..)>>` to close it.
    pub subtitle: usize,
    pub on_close: usize,
    /// Where the app keeps whether an event goes on to what lies below.
    pub propagate: usize,
    /// `render(out, layer, window, context) -> out` of User Settings.
    pub layer: usize,
    pub field: Field,
    /// Without this, Escape closes the settings along with the modal.
    pub escape: Option<Escape>,
}

/// A text field, whose state is an entity of the app's.
#[derive(Debug)]
pub struct Field {
    /// `new(out, app, window) -> out`, the entity.
    pub new: usize,
    /// `input(out, &entity) -> out`, then `into_any(out, input) -> out`.
    pub input: usize,
    pub into_any: usize,
    /// `get(out, state, app)` of the text, and `set(state, &string, &mut context)`.
    pub get: usize,
    pub set: usize,
    /// `state(&entities, generation, index)`, and where the app has its entities.
    pub state: usize,
    pub entities: usize,
    /// `update(app, &entity, name, length, closure, methods)`.
    pub update: usize,
    /// `downgrade(out, &entity) -> out`, and what drops that but for its first word.
    pub downgrade: usize,
    pub drop_weak: usize,
    /// Frees a shared string that nothing uses any more.
    pub free_text: usize,
}

/// What Escape closes is a stack that each open thing joins on every frame.
#[derive(Debug)]
pub struct Escape {
    /// `entry(out, name, length, kind, &closure)`, then `join(entry, window, app)`.
    pub entry: usize,
    pub join: usize,
    pub kind: u8,
    /// The methods of the closure that an entry boxes.
    pub methods: usize,
}

pub fn find(index: &Index, ui: &Ui) -> Result<Modals, String> {
    let into_any = most_used(
        index,
        index.users(b"leyline::hosted::modal::Modal"),
        "the modal",
    )?;
    let new = most_used(
        index,
        index.users(b"mana-modal").into_iter().filter(|&function| {
            index
                .function(function)
                .is_some_and(|own| own.len() < 0x400)
        }),
        "what makes a modal",
    )?;
    let controls = ui.controls.as_ref().ok_or("there are no buttons")?;
    // Of what goes in a footer, Discord mostly puts buttons.
    let buttoned = calling(index, controls.button_new);
    let footer = index
        .naming("hosted/modal.rs")
        .into_iter()
        .filter(|&function| moved(index, function).is_some())
        .max_by_key(|&function| {
            let users = calling(index, function);
            users.iter().filter(|user| buttoned.contains(user)).count()
        })
        .ok_or("a modal's footer not found")?;
    let child = most_used(
        index,
        calling(index, ui.div_into_any)
            .into_iter()
            .filter(|&function| {
                moved(index, function).is_some()
                    && moved(index, function) == moved(index, footer)
                    && converts(index, function, ui.div_into_any)
            }),
        "what adds to a modal",
    )?;
    let (subtitle, on_close) = parts(&index.code(new))?;
    Ok(Modals {
        new,
        child,
        footer,
        into_any,
        subtitle,
        on_close,
        propagate: propagate(index)?,
        layer: index
            .users(b"settings-layer")
            .into_iter()
            .filter(|&function| names_source(index, function, "nav/layer_host.rs"))
            .max_by_key(|&function| index.function(function).map_or(0, |own| own.len()))
            .ok_or("the layer of the settings not found")?,
        field: field(index)?,
        escape: escape(index)
            .map_err(|error| eprintln!("[waveycord] Escape closes the settings too: {error}"))
            .ok(),
    })
}

fn most_used(
    index: &Index,
    found: impl IntoIterator<Item = usize>,
    what: &str,
) -> Result<usize, String> {
    found
        .into_iter()
        .max_by_key(|&function| index.callers(function).len())
        .ok_or_else(|| format!("{what} not found"))
}

/// How many bytes `function`, a short one, moves in the end.
fn moved(index: &Index, function: usize) -> Option<u32> {
    if index.function(function)?.len() > 0x100 {
        return None;
    }
    let mut sizes = index.code(function).into_iter().filter(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == Register::EDX
            && one.op1_kind() == OpKind::Immediate32
    });
    sizes.next_back().map(|one| one.immediate32())
}

/// Whether `function` starts by having `into_any` take its third argument.
fn converts(index: &Index, function: usize, into_any: usize) -> bool {
    let mut first = None;
    trace(&index.code(function), |one, held| {
        if let Some(callee) = index.callee(one) {
            first.get_or_insert(
                callee == into_any && held.argument(1) == Some(Value::Argument(2, 0)),
            );
        }
    });
    first == Some(true)
}

/// Where the subtitle and the handler that closes a modal are, by how `code` starts
/// it out: the title is a string, right before the subtitle, which is none. The
/// handlers are the first five things in a row that take two words each.
fn parts(code: &[Instruction]) -> Result<(usize, usize), String> {
    const HANDLERS: usize = 5;
    let store = |one: &&Instruction| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() == Register::RDI
    };
    let title = code
        .iter()
        .find(|one| store(one) && one.op1_kind() == OpKind::Register)
        .map(|one| one.memory_displacement64() as usize + 8)
        .ok_or("a modal's title is set elsewhere")?;
    let none = code.iter().filter(store).any(|one| {
        one.memory_displacement64() as usize == title
            && one.op1_kind() == OpKind::Immediate8
            && one.immediate8() == 0xFF
    });
    let mut empty = code
        .iter()
        .filter(store)
        .filter(|one| one.op1_kind() == OpKind::Immediate32to64 && one.immediate32to64() == 0)
        .map(|one| one.memory_displacement64() as usize)
        .collect::<Vec<_>>();
    empty.sort_unstable();
    let handlers = empty
        .windows(HANDLERS)
        .find(|run| run.windows(2).all(|two| two[1] == two[0] + 0x10))
        .map(|run| run[0])
        .ok_or("a modal's handlers not found")?;
    none.then_some((title, handlers))
        .ok_or_else(|| "a modal's subtitle not found".into())
}

/// What the small functions that stop an event clear in the app.
fn propagate(index: &Index) -> Result<usize, String> {
    let clears = |one: &Instruction| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Immediate8
            && one.immediate8() == 0
            && one.memory_displacement64() > 0x200
            && [Register::RSI, Register::RDX, Register::RCX].contains(&one.memory_base())
    };
    let mut cleared = BTreeMap::<usize, usize>::new();
    for function in index.search(1..0x30, |code| code.len() < 6 && code.iter().any(clears)) {
        for one in index.code(function).iter().filter(|one| clears(one)) {
            *cleared
                .entry(one.memory_displacement64() as usize)
                .or_default() += 1;
        }
    }
    cleared
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(at, _)| at)
        .ok_or_else(|| "what stops an event not found".into())
}

fn field(index: &Index) -> Result<Field, String> {
    const STATE: &[u8] = b"mana_gpui::components::rich_text::state::RichT";
    let into_any = most_used(
        index,
        index.users(b"leyline::hosted::text_input::TextInput"),
        "the text field",
    )?;
    // The state's own functions name its type. The one that sets the text first
    // gets what it was.
    let states = index.referrers(index.text(STATE));
    let mut pairs = Vec::new();
    for &set in &states {
        let mut reads = [false; 2];
        let mut drops = false;
        let mut get = None;
        trace(&index.code(set), |one, held| {
            if get.is_some() {
                return;
            }
            if let Some(callee) = index.callee(one) {
                if states.contains(&callee) {
                    let own = matches!(held.argument(0), Some(Value::Stack(_)))
                        && held.argument(1) == Some(Value::Argument(0, 0))
                        // The app, out of the context that comes third.
                        && held.argument(2) == Some(Value::Field(2, 0));
                    get = Some(own.then_some(callee));
                } else if held.argument(0) == Some(Value::Argument(1, 0)) {
                    // The `String` variant drops what it is given; we borrow.
                    drops = true;
                }
            } else if one.op1_kind() == OpKind::Memory {
                // Where a string starts, and its length.
                reads[0] |= held.place(one) == Some(Value::Argument(1, 8));
                reads[1] |= held.place(one) == Some(Value::Argument(1, 0x10));
            }
        });
        if !drops
            && reads == [true; 2]
            && let Some(Some(get)) = get
        {
            pairs.push((set, get));
        }
    }
    let (set, get) = one(pairs, "what sets the text of a field")?;
    let mut entities = None;
    trace(&index.code(get), |one, held| {
        if entities.is_none()
            && index.callee(one).is_some()
            && let Some(Value::Argument(2, at @ 1..)) = held.argument(0)
        {
            entities = Some(at as usize);
        }
    });
    let entities = entities.ok_or("where the app has its entities not found")?;
    let map = index.naming("app/entity_map.rs");
    let short = |function: &usize| {
        index
            .function(*function)
            .is_some_and(|own| own.len() < 0x100)
    };
    let (new, input) = made(index, into_any)?;
    Ok(Field {
        new,
        input,
        into_any,
        get,
        set,
        state: most_used(
            index,
            map.iter().copied().filter(short),
            "what gives the state of an entity",
        )?,
        entities,
        update: most_used(
            index,
            map.iter().copied().filter(|function| !short(function)),
            "what updates an entity",
        )?,
        downgrade: most_used(
            index,
            index.search(0x20..0x34, |code| {
                counts(code, Register::RSI, Mnemonic::Inc)
            }),
            "what makes a weak entity",
        )?,
        drop_weak: most_used(
            index,
            index.search(0x18..0x28, |code| {
                counts(code, Register::RDI, Mnemonic::Dec)
            }),
            "what drops a weak entity",
        )?,
        free_text: frees(index, &index.code(set)).ok_or("what frees a text not found")?,
    })
}

/// Whether `code` is all about the weak count of what `from` points to, which comes
/// second and is skipped if there is none.
fn counts(code: &[Instruction], from: Register, change: Mnemonic) -> bool {
    let Some(at) = code.iter().position(|one| one.mnemonic() == change) else {
        return false;
    };
    let counter = code[at].memory_base();
    let read = code[..at].iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == counter
            && one.op1_kind() == OpKind::Memory
            && one.memory_base() == from
    });
    let skips = code[..at].iter().any(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.op0_register() == counter
            && one.op1_kind() == OpKind::Immediate8to64
            && one.immediate8to64() == -1
    });
    // An entity's counts are in 0x50 bytes, which the last one frees.
    let frees = change == Mnemonic::Inc
        || code[at..].iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_register() == Register::ESI
                && one.op1_kind() == OpKind::Immediate32
                && one.immediate32() == 0x50
        });
    code[at].has_lock_prefix()
        && code[at].memory_displacement64() == 8
        && read
        && skips
        && frees
        && (change == Mnemonic::Dec) == (code[0].op0_register() == Register::RDI)
}

/// What `code` calls when the count of a shared string, whose kind is 0x19, reaches
/// zero.
fn frees(index: &Index, code: &[Instruction]) -> Option<usize> {
    let shared = code.iter().position(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Immediate8
            && one.immediate8() == 0x19
    })?;
    let count = shared
        + code[shared..]
            .iter()
            .take(6)
            .position(|one| one.mnemonic() == Mnemonic::Dec && one.has_lock_prefix())?;
    code[count..]
        .iter()
        .take(5)
        .find_map(|one| index.callee(one))
}

/// What makes the state of a plain field, and what makes a field of one, which
/// `into_any` turns into an element.
fn made(index: &Index, into_any: usize) -> Result<(usize, usize), String> {
    // Fields made with a hint: they share what makes their state, which has
    // little other use.
    const HINTS: [&[u8]; 4] = [
        b"you@example.com",
        b"Search for a voice channel",
        b"Search for channels or friends",
        b"Enter your response...",
    ];
    let mut shared = BTreeMap::<usize, usize>::new();
    for hint in HINTS {
        let mut calls = index
            .referrers(index.text(hint))
            .into_iter()
            .filter(|&function| {
                index
                    .function(function)
                    .is_some_and(|own| (0x200..0x400).contains(&own.len()))
            })
            .flat_map(|function| index.calls(function))
            .map(|(_, callee)| callee)
            .collect::<Vec<_>>();
        calls.sort_unstable();
        calls.dedup();
        for callee in calls {
            *shared.entry(callee).or_default() += 1;
        }
    }
    let most = shared.values().copied().max().unwrap_or_default();
    let state = shared
        .into_iter()
        .filter(|&(_, count)| count == most && count > 1)
        .map(|(callee, _)| callee)
        .min_by_key(|&callee| index.callers(callee).len())
        .ok_or("what makes a field's state not found")?;
    // The least of what makes an entity of one sets nothing about it.
    let makers = calling(index, state)
        .into_iter()
        .filter(|&maker| {
            index
                .function(maker)
                .is_some_and(|own| own.len() > 0x200 && !index.callers(maker).is_empty())
        })
        .collect::<Vec<_>>();
    let least = makers
        .iter()
        .filter_map(|&maker| Some(index.function(maker)?.len()))
        .min();
    let new = most_used(
        index,
        makers
            .into_iter()
            .filter(|&maker| index.function(maker).map(|own| own.len()) == least),
        "what makes a plain field",
    )?;
    // What turns fields into elements was mostly given one just made, by a
    // function that fills in more of it than any other.
    let mut before = BTreeMap::<usize, usize>::new();
    for user in calling(index, into_any) {
        let mut calls = index
            .calls(user)
            .into_iter()
            .map(|(_, callee)| callee)
            .filter(|&callee| fills(index, callee))
            .collect::<Vec<_>>();
        calls.sort_unstable();
        calls.dedup();
        for callee in calls {
            *before.entry(callee).or_default() += 1;
        }
    }
    let input = before
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(callee, _)| callee)
        .ok_or("what makes a field not found")?;
    Ok((new, input))
}

/// Whether `function` shares the entity it is given, then fills in the parts of
/// what it makes.
fn fills(index: &Index, function: usize) -> bool {
    const PARTS: usize = 24;
    if index
        .function(function)
        .is_none_or(|own| !(0xC0..0x200).contains(&own.len()))
    {
        return false;
    }
    let mut parts = 0;
    let mut first = None;
    trace(&index.code(function), |one, held| {
        if index.callee(one).is_some() {
            first.get_or_insert(held.argument(1) == Some(Value::Argument(1, 0)));
        }
        if one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && matches!(held.place(one), Some(Value::Argument(0, _)))
        {
            parts += 1;
        }
    });
    first == Some(true) && parts >= PARTS
}

/// Whatever Escape closes is entered the same way: `join` moves its arguments over
/// for a function that also takes an option, and gives none.
fn escape(index: &Index) -> Result<Escape, String> {
    const LAST_KIND: u64 = 0x40;
    let joins = index.search(0x20..0x30, |code| {
        let moves = |to, from| {
            code.iter().take(6).any(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_register() == to
                    && one.op1_register() == from
            })
        };
        moves(Register::R9, Register::RDX)
            && moves(Register::R8, Register::RSI)
            && moves(Register::RSI, Register::RDI)
            && code
                .iter()
                .any(|one| one.mnemonic() == Mnemonic::Xor && one.op0_register() == Register::EDX)
    });
    let mut found = Vec::new();
    for join in joins {
        for user in calling(index, join) {
            // Other things are of other kinds.
            if !names_source(index, user, "modal.rs") {
                continue;
            }
            let mut entered = Vec::new();
            trace(&index.code(user), |one, held| {
                let Some(callee) = index.callee(one) else {
                    return;
                };
                if let (
                    Some(place @ Value::Stack(_)),
                    Some(Value::Address(_)),
                    Some(Value::Number(1..64)),
                    Some(Value::Number(kind @ 0..LAST_KIND)),
                    Some(Value::Stack(_)),
                ) = (
                    held.argument(0),
                    held.argument(1),
                    held.argument(2),
                    held.argument(3),
                    held.argument(4),
                ) {
                    entered.push((place, callee, kind));
                } else if callee == join
                    && let Some(place) = held.argument(0)
                    && let Some(&(_, entry, kind)) =
                        entered.iter().rev().find(|(at, ..)| *at == place)
                {
                    found.push((entry, join, kind));
                }
            });
        }
    }
    found.sort_unstable();
    found.dedup();
    for (entry, join, kind) in found {
        // Last, it boxes the closure it is given and stores that box's methods.
        let code = index.code(entry);
        let end = code
            .iter()
            .position(|one| one.flow_control() == FlowControl::Return);
        let methods = code[..end.unwrap_or(0)]
            .iter()
            .rev()
            .filter(|one| one.mnemonic() == Mnemonic::Lea && one.is_ip_rel_memory_operand())
            .map(|one| one.ip_rel_memory_address() as usize)
            .find(|at| {
                index.image.word(at + 0x10) == Some(8)
                    && [0x18, 0x20, 0x28].iter().all(|method| {
                        let method = index.image.word(at + method);
                        method.is_some_and(|method| index.image.is_code(method))
                    })
            });
        if let Some(methods) = methods {
            return Ok(Escape {
                entry,
                join,
                kind: kind as u8,
                methods,
            });
        }
    }
    Err("the stack of what it closes not found".into())
}
