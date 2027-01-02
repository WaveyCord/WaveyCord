//! Replaces the avatar crop slider maximum and zoom clamping bounds when enabled.
use super::{
    find::{self, CropZoom},
    settings::SETTINGS,
};
use crate::engine::patch::{Patch, function};
use std::{ffi::c_void, sync::OnceLock};

const SLIDER_MIN_OFFSET: usize = 0xe0;
const SLIDER_MAX_OFFSET: usize = 0xe4;

/// Image crop tool state layout shared with Discord's crop zoom setter.
#[repr(C)]
pub(super) struct ImageCropState {
    pub(super) _head: [u8; 8],
    pub(super) img_w: f32,
    pub(super) img_h: f32,
    pub(super) crop_w: f32,
    pub(super) crop_h: f32,
    pub(super) max_y: f32,
    pub(super) min_y: f32,
    pub(super) min_x: f32,
    pub(super) max_x: f32,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) zoom: f32,
}

type SliderPropsFn = unsafe extern "C" fn(out: *mut u8, edit_image: *const c_void) -> *mut u8;
type SetZoomFn = unsafe extern "C" fn(state: *mut ImageCropState, zoom: f32);

static SLIDER_PROPS: OnceLock<SliderPropsFn> = OnceLock::new();
static SET_ZOOM: OnceLock<SetZoomFn> = OnceLock::new();

pub fn ready() -> bool {
    SLIDER_PROPS.get().is_some() && SET_ZOOM.get().is_some()
}

pub(crate) static PATCH: Patch<CropZoom> = Patch {
    name: "Avatar crop zoom limit",
    find: |discord| find::find(discord.index),
    replacement: &[
        function(
            |found| found.slider_props,
            &SLIDER_PROPS,
            slider_props_detour,
        ),
        function(|found| found.set_zoom, &SET_ZOOM, set_zoom_detour),
    ],
    ..Patch::BASE
};

/// Updates zoom and recomputes pan bounds without exceeding `max_zoom` or panicking on invalid inputs.
pub(super) fn apply_zoom(state: &mut ImageCropState, zoom: f32, max_zoom: f32) {
    let max_zoom = if max_zoom.is_finite() && max_zoom >= 1.0 {
        max_zoom
    } else {
        1.0
    };
    let z = if zoom.is_nan() {
        1.0
    } else {
        zoom.max(1.0).min(max_zoom)
    };
    let (min_x, max_x) = pan_bounds(state.img_w * z - state.crop_w);
    let (min_y, max_y) = pan_bounds(state.img_h * z - state.crop_h);
    state.zoom = z;
    state.min_x = min_x;
    state.max_x = max_x;
    state.min_y = min_y;
    state.max_y = max_y;
    state.x = clamp_safe(state.x, min_x, max_x);
    state.y = clamp_safe(state.y, min_y, max_y);
}

fn pan_bounds(delta: f32) -> (f32, f32) {
    if delta <= 0.0 || !delta.is_finite() {
        return (0.0, 0.0);
    }
    let half = delta * 0.5;
    let lo = f32::from_bits(half.to_bits() | 0x8000_0000);
    if lo <= half { (lo, half) } else { (0.0, 0.0) }
}

fn clamp_safe(value: f32, min: f32, max: f32) -> f32 {
    if !value.is_finite() || min > max {
        0.0
    } else {
        value.clamp(min, max)
    }
}

unsafe extern "C" fn slider_props_detour(out: *mut u8, edit_image: *const c_void) -> *mut u8 {
    let result = unsafe { SLIDER_PROPS.wait()(out, edit_image) };
    if !out.is_null() {
        let _ = std::panic::catch_unwind(|| {
            let settings = SETTINGS.get();
            if !settings.enabled {
                return;
            }
            let max_zoom = settings.multiplier() as f32;
            unsafe {
                let min_ptr = out.add(SLIDER_MIN_OFFSET).cast::<f32>();
                let max_ptr = out.add(SLIDER_MAX_OFFSET).cast::<f32>();
                if *min_ptr == 1.0 && *max_ptr == 2.0 {
                    *max_ptr = max_zoom;
                }
            }
        });
    }
    result
}

unsafe extern "C" fn set_zoom_detour(state: *mut ImageCropState, zoom: f32) {
    if state.is_null() {
        unsafe { SET_ZOOM.wait()(state, zoom) };
        return;
    }
    let max_zoom = std::panic::catch_unwind(|| {
        let settings = SETTINGS.get();
        settings.enabled.then(|| settings.multiplier() as f32)
    })
    .ok()
    .flatten();
    match max_zoom {
        Some(max_zoom) => unsafe { apply_zoom(&mut *state, zoom, max_zoom) },
        None => unsafe { SET_ZOOM.wait()(state, zoom) },
    }
}
