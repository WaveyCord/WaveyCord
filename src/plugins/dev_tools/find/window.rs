//! The tools' own window.
use super::find;
use crate::engine::{
    find::{calling, names_source},
    index::Index,
    one,
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Window {
    /// `open(app, handle)`, by which the tools' own window is opened a moment later.
    pub open: usize,
    /// `shortcut(view, window, context)`.
    pub shortcut: usize,
    /// Where it has the tools shown or hidden in Discord's window, by `show(bool, app)`.
    pub show: usize,
    /// Where a window keeps its handle.
    pub handle: usize,
    /// The call of `middle(out, any, display, app, width, height) -> out`, where it opens.
    pub middle: usize,
    /// `state(app)`, of the tools' window, or null. It starts with whether there is one.
    pub state: usize,
    /// `close(app)`, by which that window goes along with Discord's.
    pub close: usize,
}

pub fn window(index: &Index) -> Result<Window, String> {
    /// From the start of a closure's methods to what calls it.
    const CALL: usize = 0x18;
    let mut opens = index.users(b"DESKTOP_DEVTOOLS_TITLE");
    opens.retain(|&function| names_source(index, function, "/src/ui/devtools/popout.rs"));
    let open = one(opens, "the opening of the tools' window")?;
    let small =
        |function: usize, most: usize| index.function(function).is_some_and(|it| it.len() < most);
    let mut slots = index.slots(open);
    if slots.is_empty() {
        slots = calling(index, open)
            .into_iter()
            .flat_map(|caller| index.slots(caller))
            .collect();
    }
    let defers = slots.into_iter().flat_map(|slot| {
        let users = index.referrers([slot - CALL]).into_iter();
        users.filter(|&user| small(user, 0xA0))
    });

    let kept = one(
        index.users(b"DISCORD_DESKTOP_DEVTOOLS_OPEN"),
        "how the developer tools were left",
    )?;
    // The shortcut asks who may use them, then hides them along with their window, or shows
    // or hides them.
    let allowed = calling(index, find(index)?);
    let shows = calling(index, kept).into_iter();
    let shows = shows.filter(|&function| small(function, 0x60));
    let shortcuts = shows.flat_map(|show| {
        let mut shortcuts = calling(index, show);
        shortcuts.retain(|function| allowed.contains(function));
        shortcuts.into_iter().filter_map(move |shortcut| {
            let mut shown = index.calls(shortcut);
            shown.retain(|&(_, callee)| callee == show);
            match shown[..] {
                [_, (site, _)] => Some((shortcut, site, show)),
                _ => None,
            }
        })
    });
    let (shortcut, show, shows) = one(shortcuts.collect(), "the shortcut of the developer tools")?;
    let defer = one(defers.collect(), "what has the tools' window opened")?;
    // As Discord's window closes, the state is asked for twice, the tools are hidden, and
    // their window is closed.
    let closes = calling(index, shows).into_iter().filter_map(|function| {
        let calls = index.calls(function);
        let calls = calls.iter().map(|&(_, callee)| callee).collect::<Vec<_>>();
        let (&state, &close) = (calls.first()?, calls.last()?);
        let asked = calls.iter().filter(|&&callee| callee == state).count();
        let hides = calls.get(calls.len().checked_sub(2)?) == Some(&shows);
        (asked == 2 && hides).then_some((state, close))
    });
    let (state, close) = one(closes.collect(), "the closing of the tools' window")?;
    Ok(Window {
        state,
        close,
        open: defer,
        shortcut,
        show,
        handle: handle(index, defer)?,
        middle: middle(index, open)?,
    })
}

/// The middle of the screen is asked for with the size that it opens with.
fn middle(index: &Index, open: usize) -> Result<usize, String> {
    const SIZE: [f32; 2] = [800.0, 600.0];
    let sizes = index.code(open).into_iter().filter_map(|one| {
        let scales = one.mnemonic() == Mnemonic::Mulss && one.is_ip_rel_memory_operand();
        let number = index.image.read(one.ip_rel_memory_address() as usize, 4);
        let number = number.filter(|_| scales)?.try_into().ok()?;
        Some((one.ip() as usize, f32::from_le_bytes(number)))
    });
    let sizes = sizes.collect::<Vec<_>>();
    let both = sizes.windows(2).filter(|two| [two[0].1, two[1].1] == SIZE);
    let after = both.map(|two| two[1].0).collect::<Vec<_>>();
    let after = one(after, "how large the tools' window is")?;
    let calls = index.calls(open);
    let next = calls.iter().find(|call| call.0 > after);
    Ok(next.ok_or("where the tools' window opens not found")?.0)
}

/// Where the button for it copies the window's handle from, in three parts.
fn handle(index: &Index, defer: usize) -> Result<usize, String> {
    let copies = index.callers(defer).into_iter().filter_map(|site| {
        let code = index.code(site);
        let at = code.iter().position(|one| one.ip() as usize == site)?;
        let read = |one: &Instruction| {
            let reads = one.op1_kind() == OpKind::Memory
                && one.op0_kind() == OpKind::Register
                && one.memory_base() != Register::RSP;
            reads.then(|| (one.memory_base(), one.memory_displacement64() as usize))
        };
        let near = &code[at.saturating_sub(14)..at];
        let read = near.iter().filter_map(read).collect::<Vec<_>>();
        let whole = |&&(base, at): &&(Register, usize)| {
            [0x10, 0x20]
                .iter()
                .all(|part| read.contains(&(base, at + part)))
        };
        read.iter().find(whole).map(|&(_, at)| at)
    });
    one(copies.collect(), "the handle of a window")
}
