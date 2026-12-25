//! An event, and what becomes of it.

/// One gateway event.
pub struct Event<'a> {
    /// Its name, like `MESSAGE_CREATE`.
    pub name: &'a str,
    pub(in crate::api) data: &'a [u8],
}

impl Event<'_> {
    /// Its data. Some events are large, so look at the name first.
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(self.data).ok()
    }

    /// As much of its data as `T` has.
    pub fn read<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_slice(self.data).ok()
    }
}

/// What becomes of an event.
#[derive(Clone)]
pub enum Action {
    Pass,
    /// Nothing that listens hears of it.
    Drop,
    /// It goes on with other data.
    Replace(serde_json::Value),
}

pub type Intercept = fn(&Event<'_>) -> Action;
