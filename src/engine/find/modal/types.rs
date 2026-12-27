//! What is found.
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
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
}

/// A text field, whose state is an entity of the app's.
#[derive(Debug, Serialize, Deserialize)]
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
#[derive(Debug, Serialize, Deserialize)]
pub struct Escape {
    /// `entry(out, name, length, kind, &closure)`, then `join(entry, window, app)`.
    pub entry: usize,
    pub join: usize,
    pub kind: u8,
    /// The methods of the closure that an entry boxes.
    pub methods: usize,
}
