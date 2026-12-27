//! Which message the mouse is over. Discord draws a row again when it comes or goes, and
//! only the one that is hovered with buttons.
use std::cell::Cell;

thread_local! {
    static HOVERED: Cell<Option<u64>> = const { Cell::new(None) };
    /// Whether the row being drawn has had its buttons made.
    static BUTTONS: Cell<bool> = const { Cell::new(false) };
}

/// Whether the message was hovered when it was last drawn.
pub(in crate::api) fn hovered(message: u64) -> bool {
    HOVERED.get() == Some(message)
}

/// The buttons of the row being drawn are made.
pub(in crate::api) fn with_buttons() {
    BUTTONS.set(true);
}

/// Draws the row of `message`, and tells too whether the mouse came or went.
pub(super) fn watch<T>(message: Option<u64>, draw: impl FnOnce() -> T) -> (T, bool) {
    // One row may be drawn within another.
    let outer = BUTTONS.replace(false);
    let drawn = draw();
    let now = BUTTONS.replace(outer);
    let changed = message.is_some_and(|message| {
        let changed = now != hovered(message);
        if changed {
            HOVERED.set(now.then_some(message));
        }
        changed
    });
    (drawn, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_hovered_while_it_has_buttons() {
        assert_eq!(watch(Some(1), || 7), (7, false));
        assert_eq!(watch(Some(1), with_buttons), ((), true));
        assert!(hovered(1) && !hovered(2));
        assert_eq!(watch(Some(1), with_buttons), ((), false));
        // The next one is drawn before the last one is drawn again.
        assert_eq!(watch(Some(2), with_buttons), ((), true));
        assert_eq!(watch(Some(1), || ()), ((), false));
        assert!(hovered(2) && !hovered(1));
        assert_eq!(watch(Some(2), || ()), ((), true));
        assert!(!hovered(2));
        // What is drawn within a row says nothing of it.
        watch(Some(1), || watch(None, with_buttons));
        assert!(!hovered(1));
    }
}
