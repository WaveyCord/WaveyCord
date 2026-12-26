//! Adds badges to profiles, in the box that has Discord's own.
//!
//! ```ignore
//! static BADGE: ProfileBadge = ProfileBadge {
//!     id: "my-badge",
//!     position: Position::Start,
//!     should_show: |user| user.user_id == 1,
//!     get_badges: |_| vec![Sign { icon: "waveycord-web", size: 20.0, color: "icon-status-online", label: "Web" }],
//! };
//! badges::add_profile_badge(&BADGE);
//! ```
//!
//! All of them are before Discord's, and the position is the one among ours.
use super::{decorations::Sign, http::memory::HEAP, icons, theme, views};
use crate::{
    engine::{
        find::badges::{Badges, Drawing},
        hook,
    },
    guard,
    ui::{self, AnyElement},
};
use std::{
    cell::Cell,
    sync::{
        OnceLock, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// Where a badge is among those of plugins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    /// Before those that were added earlier.
    Start,
    End,
}

/// Whose profile it is.
#[derive(Clone, Copy, Debug)]
pub struct BadgeUser {
    pub user_id: u64,
}

/// A badge, or several that depend on the person.
pub struct ProfileBadge {
    /// Tells it from others. Adding one with the same id again does nothing.
    pub id: &'static str,
    pub position: Position,
    /// Whether this person has it.
    pub should_show: fn(&BadgeUser) -> bool,
    /// The badges, by our own icons. Discord's are 20 large.
    pub get_badges: fn(&BadgeUser) -> Vec<Sign>,
}

/// `draw(out, name, length, _, _, panel, row, app) -> out`.
type DrawFn = unsafe extern "C" fn(
    *mut AnyElement,
    usize,
    usize,
    usize,
    usize,
    *const u8,
    usize,
    usize,
) -> *mut AnyElement;
/// `row(name, length, &mut looks, _, _) -> node`.
type RowFn = unsafe extern "C" fn(usize, usize, *mut u8, usize, usize) -> usize;
type MakeFn = unsafe extern "C" fn(*mut Room, *const u8, usize, f32) -> *mut Room;
type PutFn = unsafe extern "C" fn(usize, *mut Room) -> usize;

/// Room for a drawing.
#[repr(C, align(8))]
struct Room([u8; Drawing::SIZE]);

struct Found {
    draw: DrawFn,
    row: RowFn,
    make: MakeFn,
    put: PutFn,
    person: usize,
    badges: usize,
}

static BADGES: RwLock<Vec<&'static ProfileBadge>> = RwLock::new(Vec::new());
static FOUND: OnceLock<Found> = OnceLock::new();

thread_local! {
    /// The badges for the row that is being drawn, until it has them.
    static NEXT: Cell<Vec<Sign>> = const { Cell::new(Vec::new()) };
}

/// Has profiles show `badge` from the next time that one is drawn.
pub fn add_profile_badge(badge: &'static ProfileBadge) {
    let mut badges = BADGES.write().unwrap_or_else(PoisonError::into_inner);
    if !badges.iter().any(|other| other.id == badge.id) {
        badges.push(badge);
    }
}

/// Whether there was such a badge to take away.
pub fn remove_profile_badge(badge: &ProfileBadge) -> bool {
    let mut badges = BADGES.write().unwrap_or_else(PoisonError::into_inner);
    let before = badges.len();
    badges.retain(|other| other.id != badge.id);
    badges.len() < before
}

fn badges_of(user: &BadgeUser) -> Vec<Sign> {
    let badges = BADGES.read().unwrap_or_else(PoisonError::into_inner);
    ordered(&badges, user)
}

fn ordered(badges: &[&ProfileBadge], user: &BadgeUser) -> Vec<Sign> {
    let mut all = Vec::new();
    for badge in badges.iter().filter(|badge| (badge.should_show)(user)) {
        let signs = (badge.get_badges)(user);
        let at = match badge.position {
            Position::Start => 0,
            Position::End => all.len(),
        };
        all.splice(at..at, signs);
    }
    all
}

pub(super) fn install(found: Badges) -> Result<(), String> {
    // SAFETY: Discord's threads have not started, and the detours take what the
    // located functions do and forward it.
    unsafe {
        let row = hook::entry(found.row, row_detour as *const () as usize)?;
        let draw = hook::entry(found.draw, draw_detour as *const () as usize)?;
        let _ = FOUND.set(Found {
            draw: std::mem::transmute::<usize, DrawFn>(draw),
            row: std::mem::transmute::<usize, RowFn>(row),
            make: std::mem::transmute::<usize, MakeFn>(found.drawing.make),
            put: std::mem::transmute::<usize, PutFn>(found.drawing.put),
            person: found.person,
            badges: found.badges,
        });
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn draw_detour(
    out: *mut AnyElement,
    name: usize,
    length: usize,
    third: usize,
    fourth: usize,
    panel: *const u8,
    row: usize,
    app: usize,
) -> *mut AnyElement {
    /// Whether any was drawn, which the terminal tells once.
    static DRAWN: AtomicBool = AtomicBool::new(false);
    let found = FOUND.wait();
    let user_id = unsafe { panel.add(found.person).cast::<u64>().read() };
    let signs = std::panic::catch_unwind(|| badges_of(&BadgeUser { user_id }));
    let signs = signs
        .ok()
        .filter(|_| guard::allowed(guard::Part::Badges))
        .unwrap_or_default();
    let any = !signs.is_empty();
    let placed = signs.clone();
    if any {
        guard::acting(guard::Part::Badges);
    }
    NEXT.set(signs);
    let given = unsafe { (found.draw)(out, name, length, third, fourth, panel, row, app) };
    // Someone without any of Discord's has no row for them.
    let left = NEXT.take();
    let _ = std::panic::catch_unwind(|| {
        if !left.is_empty() {
            // SAFETY: what was just drawn, which may be nothing.
            unsafe { ui::signs_before(out, &left, user_id) };
        } else if any {
            // SAFETY: Discord's row, which starts with ours.
            unsafe { ui::label_first(out, &placed, user_id) };
        }
        if any && !DRAWN.swap(true, Ordering::Relaxed) {
            let place = if left.is_empty() { "in" } else { "without" };
            eprintln!("[waveycord] Badges drawn in a profile, {place} Discord's box.");
        }
    });
    given
}

unsafe extern "C" fn row_detour(
    name: usize,
    length: usize,
    looks: *mut u8,
    third: usize,
    fourth: usize,
) -> usize {
    let found = FOUND.wait();
    let signs = NEXT.take();
    if !signs.is_empty() {
        let placed = std::panic::catch_unwind(|| {
            // SAFETY: on the render thread, with the live `Vec` of nodes that the row is
            // about to take over.
            let badges = unsafe { looks.add(found.badges).cast::<Nodes>() };
            unsafe { put_first(found, badges, &signs) }
        });
        if !placed.is_ok_and(|placed| placed) {
            NEXT.set(signs);
        }
    }
    unsafe { (found.row)(name, length, looks, third, fourth) }
}

/// A `Vec` of nodes.
#[repr(C)]
struct Nodes {
    capacity: usize,
    start: *mut usize,
    length: usize,
}

/// Puts `signs` before the badges that are there, or else leaves all as it was.
unsafe fn put_first(found: &Found, badges: *mut Nodes, signs: &[Sign]) -> bool {
    let Some(heap) = HEAP.get() else {
        return false;
    };
    let ours = signs.iter().filter_map(|sign| {
        let path = icons::path(sign.icon)?;
        // SAFETY: one of Discord's rows is being drawn, so its colors are there.
        let color = unsafe { theme::color(sign.color) }?;
        Some((path, sign.size, color))
    });
    let ours = ours.collect::<Vec<_>>();
    if ours.len() != signs.len() {
        return false;
    }
    let mut made = Vec::with_capacity(ours.len());
    for (path, size, color) in ours {
        let Some(node) = views::empty() else {
            return false;
        };
        let mut room = Room([0; Drawing::SIZE]);
        // SAFETY: Discord's own builders. The second takes the node and the drawing over.
        made.push(unsafe {
            (found.make)(&raw mut room, path.as_ptr(), path.len(), size);
            let at = room.0.as_mut_ptr().add(Drawing::COLOR);
            at.cast::<[u32; 2]>().write_unaligned([1, color]);
            (found.put)(node.addr(), &raw mut room)
        });
    }
    // SAFETY: memory of Discord's own allocator takes the place of the other, whose nodes
    // move along with it.
    unsafe {
        let old = badges.read();
        let length = made.len() + old.length;
        let start = heap.room::<usize>(length);
        start.copy_from_nonoverlapping(made.as_ptr(), made.len());
        start
            .add(made.len())
            .copy_from_nonoverlapping(old.start, old.length);
        badges.write(Nodes {
            capacity: length,
            start,
            length,
        });
        if old.capacity > 0 {
            let size = old.capacity * size_of::<usize>();
            (heap.free)(old.start.cast(), size, align_of::<usize>());
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn badge(id: &'static str, position: Position) -> ProfileBadge {
        ProfileBadge {
            id,
            position,
            should_show: |user| user.user_id == 1,
            get_badges: |_| Vec::new(),
        }
    }

    fn sign(icon: &'static str) -> Sign {
        Sign {
            icon,
            size: 20.0,
            color: "",
            label: "",
        }
    }

    #[test]
    fn the_last_at_the_start_is_first() {
        let first = ProfileBadge {
            get_badges: |_| vec![sign("a"), sign("b")],
            ..badge("first", Position::Start)
        };
        let end = ProfileBadge {
            get_badges: |_| vec![sign("z")],
            ..badge("end", Position::End)
        };
        let last = ProfileBadge {
            get_badges: |_| vec![sign("c")],
            ..badge("last", Position::Start)
        };
        let all = [&first, &end, &last];
        let icons = |user_id| {
            let signs = ordered(&all, &BadgeUser { user_id });
            signs.iter().map(|sign| sign.icon).collect::<Vec<_>>()
        };
        assert_eq!(icons(1), ["c", "a", "b", "z"]);
        assert!(icons(2).is_empty());
    }

    #[test]
    fn a_badge_is_added_once_and_can_be_taken_away() {
        static BADGE: ProfileBadge = badge("test-only", Position::End);
        add_profile_badge(&BADGE);
        add_profile_badge(&BADGE);
        assert!(remove_profile_badge(&BADGE));
        assert!(!remove_profile_badge(&BADGE));
    }
}
