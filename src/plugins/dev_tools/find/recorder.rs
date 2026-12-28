//! What records requests, and the page of them.
use crate::engine::{
    find::{calling, names_source},
    index::Index,
    one,
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

/// What the network recorder is made of.
pub const STEPS: usize = 7;

/// Where each step of the network recorder asks `staff(client) -> bool`. Much else asks
/// the same, and is none of ours.
pub fn recorder(index: &Index) -> Result<[usize; STEPS], String> {
    let mut steps = index.users(b"network capture runs only for ");
    if steps.is_empty() {
        // When the message is copied as 8-byte immediates, its bytes appear inside code.
        const PART: &[u8] = b"aff and ";
        const NEXT: &[u8] = b"in devel";
        let mut inlined = Vec::new();
        for segment in index
            .image
            .segments
            .iter()
            .filter(|segment| segment.executable())
        {
            let mut at = 0;
            while let Some(pos) = segment.bytes[at..]
                .windows(PART.len())
                .position(|window| window == PART)
            {
                let addr = segment.addr + at + pos;
                if let Some(own) = index.function(addr)
                    && index
                        .image
                        .read(own.start, own.len())
                        .is_some_and(|bytes| bytes.windows(NEXT.len()).any(|w| w == NEXT))
                {
                    inlined.push(own.start);
                }
                at += pos + PART.len();
            }
        }
        inlined.sort_unstable();
        inlined.dedup();
        steps = inlined;
    }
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
        .partition::<Vec<_>, _>(|&function| {
            logs(&function) || calling(index, function).iter().any(logs)
        });
    let logged = one(logged, "what the log keeps")?;
    let log = if logs(&logged) {
        logged
    } else {
        one(calling(index, logged), "the log")?
    };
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
