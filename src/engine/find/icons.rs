//! Discord's Mana icons: their names in the order of their ids, the table of them, and what
//! gives their drawings.
use crate::engine::{index::Index, one};
use iced_x86::{Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Icons {
    pub names: Vec<String>,
    /// Without it there are only Discord's own.
    pub table: Result<Table, String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Table {
    /// Where Discord keeps the address of the table, and then how many entries it has.
    pub head: usize,
    pub entries: usize,
    /// `load(out, assets, path, length) -> out`.
    pub load: usize,
}

/// An icon in the table. Texts and lists are an address and a length.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[repr(C)]
pub struct Entry {
    pub name: [usize; 2],
    /// Its [`Layer`]s, and the number of each in the order that they are drawn, a byte each.
    pub layers: [usize; 2],
    pub order: [usize; 2],
    /// The part of the drawing that is not empty, by its corners.
    pub bounds: [f32; 4],
    pub size: [f32; 2],
    /// Whether it is an image with colors of its own.
    pub whole: usize,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[repr(C)]
pub struct Layer {
    /// None, for one that takes the color it is shown in.
    pub color: [usize; 3],
    /// What its drawing is loaded by.
    pub path: [usize; 2],
    pub rest: usize,
}

const _: () = assert!(size_of::<Entry>() == 0x50 && size_of::<Layer>() == 0x30);

pub fn find(index: &Index) -> Result<Icons, String> {
    let names = names(index)?;
    let table = table(index, &names);
    Ok(Icons { names, table })
}

fn table(index: &Index, names: &[String]) -> Result<Table, String> {
    const WORD: usize = size_of::<usize>();
    let word = |at: usize| index.image.word(at);
    let text = |at: usize| {
        let text = index.image.read(word(at)?, word(at + WORD)?)?;
        std::str::from_utf8(text).ok()
    };
    // A layer of the first icon has the address of its path, the icon that of the layer,
    // and the head that of the icon.
    let first = names.first().ok_or("there are no icons")?;
    let path = format!("icons/{first}.svg");
    let within = |at: usize, field: usize| index.words(at).into_iter().map(move |at| at - field);
    let paths = index.text(path.as_bytes());
    let mut found = Vec::new();
    for layer in paths.iter().flat_map(|&at| within(at, 3 * WORD)) {
        for entries in within(layer, 2 * WORD) {
            for head in within(entries, 0) {
                let whole = word(head + WORD) == Some(names.len())
                    && names
                        .iter()
                        .enumerate()
                        .all(|(at, name)| text(entries + at * size_of::<Entry>()) == Some(name));
                if whole {
                    found.push((head, entries));
                }
            }
        }
    }
    let (head, entries) = one(found, "the table of icons")?;

    // Another list goes from paths to numbers. Of the two methods that use it, the first
    // loads a drawing and the second lists them.
    let mut users = Vec::new();
    for list in paths.iter().flat_map(|&at| within(at, 0)) {
        let heads = within(list, 0).filter(|head| {
            let count = word(head + WORD);
            count.is_some_and(|count| (names.len()..names.len() * 4).contains(&count))
        });
        for kept in heads.flat_map(|head| within(head, 0).chain([head])) {
            let sites = index.references(kept);
            users.extend(sites.filter_map(|site| Some(index.function(site)?.start)));
        }
    }
    let loads = users.iter().copied().filter(|&load| {
        let next = index.slots(load).into_iter().map(|slot| word(slot + WORD));
        next.flatten()
            .any(|next| next != load && users.contains(&next))
    });
    Ok(Table {
        head,
        entries,
        load: one(loads.collect(), "what loads an icon's drawing")?,
    })
}

/// The names come space separated in one string. Each place that reads one
/// passes that string with its length.
fn names(index: &Index) -> Result<Vec<String>, String> {
    let lists = index
        .text(b"A Accessibility Achievements ")
        .into_iter()
        .flat_map(|at| index.references(at).map(move |site| (at, site)))
        .filter_map(|(at, site)| index.image.read(at, length_after(index, site)?));
    // There may be a copy for each crate that uses it.
    let mut lists = lists.collect::<Vec<_>>();
    lists.sort_unstable();
    lists.dedup();
    let list = one(lists, "the list of icon names")?;
    let list = std::str::from_utf8(list).map_err(|_| "the list of icon names is not text")?;
    Ok(list.split(' ').map(str::to_owned).collect())
}

/// The length put in `edx` right after the list's address is loaded at `site`.
fn length_after(index: &Index, site: usize) -> Option<usize> {
    index
        .code(site)
        .iter()
        .skip_while(|one| one.ip() as usize != site)
        .take(3)
        .find(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_register() == Register::EDX
                && one.op1_kind() == OpKind::Immediate32
        })
        .map(|one| one.immediate32() as usize)
}
