//! What our pages of the tools have in common.
use crate::{
    style::ALIGN_CENTER,
    ui::{self, Div, kit},
};

/// Of what stands for code, on dark and on light alike.
pub(super) const TAG: u32 = 0x5a9c_f8ff;
pub(super) const NAME: u32 = 0x4db6_c9ff;
pub(super) const VALUE: u32 = 0xe58a_4fff;
pub(super) const QUIET: u32 = 0x8f8f_8fff;

/// In rems: how high a line is, and how far one in another is from its start.
const HEIGHT: f32 = 1.125;
const STEP: f32 = 0.75;

pub(super) fn join(mut parent: Div, child: Div) -> Div {
    let mut out = Div::room();
    // SAFETY: both are ours, and given away.
    unsafe { ui::add(&raw mut out, &raw mut parent, child) };
    out
}

pub(super) fn filled(parent: Div, texts: impl IntoIterator<Item = Option<Div>>) -> Div {
    texts.into_iter().flatten().fold(parent, join)
}

pub(super) fn indented(depth: usize, inside: Option<Div>) -> Option<Div> {
    let row = ui::row(|pen| {
        pen.full_width();
        pen.tall(HEIGHT);
        pen.no_shrink();
        pen.align_items(ALIGN_CENTER);
        pen.padding_left(0.5 + STEP * depth as f32);
    })?;
    Some(filled(row, [inside]))
}

/// What tells whether a line is open, or as much room for one that cannot be.
pub(super) fn arrow(open: Option<bool>) -> Option<Div> {
    let mut arrow = ui::row(|pen| {
        pen.square_rems(0.875);
        pen.no_shrink();
    })?;
    let icon = open.map(|open| {
        if open {
            "ChevronSmallDown"
        } else {
            "ChevronSmallRight"
        }
    });
    if let Some(mut icon) = icon.and_then(|icon| kit::small_icon(icon, 12.0, QUIET)) {
        ui::push_child(&mut arrow, &mut icon);
    }
    Some(arrow)
}
