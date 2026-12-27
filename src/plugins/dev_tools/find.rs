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
