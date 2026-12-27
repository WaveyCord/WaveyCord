//! What decides who gets Discord's developer tools, and what opens them.
use crate::engine::{
    find::{calling, names_source},
    index::Index,
    one,
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

/// `allowed(accounts, app) -> bool`.
pub fn find(index: &Index) -> Result<usize, String> {
    let kept = one(
        index.users(b"DISCORD_DESKTOP_DEVTOOLS_OPEN"),
        "how the developer tools were left",
    )?;
    // Whether they show is whether they are allowed, then whether they were left open.
    let shown = index.callers(kept).into_iter().filter_map(|site| {
        let function = index.function(site)?;
        let calls = index.calls(function.start);
        let calls = calls.iter().map(|&(_, callee)| callee).collect::<Vec<_>>();
        match calls[..] {
            [allowed, second, _] if second == kept && function.len() < 0x40 => Some(allowed),
            _ => None,
        }
    });
    one(shown.collect(), "who may use the developer tools")
}

/// What the network recorder is made of.
pub const STEPS: usize = 7;

/// Where each step of the network recorder asks `staff(client) -> bool`. Much else asks
/// the same, and is none of ours.
pub fn recorder(index: &Index) -> Result<[usize; STEPS], String> {
    let steps = index.users(b"network capture runs only for ");
    let first = |step: &usize| index.calls(*step).first().copied();
    let calls = steps.iter().filter_map(first).collect::<Vec<_>>();
    // The first thing that all but the reading of a finished recording do.
    let asked = calls
        .iter()
        .map(|&(_, callee)| callee)
        .max_by_key(|callee| {
            let same = calls.iter().filter(|(_, other)| other == callee);
            same.count()
        });
    let staff = asked.ok_or("the network recorder not found")?;
    let sites = steps
        .iter()
        .map(|&step| {
            let asks = index.calls(step).into_iter();
            let asks = asks.filter(|&(_, callee)| callee == staff);
            one(
                asks.map(|(site, _)| site).collect(),
                "a check of the network recorder",
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let count = sites.len();
    let changed = |_| format!("the network recorder has {count} steps");
    sites.try_into().map_err(changed)
}

/// `begin(page, app)`, by which the page of requests starts to record as it opens, and where
/// the page has whether to record bodies too.
pub fn page(index: &Index) -> Result<(usize, usize), String> {
    let begin = one(
        index.users(b"Requests can't be recorded: {reason}"),
        "the start of the page of requests",
    )?;
    let code = index.code(begin);
    let start = &code[..code.len().min(30)];
    let moved = |one: &&Instruction| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Register
            && one.op1_kind() == OpKind::Register
            && one.op1_register() == Register::RDI
    };
    let page = start.iter().find(moved).map(Instruction::op0_register);
    let bodies = start.iter().filter(|one| {
        one.op0_kind() == OpKind::Register
            && one.op1_kind() == OpKind::Memory
            && Some(one.memory_base()) == page
            && one.memory_index() == Register::None
            && one.memory_size().size() == 1
    });
    let bodies = bodies.map(|one| one.memory_displacement64() as usize);
    Ok((begin, one(bodies.collect(), "whether to record bodies")?))
}

/// Where a request that is sent has its address shortened for the recorder, by
/// `shorten(out, url, length)` into a `String`. What Discord writes to its files, and what it
/// tells of errors, is shortened elsewhere.
pub fn address(index: &Index) -> Result<usize, String> {
    const LOG: &str = "/net/src/request_log.rs";
    let parts = one(
        index.users(b"{webhook_token}"),
        "the shortening of addresses",
    )?;
    let logs = |&function: &usize| names_source(index, function, LOG);
    // Of the two that shorten a whole address, one is for the log. What sends a request
    // has it logged, and recorded.
    let (logged, whole) = calling(index, parts)
        .into_iter()
        .partition::<Vec<_>, _>(|&function| calling(index, function).iter().any(logs));
    let log = one(
        calling(index, one(logged, "what the log keeps")?),
        "the log",
    )?;
    let send = calling(index, log);
    let whole = one(whole, "the shortening of whole addresses")?;
    let sites = calling(index, whole).into_iter().filter(|&function| {
        let callers = calling(index, function);
        callers.iter().any(|caller| send.contains(caller))
    });
    let sites = sites.flat_map(|function| {
        let calls = index.calls(function).into_iter();
        calls.filter(move |&(_, callee)| callee == whole)
    });
    one(
        sites.map(|(site, _)| site).collect(),
        "the recorded address",
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Tabs {
    /// `tabs(out, all) -> out`, the numbers of those in the strip.
    pub strip: usize,
    /// Where how the tools were left is taken over, by `keep(app, left)`: their width, tab,
    /// and whether they are open.
    pub left: usize,
    /// The number of the page of requests.
    pub requests: u8,
}

pub fn tabs(index: &Index) -> Result<Tabs, String> {
    let name = one(
        index.users(b"DESKTOP_DEVTOOLS_TAB_REQUESTS"),
        "the names of the tabs",
    )?;
    let bar = one(index.users(b"devtools-tab-bar"), "the strip of tabs")?;
    let kept = one(
        index.users(b"DISCORD_DESKTOP_DEVTOOLS_OPEN"),
        "how the developer tools were left",
    )?;
    // Alone called by it and by what changes how they are left.
    let mut users = index.users(b"devtools prefs");
    users.push(kept);
    users.sort_unstable();
    let keeps = index.calls(kept).into_iter();
    let keeps = keeps.filter(|&(_, callee)| calling(index, callee) == users);
    Ok(Tabs {
        strip: strip(index, bar)?,
        left: one(
            keeps.map(|(site, _)| site).collect(),
            "what keeps how the tools were left",
        )?,
        requests: number(index, name, b"DESKTOP_DEVTOOLS_TAB_REQUESTS")?,
    })
}

/// What fills a list of bytes, from one of 24 bytes an entry, for the strip alone.
fn strip(index: &Index, bar: usize) -> Result<usize, String> {
    const ENTRY: u64 = 0x18;
    let fills = index.calls(bar).into_iter().filter(|&(_, callee)| {
        let code = index.code(callee);
        let small = index.function(callee).is_some_and(|it| it.len() < 0x200);
        let steps = code.iter().any(|one| {
            matches!(one.mnemonic(), Mnemonic::Add | Mnemonic::Lea)
                && (one.try_immediate(1).ok() == Some(ENTRY)
                    || (one.op1_kind() == OpKind::Memory
                        && one.memory_base() == one.op0_register()
                        && one.memory_displacement64() == ENTRY))
        });
        let bytes = code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Memory
                && one.op1_kind() == OpKind::Register
                && one.op1_register().size() == 1
                && one.memory_displacement64() == 0
        });
        small && steps && bytes && calling(index, callee) == [bar]
    });
    one(
        fills.map(|(_, callee)| callee).collect(),
        "the tabs in the strip",
    )
}

/// Which case of the names of the tabs is the one with `key`.
fn number(index: &Index, names: usize, key: &[u8]) -> Result<u8, String> {
    let code = index.code(names);
    let range = index
        .function(names)
        .ok_or("the names of the tabs not found")?;
    let table = code
        .iter()
        .take(12)
        .find(|one| one.mnemonic() == Mnemonic::Lea && one.is_ip_rel_memory_operand());
    let table = table.ok_or("the names of the tabs have no table")?;
    let table = table.ip_rel_memory_address() as usize;
    let cases = (0..=u8::MAX).map_while(|case| {
        let word = index.image.read(table + usize::from(case) * 4, 4)?;
        let by = i32::from_le_bytes(word.try_into().ok()?);
        let at = table.wrapping_add_signed(by as isize);
        range.contains(&at).then_some((case, at))
    });
    let named = cases.filter(|&(_, at)| {
        let case = code.iter().skip_while(|one| (one.ip() as usize) < at);
        let mut texts = case
            .take(24)
            .filter(|one| one.is_ip_rel_memory_operand())
            .filter_map(|one| {
                index
                    .image
                    .read(one.ip_rel_memory_address() as usize, key.len())
            })
            .filter(|text| text.starts_with(b"DESKTOP_DEVTOOLS_TAB_"));
        texts.next() == Some(key)
    });
    one(
        named.map(|(case, _)| case).collect(),
        "the page of requests",
    )
}
