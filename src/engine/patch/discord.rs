//! What patches look at.
use super::Version;
use crate::engine::{
    find::{self, icons::Icons, message::Messages, node::Nodes, ui::Ui},
    index::Index,
};
use std::sync::OnceLock;

/// The version of Discord that patches look at, and what several of them need of it.
pub struct Discord<'a> {
    pub index: &'a Index,
    pub version: Option<Version>,
    given: Option<&'a Ui>,
    ui: OnceLock<Result<Ui, String>>,
    icons: OnceLock<Result<Icons, String>>,
    nodes: OnceLock<Result<Nodes, String>>,
    messages: OnceLock<Result<Messages, String>>,
}

impl<'a> Discord<'a> {
    pub fn new(index: &'a Index, version: Option<Version>) -> Self {
        Self {
            index,
            version,
            given: None,
            ui: OnceLock::new(),
            icons: OnceLock::new(),
            nodes: OnceLock::new(),
            messages: OnceLock::new(),
        }
    }

    /// Spares looking for the elements again.
    pub fn with_ui(mut self, ui: &'a Ui) -> Self {
        self.given = Some(ui);
        self
    }

    pub fn ui(&self) -> Result<&Ui, String> {
        if let Some(ui) = self.given {
            return Ok(ui);
        }
        let ui = self.ui.get_or_init(|| find::ui::find(self.index));
        ui.as_ref().map_err(Clone::clone)
    }

    /// The elements that were looked for, to keep.
    pub fn into_ui(self) -> Result<Ui, String> {
        let _ = self.ui();
        self.ui.into_inner().ok_or("the elements were given")?
    }

    pub fn icons(&self) -> Result<&Icons, String> {
        let icons = self.icons.get_or_init(|| find::icons::find(self.index));
        icons.as_ref().map_err(Clone::clone)
    }

    pub fn nodes(&self) -> Result<&Nodes, String> {
        let nodes = self.nodes.get_or_init(|| {
            let style = self.ui()?.style.as_ref().ok_or("text cannot be styled")?;
            find::node::find(self.index, style.text_color)
        });
        nodes.as_ref().map_err(Clone::clone)
    }

    pub fn messages(&self) -> Result<&Messages, String> {
        let messages = self
            .messages
            .get_or_init(|| find::message::find(self.index, self.nodes()?));
        messages.as_ref().map_err(Clone::clone)
    }
}
