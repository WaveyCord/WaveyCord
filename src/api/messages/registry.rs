//! What plugins have registered.
use super::types::{Accessories, Button, Restyle, Strip};
use std::sync::{PoisonError, RwLock, RwLockReadGuard};

pub(super) static LOOKS: RwLock<Vec<Restyle>> = RwLock::new(Vec::new());

pub(super) static BUTTONS: RwLock<Vec<Button>> = RwLock::new(Vec::new());

pub(super) static ACCESSORIES: RwLock<Vec<Accessories>> = RwLock::new(Vec::new());

pub(super) static STRIPS: RwLock<Vec<Strip>> = RwLock::new(Vec::new());

pub(super) fn read<T>(from: &RwLock<Vec<T>>) -> RwLockReadGuard<'_, Vec<T>> {
    from.read().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn list<T: Copy>(from: &RwLock<Vec<T>>) -> Vec<T> {
    read(from).clone()
}

pub(super) fn add<T>(to: &RwLock<Vec<T>>, new: T) {
    to.write().unwrap_or_else(PoisonError::into_inner).push(new);
}

pub fn add_button(button: Button) {
    add(&BUTTONS, button);
}

pub fn add_accessory(accessory: Accessories) {
    add(&ACCESSORIES, accessory);
}

/// Has the messages that `look` picks drawn in other colors.
pub fn restyle(look: Restyle) {
    add(&LOOKS, look);
}

pub fn strip_components(strip: Strip) {
    add(&STRIPS, strip);
}
