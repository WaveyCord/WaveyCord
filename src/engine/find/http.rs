//! Discord's own way to make API requests, and the transport they all leave by.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Serialize, Deserialize)]
pub struct Http {
    /// `send(&transport, request) -> future`.
    pub send: usize,
    /// `alloc(size, align)` and `free(pointer, size, align)`.
    pub alloc: usize,
    pub free: usize,
    pub calls: Calls,
}

/// What a route of Discord's makes its request with.
#[derive(Debug, Serialize, Deserialize)]
pub struct Calls {
    /// `request(&mut call) -> Box<dyn Future>`, which takes the call over.
    pub request: usize,
    /// How large a call is, and where it keeps how far along it is.
    pub size: usize,
    pub state: usize,
    /// The options of a request that asks for nothing special.
    pub options: Vec<u8>,
    /// `new(out)`, a JSON object with nothing in it.
    pub object: usize,
    /// `insert(out, &mut object, key, value)`, which takes the last two over.
    pub insert: usize,
    /// Drop a JSON value, and a response.
    pub drop_value: usize,
    pub drop_response: usize,
    /// `fmt(&error, &mut Formatter) -> bool`, true if it fails.
    pub explain: usize,
}

const ROUTE: &[u8] = b"/billing/verify-purchase-request";

/// Where a request keeps its body, and its timeouts.
pub const BODY: u64 = 0x78;
pub const TIMEOUTS: u64 = 0xC8;
/// Where a call keeps its client, its path, its options and its body.
pub const CLIENT: usize = 0x18;
pub const PATH: usize = 0x20;
pub const OPTIONS: usize = 0x30;
pub const JSON: usize = 0x38;

pub fn find(index: &Index) -> Result<Http, String> {
    let send = one(
        tabled(index, b"client variant didn", |code| {
            [BODY, TIMEOUTS].iter().all(|&offset| {
                code.iter().any(|one| {
                    one.memory_base() == Register::RBX && one.memory_displacement64() == offset
                })
            })
        }),
        "the function that sends a request",
    )?;
    let (alloc, free) = heap(index, &index.code(send))?;
    Ok(Http {
        send,
        alloc,
        free,
        calls: calls(index)?,
    })
}

/// Reads how to make a request off a route that posts one small JSON object, and
/// asks for nothing special.
fn calls(index: &Index) -> Result<Calls, String> {
    let texts = index.text(ROUTE);
    // Something else may name the path too, but only the route sends it.
    let mut learned = Vec::new();
    let mut error = "nothing names the route to learn from".to_owned();
    for route in index.referrers(texts.iter().copied()) {
        match learn(index, route, &texts) {
            Ok(calls) => learned.push(calls),
            Err(why) => error = why,
        }
    }
    if learned.len() > 1 {
        return Err("two functions send the route to learn from".into());
    }
    learned.pop().ok_or(error)
}

fn learn(index: &Index, route: usize, texts: &[usize]) -> Result<Calls, String> {
    const POST: u64 = 2;
    let code = index.code(route);
    let path = code
        .iter()
        .position(|one| {
            one.mnemonic() == Mnemonic::Lea
                && one.is_ip_rel_memory_operand()
                && texts.contains(&(one.ip_rel_memory_address() as usize))
        })
        .ok_or("the route does not name its path")?;
    let sent = (path..code.len())
        .find(|&at| index.callee(&code[at]).is_some())
        .ok_or("the route sends nothing")?;

    // The call is put together right before it is made.
    let call = code[path..sent]
        .iter()
        .find(|one| stores(one) && one.op1_register() == code[path].op0_register())
        .filter(|one| one.memory_displacement64() as usize == PATH)
        .map(Instruction::memory_base)
        .ok_or("the route keeps its path elsewhere")?;
    let own = |one: &&Instruction| stores(one) && one.memory_base() == call;
    let at = |offset: usize| {
        let mut found = code[..sent].iter().filter(own);
        found.rfind(|one| one.memory_displacement64() as usize == offset)
    };
    let length = at(PATH + size_of::<usize>());
    if length.is_none_or(|one| one.try_immediate(1).ok() != Some(ROUTE.len() as u64)) {
        return Err("the route keeps its path's length elsewhere".into());
    }
    if at(CLIENT).is_none() {
        return Err("the route keeps its client elsewhere".into());
    }
    let state = code[path..sent]
        .iter()
        .filter(own)
        .filter(|one| one.memory_size().size() == 1)
        .map(|one| one.memory_displacement64() as usize)
        .max()
        .ok_or("the route's call has no state")?;

    // Options and body are lent to the call, from the route's own memory.
    let lent = |offset: usize| {
        let register = at(offset)?.op1_register();
        let lea = code[..sent]
            .iter()
            .rposition(|one| one.op0_register() == register && one.op1_kind() == OpKind::Memory)?;
        (code[lea].mnemonic() == Mnemonic::Lea).then_some(lea)
    };
    lent(JSON).ok_or("the route lends no body")?;
    let start = lent(OPTIONS).ok_or("the route lends no options")?;
    let options = constants(&code[start..sent], &code[start])?;

    let made = index.calls(route);
    let request = index.callee(&code[sent]).ok_or("the route sends nothing")?;
    let sent = made
        .iter()
        .position(|&(_, callee)| callee == request)
        .ok_or("the route sends nothing")?;
    let callee = |at: usize| {
        let call = made.get(at).map(|&(_, callee)| callee);
        call.ok_or("the route calls less than it did")
    };
    // It makes an object and puts a value in it, dropping the one that was there.
    // After the request it drops the future, the response, the options and the
    // object.
    let before = |back: usize| sent.checked_sub(back).ok_or("the route sends too soon");
    let drop_value = callee(before(1)?)?;
    if callee(sent + 4)? != drop_value {
        return Err("the route does not drop its body".into());
    }
    let size = index
        .code(request)
        .iter()
        .find(|one| one.mnemonic() == Mnemonic::Mov && one.op0_register() == Register::EDI)
        .filter(|one| one.op1_kind() == OpKind::Immediate32)
        .map(|one| one.immediate32() as usize)
        .filter(|size| (state..0x1_0000).contains(size))
        .ok_or("how large a call is not found")?;
    let method = {
        let one = at(0).ok_or("the route has no method")?;
        code[..code
            .iter()
            .position(|other| other.ip() == one.ip())
            .unwrap_or(0)]
            .iter()
            .rev()
            .find(|other| other.op0_register() == one.op1_register())
            .and_then(|other| other.try_immediate(1).ok())
    };
    if method.map(|method| method & 0xFF) != Some(POST) {
        return Err("the route's method is kept elsewhere".into());
    }
    Ok(Calls {
        request,
        size,
        state,
        options,
        object: callee(0)?,
        insert: callee(before(2)?)?,
        drop_value,
        drop_response: callee(sent + 2)?,
        explain: one(
            index.referrers(index.text(b"two-factor authentication required")),
            "what explains an error",
        )?,
    })
}

/// Whether `one` writes to memory.
fn stores(one: &Instruction) -> bool {
    one.mnemonic() == Mnemonic::Mov && one.op0_kind() == OpKind::Memory
}

/// What `code` writes to the place that `start` gives the address of. All of it is
/// known beforehand.
fn constants(code: &[Instruction], start: &Instruction) -> Result<Vec<u8>, String> {
    const MOST: usize = 0x1000;
    const LEAST: usize = 20;
    let (base, from) = (start.memory_base(), start.memory_displacement64() as usize);
    let mut held = HashMap::<Register, u64>::new();
    let mut bytes = Vec::new();
    let mut count = 0;
    for one in &code[1..] {
        let known = |held: &HashMap<Register, u64>| match one.op1_kind() {
            OpKind::Register => held.get(&one.op1_register().full_register()).copied(),
            OpKind::Memory => None,
            _ => one.try_immediate(1).ok(),
        };
        let writes = one.op_count() == 2
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() == base
            && one.memory_displacement64() as usize >= from;
        if writes {
            let at = one.memory_displacement64() as usize - from;
            let size = one.memory_size().size();
            let value = known(&held).ok_or("an option is not known beforehand")?;
            if at + size > MOST {
                return Err("the options are too large".into());
            }
            bytes.resize(bytes.len().max(at + size), 0);
            let value = u128::from(value).to_le_bytes();
            bytes[at..at + size].copy_from_slice(&value[..size]);
            count += 1;
        } else if one.op_count() > 0 && one.op0_kind() == OpKind::Register {
            let to = one.op0_register().full_register();
            let cleared = matches!(one.mnemonic(), Mnemonic::Xor | Mnemonic::Xorps)
                && one.op1_kind() == OpKind::Register
                && one.op1_register() == one.op0_register();
            let value = match one.mnemonic() {
                _ if cleared => Some(0),
                Mnemonic::Mov => known(&held),
                _ => None,
            };
            match value {
                Some(value) => held.insert(to, value),
                None => held.remove(&to),
            };
        }
    }
    if count < LEAST {
        return Err(format!("only {count} options are set"));
    }
    Ok(bytes)
}

/// The functions near `text` that a table leads to and whose code is `like` this.
/// Texts lie back to back, so where one starts is only known to its user.
fn tabled(index: &Index, text: &[u8], like: impl Fn(&[Instruction]) -> bool) -> Vec<usize> {
    const LEAD: usize = 64;
    let near = index
        .text(text)
        .into_iter()
        .flat_map(|at| at.saturating_sub(LEAD)..=at);
    let mut found = index.referrers(near);
    found.retain(|&function| !index.slots(function).is_empty() && like(&index.code(function)));
    found
}

/// Discord's allocator: what `code` asks for a few aligned bytes, and what
/// follows it both in the program and among its imports.
fn heap(index: &Index, code: &[Instruction]) -> Result<(usize, usize), String> {
    let sets = |one: &Instruction, register| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == register
            && one.op1_kind() == OpKind::Immediate32
    };
    let found = code
        .windows(3)
        .filter(|three| {
            sets(&three[0], Register::EDI)
                && sets(&three[1], Register::ESI)
                && three[1].immediate32() == 8
                && three[2].mnemonic() == Mnemonic::Call
        })
        .filter_map(|three| {
            // It is right before what frees, whether or not they are called through a table.
            let alloc = index.callee(&three[2])?;
            let free = index.function(alloc)?.end;
            let fits = !three[2].is_ip_rel_memory_operand()
                || index
                    .image
                    .word(three[2].ip_rel_memory_address() as usize + 8)
                    == Some(free);
            fits.then_some((alloc, free))
        })
        .collect();
    one(found, "Discord's allocator")
}
